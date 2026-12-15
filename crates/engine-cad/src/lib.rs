use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::io::Cursor;
use std::path::Path;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use dxf::entities::{Entity, EntityType};
use dxf::Drawing;
use resvg::{tiny_skia, usvg};
use rustykit_core::{KitError, KitResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CadLayerInfo {
    pub name: String,
    pub color: String,
    pub is_on: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundingBox {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone)]
enum CadPrimitive {
    Line {
        layer: String,
        color: String,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
    Polyline {
        layer: String,
        color: String,
        points: Vec<(f64, f64)>,
        closed: bool,
    },
    Circle {
        layer: String,
        color: String,
        cx: f64,
        cy: f64,
        r: f64,
    },
    Arc {
        layer: String,
        color: String,
        cx: f64,
        cy: f64,
        r: f64,
        start_deg: f64,
        end_deg: f64,
    },
    Ellipse {
        layer: String,
        color: String,
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        rotation_rad: f64,
        start_param: f64,
        end_param: f64,
    },
    Text {
        layer: String,
        color: String,
        x: f64,
        y: f64,
        height: f64,
        text: String,
    },
    Point {
        layer: String,
        color: String,
        x: f64,
        y: f64,
    },
}

struct DxfScene {
    layers: Vec<CadLayerInfo>,
    entity_counts: BTreeMap<String, usize>,
    total_entities: usize,
    bbox: BoundingBox,
    primitives: Vec<CadPrimitive>,
}

/// Execute a CAD engine mode: `dxf-viewer` or `dxf-to-pdf`.
pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        "dxf-viewer" => execute_dxf_viewer(&params),
        "dxf-to-pdf" => execute_dxf_to_pdf(&params),
        other => Err(KitError::UnsupportedFormat(format!(
            "Unsupported CAD mode: {other}"
        ))),
    }
}

fn load_drawing(params: &Value) -> KitResult<Drawing> {
    if let Some(path_str) = params.get("path").and_then(|v| v.as_str()) {
        let p = Path::new(path_str);
        if !p.exists() {
            return Err(KitError::InvalidInput(format!(
                "DXF file does not exist: {}",
                p.display()
            )));
        }
        Drawing::load_file(p)
            .map_err(|e| KitError::ParseError(format!("Failed parsing DXF file: {e}")))
    } else if let Some(content) = params.get("content").and_then(|v| v.as_str()) {
        let mut cursor = Cursor::new(content.as_bytes());
        Drawing::load(&mut cursor)
            .map_err(|e| KitError::ParseError(format!("Failed parsing DXF content: {e}")))
    } else {
        Err(KitError::InvalidInput(
            "Expected 'path' or 'content' parameter for DXF".to_string(),
        ))
    }
}

fn execute_dxf_viewer(params: &Value) -> KitResult<Value> {
    let drawing = load_drawing(params)?;
    let scene = extract_scene(&drawing);

    let width = params
        .get("width")
        .and_then(|v| v.as_u64())
        .map(|v| (v as u32).clamp(128, 4096))
        .unwrap_or(1000);
    let height = params
        .get("height")
        .and_then(|v| v.as_u64())
        .map(|v| (v as u32).clamp(128, 4096))
        .unwrap_or(800);
    let background = params
        .get("background")
        .and_then(|v| v.as_str())
        .unwrap_or("#FFFFFF");
    let render_png = params
        .get("render_png")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let svg = render_scene_svg(&scene, width, height, background);

    let mut png_base64: Option<String> = None;
    let mut png_data_uri: Option<String> = None;
    if render_png {
        let png_bytes = rasterize_svg_to_png(&svg)?;
        let b64 = B64.encode(&png_bytes);
        png_data_uri = Some(format!("data:image/png;base64,{b64}"));
        png_base64 = Some(b64);
    }

    if let Some(out_str) = params.get("output_path").and_then(|v| v.as_str()) {
        let out_path = Path::new(out_str);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        if out_path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        {
            let png_bytes = rasterize_svg_to_png(&svg)?;
            std::fs::write(out_path, &png_bytes)?;
        } else {
            std::fs::write(out_path, svg.as_bytes())?;
        }
    }

    Ok(json!({
        "total_entities": scene.total_entities,
        "entity_counts": scene.entity_counts,
        "layers": scene.layers,
        "bounding_box": scene.bbox,
        "width": width,
        "height": height,
        "svg": svg,
        "png_base64": png_base64,
        "png_data_uri": png_data_uri,
    }))
}

