use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use gif::{DecodeOptions, DisposalMethod, Encoder as GifEncoder, Frame as GifFrame, Repeat};
use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
use image::imageops::{self, FilterType};
use image::{DynamicImage, GenericImageView, ImageFormat, Rgba, RgbaImage};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options as UsvgOptions, Tree as SvgTree};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::font::{draw_text, load_font, measure_text};
use crate::transform::apply_rounded_corners_rgba;
use crate::util::{
    format_extension, format_mime, image_result, load_image, opt_bool, opt_color, opt_f32,
    opt_str, opt_u32, opt_usize, parse_format_str, req_paths, req_str, resolve_output_path,
    save_image, write_zip_from_files,
};

pub fn image_convert(params: &Value, forced_target: Option<ImageFormat>) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let target_fmt = match forced_target {
        Some(f) => f,
        None => {
            let fmt_str = req_str(params, &["format", "target_format", "to"])?;
            parse_format_str(&fmt_str)?
        }
    };

    let (img, orig_fmt) = load_image(path)?;
    let quality = opt_u32(params, &["quality"], 90).clamp(1, 100) as u8;
    let bg = opt_color(params, &["bg_color", "background"], Rgba([255, 255, 255, 255]))?;
    let ext = format_extension(target_fmt);
    let out_path = resolve_output_path(params, path, "converted", ext);

    let (fmt, bytes_out) = save_image(&img, &out_path, Some(target_fmt), quality, bg)?;
    let mut res = image_result(params, &out_path, &img, fmt, bytes_out)?;
    res["source_format"] = json!(format_extension(orig_fmt));
    Ok(res)
}

pub(crate) fn rasterize_svg_bytes(
    svg_bytes: &[u8],
    req_w: Option<u32>,
    req_h: Option<u32>,
    scale: f32,
    bg: Option<Rgba<u8>>,
) -> KitResult<DynamicImage> {
    let opt = UsvgOptions::default();
    let tree = SvgTree::from_data(svg_bytes, &opt)
        .map_err(|e| KitError::ParseError(format!("Invalid SVG: {e}")))?;

    let svg_size = tree.size();
    let base_w = svg_size.width().max(1.0);
    let base_h = svg_size.height().max(1.0);

    let (out_w, out_h, sx, sy) = match (req_w, req_h) {
        (Some(w), Some(h)) if w > 0 && h > 0 => (w, h, w as f32 / base_w, h as f32 / base_h),
        (Some(w), None) if w > 0 => {
            let s = w as f32 / base_w;
            let h = (base_h * s).round().max(1.0) as u32;
            (w, h, s, s)
        }
        (None, Some(h)) if h > 0 => {
            let s = h as f32 / base_h;
            let w = (base_w * s).round().max(1.0) as u32;
            (w, h, s, s)
        }
        _ => {
            let s = scale.max(0.05);
            let w = (base_w * s).round().max(1.0) as u32;
            let h = (base_h * s).round().max(1.0) as u32;
            (w, h, s, s)
        }
    };

    let mut pixmap = Pixmap::new(out_w, out_h)
        .ok_or_else(|| KitError::InvalidInput("SVG target dimensions are too large or zero".into()))?;
    if let Some(bg_col) = bg {
        if bg_col[3] > 0 {
            let color = resvg::tiny_skia::Color::from_rgba8(bg_col[0], bg_col[1], bg_col[2], bg_col[3]);
            pixmap.fill(color);
        }
    }

    resvg::render(&tree, Transform::from_scale(sx, sy), &mut pixmap.as_mut());

    // Convert premultiplied RGBA from tiny-skia back to straight RGBA for `image::RgbaImage`
    let mut raw = pixmap.take();
    for chunk in raw.chunks_exact_mut(4) {
        let a = chunk[3];
        if a > 0 && a < 255 {
            let a16 = a as u16;
            chunk[0] = (((chunk[0] as u16) * 255) / a16).min(255) as u8;
            chunk[1] = (((chunk[1] as u16) * 255) / a16).min(255) as u8;
            chunk[2] = (((chunk[2] as u16) * 255) / a16).min(255) as u8;
        }
    }

    let rgba = RgbaImage::from_raw(out_w, out_h, raw)
        .ok_or_else(|| KitError::ExecutionFailed("Failed to build RGBA buffer from SVG".into()))?;
    Ok(DynamicImage::ImageRgba8(rgba))
}

