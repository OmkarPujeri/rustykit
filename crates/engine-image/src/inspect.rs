use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

use exif::{In, Reader as ExifReader, Tag, Value as ExifValue};
use image::{DynamicImage, GenericImageView, ImageReader, Rgba, RgbaImage};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Map, Value};

use crate::util::{
    format_extension, image_result, load_image, opt_bool, opt_color, opt_str, opt_u32,
    preview_data_uri, req_str, resolve_output_path, save_image,
};

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a.max(1)
}

fn gps_dms_to_decimal(field: &exif::Field) -> Option<f64> {
    if let ExifValue::Rational(ref rats) = field.value {
        if rats.len() >= 3 && rats[0].denom != 0 && rats[1].denom != 0 && rats[2].denom != 0 {
            let d = rats[0].to_f64();
            let m = rats[1].to_f64();
            let s = rats[2].to_f64();
            return Some(d + m / 60.0 + s / 3600.0);
        }
    }
    None
}

fn read_exif_info(path: &Path) -> (Vec<Value>, Map<String, Value>, Option<Value>) {
    let mut all_tags = Vec::new();
    let mut summary = Map::new();
    let mut gps: Option<Value> = None;

    if let Ok(file) = File::open(path) {
        let mut bufreader = BufReader::new(file);
        if let Ok(exif) = ExifReader::new().read_from_container(&mut bufreader) {
            for f in exif.fields() {
                let tag_name = f.tag.to_string();
                let val_str = f.display_value().with_unit(&exif).to_string();
                all_tags.push(json!({
                    "tag": tag_name,
                    "ifd": format!("{:?}", f.ifd_num),
                    "value": val_str,
                }));
                match f.tag {
                    Tag::Make => { summary.insert("make".into(), json!(val_str)); }
                    Tag::Model => { summary.insert("model".into(), json!(val_str)); }
                    Tag::DateTimeOriginal | Tag::DateTime => {
                        summary.entry("datetime").or_insert_with(|| json!(val_str));
                    }
                    Tag::ExposureTime => { summary.insert("exposure_time".into(), json!(val_str)); }
                    Tag::FNumber => { summary.insert("f_number".into(), json!(val_str)); }
                    Tag::PhotographicSensitivity => { summary.insert("iso".into(), json!(val_str)); }
                    Tag::FocalLength => { summary.insert("focal_length".into(), json!(val_str)); }
                    Tag::Orientation => { summary.insert("orientation".into(), json!(val_str)); }
                    Tag::Software => { summary.insert("software".into(), json!(val_str)); }
                    _ => {}
                }
            }

            let lat = exif
                .get_field(Tag::GPSLatitude, In::PRIMARY)
                .and_then(gps_dms_to_decimal);
            let lat_ref = exif
                .get_field(Tag::GPSLatitudeRef, In::PRIMARY)
                .map(|f| f.display_value().to_string());
            let lon = exif
                .get_field(Tag::GPSLongitude, In::PRIMARY)
                .and_then(gps_dms_to_decimal);
            let lon_ref = exif
                .get_field(Tag::GPSLongitudeRef, In::PRIMARY)
                .map(|f| f.display_value().to_string());

            if let (Some(mut la), Some(mut lo)) = (lat, lon) {
                if lat_ref.as_deref().map(|s| s.contains('S')).unwrap_or(false) {
                    la = -la.abs();
                }
                if lon_ref.as_deref().map(|s| s.contains('W')).unwrap_or(false) {
                    lo = -lo.abs();
                }
                gps = Some(json!({
                    "latitude": (la * 1_000_000.0).round() / 1_000_000.0,
                    "longitude": (lo * 1_000_000.0).round() / 1_000_000.0,
                }));
            }
        }
    }

    (all_tags, summary, gps)
}

pub fn image_metadata(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, fmt) = load_image(path)?;
    let file_size = fs::metadata(path)?.len();
    let (w, h) = img.dimensions();
    let g = gcd(w, h);
    let (exif_tags, summary, gps) = read_exif_info(path);

    let mut result = json!({
        "path": path.to_string_lossy(),
        "format": format_extension(fmt),
        "width": w,
        "height": h,
        "aspect_ratio": format!("{}:{}", w / g, h / g),
        "megapixels": (((w as f64 * h as f64) / 1_000_000.0) * 100.0).round() / 100.0,
        "color_type": format!("{:?}", img.color()),
        "has_alpha": img.color().has_alpha(),
        "file_size": file_size,
        "exif_count": exif_tags.len(),
        "exif_summary": summary,
        "exif_tags": exif_tags,
        "gps": gps,
    });

    if opt_bool(params, &["include_preview", "preview"], false) {
        let max_dim = opt_u32(params, &["preview_max_dim"], 512).clamp(32, 2048);
        result["preview_data_uri"] = json!(preview_data_uri(&img, max_dim)?);
    }

    Ok(result)
}

pub fn image_dimensions(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    if !path.is_file() {
        return Err(KitError::InvalidInput(format!(
            "Image file does not exist: {}",
            path.display()
        )));
    }
    let file_size = fs::metadata(path)?.len();
    let reader = ImageReader::open(path)?
        .with_guessed_format()
        .map_err(|e| KitError::ParseError(format!("Could not read image format: {e}")))?;
    let fmt = reader.format().unwrap_or(image::ImageFormat::Png);
    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| KitError::ParseError(format!("Failed to read dimensions: {e}")))?;
    let g = gcd(w, h);

    Ok(json!({
        "path": path.to_string_lossy(),
        "width": w,
        "height": h,
        "aspect_ratio": format!("{}:{}", w / g, h / g),
        "megapixels": (((w as f64 * h as f64) / 1_000_000.0) * 100.0).round() / 100.0,
        "format": format_extension(fmt),
        "file_size": file_size,
    }))
}

