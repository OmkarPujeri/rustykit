use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader, Rgba, RgbaImage};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Map, Value};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub(crate) fn req_str(params: &Value, keys: &[&str]) -> KitResult<String> {
    for k in keys {
        if let Some(s) = params.get(*k).and_then(|v| v.as_str()) {
            if !s.is_empty() {
                return Ok(s.to_string());
            }
        }
    }
    Err(KitError::InvalidInput(format!(
        "Missing required string parameter: {}",
        keys[0]
    )))
}

pub(crate) fn opt_str<'a>(params: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = params.get(*k).and_then(|v| v.as_str()) {
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

pub(crate) fn opt_str_allow_empty<'a>(params: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = params.get(*k).and_then(|v| v.as_str()) {
            return Some(s);
        }
    }
    None
}

pub(crate) fn opt_bool(params: &Value, keys: &[&str], default: bool) -> bool {
    for k in keys {
        if let Some(b) = params.get(*k).and_then(|v| v.as_bool()) {
            return b;
        }
    }
    default
}

pub(crate) fn opt_u64(params: &Value, keys: &[&str]) -> Option<u64> {
    for k in keys {
        if let Some(n) = params.get(*k).and_then(|v| v.as_u64()) {
            return Some(n);
        }
    }
    None
}

pub(crate) fn opt_u32(params: &Value, keys: &[&str], default: u32) -> u32 {
    opt_u64(params, keys).map(|n| n as u32).unwrap_or(default)
}

pub(crate) fn opt_usize(params: &Value, keys: &[&str], default: usize) -> usize {
    opt_u64(params, keys).map(|n| n as usize).unwrap_or(default)
}

pub(crate) fn opt_f64(params: &Value, keys: &[&str]) -> Option<f64> {
    for k in keys {
        if let Some(f) = params.get(*k).and_then(|v| v.as_f64()) {
            return Some(f);
        }
    }
    None
}

pub(crate) fn opt_f32(params: &Value, keys: &[&str], default: f32) -> f32 {
    opt_f64(params, keys).map(|f| f as f32).unwrap_or(default)
}

pub(crate) fn req_paths(params: &Value) -> KitResult<Vec<PathBuf>> {
    let arr = params
        .get("paths")
        .or_else(|| params.get("inputs"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| KitError::InvalidInput("Missing required array parameter: paths".into()))?;
    if arr.is_empty() {
        return Err(KitError::InvalidInput("paths array must not be empty".into()));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| KitError::InvalidInput("Each path in 'paths' must be a non-empty string".into()))?;
        let p = PathBuf::from(s);
        if !p.is_file() {
            return Err(KitError::InvalidInput(format!(
                "Input image file does not exist: {}",
                p.display()
            )));
        }
        out.push(p);
    }
    Ok(out)
}

pub(crate) fn load_image(path: &Path) -> KitResult<(DynamicImage, ImageFormat)> {
    if !path.is_file() {
        return Err(KitError::InvalidInput(format!(
            "Image file does not exist: {}",
            path.display()
        )));
    }
    let reader = ImageReader::open(path)?
        .with_guessed_format()
        .map_err(|e| KitError::ParseError(format!("Could not read image format: {e}")))?;
    let format = reader.format().unwrap_or(ImageFormat::Png);
    let img = reader
        .decode()
        .map_err(|e| KitError::ParseError(format!("Failed to decode image '{}': {e}", path.display())))?;
    Ok((img, format))
}

pub(crate) fn parse_format_str(s: &str) -> KitResult<ImageFormat> {
    match s.trim().to_ascii_lowercase().trim_start_matches('.') {
        "png" => Ok(ImageFormat::Png),
        "jpg" | "jpeg" => Ok(ImageFormat::Jpeg),
        "webp" => Ok(ImageFormat::WebP),
        "gif" => Ok(ImageFormat::Gif),
        "bmp" => Ok(ImageFormat::Bmp),
        "ico" => Ok(ImageFormat::Ico),
        "tiff" | "tif" => Ok(ImageFormat::Tiff),
        "tga" => Ok(ImageFormat::Tga),
        "qoi" => Ok(ImageFormat::Qoi),
        "avif" => Ok(ImageFormat::Avif),
        other => Err(KitError::UnsupportedFormat(format!(
            "Unsupported image format: {other}"
        ))),
    }
}

pub(crate) fn format_extension(fmt: ImageFormat) -> &'static str {
    match fmt {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::WebP => "webp",
        ImageFormat::Gif => "gif",
        ImageFormat::Bmp => "bmp",
        ImageFormat::Ico => "ico",
        ImageFormat::Tiff => "tiff",
        ImageFormat::Tga => "tga",
        ImageFormat::Qoi => "qoi",
        ImageFormat::Avif => "avif",
        _ => "png",
    }
}