fn execute_dxf_to_pdf(params: &Value) -> KitResult<Value> {
    let drawing = load_drawing(params)?;
    let scene = extract_scene(&drawing);

    let default_landscape = scene.bbox.width > scene.bbox.height;
    let page_width_pt = params
        .get("page_width_pt")
        .and_then(|v| v.as_f64())
        .unwrap_or(if default_landscape { 842.0 } else { 595.0 });
    let page_height_pt = params
        .get("page_height_pt")
        .and_then(|v| v.as_f64())
        .unwrap_or(if default_landscape { 595.0 } else { 842.0 });
    let margin_pt = params
        .get("margin_pt")
        .and_then(|v| v.as_f64())
        .unwrap_or(36.0);

    let svg = render_scene_svg(&scene, 1000, 800, "#FFFFFF");
    let png_bytes = rasterize_svg_to_png(&svg)?;
    let png_base64 = B64.encode(&png_bytes);

    let pdf_bytes = render_scene_vector_pdf(&scene, page_width_pt, page_height_pt, margin_pt);
    let pdf_base64 = B64.encode(&pdf_bytes);

    let written_path = if let Some(out_str) = params.get("output_path").and_then(|v| v.as_str()) {
        let out_path = Path::new(out_str);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(out_path, &pdf_bytes)?;
        Some(out_str.to_string())
    } else {
        None
    };

    Ok(json!({
        "total_entities": scene.total_entities,
        "entity_counts": scene.entity_counts,
        "layers": scene.layers,
        "bounding_box": scene.bbox,
        "page_width_pt": page_width_pt,
        "page_height_pt": page_height_pt,
        "pdf_size_bytes": pdf_bytes.len(),
        "pdf_base64": pdf_base64,
        "svg": svg,
        "png_base64": png_base64,
        "output_path": written_path,
    }))
}

