use std::collections::{HashMap, VecDeque};
use std::path::Path;

use image::{DynamicImage, GenericImageView, ImageFormat, Rgba};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::util::{
    format_extension, image_result, load_image, opt_f32, opt_str, opt_u32, opt_usize,
    parse_format_str, req_str, resolve_output_path, rgb_to_hsl, rgba_to_hex, save_image,
};

fn color_dist(a: Rgba<u8>, b: Rgba<u8>) -> f32 {
    let dr = a[0] as f32 - b[0] as f32;
    let dg = a[1] as f32 - b[1] as f32;
    let db = a[2] as f32 - b[2] as f32;
    (dr * dr + dg * dg + db * db).sqrt()
}

pub fn remove_white_background(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let tolerance = opt_f32(params, &["tolerance"], 32.0).clamp(1.0, 200.0);
    let feather = opt_f32(params, &["feather"], 12.0).clamp(0.0, 60.0);

    let mut rgba = img.to_rgba8();
    let white = Rgba([255, 255, 255, 255]);
    for px in rgba.pixels_mut() {
        let dist = color_dist(*px, white);
        if dist <= tolerance {
            px[3] = 0;
        } else if feather > 0.0 && dist < tolerance + feather {
            let t = (dist - tolerance) / feather;
            px[3] = ((px[3] as f32) * t).round().clamp(0.0, 255.0) as u8;
        }
    }

    let dyn_img = DynamicImage::ImageRgba8(rgba);
    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(ImageFormat::Png);
    let out_path = resolve_output_path(params, path, "nobg", format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&dyn_img, &out_path, Some(out_fmt), 95, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &dyn_img, fmt, bytes_out)
}

pub fn green_screen_remover(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let key_color_name = opt_str(params, &["key_color", "screen", "color"])
        .unwrap_or("green")
        .to_ascii_lowercase();
    let tolerance = opt_f32(params, &["tolerance", "threshold"], 65.0).clamp(5.0, 220.0);
    let feather = opt_f32(params, &["feather"], 25.0).clamp(1.0, 80.0);

    let mut rgba = img.to_rgba8();
    for px in rgba.pixels_mut() {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        let (dominance, target) = if key_color_name == "blue" {
            (b - r.max(g), Rgba([0, 0, 255, 255]))
        } else {
            (g - r.max(b), Rgba([0, 255, 0, 255]))
        };
        let chroma_dist = color_dist(*px, target);
        // Combine chroma dominance and distance so bright/dark greens both key cleanly
        let score = if dominance > 15.0 {
            (255.0 - dominance * 1.8).max(0.0).min(chroma_dist)
        } else {
            chroma_dist
        };

        if score <= tolerance {
            px[3] = 0;
        } else if score < tolerance + feather {
            let alpha_factor = (score - tolerance) / feather;
            px[3] = ((px[3] as f32) * alpha_factor).round().clamp(0.0, 255.0) as u8;
            // Spill suppression on edge pixels
            if key_color_name == "blue" {
                px[2] = px[2].min(px[0].max(px[1]));
            } else {
                px[1] = px[1].min(px[0].max(px[2]));
            }
        }
    }

    let dyn_img = DynamicImage::ImageRgba8(rgba);
    let out_path = resolve_output_path(params, path, "chromakey", "png");
    let (fmt, bytes_out) = save_image(&dyn_img, &out_path, Some(ImageFormat::Png), 95, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &dyn_img, fmt, bytes_out)
}

pub fn signature_extractor(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let threshold = opt_f32(params, &["threshold"], 165.0).clamp(30.0, 245.0);
    let ink_color = opt_str(params, &["ink_color", "color"])
        .map(crate::util::parse_hex_color)
        .transpose()?;

    let mut rgba = img.to_rgba8();
    for px in rgba.pixels_mut() {
        let luma = 0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32;
        if luma >= threshold {
            px[3] = 0;
        } else {
            // Smooth alpha ramp for dark strokes vs paper grain
            let strength = ((threshold - luma) / threshold.max(1.0) * 1.6).clamp(0.0, 1.0);
            px[3] = (strength * 255.0).round() as u8;
            if let Some(ink) = ink_color {
                px[0] = ink[0];
                px[1] = ink[1];
                px[2] = ink[2];
            }
        }
    }

    let dyn_img = DynamicImage::ImageRgba8(rgba);
    let out_path = resolve_output_path(params, path, "signature", "png");
    let (fmt, bytes_out) = save_image(&dyn_img, &out_path, Some(ImageFormat::Png), 95, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &dyn_img, fmt, bytes_out)
}

