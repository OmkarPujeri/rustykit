use std::path::Path;

use image::imageops::{self, FilterType};
use image::{DynamicImage, GenericImageView, ImageFormat, Rgba, RgbaImage};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::util::{
    format_extension, image_result, load_image, opt_bool, opt_color, opt_f32, opt_str, opt_u32,
    parse_format_str, req_str, resolve_output_path, save_image,
};

fn parse_filter(s: Option<&str>) -> FilterType {
    match s.unwrap_or("lanczos3").to_ascii_lowercase().as_str() {
        "nearest" => FilterType::Nearest,
        "triangle" | "bilinear" => FilterType::Triangle,
        "catmullrom" | "bicubic" => FilterType::CatmullRom,
        "gaussian" => FilterType::Gaussian,
        _ => FilterType::Lanczos3,
    }
}

pub fn image_compress(params: &Value, is_optimizer: bool) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let bytes_in = std::fs::metadata(path)?.len();
    let (mut img, orig_fmt) = load_image(path)?;

    if is_optimizer {
        let max_w = opt_u32(params, &["max_width"], 0);
        let max_h = opt_u32(params, &["max_height"], 0);
        let (w, h) = img.dimensions();
        if (max_w > 0 && w > max_w) || (max_h > 0 && h > max_h) {
            let tw = if max_w > 0 { max_w } else { u32::MAX };
            let th = if max_h > 0 { max_h } else { u32::MAX };
            img = img.resize(tw, th, FilterType::Lanczos3);
        }
    }

    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let quality = opt_u32(params, &["quality"], if is_optimizer { 82 } else { 78 }).clamp(1, 100) as u8;
    let bg = opt_color(params, &["bg_color", "background"], Rgba([255, 255, 255, 255]))?;
    let out_path = resolve_output_path(
        params,
        path,
        if is_optimizer { "optimized" } else { "compressed" },
        format_extension(out_fmt),
    );

    let (fmt, bytes_out) = save_image(&img, &out_path, Some(out_fmt), quality, bg)?;
    let savings = if bytes_in > 0 {
        (((bytes_in as f64 - bytes_out as f64) / bytes_in as f64) * 100.0 * 100.0).round() / 100.0
    } else {
        0.0
    };

    let mut res = image_result(params, &out_path, &img, fmt, bytes_out)?;
    res["bytes_in"] = json!(bytes_in);
    res["quality"] = json!(quality);
    res["savings_percent"] = json!(savings);
    Ok(res)
}

pub(crate) fn resize_dynamic(img: &DynamicImage, params: &Value) -> KitResult<DynamicImage> {
    let (orig_w, orig_h) = img.dimensions();
    let filter = parse_filter(opt_str(params, &["filter"]));
    let keep_aspect = opt_bool(params, &["keep_aspect", "preserve_aspect"], true);

    if let Some(pct) = crate::util::opt_f64(params, &["percent", "scale"]) {
        if pct <= 0.0 {
            return Err(KitError::InvalidInput("percent/scale must be > 0".into()));
        }
        let factor = if pct > 5.0 { pct / 100.0 } else { pct };
        let nw = ((orig_w as f64) * factor).round().max(1.0) as u32;
        let nh = ((orig_h as f64) * factor).round().max(1.0) as u32;
        return Ok(img.resize_exact(nw, nh, filter));
    }

    let req_w = params.get("width").and_then(|v| v.as_u64()).map(|n| n as u32);
    let req_h = params.get("height").and_then(|v| v.as_u64()).map(|n| n as u32);

    match (req_w, req_h) {
        (Some(w), Some(h)) if w > 0 && h > 0 => {
            if keep_aspect && opt_bool(params, &["fit"], false) {
                Ok(img.resize(w, h, filter))
            } else {
                Ok(img.resize_exact(w, h, filter))
            }
        }
        (Some(w), None) if w > 0 => {
            let nh = ((orig_h as f64) * (w as f64 / orig_w as f64)).round().max(1.0) as u32;
            Ok(img.resize_exact(w, nh, filter))
        }
        (None, Some(h)) if h > 0 => {
            let nw = ((orig_w as f64) * (h as f64 / orig_h as f64)).round().max(1.0) as u32;
            Ok(img.resize_exact(nw, h, filter))
        }
        _ => Err(KitError::InvalidInput(
            "Provide positive 'width', 'height', or 'percent' for resize".into(),
        )),
    }
}

pub fn image_resize(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let resized = resize_dynamic(&img, params)?;
    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let quality = opt_u32(params, &["quality"], 92).clamp(1, 100) as u8;
    let bg = opt_color(params, &["bg_color"], Rgba([255, 255, 255, 255]))?;
    let out_path = resolve_output_path(params, path, "resized", format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&resized, &out_path, Some(out_fmt), quality, bg)?;
    image_result(params, &out_path, &resized, fmt, bytes_out)
}

