use std::fs;
use std::path::{Path, PathBuf};

use image::Rgba;
use rayon::prelude::*;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::transform::{crop_dynamic, resize_dynamic, rotate_dynamic};
use crate::util::{
    format_extension, load_image, opt_color, opt_f32, opt_str, opt_u32, parse_format_str,
    req_paths, save_image, write_zip_from_files,
};

pub fn execute_batch(mode: &str, params: &Value) -> KitResult<Value> {
    let paths = req_paths(params)?;

    let out_dir = opt_str(params, &["output_dir"])
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let parent = paths[0].parent().unwrap_or_else(|| Path::new("."));
            parent.join("batch_output")
        });
    fs::create_dir_all(&out_dir)?;

    let target_fmt_override = opt_str(params, &["format", "target_format"])
        .map(parse_format_str)
        .transpose()?;
    let quality = opt_u32(
        params,
        &["quality"],
        if mode == "batch-compress" { 75 } else { 90 },
    )
    .clamp(1, 100) as u8;
    let bg = opt_color(params, &["bg_color", "background"], Rgba([255, 255, 255, 255]))?;
    let angle = opt_f32(params, &["angle", "degrees"], 90.0);
    let prefix = opt_str(params, &["prefix"]).unwrap_or("");
    let suffix = opt_str(params, &["suffix"]).unwrap_or("");

    let results: Vec<KitResult<(String, PathBuf, Value)>> = paths
        .par_iter()
        .enumerate()
        .map(|(idx, in_path)| {
            let (mut img, orig_fmt) = load_image(in_path)?;
            let bytes_in = fs::metadata(in_path)?.len();

            match mode {
                "batch-resize" => {
                    img = resize_dynamic(&img, params)?;
                }
                "batch-rotate" => {
                    img = rotate_dynamic(&img, angle, Rgba([0, 0, 0, 0]));
                }
                "batch-crop" => {
                    img = crop_dynamic(&img, params)?;
                }
                "batch-convert" | "batch-compress" => {}
                "batch-images" => {
                    if params.get("crop").map(|v| v.is_object()).unwrap_or(false) {
                        img = crop_dynamic(&img, &params["crop"])?;
                    }
                    if let Some(a) = params.get("angle").and_then(|v| v.as_f64()) {
                        img = rotate_dynamic(&img, a as f32, Rgba([0, 0, 0, 0]));
                    }
                    if params.get("width").is_some()
                        || params.get("height").is_some()
                        || params.get("percent").is_some()
                    {
                        img = resize_dynamic(&img, params)?;
                    }
                }
                other => {
                    return Err(KitError::UnsupportedFormat(format!(
                        "Unknown batch mode: {other}"
                    )))
                }
            }

            let out_fmt = target_fmt_override.unwrap_or(orig_fmt);
            let ext = format_extension(out_fmt);
            let stem = in_path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| format!("image_{idx}"));
            let file_name = format!("{prefix}{stem}{suffix}.{ext}");
            let out_path = out_dir.join(&file_name);

            let (saved_fmt, bytes_out) = save_image(&img, &out_path, Some(out_fmt), quality, bg)?;
            let meta = json!({
                "input_path": in_path.to_string_lossy(),
                "output_path": out_path.to_string_lossy(),
                "format": format_extension(saved_fmt),
                "bytes_in": bytes_in,
                "bytes_out": bytes_out,
            });
            Ok((file_name, out_path, meta))
        })
        .collect();

    let mut items = Vec::with_capacity(results.len());
    let mut zip_files = Vec::with_capacity(results.len());
    for res in results {
        let (name, out_p, meta) = res?;
        zip_files.push((name, out_p));
        items.push(meta);
    }

    let zip_bytes = if let Some(zp) = opt_str(params, &["output_zip"]) {
        Some(write_zip_from_files(Path::new(zp), &zip_files)?)
    } else {
        None
    };

    Ok(json!({
        "mode": mode,
        "count": items.len(),
        "output_dir": out_dir.to_string_lossy(),
        "output_zip": opt_str(params, &["output_zip"]),
        "zip_bytes": zip_bytes,
        "items": items,
    }))
}