pub(crate) fn load_image_or_svg(path: &Path, width: Option<u32>, height: Option<u32>) -> KitResult<(DynamicImage, ImageFormat)> {
    let is_svg = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("svg"))
        .unwrap_or(false);
    if is_svg {
        let bytes = fs::read(path)?;
        let img = rasterize_svg_bytes(&bytes, width, height, 1.0, None)?;
        Ok((img, ImageFormat::Png))
    } else {
        load_image(path)
    }
}

pub fn svg_to_png(params: &Value) -> KitResult<Value> {
    let req_w = params.get("width").and_then(|v| v.as_u64()).map(|n| n as u32);
    let req_h = params.get("height").and_then(|v| v.as_u64()).map(|n| n as u32);
    let scale = opt_f32(params, &["scale"], 1.0);
    let bg = opt_str(params, &["bg_color", "background"])
        .map(crate::util::parse_hex_color)
        .transpose()?;

    let (svg_bytes, ref_path) = if let Some(svg_code) = opt_str(params, &["svg", "content", "input", "text"]) {
        let out_fallback = PathBuf::from("svg_render.svg");
        (svg_code.as_bytes().to_vec(), out_fallback)
    } else {
        let path_str = req_str(params, &["path", "input_path"])?;
        let p = PathBuf::from(&path_str);
        if !p.is_file() {
            return Err(KitError::InvalidInput(format!(
                "SVG file does not exist: {}",
                p.display()
            )));
        }
        (fs::read(&p)?, p)
    };

    let img = rasterize_svg_bytes(&svg_bytes, req_w, req_h, scale, bg)?;
    let out_path = resolve_output_path(params, &ref_path, "raster", "png");
    let (fmt, bytes_out) = save_image(&img, &out_path, Some(ImageFormat::Png), 95, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &img, fmt, bytes_out)
}