fn parse_aspect_ratio(s: &str) -> KitResult<(f64, f64)> {
    let parts: Vec<&str> = s.split([':', '/']).collect();
    if parts.len() != 2 {
        return Err(KitError::InvalidInput(format!(
            "Invalid aspect_ratio '{s}', expected 'W:H'"
        )));
    }
    let w: f64 = parts[0].trim().parse().map_err(|_| KitError::InvalidInput("Invalid aspect ratio width".into()))?;
    let h: f64 = parts[1].trim().parse().map_err(|_| KitError::InvalidInput("Invalid aspect ratio height".into()))?;
    if w <= 0.0 || h <= 0.0 {
        return Err(KitError::InvalidInput("Aspect ratio values must be > 0".into()));
    }
    Ok((w, h))
}

pub(crate) fn crop_dynamic(img: &DynamicImage, params: &Value) -> KitResult<DynamicImage> {
    let (img_w, img_h) = img.dimensions();
    if let Some(aspect) = opt_str(params, &["aspect_ratio"]) {
        let (aw, ah) = parse_aspect_ratio(aspect)?;
        let target_ratio = aw / ah;
        let current_ratio = img_w as f64 / img_h as f64;
        let (cw, ch) = if current_ratio > target_ratio {
            let nw = ((img_h as f64) * target_ratio).round().max(1.0) as u32;
            (nw.min(img_w), img_h)
        } else {
            let nh = ((img_w as f64) / target_ratio).round().max(1.0) as u32;
            (img_w, nh.min(img_h))
        };
        let x = (img_w - cw) / 2;
        let y = (img_h - ch) / 2;
        return Ok(DynamicImage::ImageRgba8(imageops::crop_imm(&img.to_rgba8(), x, y, cw, ch).to_image()));
    }

    let x = opt_u32(params, &["x"], 0);
    let y = opt_u32(params, &["y"], 0);
    let cw = params
        .get("width")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .unwrap_or_else(|| img_w.saturating_sub(x));
    let ch = params
        .get("height")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .unwrap_or_else(|| img_h.saturating_sub(y));

    if cw == 0 || ch == 0 || x >= img_w || y >= img_h {
        return Err(KitError::InvalidInput("Crop region is empty or out of bounds".into()));
    }
    let cw = cw.min(img_w - x);
    let ch = ch.min(img_h - y);
    Ok(DynamicImage::ImageRgba8(imageops::crop_imm(&img.to_rgba8(), x, y, cw, ch).to_image()))
}

pub fn image_crop(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let cropped = crop_dynamic(&img, params)?;
    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let quality = opt_u32(params, &["quality"], 92).clamp(1, 100) as u8;
    let bg = opt_color(params, &["bg_color"], Rgba([255, 255, 255, 255]))?;
    let out_path = resolve_output_path(params, path, "cropped", format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&cropped, &out_path, Some(out_fmt), quality, bg)?;
    image_result(params, &out_path, &cropped, fmt, bytes_out)
}