pub(crate) fn format_mime(fmt: ImageFormat) -> &'static str {
    match fmt {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::WebP => "image/webp",
        ImageFormat::Gif => "image/gif",
        ImageFormat::Bmp => "image/bmp",
        ImageFormat::Ico => "image/x-icon",
        ImageFormat::Tiff => "image/tiff",
        ImageFormat::Avif => "image/avif",
        _ => "application/octet-stream",
    }
}

pub(crate) fn infer_format_from_path(path: &Path, fallback: ImageFormat) -> ImageFormat {
    path.extension()
        .and_then(|e| e.to_str())
        .and_then(|ext| parse_format_str(ext).ok())
        .unwrap_or(fallback)
}

pub(crate) fn resolve_output_path(
    params: &Value,
    input_path: &Path,
    suffix: &str,
    ext: &str,
) -> PathBuf {
    if let Some(out) = opt_str(params, &["output_path"]) {
        return PathBuf::from(out);
    }
    let parent = input_path.parent().unwrap_or_else(|| Path::new("."));
    let stem = input_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    parent.join(format!("{stem}_{suffix}.{ext}"))
}

pub(crate) fn flatten_rgba_on_bg(rgba: &RgbaImage, bg: Rgba<u8>) -> image::RgbImage {
    let (w, h) = rgba.dimensions();
    let mut rgb = image::RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let a = px[3] as f32 / 255.0;
        let inv = 1.0 - a;
        let r = (px[0] as f32 * a + bg[0] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        let g = (px[1] as f32 * a + bg[1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        let b = (px[2] as f32 * a + bg[2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        rgb.put_pixel(x, y, image::Rgb([r, g, b]));
    }
    rgb
}

pub(crate) fn save_image(
    img: &DynamicImage,
    out_path: &Path,
    format_override: Option<ImageFormat>,
    quality: u8,
    bg_fill: Rgba<u8>,
) -> KitResult<(ImageFormat, u64)> {
    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let fmt = format_override.unwrap_or_else(|| infer_format_from_path(out_path, ImageFormat::Png));
    let quality = quality.clamp(1, 100);

    {
        let file = File::create(out_path)?;
        let mut writer = BufWriter::new(file);
        match fmt {
            ImageFormat::Jpeg => {
                let rgb = flatten_rgba_on_bg(&img.to_rgba8(), bg_fill);
                let encoder = JpegEncoder::new_with_quality(&mut writer, quality);
                rgb.write_with_encoder(encoder)
                    .map_err(|e| KitError::ExecutionFailed(format!("JPEG encode failed: {e}")))?;
            }
            ImageFormat::Png => {
                let compression = if quality < 85 {
                    CompressionType::Best
                } else {
                    CompressionType::Default
                };
                let encoder =
                    PngEncoder::new_with_quality(&mut writer, compression, PngFilterType::Adaptive);
                img.to_rgba8()
                    .write_with_encoder(encoder)
                    .map_err(|e| KitError::ExecutionFailed(format!("PNG encode failed: {e}")))?;
            }
            ImageFormat::Bmp => {
                let rgb = flatten_rgba_on_bg(&img.to_rgba8(), bg_fill);
                DynamicImage::ImageRgb8(rgb)
                    .write_to(&mut writer, ImageFormat::Bmp)
                    .map_err(|e| KitError::ExecutionFailed(format!("BMP encode failed: {e}")))?;
            }
            _ => {
                img.write_to(&mut writer, fmt)
                    .map_err(|e| KitError::ExecutionFailed(format!("Image encode failed: {e}")))?;
            }
        }
        writer.flush()?;
    }

    let bytes_out = fs::metadata(out_path)?.len();
    Ok((fmt, bytes_out))
}

pub(crate) fn preview_data_uri(img: &DynamicImage, max_dim: u32) -> KitResult<String> {
    let (w, h) = img.dimensions();
    let thumb = if w > max_dim || h > max_dim {
        img.thumbnail(max_dim, max_dim)
    } else {
        img.clone()
    };
    let mut buf = Vec::new();
    let encoder = PngEncoder::new_with_quality(
        &mut buf,
        CompressionType::Fast,
        PngFilterType::Adaptive,
    );
    thumb
        .to_rgba8()
        .write_with_encoder(encoder)
        .map_err(|e| KitError::ExecutionFailed(format!("Preview encode failed: {e}")))?;
    Ok(format!("data:image/png;base64,{}", BASE64.encode(buf)))
}

pub(crate) fn maybe_attach_preview(
    map: &mut Map<String, Value>,
    params: &Value,
    img: &DynamicImage,
) -> KitResult<()> {
    if opt_bool(params, &["include_preview", "preview"], false) {
        let max_dim = opt_u32(params, &["preview_max_dim"], 512).clamp(32, 2048);
        let uri = preview_data_uri(img, max_dim)?;
        map.insert("preview_data_uri".into(), json!(uri));
    }
    Ok(())
}

pub(crate) fn image_result(
    params: &Value,
    out_path: &Path,
    img: &DynamicImage,
    fmt: ImageFormat,
    bytes_out: u64,
) -> KitResult<Value> {
    let (w, h) = img.dimensions();
    let mut map = Map::new();
    map.insert("output_path".into(), json!(out_path.to_string_lossy()));
    map.insert("width".into(), json!(w));
    map.insert("height".into(), json!(h));
    map.insert("format".into(), json!(format_extension(fmt)));
    map.insert("bytes_out".into(), json!(bytes_out));
    maybe_attach_preview(&mut map, params, img)?;
    Ok(Value::Object(map))
}

pub(crate) fn parse_hex_color(s: &str) -> KitResult<Rgba<u8>> {
    let trimmed = s.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                let g = u8::from_str_radix(&hex[1..2], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                let b = u8::from_str_radix(&hex[2..3], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                Ok(Rgba([r * 17, g * 17, b * 17, 255]))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                Ok(Rgba([r, g, b, 255]))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                let a = u8::from_str_radix(&hex[6..8], 16).map_err(|_| KitError::InvalidInput(format!("Invalid hex color: {s}")))?;
                Ok(Rgba([r, g, b, a]))
            }
            _ => Err(KitError::InvalidInput(format!("Invalid hex color length: {s}"))),
        }
    } else if trimmed.eq_ignore_ascii_case("transparent") {
        Ok(Rgba([0, 0, 0, 0]))
    } else if trimmed.eq_ignore_ascii_case("white") {
        Ok(Rgba([255, 255, 255, 255]))
    } else if trimmed.eq_ignore_ascii_case("black") {
        Ok(Rgba([0, 0, 0, 255]))
    } else {
        Err(KitError::InvalidInput(format!("Unsupported color format: {s}")))
    }
}

pub(crate) fn opt_color(params: &Value, keys: &[&str], default: Rgba<u8>) -> KitResult<Rgba<u8>> {
    if let Some(s) = opt_str(params, keys) {
        parse_hex_color(s)
    } else {
        Ok(default)
    }
}

pub(crate) fn rgba_to_hex(px: Rgba<u8>) -> String {
    format!("#{:02X}{:02X}{:02X}", px[0], px[1], px[2])
}

pub(crate) fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - rf).abs() < 1e-6 {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < 1e-6 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    (h / 6.0, s, l)
}

pub(crate) fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    if s <= 1e-6 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return (v, v, v);
    }
    let hue2rgb = |p: f32, q: f32, mut t: f32| -> f32 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let r = (hue2rgb(p, q, h + 1.0 / 3.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (hue2rgb(p, q, h) * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (hue2rgb(p, q, h - 1.0 / 3.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    (r, g, b)
}

pub(crate) fn blend_pixel(dst: Rgba<u8>, src: Rgba<u8>) -> Rgba<u8> {
    let sa = src[3] as f32 / 255.0;
    if sa <= 0.0 {
        return dst;
    }
    if sa >= 1.0 {
        return src;
    }
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-6 {
        return Rgba([0, 0, 0, 0]);
    }
    let blend = |sc: u8, dc: u8| -> u8 {
        ((sc as f32 * sa + dc as f32 * da * (1.0 - sa)) / out_a)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba([
        blend(src[0], dst[0]),
        blend(src[1], dst[1]),
        blend(src[2], dst[2]),
        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
    ])
}

pub(crate) fn write_zip_from_files(zip_path: &Path, files: &[(String, PathBuf)]) -> KitResult<u64> {
    if let Some(parent) = zip_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let file = File::create(zip_path)?;
    let mut zw = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (entry_name, src_path) in files {
        let data = fs::read(src_path)?;
        zw.start_file(entry_name, options)
            .map_err(|e| KitError::ExecutionFailed(format!("Zip write error: {e}")))?;
        zw.write_all(&data)?;
    }
    zw.finish()
        .map_err(|e| KitError::ExecutionFailed(format!("Zip finalize error: {e}")))?;
    Ok(fs::metadata(zip_path)?.len())
}