pub fn gif_frames(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    if !path.is_file() {
        return Err(KitError::InvalidInput(format!(
            "GIF file does not exist: {}",
            path.display()
        )));
    }

    let out_dir = opt_str(params, &["output_dir"])
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let parent = path.parent().unwrap_or_else(|| Path::new("."));
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "gif".into());
            parent.join(format!("{stem}_frames"))
        });
    fs::create_dir_all(&out_dir)?;

    let file = File::open(path)?;
    let mut opts = DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = opts
        .read_info(file)
        .map_err(|e| KitError::ParseError(format!("Failed to decode GIF: {e}")))?;

    let canvas_w = decoder.width() as usize;
    let canvas_h = decoder.height() as usize;
    let mut canvas = vec![0u8; canvas_w * canvas_h * 4];
    let mut frames_meta = Vec::new();
    let mut saved_files = Vec::new();
    let mut idx = 0usize;

    while let Some(frame) = decoder
        .read_next_frame()
        .map_err(|e| KitError::ParseError(format!("Error reading GIF frame {idx}: {e}")))?
    {
        let prev_canvas = if frame.dispose == DisposalMethod::Previous {
            Some(canvas.clone())
        } else {
            None
        };

        let fw = frame.width as usize;
        let fh = frame.height as usize;
        let fx = frame.left as usize;
        let fy = frame.top as usize;

        for row in 0..fh {
            let cy = fy + row;
            if cy >= canvas_h {
                break;
            }
            for col in 0..fw {
                let cx = fx + col;
                if cx >= canvas_w {
                    break;
                }
                let src_i = (row * fw + col) * 4;
                let dst_i = (cy * canvas_w + cx) * 4;
                let a = frame.buffer[src_i + 3];
                if a > 0 {
                    canvas[dst_i] = frame.buffer[src_i];
                    canvas[dst_i + 1] = frame.buffer[src_i + 1];
                    canvas[dst_i + 2] = frame.buffer[src_i + 2];
                    canvas[dst_i + 3] = a;
                }
            }
        }

        let frame_img = RgbaImage::from_raw(canvas_w as u32, canvas_h as u32, canvas.clone())
            .ok_or_else(|| KitError::ExecutionFailed("Invalid GIF canvas size".into()))?;
        let file_name = format!("frame_{:04}.png", idx + 1);
        let frame_path = out_dir.join(&file_name);
        save_image(
            &DynamicImage::ImageRgba8(frame_img),
            &frame_path,
            Some(ImageFormat::Png),
            92,
            Rgba([255, 255, 255, 255]),
        )?;

        frames_meta.push(json!({
            "index": idx,
            "path": frame_path.to_string_lossy(),
            "delay_ms": (frame.delay as u32) * 10,
        }));
        saved_files.push((file_name, frame_path));

        match frame.dispose {
            DisposalMethod::Background => {
                for row in 0..fh {
                    let cy = fy + row;
                    if cy >= canvas_h {
                        break;
                    }
                    for col in 0..fw {
                        let cx = fx + col;
                        if cx >= canvas_w {
                            break;
                        }
                        let dst_i = (cy * canvas_w + cx) * 4;
                        canvas[dst_i..dst_i + 4].fill(0);
                    }
                }
            }
            DisposalMethod::Previous => {
                if let Some(prev) = prev_canvas {
                    canvas = prev;
                }
            }
            _ => {}
        }

        idx += 1;
    }

    let zip_bytes = if let Some(zp) = opt_str(params, &["output_zip"]) {
        Some(write_zip_from_files(Path::new(zp), &saved_files)?)
    } else {
        None
    };

    Ok(json!({
        "output_dir": out_dir.to_string_lossy(),
        "output_zip": opt_str(params, &["output_zip"]),
        "zip_bytes": zip_bytes,
        "width": canvas_w,
        "height": canvas_h,
        "frame_count": frames_meta.len(),
        "frames": frames_meta,
    }))
}

pub fn gif_maker(params: &Value) -> KitResult<Value> {
    let paths = req_paths(params)?;
    let delay_ms = opt_u32(params, &["delay_ms", "delay"], 200).max(20);
    let repeat_count = params.get("repeat").and_then(|v| v.as_u64());

    let mut loaded = Vec::with_capacity(paths.len());
    for p in &paths {
        let (img, _) = load_image(p)?;
        loaded.push(img);
    }

    let (first_w, first_h) = loaded[0].dimensions();
    let target_w = opt_u32(params, &["width"], first_w).clamp(1, 2048);
    let target_h = opt_u32(params, &["height"], first_h).clamp(1, 2048);

    let out_path = resolve_output_path(params, &paths[0], "animated", "gif");
    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }

    {
        let file = File::create(&out_path)?;
        let mut encoder = GifEncoder::new(file, target_w as u16, target_h as u16, &[])
            .map_err(|e| KitError::ExecutionFailed(format!("GIF encoder init failed: {e}")))?;
        let repeat = match repeat_count {
            Some(0) | None => Repeat::Infinite,
            Some(n) => Repeat::Finite(n.min(u16::MAX as u64) as u16),
        };
        encoder
            .set_repeat(repeat)
            .map_err(|e| KitError::ExecutionFailed(format!("GIF repeat failed: {e}")))?;

        let delay_cs = (delay_ms / 10).max(1).min(u16::MAX as u32) as u16;
        for img in &loaded {
            let resized = if img.dimensions() != (target_w, target_h) {
                img.resize_exact(target_w, target_h, FilterType::Lanczos3)
            } else {
                img.clone()
            };
            let mut raw = resized.to_rgba8().into_raw();
            let mut frame = GifFrame::from_rgba_speed(target_w as u16, target_h as u16, &mut raw, 10);
            frame.delay = delay_cs;
            encoder
                .write_frame(&frame)
                .map_err(|e| KitError::ExecutionFailed(format!("GIF frame encode failed: {e}")))?;
        }
    }

    let bytes_out = fs::metadata(&out_path)?.len();
    Ok(json!({
        "output_path": out_path.to_string_lossy(),
        "width": target_w,
        "height": target_h,
        "frame_count": loaded.len(),
        "delay_ms": delay_ms,
        "format": "gif",
        "bytes_out": bytes_out,
    }))
}