fn sample_bilinear(img: &RgbaImage, x: f32, y: f32, bg: Rgba<u8>) -> Rgba<u8> {
    let (w, h) = img.dimensions();
    if x < -0.5 || y < -0.5 || x > (w as f32 - 0.5) || y > (h as f32 - 0.5) {
        return bg;
    }
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let get = |px: i32, py: i32| -> [f32; 4] {
        if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h {
            let p = img.get_pixel(px as u32, py as u32);
            [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
        } else {
            [bg[0] as f32, bg[1] as f32, bg[2] as f32, bg[3] as f32]
        }
    };

    let c00 = get(x0, y0);
    let c10 = get(x0 + 1, y0);
    let c01 = get(x0, y0 + 1);
    let c11 = get(x0 + 1, y0 + 1);

    let mut out = [0u8; 4];
    for i in 0..4 {
        let top = c00[i] * (1.0 - fx) + c10[i] * fx;
        let bot = c01[i] * (1.0 - fx) + c11[i] * fx;
        out[i] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
    }
    Rgba(out)
}

pub(crate) fn rotate_dynamic(img: &DynamicImage, angle_deg: f32, bg: Rgba<u8>) -> DynamicImage {
    let norm = ((angle_deg % 360.0) + 360.0) % 360.0;
    if (norm - 0.0).abs() < 1e-3 || (norm - 360.0).abs() < 1e-3 {
        return img.clone();
    }
    if (norm - 90.0).abs() < 1e-3 {
        return DynamicImage::ImageRgba8(imageops::rotate90(&img.to_rgba8()));
    }
    if (norm - 180.0).abs() < 1e-3 {
        return DynamicImage::ImageRgba8(imageops::rotate180(&img.to_rgba8()));
    }
    if (norm - 270.0).abs() < 1e-3 {
        return DynamicImage::ImageRgba8(imageops::rotate270(&img.to_rgba8()));
    }

    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let rad = norm.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let new_w = ((w as f32 * cos_a.abs()) + (h as f32 * sin_a.abs())).ceil().max(1.0) as u32;
    let new_h = ((w as f32 * sin_a.abs()) + (h as f32 * cos_a.abs())).ceil().max(1.0) as u32;

    let mut out = RgbaImage::from_pixel(new_w, new_h, bg);
    let cx = w as f32 / 2.0;
    let cy = h as f32 / 2.0;
    let ncx = new_w as f32 / 2.0;
    let ncy = new_h as f32 / 2.0;

    for y in 0..new_h {
        let dy = y as f32 - ncy;
        for x in 0..new_w {
            let dx = x as f32 - ncx;
            let sx = dx * cos_a + dy * sin_a + cx;
            let sy = -dx * sin_a + dy * cos_a + cy;
            if sx >= -0.5 && sy >= -0.5 && sx <= (w as f32 - 0.5) && sy <= (h as f32 - 0.5) {
                out.put_pixel(x, y, sample_bilinear(&rgba, sx, sy, bg));
            }
        }
    }
    DynamicImage::ImageRgba8(out)
}

pub fn image_rotate(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let angle = opt_f32(params, &["angle", "degrees"], 90.0);
    let bg = opt_color(params, &["bg_color", "background"], Rgba([0, 0, 0, 0]))?;
    let rotated = rotate_dynamic(&img, angle, bg);

    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let quality = opt_u32(params, &["quality"], 92).clamp(1, 100) as u8;
    let out_path = resolve_output_path(params, path, "rotated", format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&rotated, &out_path, Some(out_fmt), quality, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &rotated, fmt, bytes_out)
}

pub fn image_flip(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let dir = opt_str(params, &["direction", "axis"])
        .unwrap_or("horizontal")
        .to_ascii_lowercase();

    let flipped = match dir.as_str() {
        "horizontal" | "h" | "x" => DynamicImage::ImageRgba8(imageops::flip_horizontal(&img.to_rgba8())),
        "vertical" | "v" | "y" => DynamicImage::ImageRgba8(imageops::flip_vertical(&img.to_rgba8())),
        "both" => {
            let h = imageops::flip_horizontal(&img.to_rgba8());
            DynamicImage::ImageRgba8(imageops::flip_vertical(&h))
        }
        other => {
            return Err(KitError::InvalidInput(format!(
                "Invalid flip direction '{other}' (expected horizontal, vertical, or both)"
            )))
        }
    };

    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let quality = opt_u32(params, &["quality"], 92).clamp(1, 100) as u8;
    let out_path = resolve_output_path(params, path, "flipped", format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&flipped, &out_path, Some(out_fmt), quality, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &flipped, fmt, bytes_out)
}

pub fn image_transform(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (mut img, orig_fmt) = load_image(path)?;
    let bg = opt_color(params, &["bg_color", "background"], Rgba([0, 0, 0, 0]))?;

    if opt_bool(params, &["flip_horizontal", "flip_h"], false) {
        img = DynamicImage::ImageRgba8(imageops::flip_horizontal(&img.to_rgba8()));
    }
    if opt_bool(params, &["flip_vertical", "flip_v"], false) {
        img = DynamicImage::ImageRgba8(imageops::flip_vertical(&img.to_rgba8()));
    }
    let angle = opt_f32(params, &["rotate", "angle"], 0.0);
    if angle.abs() > 1e-3 {
        img = rotate_dynamic(&img, angle, bg);
    }
    if params.get("width").is_some() || params.get("height").is_some() || params.get("scale").is_some() || params.get("percent").is_some() {
        img = resize_dynamic(&img, params)?;
    }

    let skew_x = opt_f32(params, &["skew_x"], 0.0);
    let skew_y = opt_f32(params, &["skew_y"], 0.0);
    if skew_x.abs() > 1e-3 || skew_y.abs() > 1e-3 {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let sx_tan = skew_x.to_radians().tan();
        let sy_tan = skew_y.to_radians().tan();
        let extra_w = (h as f32 * sx_tan.abs()).ceil() as u32;
        let extra_h = (w as f32 * sy_tan.abs()).ceil() as u32;
        let nw = (w + extra_w).max(1);
        let nh = (h + extra_h).max(1);
        let mut out = RgbaImage::from_pixel(nw, nh, bg);
        let cx = w as f32 / 2.0;
        let cy = h as f32 / 2.0;
        let ncx = nw as f32 / 2.0;
        let ncy = nh as f32 / 2.0;
        let det = 1.0 - sx_tan * sy_tan;
        if det.abs() > 1e-4 {
            for y in 0..nh {
                let dy = y as f32 - ncy;
                for x in 0..nw {
                    let dx = x as f32 - ncx;
                    let src_x = (dx - sx_tan * dy) / det + cx;
                    let src_y = (-sy_tan * dx + dy) / det + cy;
                    if src_x >= 0.0 && src_y >= 0.0 && src_x < w as f32 && src_y < h as f32 {
                        out.put_pixel(x, y, sample_bilinear(&rgba, src_x, src_y, bg));
                    }
                }
            }
            img = DynamicImage::ImageRgba8(out);
        }
    }

    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let quality = opt_u32(params, &["quality"], 92).clamp(1, 100) as u8;
    let out_path = resolve_output_path(params, path, "transformed", format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&img, &out_path, Some(out_fmt), quality, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &img, fmt, bytes_out)
}

pub fn image_border(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let default_bw = opt_u32(params, &["border_width", "width", "padding"], 20);
    let top = opt_u32(params, &["top"], default_bw);
    let right = opt_u32(params, &["right"], default_bw);
    let bottom = opt_u32(params, &["bottom"], default_bw);
    let left = opt_u32(params, &["left"], default_bw);
    let color = opt_color(params, &["color", "bg_color", "border_color"], Rgba([255, 255, 255, 255]))?;

    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut canvas = RgbaImage::from_pixel(w + left + right, h + top + bottom, color);
    imageops::overlay(&mut canvas, &rgba, left as i64, top as i64);

    let out_img = DynamicImage::ImageRgba8(canvas);
    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let quality = opt_u32(params, &["quality"], 92).clamp(1, 100) as u8;
    let out_path = resolve_output_path(params, path, "bordered", format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&out_img, &out_path, Some(out_fmt), quality, color)?;
    image_result(params, &out_path, &out_img, fmt, bytes_out)
}

pub(crate) fn apply_rounded_corners_rgba(rgba: &RgbaImage, radius: f32) -> RgbaImage {
    let (w, h) = rgba.dimensions();
    let r = radius.min(w as f32 / 2.0).min(h as f32 / 2.0).max(0.0);
    let mut out = rgba.clone();
    if r <= 0.0 {
        return out;
    }

    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let cx = if fx < r {
                r
            } else if fx > w as f32 - r {
                w as f32 - r
            } else {
                continue;
            };
            let cy = if fy < r {
                r
            } else if fy > h as f32 - r {
                h as f32 - r
            } else {
                continue;
            };
            let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
            let px = out.get_pixel_mut(x, y);
            px[3] = ((px[3] as f32) * cov).round() as u8;
        }
    }
    out
}