fn extract_scene(drawing: &Drawing) -> DxfScene {
    let mut layer_colors: BTreeMap<String, String> = BTreeMap::new();
    let mut layers: Vec<CadLayerInfo> = Vec::new();
    for layer in drawing.layers() {
        let color = layer
            .color
            .index()
            .map(|i| aci_to_hex(i as i16))
            .unwrap_or("#1E293B")
            .to_string();
        layer_colors.insert(layer.name.clone(), color.clone());
        layers.push(CadLayerInfo {
            name: layer.name.clone(),
            color,
            is_on: layer.is_layer_on,
        });
    }

    let mut entity_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_entities = 0usize;
    let mut primitives = Vec::new();
    let mut bounds = BoundsTracker::default();

    for entity in drawing.entities() {
        total_entities += 1;
        let kind_name = entity_type_label(&entity.specific);
        *entity_counts.entry(kind_name.to_string()).or_insert(0) += 1;

        let layer_name = entity.common.layer.clone();
        let color = resolve_entity_color(entity, &layer_colors);

        match &entity.specific {
            EntityType::Line(line) => {
                let (x1, y1) = (line.p1.x, line.p1.y);
                let (x2, y2) = (line.p2.x, line.p2.y);
                bounds.include(x1, y1);
                bounds.include(x2, y2);
                primitives.push(CadPrimitive::Line {
                    layer: layer_name,
                    color,
                    x1,
                    y1,
                    x2,
                    y2,
                });
            }
            EntityType::Circle(circle) => {
                let (cx, cy, r) = (circle.center.x, circle.center.y, circle.radius.abs());
                bounds.include(cx - r, cy - r);
                bounds.include(cx + r, cy + r);
                primitives.push(CadPrimitive::Circle {
                    layer: layer_name,
                    color,
                    cx,
                    cy,
                    r,
                });
            }
            EntityType::Arc(arc) => {
                let (cx, cy, r) = (arc.center.x, arc.center.y, arc.radius.abs());
                for pt in sample_arc_points(cx, cy, r, arc.start_angle, arc.end_angle, 24) {
                    bounds.include(pt.0, pt.1);
                }
                primitives.push(CadPrimitive::Arc {
                    layer: layer_name,
                    color,
                    cx,
                    cy,
                    r,
                    start_deg: arc.start_angle,
                    end_deg: arc.end_angle,
                });
            }
            EntityType::LwPolyline(lw) => {
                let pts: Vec<(f64, f64)> = lw.vertices.iter().map(|v| (v.x, v.y)).collect();
                for &(x, y) in &pts {
                    bounds.include(x, y);
                }
                if !pts.is_empty() {
                    primitives.push(CadPrimitive::Polyline {
                        layer: layer_name,
                        color,
                        points: pts,
                        closed: lw.is_closed(),
                    });
                }
            }
            EntityType::Polyline(poly) => {
                let pts: Vec<(f64, f64)> = poly
                    .vertices()
                    .map(|v| (v.location.x, v.location.y))
                    .collect();
                for &(x, y) in &pts {
                    bounds.include(x, y);
                }
                if !pts.is_empty() {
                    primitives.push(CadPrimitive::Polyline {
                        layer: layer_name,
                        color,
                        points: pts,
                        closed: poly.is_closed(),
                    });
                }
            }
            EntityType::Ellipse(ell) => {
                let cx = ell.center.x;
                let cy = ell.center.y;
                let rx = (ell.major_axis.x.powi(2) + ell.major_axis.y.powi(2)).sqrt();
                let ry = rx * ell.minor_axis_ratio.abs();
                let rot = ell.major_axis.y.atan2(ell.major_axis.x);
                let max_r = rx.max(ry);
                bounds.include(cx - max_r, cy - max_r);
                bounds.include(cx + max_r, cy + max_r);
                primitives.push(CadPrimitive::Ellipse {
                    layer: layer_name,
                    color,
                    cx,
                    cy,
                    rx,
                    ry,
                    rotation_rad: rot,
                    start_param: ell.start_parameter,
                    end_param: ell.end_parameter,
                });
            }
            EntityType::Spline(spl) => {
                let pts: Vec<(f64, f64)> = if !spl.fit_points.is_empty() {
                    spl.fit_points.iter().map(|p| (p.x, p.y)).collect()
                } else {
                    spl.control_points.iter().map(|p| (p.x, p.y)).collect()
                };
                for &(x, y) in &pts {
                    bounds.include(x, y);
                }
                if !pts.is_empty() {
                    primitives.push(CadPrimitive::Polyline {
                        layer: layer_name,
                        color,
                        points: pts,
                        closed: spl.is_closed(),
                    });
                }
            }
            EntityType::Text(txt) => {
                let x = txt.location.x;
                let y = txt.location.y;
                let h = txt.text_height.max(1.0);
                bounds.include(x, y);
                bounds.include(x + h * txt.value.len() as f64 * 0.5, y + h);
                primitives.push(CadPrimitive::Text {
                    layer: layer_name,
                    color,
                    x,
                    y,
                    height: h,
                    text: txt.value.clone(),
                });
            }
            EntityType::MText(mtxt) => {
                let x = mtxt.insertion_point.x;
                let y = mtxt.insertion_point.y;
                let h = mtxt.initial_text_height.max(1.0);
                bounds.include(x, y);
                primitives.push(CadPrimitive::Text {
                    layer: layer_name,
                    color,
                    x,
                    y,
                    height: h,
                    text: mtxt.text.clone(),
                });
            }
            EntityType::ModelPoint(pt) => {
                bounds.include(pt.location.x, pt.location.y);
                primitives.push(CadPrimitive::Point {
                    layer: layer_name,
                    color,
                    x: pt.location.x,
                    y: pt.location.y,
                });
            }
            _ => {}
        }
    }

    let bbox = bounds.finish();
    DxfScene {
        layers,
        entity_counts,
        total_entities,
        bbox,
        primitives,
    }
}