fn write_ico_file(img: &DynamicImage, out_path: &Path, sizes: &[u32]) -> KitResult<u64> {
    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut icon_dir = IconDir::new(ResourceType::Icon);
    let rgba = img.to_rgba8();
    for &sz in sizes {
        let s = sz.clamp(16, 256);
        let resized = imageops::resize(&rgba, s, s, FilterType::Lanczos3);
        let icon_img = IconImage::from_rgba_data(s, s, resized.into_raw());
        let entry = IconDirEntry::encode(&icon_img)
            .map_err(|e| KitError::ExecutionFailed(format!("ICO encode failed for {s}px: {e}")))?;
        icon_dir.add_entry(entry);
    }
    let file = File::create(out_path)?;
    icon_dir
        .write(file)
        .map_err(|e| KitError::ExecutionFailed(format!("ICO write failed: {e}")))?;
    Ok(fs::metadata(out_path)?.len())
}

fn parse_sizes_param(params: &Value, default_sizes: &[u32]) -> Vec<u32> {
    if let Some(arr) = params.get("sizes").and_then(|v| v.as_array()) {
        let parsed: Vec<u32> = arr
            .iter()
            .filter_map(|v| v.as_u64().map(|n| n as u32))
            .filter(|&n| (16..=1024).contains(&n))
            .collect();
        if !parsed.is_empty() {
            return parsed;
        }
    }
    default_sizes.to_vec()
}

pub fn image_to_ico(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image_or_svg(path, Some(256), Some(256))?;
    let sizes = parse_sizes_param(params, &[16, 32, 48, 64, 128, 256]);
    let out_path = resolve_output_path(params, path, "icon", "ico");
    let bytes_out = write_ico_file(&img, &out_path, &sizes)?;
    Ok(json!({
        "output_path": out_path.to_string_lossy(),
        "sizes": sizes,
        "format": "ico",
        "bytes_out": bytes_out,
    }))
}