pub fn image_viewer(params: &Value) -> KitResult<Value> {
    let mut p = params.clone();
    if let Some(obj) = p.as_object_mut() {
        obj.entry("include_preview").or_insert(json!(true));
        obj.entry("preview_max_dim").or_insert(json!(1024));
    }
    image_metadata(&p)
}

pub fn image_compare(params: &Value) -> KitResult<Value> {
    let path_a_str = req_str(params, &["path", "path_a", "input_path"])?;
    let path_b_str = req_str(params, &["second_path", "path_b", "compare_path"])?;
    let (img_a, _) = load_image(Path::new(&path_a_str))?;
    let (img_b, _) = load_image(Path::new(&path_b_str))?;

    let (wa, ha) = img_a.dimensions();
    let (wb, hb) = img_b.dimensions();

    let resized_b;
    let cmp_b = if (wa, ha) != (wb, hb) {
        resized_b = img_b.resize_exact(wa, ha, image::imageops::FilterType::Lanczos3);
        &resized_b
    } else {
        &img_b
    };

    let rgba_a = img_a.to_rgba8();
    let rgba_b = cmp_b.to_rgba8();
    let total_pixels = (wa as u64) * (ha as u64);
    let mut diff_pixels: u64 = 0;
    let mut sum_abs: u64 = 0;
    let mut sum_sq: u64 = 0;
    let mut max_channel_diff: u8 = 0;

    let produce_diff_image = opt_str(params, &["output_path"]).is_some();
    let mut diff_img = if produce_diff_image {
        Some(RgbaImage::new(wa, ha))
    } else {
        None
    };

    for y in 0..ha {
        for x in 0..wa {
            let pa = rgba_a.get_pixel(x, y);
            let pb = rgba_b.get_pixel(x, y);
            let dr = pa[0].abs_diff(pb[0]);
            let dg = pa[1].abs_diff(pb[1]);
            let db = pa[2].abs_diff(pb[2]);
            let da = pa[3].abs_diff(pb[3]);
            let m = dr.max(dg).max(db).max(da);
            if m > 0 {
                diff_pixels += 1;
            }
            if m > max_channel_diff {
                max_channel_diff = m;
            }
            sum_abs += dr as u64 + dg as u64 + db as u64;
            sum_sq += (dr as u64).pow(2) + (dg as u64).pow(2) + (db as u64).pow(2);
            if let Some(ref mut out) = diff_img {
                let amp = (m as u16 * 3).min(255) as u8;
                out.put_pixel(x, y, Rgba([amp, (255 - amp) / 3, 40, 255]));
            }
        }
    }

    let total_channels = (total_pixels * 3).max(1) as f64;
    let mae = sum_abs as f64 / total_channels;
    let mse = sum_sq as f64 / total_channels;
    let rmse = mse.sqrt();
    let psnr = if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * ((255.0_f64 * 255.0) / mse).log10()
    };
    let diff_percent = ((diff_pixels as f64 / total_pixels.max(1) as f64) * 100.0 * 1000.0).round() / 1000.0;

    let mut out_val = json!({
        "dimensions_a": [wa, ha],
        "dimensions_b": [wb, hb],
        "dimensions_match": (wa, ha) == (wb, hb),
        "identical": (wa, ha) == (wb, hb) && diff_pixels == 0,
        "total_pixels": total_pixels,
        "diff_pixels": diff_pixels,
        "diff_percent": diff_percent,
        "max_channel_diff": max_channel_diff,
        "mae": (mae * 1000.0).round() / 1000.0,
        "rmse": (rmse * 1000.0).round() / 1000.0,
        "psnr_db": if psnr.is_infinite() { json!(null) } else { json!((psnr * 100.0).round() / 100.0) },
    });

    if let (Some(diff), Some(out_str)) = (diff_img, opt_str(params, &["output_path"])) {
        let dyn_diff = DynamicImage::ImageRgba8(diff);
        let (fmt, bytes_out) = save_image(&dyn_diff, Path::new(out_str), None, 92, Rgba([255, 255, 255, 255]))?;
        out_val["output_path"] = json!(out_str);
        out_val["diff_format"] = json!(format_extension(fmt));
        out_val["bytes_out"] = json!(bytes_out);
    }

    Ok(out_val)
}

pub fn remove_metadata(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (exif_before, _, _) = read_exif_info(path);
    let (img, orig_fmt) = load_image(path)?;

    let out_fmt = opt_str(params, &["format"])
        .map(crate::util::parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let quality = opt_u32(params, &["quality"], 92).clamp(1, 100) as u8;
    let bg = opt_color(params, &["bg_color", "background"], Rgba([255, 255, 255, 255]))?;
    let out_path = resolve_output_path(params, path, "clean", format_extension(out_fmt));

    // Re-encoding solely from raw pixel buffer guarantees zero EXIF/GPS/XMP/IPTC chunks remain
    let clean_img = DynamicImage::ImageRgba8(img.to_rgba8());
    let (fmt, bytes_out) = save_image(&clean_img, &out_path, Some(out_fmt), quality, bg)?;
    let (exif_after, _, _) = read_exif_info(&out_path);

    let mut res = image_result(params, &out_path, &clean_img, fmt, bytes_out)?;
    res["exif_tags_removed"] = json!(exif_before.len());
    res["exif_tags_remaining"] = json!(exif_after.len());
    Ok(res)
}