fn render_scene_svg(scene: &DxfScene, width: u32, height: u32, background: &str) -> String {
    let pad = 32.0;
    let avail_w = (width as f64 - 2.0 * pad).max(1.0);
    let avail_h = (height as f64 - 2.0 * pad).max(1.0);
    let dw = scene.bbox.width.max(1e-6);
    let dh = scene.bbox.height.max(1e-6);
    let scale = (avail_w / dw).min(avail_h / dh);

    let offset_x = pad + (avail_w - dw * scale) * 0.5;
    let offset_y = pad + (avail_h - dh * scale) * 0.5;

    let map_pt = |x: f64, y: f64| -> (f64, f64) {
        let sx = offset_x + (x - scene.bbox.min_x) * scale;
        let sy = offset_y + (scene.bbox.max_y - y) * scale;
        (sx, sy)
    };

    let stroke_w = 1.4_f64;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\">\n"
    );
    svg.push_str(&format!(
        "  <rect width=\"100%\" height=\"100%\" fill=\"{background}\"/>\n"
    ));

    // Group primitives by layer name
    let mut by_layer: BTreeMap<&str, Vec<&CadPrimitive>> = BTreeMap::new();
    for prim in &scene.primitives {
        let layer = match prim {
            CadPrimitive::Line { layer, .. }
            | CadPrimitive::Polyline { layer, .. }
            | CadPrimitive::Circle { layer, .. }
            | CadPrimitive::Arc { layer, .. }
            | CadPrimitive::Ellipse { layer, .. }
            | CadPrimitive::Text { layer, .. }
            | CadPrimitive::Point { layer, .. } => layer.as_str(),
        };
        by_layer.entry(layer).or_default().push(prim);
    }

    for (layer, items) in by_layer {
        let escaped_layer = escape_xml(layer);
        svg.push_str(&format!("  <g data-layer=\"{escaped_layer}\">\n"));
        for prim in items {
            match prim {
                CadPrimitive::Line {
                    color,
                    x1,
                    y1,
                    x2,
                    y2,
                    ..
                } => {
                    let (sx1, sy1) = map_pt(*x1, *y1);
                    let (sx2, sy2) = map_pt(*x2, *y2);
                    svg.push_str(&format!(
                        "    <line x1=\"{sx1:.2}\" y1=\"{sy1:.2}\" x2=\"{sx2:.2}\" y2=\"{sy2:.2}\" stroke=\"{color}\" stroke-width=\"{stroke_w:.2}\" stroke-linecap=\"round\"/>\n"
                    ));
                }
                CadPrimitive::Polyline {
                    color,
                    points,
                    closed,
                    ..
                } => {
                    let mapped: Vec<String> = points
                        .iter()
                        .map(|(x, y)| {
                            let (sx, sy) = map_pt(*x, *y);
                            format!("{sx:.2},{sy:.2}")
                        })
                        .collect();
                    let tag = if *closed { "polygon" } else { "polyline" };
                    svg.push_str(&format!(
                        "    <{tag} points=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{stroke_w:.2}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>\n",
                        mapped.join(" ")
                    ));
                }
                CadPrimitive::Circle {
                    color, cx, cy, r, ..
                } => {
                    let (scx, scy) = map_pt(*cx, *cy);
                    let sr = r * scale;
                    svg.push_str(&format!(
                        "    <circle cx=\"{scx:.2}\" cy=\"{scy:.2}\" r=\"{sr:.2}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{stroke_w:.2}\"/>\n"
                    ));
                }
                CadPrimitive::Arc {
                    color,
                    cx,
                    cy,
                    r,
                    start_deg,
                    end_deg,
                    ..
                } => {
                    let pts = sample_arc_points(*cx, *cy, *r, *start_deg, *end_deg, 48);
                    if let Some((first, rest)) = pts.split_first() {
                        let (sx0, sy0) = map_pt(first.0, first.1);
                        let mut d = format!("M{sx0:.2},{sy0:.2}");
                        for (px, py) in rest {
                            let (sx, sy) = map_pt(*px, *py);
                            d.push_str(&format!(" L{sx:.2},{sy:.2}"));
                        }
                        svg.push_str(&format!(
                            "    <path d=\"{d}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{stroke_w:.2}\" stroke-linecap=\"round\"/>\n"
                        ));
                    }
                }
                CadPrimitive::Ellipse {
                    color,
                    cx,
                    cy,
                    rx,
                    ry,
                    rotation_rad,
                    start_param,
                    end_param,
                    ..
                } => {
                    let pts = sample_ellipse_points(
                        *cx,
                        *cy,
                        *rx,
                        *ry,
                        *rotation_rad,
                        *start_param,
                        *end_param,
                        64,
                    );
                    if let Some((first, rest)) = pts.split_first() {
                        let (sx0, sy0) = map_pt(first.0, first.1);
                        let mut d = format!("M{sx0:.2},{sy0:.2}");
                        for (px, py) in rest {
                            let (sx, sy) = map_pt(*px, *py);
                            d.push_str(&format!(" L{sx:.2},{sy:.2}"));
                        }
                        svg.push_str(&format!(
                            "    <path d=\"{d}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{stroke_w:.2}\" stroke-linecap=\"round\"/>\n"
                        ));
                    }
                }
                CadPrimitive::Text {
                    color,
                    x,
                    y,
                    height,
                    text,
                    ..
                } => {
                    let (sx, sy) = map_pt(*x, *y);
                    let font_px = (*height * scale).clamp(8.0, 72.0);
                    let esc = escape_xml(text);
                    svg.push_str(&format!(
                        "    <text x=\"{sx:.2}\" y=\"{sy:.2}\" font-family=\"sans-serif\" font-size=\"{font_px:.1}\" fill=\"{color}\">{esc}</text>\n"
                    ));
                }
                CadPrimitive::Point { color, x, y, .. } => {
                    let (sx, sy) = map_pt(*x, *y);
                    svg.push_str(&format!(
                        "    <circle cx=\"{sx:.2}\" cy=\"{sy:.2}\" r=\"2.0\" fill=\"{color}\"/>\n"
                    ));
                }
            }
        }
        svg.push_str("  </g>\n");
    }

    svg.push_str("</svg>");
    svg
}