pub fn favicon_generator(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image_or_svg(path, Some(512), Some(512))?;

    let out_dir = opt_str(params, &["output_dir"])
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let parent = path.parent().unwrap_or_else(|| Path::new("."));
            parent.join("favicons")
        });
    fs::create_dir_all(&out_dir)?;

    let mut generated = Vec::new();
    let ico_path = out_dir.join("favicon.ico");
    write_ico_file(&img, &ico_path, &[16, 32, 48])?;
    generated.push(("favicon.ico".to_string(), ico_path.clone()));

    let png_specs = [
        ("favicon-16x16.png", 16),
        ("favicon-32x32.png", 32),
        ("apple-touch-icon.png", 180),
        ("android-chrome-192x192.png", 192),
        ("android-chrome-512x512.png", 512),
    ];
    let rgba = img.to_rgba8();
    for (name, sz) in png_specs {
        let resized = DynamicImage::ImageRgba8(imageops::resize(&rgba, sz, sz, FilterType::Lanczos3));
        let p = out_dir.join(name);
        save_image(&resized, &p, Some(ImageFormat::Png), 95, Rgba([255, 255, 255, 255]))?;
        generated.push((name.to_string(), p));
    }

    let manifest = json!({
        "name": opt_str(params, &["app_name"]).unwrap_or("App"),
        "icons": [
            { "src": "/android-chrome-192x192.png", "sizes": "192x192", "type": "image/png" },
            { "src": "/android-chrome-512x512.png", "sizes": "512x512", "type": "image/png" }
        ]
    });
    let manifest_path = out_dir.join("site.webmanifest");
    fs::write(&manifest_path, serde_json::to_string_pretty(&manifest).unwrap())?;
    generated.push(("site.webmanifest".to_string(), manifest_path));

    let html_tags = "<link rel=\"icon\" href=\"/favicon.ico\" sizes=\"any\">\n<link rel=\"icon\" type=\"image/png\" sizes=\"32x32\" href=\"/favicon-32x32.png\">\n<link rel=\"icon\" type=\"image/png\" sizes=\"16x16\" href=\"/favicon-16x16.png\">\n<link rel=\"apple-touch-icon\" sizes=\"180x180\" href=\"/apple-touch-icon.png\">\n<link rel=\"manifest\" href=\"/site.webmanifest\">";

    let zip_bytes = if let Some(zp) = opt_str(params, &["output_zip"]) {
        Some(write_zip_from_files(Path::new(zp), &generated)?)
    } else {
        None
    };

    let file_paths: Vec<String> = generated
        .iter()
        .map(|(_, p)| p.to_string_lossy().into_owned())
        .collect();

    Ok(json!({
        "output_dir": out_dir.to_string_lossy(),
        "output_zip": opt_str(params, &["output_zip"]),
        "zip_bytes": zip_bytes,
        "files": file_paths,
        "html_tags": html_tags,
    }))
}

pub fn text_favicon(params: &Value) -> KitResult<Value> {
    let text = opt_str(params, &["text", "initials", "letter"]).unwrap_or("R");
    let size = opt_u32(params, &["size"], 256).clamp(32, 1024);
    let bg_color = opt_color(params, &["bg_color", "background"], Rgba([37, 99, 235, 255]))?;
    let text_color = opt_color(params, &["text_color", "color"], Rgba([255, 255, 255, 255]))?;
    let shape = opt_str(params, &["shape"]).unwrap_or("rounded").to_ascii_lowercase();
    let font = load_font(opt_str(params, &["font_path"]));

    let mut canvas = RgbaImage::from_pixel(size, size, bg_color);
    let char_count = text.chars().count().max(1) as f32;
    let font_px = (size as f32 * 0.56 / (char_count * 0.65).max(1.0)).max(12.0);
    let (tw, th) = measure_text(text, font_px, font.as_ref());
    let tx = ((size as i32) - (tw as i32)) / 2;
    let ty = ((size as i32) - (th as i32)) / 2;
    draw_text(&mut canvas, text, tx, ty, font_px, text_color, None, font.as_ref());

    canvas = match shape.as_str() {
        "circle" => apply_rounded_corners_rgba(&canvas, size as f32 / 2.0),
        "rounded" => apply_rounded_corners_rgba(&canvas, size as f32 * 0.2),
        _ => canvas,
    };

    let dyn_img = DynamicImage::ImageRgba8(canvas);
    let out_path = opt_str(params, &["output_path"])
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("favicon.ico"));

    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("ico")
        .to_ascii_lowercase();

    if ext == "ico" {
        let bytes_out = write_ico_file(&dyn_img, &out_path, &[16, 32, 48, 64])?;
        let mut res = json!({
            "output_path": out_path.to_string_lossy(),
            "width": size,
            "height": size,
            "format": "ico",
            "bytes_out": bytes_out,
        });
        if opt_bool(params, &["include_preview", "preview"], false) {
            res["preview_data_uri"] = json!(crate::util::preview_data_uri(&dyn_img, 256)?);
        }
        Ok(res)
    } else {
        let (fmt, bytes_out) = save_image(&dyn_img, &out_path, None, 95, Rgba([255, 255, 255, 255]))?;
        image_result(params, &out_path, &dyn_img, fmt, bytes_out)
    }
}