pub fn rounded_corners(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let radius = opt_f32(params, &["radius"], (w.min(h) as f32) * 0.1);
    let rounded = DynamicImage::ImageRgba8(apply_rounded_corners_rgba(&rgba, radius));

    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(ImageFormat::Png);
    let out_path = resolve_output_path(params, path, "rounded", format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&rounded, &out_path, Some(out_fmt), 95, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &rounded, fmt, bytes_out)
}

pub(crate) fn apply_circle_crop_rgba(rgba: &RgbaImage) -> RgbaImage {
    let (w, h) = rgba.dimensions();
    let side = w.min(h);
    let ox = (w - side) / 2;
    let oy = (h - side) / 2;
    let mut out = imageops::crop_imm(rgba, ox, oy, side, side).to_image();
    let r = side as f32 / 2.0;
    for y in 0..side {
        for x in 0..side {
            let dx = (x as f32 + 0.5) - r;
            let dy = (y as f32 + 0.5) - r;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
            let px = out.get_pixel_mut(x, y);
            px[3] = ((px[3] as f32) * cov).round() as u8;
        }
    }
    out
}

pub fn circle_crop(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let mut circled = apply_circle_crop_rgba(&img.to_rgba8());
    if let Some(size) = params.get("size").and_then(|v| v.as_u64()) {
        let s = (size as u32).clamp(16, 4096);
        circled = imageops::resize(&circled, s, s, FilterType::Lanczos3);
    }
    let dyn_img = DynamicImage::ImageRgba8(circled);
    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(ImageFormat::Png);
    let out_path = resolve_output_path(params, path, "circle", format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&dyn_img, &out_path, Some(out_fmt), 95, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &dyn_img, fmt, bytes_out)
}