fn rasterize_svg_to_png(svg: &str) -> KitResult<Vec<u8>> {
    let opt = usvg::Options::default();
    let tree = usvg::Tree::from_str(svg, &opt)
        .map_err(|e| KitError::ExecutionFailed(format!("SVG parse error: {e}")))?;
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).ok_or_else(|| {
        KitError::ExecutionFailed("Failed allocating raster pixmap for SVG".to_string())
    })?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|e| KitError::ExecutionFailed(format!("PNG encode error: {e}")))
}

/// Generate a pure-Rust vector PDF 1.4 document from the DXF primitives.
fn render_scene_vector_pdf(
    scene: &DxfScene,
    page_w: f64,
    page_h: f64,
    margin: f64,
) -> Vec<u8> {
    let avail_w = (page_w - 2.0 * margin).max(1.0);
    let avail_h = (page_h - 2.0 * margin).max(1.0);
    let dw = scene.bbox.width.max(1e-6);
    let dh = scene.bbox.height.max(1e-6);
    let scale = (avail_w / dw).min(avail_h / dh);
    let offset_x = margin + (avail_w - dw * scale) * 0.5;
    let offset_y = margin + (avail_h - dh * scale) * 0.5;

    // PDF coordinate space is already Y-up (origin at bottom-left), matching DXF!
    let map_pt = |x: f64, y: f64| -> (f64, f64) {
        let px = offset_x + (x - scene.bbox.min_x) * scale;
        let py = offset_y + (y - scene.bbox.min_y) * scale;
        (px, py)
    };

    let mut stream = String::new();
    stream.push_str("1 J 1 j 0.9 w\n");

    for prim in &scene.primitives {
        match prim {
            CadPrimitive::Line {
                color,
                x1,
                y1,
                x2,
                y2,
                ..
            } => {
                let (r, g, b) = hex_to_pdf_rgb(color);
                let (px1, py1) = map_pt(*x1, *y1);
                let (px2, py2) = map_pt(*x2, *y2);
                stream.push_str(&format!(
                    "{r:.3} {g:.3} {b:.3} RG {px1:.2} {py1:.2} m {px2:.2} {py2:.2} l S\n"
                ));
            }
            CadPrimitive::Polyline {
                color,
                points,
                closed,
                ..
            } => {
                if let Some((first, rest)) = points.split_first() {
                    let (r, g, b) = hex_to_pdf_rgb(color);
                    let (px0, py0) = map_pt(first.0, first.1);
                    stream.push_str(&format!("{r:.3} {g:.3} {b:.3} RG {px0:.2} {py0:.2} m "));
                    for (x, y) in rest {
                        let (px, py) = map_pt(*x, *y);
                        stream.push_str(&format!("{px:.2} {py:.2} l "));
                    }
                    stream.push_str(if *closed { "s\n" } else { "S\n" });
                }
            }
            CadPrimitive::Circle {
                color, cx, cy, r, ..
            } => {
                let (cr, cg, cb) = hex_to_pdf_rgb(color);
                let pts = sample_arc_points(*cx, *cy, *r, 0.0, 360.0, 64);
                if let Some((first, rest)) = pts.split_first() {
                    let (px0, py0) = map_pt(first.0, first.1);
                    stream.push_str(&format!("{cr:.3} {cg:.3} {cb:.3} RG {px0:.2} {py0:.2} m "));
                    for (x, y) in rest {
                        let (px, py) = map_pt(*x, *y);
                        stream.push_str(&format!("{px:.2} {py:.2} l "));
                    }
                    stream.push_str("s\n");
                }
            }
            CadPrimitive::Arc {
                color,
                cx,
                cy,
                r,
                start_deg,
                end_deg,
                ..
            } => {
                let (cr, cg, cb) = hex_to_pdf_rgb(color);
                let pts = sample_arc_points(*cx, *cy, *r, *start_deg, *end_deg, 48);
                if let Some((first, rest)) = pts.split_first() {
                    let (px0, py0) = map_pt(first.0, first.1);
                    stream.push_str(&format!("{cr:.3} {cg:.3} {cb:.3} RG {px0:.2} {py0:.2} m "));
                    for (x, y) in rest {
                        let (px, py) = map_pt(*x, *y);
                        stream.push_str(&format!("{px:.2} {py:.2} l "));
                    }
                    stream.push_str("S\n");
                }
            }
            CadPrimitive::Ellipse {
                color,
                cx,
                cy,
                rx,
                ry,
                rotation_rad,
                start_param,
                end_param,
                ..
            } => {
                let (cr, cg, cb) = hex_to_pdf_rgb(color);
                let pts = sample_ellipse_points(
                    *cx,
                    *cy,
                    *rx,
                    *ry,
                    *rotation_rad,
                    *start_param,
                    *end_param,
                    64,
                );
                if let Some((first, rest)) = pts.split_first() {
                    let (px0, py0) = map_pt(first.0, first.1);
                    stream.push_str(&format!("{cr:.3} {cg:.3} {cb:.3} RG {px0:.2} {py0:.2} m "));
                    for (x, y) in rest {
                        let (px, py) = map_pt(*x, *y);
                        stream.push_str(&format!("{px:.2} {py:.2} l "));
                    }
                    stream.push_str("S\n");
                }
            }
            CadPrimitive::Point { color, x, y, .. } => {
                let (cr, cg, cb) = hex_to_pdf_rgb(color);
                let (px, py) = map_pt(*x, *y);
                stream.push_str(&format!(
                    "{cr:.3} {cg:.3} {cb:.3} rg {px:.2} {py:.2} 1.5 1.5 re f\n"
                ));
            }
            CadPrimitive::Text {
                color,
                x,
                y,
                height,
                text,
                ..
            } => {
                let (cr, cg, cb) = hex_to_pdf_rgb(color);
                let (px, py) = map_pt(*x, *y);
                let font_pt = (*height * scale).clamp(6.0, 48.0);
                let safe_text = escape_pdf_text(text);
                stream.push_str(&format!(
                    "BT /F1 {font_pt:.1} Tf {cr:.3} {cg:.3} {cb:.3} rg {px:.2} {py:.2} Td ({safe_text}) Tj ET\n"
                ));
            }
        }
    }

    build_pdf_document(page_w, page_h, stream.as_bytes())
}