pub fn remove_background(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let tolerance = opt_f32(params, &["tolerance"], 38.0).clamp(2.0, 200.0);
    let feather = opt_f32(params, &["feather"], 14.0).clamp(0.0, 60.0);

    let mut rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return Err(KitError::InvalidInput("Image has zero dimensions".into()));
    }

    // Estimate background color from image border / user override
    let bg_ref = if let Some(c) = opt_str(params, &["bg_color", "target_color"]) {
        crate::util::parse_hex_color(c)?
    } else {
        let mut sr = 0u64;
        let mut sg = 0u64;
        let mut sb = 0u64;
        let mut cnt = 0u64;
        for x in 0..w {
            for y in [0, h - 1] {
                let p = rgba.get_pixel(x, y);
                sr += p[0] as u64;
                sg += p[1] as u64;
                sb += p[2] as u64;
                cnt += 1;
            }
        }
        for y in 0..h {
            for x in [0, w - 1] {
                let p = rgba.get_pixel(x, y);
                sr += p[0] as u64;
                sg += p[1] as u64;
                sb += p[2] as u64;
                cnt += 1;
            }
        }
        Rgba([
            (sr / cnt.max(1)) as u8,
            (sg / cnt.max(1)) as u8,
            (sb / cnt.max(1)) as u8,
            255,
        ])
    };

    // Edge-connected flood fill preserves interior details that happen to match bg color
    let mut visited = vec![false; (w * h) as usize];
    let mut queue = VecDeque::new();
    for x in 0..w {
        queue.push_back((x, 0));
        if h > 1 {
            queue.push_back((x, h - 1));
        }
    }
    for y in 1..h.saturating_sub(1) {
        queue.push_back((0, y));
        if w > 1 {
            queue.push_back((w - 1, y));
        }
    }

    let max_dist = tolerance + feather;
    while let Some((x, y)) = queue.pop_front() {
        let idx = (y * w + x) as usize;
        if visited[idx] {
            continue;
        }
        visited[idx] = true;
        let px = *rgba.get_pixel(x, y);
        let dist = color_dist(px, bg_ref);
        if dist <= max_dist {
            if dist <= tolerance {
                rgba.get_pixel_mut(x, y)[3] = 0;
            } else if feather > 0.0 {
                let alpha_scale = (dist - tolerance) / feather;
                let a = ((px[3] as f32) * alpha_scale).round().clamp(0.0, 255.0) as u8;
                rgba.get_pixel_mut(x, y)[3] = a;
            }
            if x > 0 {
                queue.push_back((x - 1, y));
            }
            if x + 1 < w {
                queue.push_back((x + 1, y));
            }
            if y > 0 {
                queue.push_back((x, y - 1));
            }
            if y + 1 < h {
                queue.push_back((x, y + 1));
            }
        }
    }

    let dyn_img = DynamicImage::ImageRgba8(rgba);
    let out_path = resolve_output_path(params, path, "cutout", "png");
    let (fmt, bytes_out) = save_image(&dyn_img, &out_path, Some(ImageFormat::Png), 95, Rgba([255, 255, 255, 255]))?;
    let mut res = image_result(params, &out_path, &dyn_img, fmt, bytes_out)?;
    res["detected_bg_hex"] = json!(rgba_to_hex(bg_ref));
    Ok(res)
}

fn color_info_json(px: Rgba<u8>) -> Value {
    let (h, s, l) = rgb_to_hsl(px[0], px[1], px[2]);
    json!({
        "hex": rgba_to_hex(px),
        "rgb": { "r": px[0], "g": px[1], "b": px[2], "a": px[3] },
        "rgb_css": format!("rgb({}, {}, {})", px[0], px[1], px[2]),
        "hsl": {
            "h": (h * 360.0).round() as u32,
            "s": (s * 100.0).round() as u32,
            "l": (l * 100.0).round() as u32,
        },
        "hsl_css": format!(
            "hsl({}, {}%, {}%)",
            (h * 360.0).round() as u32,
            (s * 100.0).round() as u32,
            (l * 100.0).round() as u32
        ),
    })
}

pub fn color_extractor(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let (w, h) = img.dimensions();
    let x = opt_u32(params, &["x"], w / 2).min(w.saturating_sub(1));
    let y = opt_u32(params, &["y"], h / 2).min(h.saturating_sub(1));
    let rgba = img.to_rgba8();
    let px = *rgba.get_pixel(x, y);

    let mut info = color_info_json(px);
    info["x"] = json!(x);
    info["y"] = json!(y);
    info["width"] = json!(w);
    info["height"] = json!(h);
    Ok(info)
}

pub fn image_palette(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let count = opt_usize(params, &["count", "colors"], 6).clamp(1, 24);

    // Downsample for fast, accurate dominant color extraction
    let thumb = img.thumbnail(128, 128).to_rgba8();
    let mut buckets: HashMap<(u8, u8, u8), (u64, u64, u64, u64)> = HashMap::new();
    let mut total = 0u64;

    for px in thumb.pixels() {
        if px[3] < 20 {
            continue;
        }
        // Quantize into 16-unit RGB buckets
        let qr = px[0] >> 4;
        let qg = px[1] >> 4;
        let qb = px[2] >> 4;
        let entry = buckets.entry((qr, qg, qb)).or_insert((0, 0, 0, 0));
        entry.0 += px[0] as u64;
        entry.1 += px[1] as u64;
        entry.2 += px[2] as u64;
        entry.3 += 1;
        total += 1;
    }

    let mut sorted: Vec<(Rgba<u8>, u64)> = buckets
        .into_values()
        .map(|(sr, sg, sb, c)| {
            (
                Rgba([(sr / c) as u8, (sg / c) as u8, (sb / c) as u8, 255]),
                c,
            )
        })
        .collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1));

    // Greedy perceptual deduplication so similar shades don't crowd the palette
    let mut chosen: Vec<(Rgba<u8>, u64)> = Vec::new();
    for (col, cnt) in &sorted {
        if chosen.len() >= count {
            break;
        }
        if chosen.iter().all(|(c, _)| color_dist(*c, *col) > 36.0) {
            chosen.push((*col, *cnt));
        }
    }
    if chosen.len() < count {
        for (col, cnt) in sorted {
            if chosen.len() >= count {
                break;
            }
            if !chosen.iter().any(|(c, _)| *c == col) {
                chosen.push((col, cnt));
            }
        }
    }

    let palette: Vec<Value> = chosen
        .into_iter()
        .map(|(px, cnt)| {
            let mut obj = color_info_json(px);
            let pct = if total > 0 {
                ((cnt as f64 / total as f64) * 100.0 * 100.0).round() / 100.0
            } else {
                0.0
            };
            obj["percent"] = json!(pct);
            obj
        })
        .collect();

    Ok(json!({
        "path": path.to_string_lossy(),
        "count": palette.len(),
        "palette": palette,
    }))
}