pub fn app_icon_generator(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image_or_svg(path, Some(1024), Some(1024))?;

    let out_dir = opt_str(params, &["output_dir"])
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let parent = path.parent().unwrap_or_else(|| Path::new("."));
            parent.join("app_icons")
        });
    fs::create_dir_all(&out_dir)?;

    let sizes = parse_sizes_param(params, &[48, 72, 96, 120, 144, 152, 180, 192, 512, 1024]);
    let rgba = img.to_rgba8();
    let mut files = Vec::new();

    for &sz in &sizes {
        let resized = DynamicImage::ImageRgba8(imageops::resize(&rgba, sz, sz, FilterType::Lanczos3));
        let name = format!("icon-{sz}x{sz}.png");
        let p = out_dir.join(&name);
        save_image(&resized, &p, Some(ImageFormat::Png), 95, Rgba([255, 255, 255, 255]))?;
        files.push((name, p));
    }

    let zip_bytes = if let Some(zp) = opt_str(params, &["output_zip"]) {
        Some(write_zip_from_files(Path::new(zp), &files)?)
    } else {
        None
    };

    let paths_out: Vec<String> = files
        .iter()
        .map(|(_, p)| p.to_string_lossy().into_owned())
        .collect();

    Ok(json!({
        "output_dir": out_dir.to_string_lossy(),
        "output_zip": opt_str(params, &["output_zip"]),
        "zip_bytes": zip_bytes,
        "sizes": sizes,
        "files": paths_out,
    }))
}

pub fn image_to_base64(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    if !path.is_file() {
        return Err(KitError::InvalidInput(format!(
            "File does not exist: {}",
            path.display()
        )));
    }
    let bytes = fs::read(path)?;
    let mime = match path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("svg") => "image/svg+xml",
        _ => {
            let fmt = image::guess_format(&bytes).unwrap_or(ImageFormat::Png);
            format_mime(fmt)
        }
    };
    let b64 = BASE64.encode(&bytes);
    let data_uri = format!("data:{mime};base64,{b64}");

    Ok(json!({
        "path": path.to_string_lossy(),
        "mime_type": mime,
        "bytes": bytes.len(),
        "base64": b64,
        "data_uri": data_uri,
    }))
}

pub fn image_to_ascii(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let cols = opt_usize(params, &["width", "columns"], 80).clamp(10, 320) as u32;
    let invert = opt_bool(params, &["invert"], false);
    let ramp: Vec<char> = opt_str(params, &["charset", "ramp"])
        .unwrap_or(" .:-=+*#%@")
        .chars()
        .collect();
    if ramp.is_empty() {
        return Err(KitError::InvalidInput("ASCII ramp must not be empty".into()));
    }

    let (w, h) = img.dimensions();
    // Terminal characters are roughly twice as tall as wide (~0.5 aspect ratio)
    let rows = (((h as f64 / w.max(1) as f64) * cols as f64) * 0.5)
        .round()
        .max(1.0) as u32;

    let resized = img.resize_exact(cols, rows, FilterType::Triangle).to_luma8();
    let mut lines = Vec::with_capacity(rows as usize);
    for y in 0..rows {
        let mut line = String::with_capacity(cols as usize);
        for x in 0..cols {
            let luma = resized.get_pixel(x, y)[0] as f32 / 255.0;
            let norm = if invert { 1.0 - luma } else { luma };
            let idx = (norm * (ramp.len() - 1) as f32).round() as usize;
            line.push(ramp[idx.min(ramp.len() - 1)]);
        }
        lines.push(line);
    }
    let ascii = lines.join("\n");

    if let Some(out_str) = opt_str(params, &["output_path"]) {
        let out_p = Path::new(out_str);
        if let Some(parent) = out_p.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let mut f = BufWriter::new(File::create(out_p)?);
        f.write_all(ascii.as_bytes())?;
        f.flush()?;
    }

    Ok(json!({
        "ascii": ascii,
        "columns": cols,
        "rows": rows,
        "output_path": opt_str(params, &["output_path"]),
    }))
}