fn build_pdf_document(page_w: f64, page_h: f64, content_stream: &[u8]) -> Vec<u8> {
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets = Vec::new();

    // Obj 1: Catalog
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    // Obj 2: Pages
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

    // Obj 3: Page
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
        )
        .as_bytes(),
    );

    // Obj 4: Standard Helvetica font
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        b"4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
    );

    // Obj 5: Content stream
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!("5 0 obj\n<< /Length {} >>\nstream\n", content_stream.len()).as_bytes(),
    );
    pdf.extend_from_slice(content_stream);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for off in offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
        )
        .as_bytes(),
    );
    pdf
}

fn sample_arc_points(
    cx: f64,
    cy: f64,
    r: f64,
    start_deg: f64,
    end_deg: f64,
    steps: usize,
) -> Vec<(f64, f64)> {
    let mut sweep = end_deg - start_deg;
    if sweep <= 0.0 {
        sweep += 360.0;
    }
    let steps = steps.max(4);
    (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let rad = (start_deg + sweep * t).to_radians();
            (cx + r * rad.cos(), cy + r * rad.sin())
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn sample_ellipse_points(
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    rot: f64,
    start_param: f64,
    end_param: f64,
    steps: usize,
) -> Vec<(f64, f64)> {
    let mut sweep = end_param - start_param;
    if sweep <= 0.0 {
        sweep += 2.0 * PI;
    }
    let cos_r = rot.cos();
    let sin_r = rot.sin();
    let steps = steps.max(8);
    (0..=steps)
        .map(|i| {
            let t = start_param + sweep * (i as f64 / steps as f64);
            let lx = rx * t.cos();
            let ly = ry * t.sin();
            (cx + lx * cos_r - ly * sin_r, cy + lx * sin_r + ly * cos_r)
        })
        .collect()
}

#[derive(Default)]
struct BoundsTracker {
    has_any: bool,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl BoundsTracker {
    fn include(&mut self, x: f64, y: f64) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        if !self.has_any {
            self.has_any = true;
            self.min_x = x;
            self.max_x = x;
            self.min_y = y;
            self.max_y = y;
        } else {
            self.min_x = self.min_x.min(x);
            self.max_x = self.max_x.max(x);
            self.min_y = self.min_y.min(y);
            self.max_y = self.max_y.max(y);
        }
    }

    fn finish(self) -> BoundingBox {
        if !self.has_any {
            BoundingBox {
                min_x: 0.0,
                min_y: 0.0,
                max_x: 100.0,
                max_y: 100.0,
                width: 100.0,
                height: 100.0,
            }
        } else {
            let w = (self.max_x - self.min_x).max(1.0);
            let h = (self.max_y - self.min_y).max(1.0);
            BoundingBox {
                min_x: self.min_x,
                min_y: self.min_y,
                max_x: self.max_x,
                max_y: self.max_y,
                width: w,
                height: h,
            }
        }
    }
}

fn entity_type_label(specific: &EntityType) -> &'static str {
    match specific {
        EntityType::Line(_) => "LINE",
        EntityType::Circle(_) => "CIRCLE",
        EntityType::Arc(_) => "ARC",
        EntityType::LwPolyline(_) => "LWPOLYLINE",
        EntityType::Polyline(_) => "POLYLINE",
        EntityType::Ellipse(_) => "ELLIPSE",
        EntityType::Spline(_) => "SPLINE",
        EntityType::Text(_) => "TEXT",
        EntityType::MText(_) => "MTEXT",
        EntityType::ModelPoint(_) => "POINT",
        EntityType::Insert(_) => "INSERT",
        _ => "OTHER",
    }
}

fn resolve_entity_color(entity: &Entity, layer_colors: &BTreeMap<String, String>) -> String {
    match entity.common.color.index() {
        Some(idx) => aci_to_hex(idx as i16).to_string(),
        None => layer_colors
            .get(&entity.common.layer)
            .cloned()
            .unwrap_or_else(|| "#1E293B".to_string()),
    }
}

fn aci_to_hex(index: i16) -> &'static str {
    match index.abs() {
        1 => "#DC2626", // Red
        2 => "#CA8A04", // Yellow
        3 => "#16A34A", // Green
        4 => "#0891B2", // Cyan
        5 => "#2563EB", // Blue
        6 => "#C026D3", // Magenta
        7 => "#1E293B", // White/Black contrast
        8 => "#64748B", // Dark gray
        9 => "#94A3B8", // Light gray
        _ => "#0F172A",
    }
}

fn hex_to_pdf_rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return (0.1, 0.1, 0.1);
    }
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(15) as f64 / 255.0;
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(23) as f64 / 255.0;
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(42) as f64 / 255.0;
    (r, g, b)
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn escape_pdf_text(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii() && !c.is_control())
        .map(|c| match c {
            '\\' => "\\\\".to_string(),
            '(' => "\\(".to_string(),
            ')' => "\\)".to_string(),
            other => other.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dxf::entities::{Arc, Circle, Line, LwPolyline};
    use dxf::tables::Layer;
    use dxf::{Color, LwPolylineVertex, Point};

    fn sample_drawing() -> Drawing {
        let mut drawing = Drawing::new();
        drawing.header.version = dxf::enums::AcadVersion::R2000;

        let mut layer = Layer::default();
        layer.name = "FRAME".to_string();
        layer.color = Color::from_index(5);
        drawing.add_layer(layer);

        let mut line = Line::default();
        line.p1 = Point::new(0.0, 0.0, 0.0);
        line.p2 = Point::new(100.0, 0.0, 0.0);
        let mut e_line = Entity::new(EntityType::Line(line));
        e_line.common.layer = "FRAME".to_string();
        drawing.add_entity(e_line);

        let mut circle = Circle::default();
        circle.center = Point::new(50.0, 40.0, 0.0);
        circle.radius = 20.0;
        let mut e_circle = Entity::new(EntityType::Circle(circle));
        e_circle.common.color = Color::from_index(1);
        drawing.add_entity(e_circle);

        let mut arc = Arc::default();
        arc.center = Point::new(50.0, 40.0, 0.0);
        arc.radius = 30.0;
        arc.start_angle = 0.0;
        arc.end_angle = 180.0;
        drawing.add_entity(Entity::new(EntityType::Arc(arc)));

        let mut poly = LwPolyline::default();
        poly.vertices = vec![
            LwPolylineVertex { x: 0.0, y: 0.0, ..Default::default() },
            LwPolylineVertex { x: 0.0, y: 80.0, ..Default::default() },
            LwPolylineVertex { x: 100.0, y: 80.0, ..Default::default() },
            LwPolylineVertex { x: 100.0, y: 0.0, ..Default::default() },
        ];
        poly.set_is_closed(true);
        drawing.add_entity(Entity::new(EntityType::LwPolyline(poly)));

        drawing
    }

    #[test]
    fn dxf_viewer_extracts_layers_bounds_svg_and_png() {
        let dir = tempfile::tempdir().unwrap();
        let dxf_path = dir.path().join("part.dxf");
        sample_drawing().save_file(&dxf_path).unwrap();

        let res = execute(
            "dxf-viewer",
            json!({
                "path": dxf_path.to_string_lossy(),
                "width": 640,
                "height": 480,
                "render_png": true,
            }),
        )
        .unwrap();

        assert_eq!(res["total_entities"], 4);
        assert_eq!(res["entity_counts"]["LINE"], 1);
        assert_eq!(res["entity_counts"]["CIRCLE"], 1);
        assert_eq!(res["entity_counts"]["ARC"], 1);
        assert_eq!(res["entity_counts"]["LWPOLYLINE"], 1);
        assert_eq!(res["bounding_box"]["min_x"], 0.0);
        assert_eq!(res["bounding_box"]["max_x"], 100.0);

        let svg = res["svg"].as_str().unwrap();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("<line"));
        assert!(svg.contains("<circle"));
        assert!(svg.contains("<polygon"));

        let png_b64 = res["png_base64"].as_str().unwrap();
        let png_bytes = B64.decode(png_b64).unwrap();
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn dxf_to_pdf_writes_valid_vector_pdf() {
        let dir = tempfile::tempdir().unwrap();
        let dxf_path = dir.path().join("part.dxf");
        let pdf_path = dir.path().join("part.pdf");
        sample_drawing().save_file(&dxf_path).unwrap();

        let res = execute(
            "dxf-to-pdf",
            json!({
                "path": dxf_path.to_string_lossy(),
                "output_path": pdf_path.to_string_lossy(),
            }),
        )
        .unwrap();

        assert!(pdf_path.exists());
        let pdf_bytes = std::fs::read(&pdf_path).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-1.4"));
        let text = String::from_utf8_lossy(&pdf_bytes);
        assert!(text.contains("xref"));
        assert!(text.contains("%%EOF"));
        assert!(res["pdf_size_bytes"].as_u64().unwrap() > 200);
    }
}
