use std::path::Path;

use image::imageops::{self, FilterType};
use image::{DynamicImage, Rgba, RgbaImage};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::font::{draw_text, load_font};
use crate::transform::{crop_dynamic, resize_dynamic, rotate_dynamic};
use crate::util::{
    format_extension, hsl_to_rgb, image_result, load_image, opt_bool, opt_color, opt_f32,
    opt_str, opt_u32, parse_format_str, req_str, resolve_output_path, rgb_to_hsl, save_image,
};

fn luma(px: &Rgba<u8>) -> f32 {
    0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32
}

fn clamp_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

pub(crate) fn apply_grayscale(rgba: &RgbaImage) -> RgbaImage {
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        let y = clamp_u8(luma(px));
        px[0] = y;
        px[1] = y;
        px[2] = y;
    }
    out
}

pub(crate) fn apply_sepia(rgba: &RgbaImage, intensity: f32) -> RgbaImage {
    let k = intensity.clamp(0.0, 1.0);
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        let sr = 0.393 * r + 0.769 * g + 0.189 * b;
        let sg = 0.349 * r + 0.686 * g + 0.168 * b;
        let sb = 0.272 * r + 0.534 * g + 0.131 * b;
        px[0] = clamp_u8(r * (1.0 - k) + sr * k);
        px[1] = clamp_u8(g * (1.0 - k) + sg * k);
        px[2] = clamp_u8(b * (1.0 - k) + sb * k);
    }
    out
}

pub(crate) fn apply_invert(rgba: &RgbaImage) -> RgbaImage {
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        px[0] = 255 - px[0];
        px[1] = 255 - px[1];
        px[2] = 255 - px[2];
    }
    out
}

pub(crate) fn apply_duotone(rgba: &RgbaImage, shadow: Rgba<u8>, highlight: Rgba<u8>) -> RgbaImage {
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        let t = (luma(px) / 255.0).clamp(0.0, 1.0);
        px[0] = clamp_u8(shadow[0] as f32 * (1.0 - t) + highlight[0] as f32 * t);
        px[1] = clamp_u8(shadow[1] as f32 * (1.0 - t) + highlight[1] as f32 * t);
        px[2] = clamp_u8(shadow[2] as f32 * (1.0 - t) + highlight[2] as f32 * t);
    }
    out
}

pub(crate) fn apply_posterize(rgba: &RgbaImage, levels: u8) -> RgbaImage {
    let lv = levels.max(2) as f32;
    let step = 255.0 / (lv - 1.0);
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        for c in 0..3 {
            let bucket = ((px[c] as f32 / 255.0) * (lv - 1.0)).round();
            px[c] = clamp_u8(bucket * step);
        }
    }
    out
}

pub(crate) fn apply_threshold(rgba: &RgbaImage, cutoff: u8) -> RgbaImage {
    let c = cutoff as f32;
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        let v = if luma(px) >= c { 255 } else { 0 };
        px[0] = v;
        px[1] = v;
        px[2] = v;
    }
    out
}

fn convolve_3x3(rgba: &RgbaImage, kernel: [f32; 9], bias: f32) -> RgbaImage {
    let (w, h) = rgba.dimensions();
    let mut out = rgba.clone();
    for y in 0..h {
        for x in 0..w {
            let mut acc = [bias; 3];
            for ky in -1i32..=1 {
                for kx in -1i32..=1 {
                    let sx = (x as i32 + kx).clamp(0, w as i32 - 1) as u32;
                    let sy = (y as i32 + ky).clamp(0, h as i32 - 1) as u32;
                    let p = rgba.get_pixel(sx, sy);
                    let kv = kernel[((ky + 1) * 3 + (kx + 1)) as usize];
                    acc[0] += p[0] as f32 * kv;
                    acc[1] += p[1] as f32 * kv;
                    acc[2] += p[2] as f32 * kv;
                }
            }
            let dst = out.get_pixel_mut(x, y);
            dst[0] = clamp_u8(acc[0]);
            dst[1] = clamp_u8(acc[1]);
            dst[2] = clamp_u8(acc[2]);
        }
    }
    out
}

pub(crate) fn apply_emboss(rgba: &RgbaImage) -> RgbaImage {
    let kernel = [-2.0, -1.0, 0.0, -1.0, 1.0, 1.0, 0.0, 1.0, 2.0];
    apply_grayscale(&convolve_3x3(rgba, kernel, 128.0))
}

pub(crate) fn apply_edge_detection(rgba: &RgbaImage) -> RgbaImage {
    let (w, h) = rgba.dimensions();
    let gray = apply_grayscale(rgba);
    let mut out = rgba.clone();
    for y in 0..h {
        for x in 0..w {
            let sample = |dx: i32, dy: i32| -> f32 {
                let sx = (x as i32 + dx).clamp(0, w as i32 - 1) as u32;
                let sy = (y as i32 + dy).clamp(0, h as i32 - 1) as u32;
                gray.get_pixel(sx, sy)[0] as f32
            };
            let gx = -sample(-1, -1) + sample(1, -1) - 2.0 * sample(-1, 0) + 2.0 * sample(1, 0)
                - sample(-1, 1)
                + sample(1, 1);
            let gy = -sample(-1, -1) - 2.0 * sample(0, -1) - sample(1, -1)
                + sample(-1, 1)
                + 2.0 * sample(0, 1)
                + sample(1, 1);
            let mag = clamp_u8((gx * gx + gy * gy).sqrt());
            let dst = out.get_pixel_mut(x, y);
            dst[0] = mag;
            dst[1] = mag;
            dst[2] = mag;
        }
    }
    out
}

pub(crate) fn apply_sketch(rgba: &RgbaImage, sigma: f32) -> RgbaImage {
    let gray = apply_grayscale(rgba);
    let inv = apply_invert(&gray);
    let blurred = imageops::blur(&inv, sigma.max(1.0));
    let (w, h) = gray.dimensions();
    let mut out = gray.clone();
    for y in 0..h {
        for x in 0..w {
            let base = gray.get_pixel(x, y)[0] as u32;
            let blend = blurred.get_pixel(x, y)[0] as u32;
            let dodged = if blend >= 255 {
                255
            } else {
                ((base * 256) / (255 - blend).max(1)).min(255)
            } as u8;
            let dst = out.get_pixel_mut(x, y);
            dst[0] = dodged;
            dst[1] = dodged;
            dst[2] = dodged;
        }
    }
    out
}

pub(crate) fn apply_halftone(
    rgba: &RgbaImage,
    dot_spacing: u32,
    dot_color: Rgba<u8>,
    bg_color: Rgba<u8>,
) -> RgbaImage {
    let spacing = dot_spacing.clamp(4, 64);
    let (w, h) = rgba.dimensions();
    let mut out = RgbaImage::from_pixel(w, h, bg_color);
    let max_r = spacing as f32 * 0.54;

    let mut cy = 0u32;
    while cy < h {
        let mut cx = 0u32;
        while cx < w {
            let x_end = (cx + spacing).min(w);
            let y_end = (cy + spacing).min(h);
            let mut sum_luma = 0.0f32;
            let mut cnt = 0.0f32;
            for py in cy..y_end {
                for px in cx..x_end {
                    sum_luma += luma(rgba.get_pixel(px, py));
                    cnt += 1.0;
                }
            }
            let avg = (sum_luma / cnt.max(1.0)) / 255.0;
            let radius = (1.0 - avg).sqrt() * max_r;
            let center_x = cx as f32 + spacing as f32 * 0.5;
            let center_y = cy as f32 + spacing as f32 * 0.5;

            for py in cy..y_end {
                for px in cx..x_end {
                    let dist = ((px as f32 + 0.5 - center_x).powi(2)
                        + (py as f32 + 0.5 - center_y).powi(2))
                    .sqrt();
                    let cov = (radius + 0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let dst = out.get_pixel_mut(px, py);
                        dst[0] = clamp_u8(bg_color[0] as f32 * (1.0 - cov) + dot_color[0] as f32 * cov);
                        dst[1] = clamp_u8(bg_color[1] as f32 * (1.0 - cov) + dot_color[1] as f32 * cov);
                        dst[2] = clamp_u8(bg_color[2] as f32 * (1.0 - cov) + dot_color[2] as f32 * cov);
                    }
                }
            }
            cx += spacing;
        }
        cy += spacing;
    }
    out
}

pub(crate) fn apply_pixelate_region(
    rgba: &RgbaImage,
    block_size: u32,
    rx: u32,
    ry: u32,
    rw: u32,
    rh: u32,
) -> RgbaImage {
    let bs = block_size.clamp(2, 256);
    let (w, h) = rgba.dimensions();
    let x0 = rx.min(w);
    let y0 = ry.min(h);
    let x1 = (rx + rw).min(w);
    let y1 = (ry + rh).min(h);
    let mut out = rgba.clone();

    let mut by = y0;
    while by < y1 {
        let mut bx = x0;
        while bx < x1 {
            let bx_end = (bx + bs).min(x1);
            let by_end = (by + bs).min(y1);
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for py in by..by_end {
                for px in bx..bx_end {
                    let p = rgba.get_pixel(px, py);
                    sum[0] += p[0] as u64;
                    sum[1] += p[1] as u64;
                    sum[2] += p[2] as u64;
                    sum[3] += p[3] as u64;
                    count += 1;
                }
            }
            if count > 0 {
                let avg = Rgba([
                    (sum[0] / count) as u8,
                    (sum[1] / count) as u8,
                    (sum[2] / count) as u8,
                    (sum[3] / count) as u8,
                ]);
                for py in by..by_end {
                    for px in bx..bx_end {
                        out.put_pixel(px, py, avg);
                    }
                }
            }
            bx += bs;
        }
        by += bs;
    }
    out
}

pub(crate) fn apply_colorize(rgba: &RgbaImage, tint: Rgba<u8>, strength: f32) -> RgbaImage {
    let s = strength.clamp(0.0, 1.0);
    let (th, ts, _) = rgb_to_hsl(tint[0], tint[1], tint[2]);
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        let l = luma(px) / 255.0;
        let (cr, cg, cb) = hsl_to_rgb(th, ts.max(0.55), l);
        px[0] = clamp_u8(px[0] as f32 * (1.0 - s) + cr as f32 * s);
        px[1] = clamp_u8(px[1] as f32 * (1.0 - s) + cg as f32 * s);
        px[2] = clamp_u8(px[2] as f32 * (1.0 - s) + cb as f32 * s);
    }
    out
}

pub(crate) fn apply_vignette(rgba: &RgbaImage, strength: f32, radius: f32) -> RgbaImage {
    let (w, h) = rgba.dimensions();
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let max_d = (cx * cx + cy * cy).sqrt().max(1.0);
    let s = strength.clamp(0.0, 1.0);
    let inner = radius.clamp(0.1, 0.95);
    let mut out = rgba.clone();

    for y in 0..h {
        let dy = y as f32 - cy;
        for x in 0..w {
            let dx = x as f32 - cx;
            let dist_norm = ((dx * dx + dy * dy).sqrt() / max_d).min(1.0);
            let t = ((dist_norm - inner) / (1.0 - inner)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            let factor = 1.0 - s * smooth;
            let px = out.get_pixel_mut(x, y);
            px[0] = clamp_u8(px[0] as f32 * factor);
            px[1] = clamp_u8(px[1] as f32 * factor);
            px[2] = clamp_u8(px[2] as f32 * factor);
        }
    }
    out
}

pub(crate) fn apply_film_grain(rgba: &RgbaImage, amount: f32, monochrome: bool) -> RgbaImage {
    let amp = amount.clamp(0.0, 100.0);
    let (w, h) = rgba.dimensions();
    let mut out = rgba.clone();
    for y in 0..h {
        for x in 0..w {
            // Fast deterministic integer hash PRNG per pixel
            let mut seed = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
            seed = (seed ^ (seed >> 13)).wrapping_mul(1274126177);
            let n1 = ((seed & 0xFF) as f32 / 127.5) - 1.0;
            let n2 = (((seed >> 8) & 0xFF) as f32 / 127.5) - 1.0;
            let n3 = (((seed >> 16) & 0xFF) as f32 / 127.5) - 1.0;
            let px = out.get_pixel_mut(x, y);
            if monochrome {
                let d = n1 * amp;
                px[0] = clamp_u8(px[0] as f32 + d);
                px[1] = clamp_u8(px[1] as f32 + d);
                px[2] = clamp_u8(px[2] as f32 + d);
            } else {
                px[0] = clamp_u8(px[0] as f32 + n1 * amp);
                px[1] = clamp_u8(px[1] as f32 + n2 * amp);
                px[2] = clamp_u8(px[2] as f32 + n3 * amp);
            }
        }
    }
    out
}

pub(crate) fn apply_gamma(rgba: &RgbaImage, gamma: f32) -> RgbaImage {
    let g = gamma.clamp(0.05, 10.0);
    let inv_g = 1.0 / g;
    let mut lut = [0u8; 256];
    for (i, entry) in lut.iter_mut().enumerate() {
        *entry = clamp_u8((i as f32 / 255.0).powf(inv_g) * 255.0);
    }
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        px[0] = lut[px[0] as usize];
        px[1] = lut[px[1] as usize];
        px[2] = lut[px[2] as usize];
    }
    out
}

pub(crate) fn apply_hue_shift(rgba: &RgbaImage, degrees: f32) -> RgbaImage {
    let shift = degrees / 360.0;
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        let (mut h, s, l) = rgb_to_hsl(px[0], px[1], px[2]);
        h = (h + shift).rem_euclid(1.0);
        let (r, g, b) = hsl_to_rgb(h, s, l);
        px[0] = r;
        px[1] = g;
        px[2] = b;
    }
    out
}

pub(crate) fn apply_solarize(rgba: &RgbaImage, threshold: u8) -> RgbaImage {
    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        for c in 0..3 {
            if px[c] >= threshold {
                px[c] = 255 - px[c];
            }
        }
    }
    out
}

pub(crate) fn apply_color_blindness(rgba: &RgbaImage, kind: &str) -> KitResult<RgbaImage> {
    let matrix: [f32; 9] = match kind.to_ascii_lowercase().as_str() {
        "protanopia" => [
            0.567, 0.433, 0.000,
            0.558, 0.442, 0.000,
            0.000, 0.242, 0.758,
        ],
        "deuteranopia" => [
            0.625, 0.375, 0.000,
            0.700, 0.300, 0.000,
            0.000, 0.300, 0.700,
        ],
        "tritanopia" => [
            0.950, 0.050, 0.000,
            0.000, 0.433, 0.567,
            0.000, 0.475, 0.525,
        ],
        "achromatopsia" | "monochromacy" => [
            0.299, 0.587, 0.114,
            0.299, 0.587, 0.114,
            0.299, 0.587, 0.114,
        ],
        other => {
            return Err(KitError::UnsupportedFormat(format!(
                "Unsupported color blindness type '{other}' (expected protanopia, deuteranopia, tritanopia, achromatopsia)"
            )))
        }
    };

    let mut out = rgba.clone();
    for px in out.pixels_mut() {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        px[0] = clamp_u8(r * matrix[0] + g * matrix[1] + b * matrix[2]);
        px[1] = clamp_u8(r * matrix[3] + g * matrix[4] + b * matrix[5]);
        px[2] = clamp_u8(r * matrix[6] + g * matrix[7] + b * matrix[8]);
    }
    Ok(out)
}

fn apply_adjustments(
    rgba: &RgbaImage,
    brightness: f32,
    contrast: f32,
    saturation: f32,
) -> RgbaImage {
    let mut out = rgba.clone();
    let c_factor = (259.0 * (contrast * 255.0 + 255.0)) / (255.0 * (259.0 - contrast * 255.0)).max(1.0);
    for px in out.pixels_mut() {
        let mut r = px[0] as f32 + brightness * 255.0;
        let mut g = px[1] as f32 + brightness * 255.0;
        let mut b = px[2] as f32 + brightness * 255.0;

        if contrast.abs() > 1e-4 {
            r = c_factor * (r - 128.0) + 128.0;
            g = c_factor * (g - 128.0) + 128.0;
            b = c_factor * (b - 128.0) + 128.0;
        }

        if (saturation - 1.0).abs() > 1e-4 {
            let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            r = gray + (r - gray) * saturation;
            g = gray + (g - gray) * saturation;
            b = gray + (b - gray) * saturation;
        }

        px[0] = clamp_u8(r);
        px[1] = clamp_u8(g);
        px[2] = clamp_u8(b);
    }
    out
}

fn save_filtered(params: &Value, orig_path: &Path, orig_fmt: image::ImageFormat, out: RgbaImage, suffix: &str) -> KitResult<Value> {
    let dyn_img = DynamicImage::ImageRgba8(out);
    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let quality = opt_u32(params, &["quality"], 92).clamp(1, 100) as u8;
    let out_path = resolve_output_path(params, orig_path, suffix, format_extension(out_fmt));
    let (fmt, bytes_out) = save_image(&dyn_img, &out_path, Some(out_fmt), quality, Rgba([255, 255, 255, 255]))?;
    image_result(params, &out_path, &dyn_img, fmt, bytes_out)
}

pub fn execute_filter(mode: &str, params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let rgba = img.to_rgba8();

    match mode {
        "grayscale-image" => save_filtered(params, path, orig_fmt, apply_grayscale(&rgba), "grayscale"),
        "sepia-filter" => {
            let intensity = opt_f32(params, &["intensity", "amount"], 1.0);
            save_filtered(params, path, orig_fmt, apply_sepia(&rgba, intensity), "sepia")
        }
        "invert-image" => save_filtered(params, path, orig_fmt, apply_invert(&rgba), "inverted"),
        "duotone-generator" => {
            let shadow = opt_color(params, &["shadow_color", "dark_color"], Rgba([18, 25, 74, 255]))?;
            let highlight = opt_color(params, &["highlight_color", "light_color"], Rgba([244, 114, 182, 255]))?;
            save_filtered(params, path, orig_fmt, apply_duotone(&rgba, shadow, highlight), "duotone")
        }
        "posterize-image" => {
            let levels = opt_u32(params, &["levels"], 4).clamp(2, 32) as u8;
            save_filtered(params, path, orig_fmt, apply_posterize(&rgba, levels), "posterized")
        }
        "threshold-image" => {
            let cutoff = opt_u32(params, &["threshold", "cutoff"], 128).min(255) as u8;
            save_filtered(params, path, orig_fmt, apply_threshold(&rgba, cutoff), "threshold")
        }
        "emboss-image" => save_filtered(params, path, orig_fmt, apply_emboss(&rgba), "emboss"),
        "edge-detection" => save_filtered(params, path, orig_fmt, apply_edge_detection(&rgba), "edges"),
        "photo-to-sketch" => {
            let sigma = opt_f32(params, &["sigma", "blur", "contrast"], 4.0);
            save_filtered(params, path, orig_fmt, apply_sketch(&rgba, sigma), "sketch")
        }
        "halftone-generator" => {
            let spacing = opt_u32(params, &["dot_spacing", "spacing", "size"], 8);
            let dot_color = opt_color(params, &["dot_color", "color"], Rgba([15, 23, 42, 255]))?;
            let bg_color = opt_color(params, &["bg_color", "background"], Rgba([255, 255, 255, 255]))?;
            save_filtered(params, path, orig_fmt, apply_halftone(&rgba, spacing, dot_color, bg_color), "halftone")
        }
        "pixel-art-maker" => {
            let pixel_size = opt_u32(params, &["pixel_size", "size"], 8).clamp(2, 128);
            let palette_levels = opt_u32(params, &["levels", "palette_levels"], 6).clamp(2, 32) as u8;
            let (w, h) = rgba.dimensions();
            let dw = (w / pixel_size).max(1);
            let dh = (h / pixel_size).max(1);
            let small = imageops::resize(&rgba, dw, dh, FilterType::Nearest);
            let quantized = apply_posterize(&small, palette_levels);
            let upscaled = imageops::resize(&quantized, w, h, FilterType::Nearest);
            save_filtered(params, path, orig_fmt, upscaled, "pixelart")
        }
        "colorize-image" => {
            let tint = opt_color(params, &["color", "tint"], Rgba([59, 130, 246, 255]))?;
            let strength = opt_f32(params, &["strength", "amount"], 0.75);
            save_filtered(params, path, orig_fmt, apply_colorize(&rgba, tint, strength), "colorized")
        }
        "vignette-effect" => {
            let strength = opt_f32(params, &["strength", "intensity"], 0.7);
            let radius = opt_f32(params, &["radius"], 0.45);
            save_filtered(params, path, orig_fmt, apply_vignette(&rgba, strength, radius), "vignette")
        }
        "film-grain" => {
            let amount = opt_f32(params, &["amount", "intensity"], 22.0);
            let mono = opt_bool(params, &["monochrome"], true);
            save_filtered(params, path, orig_fmt, apply_film_grain(&rgba, amount, mono), "grain")
        }
        "blur-image" => {
            let sigma = opt_f32(params, &["sigma", "radius"], 3.0).clamp(0.1, 60.0);
            save_filtered(params, path, orig_fmt, imageops::blur(&rgba, sigma), "blurred")
        }
        "sharpen-image" => {
            let sigma = opt_f32(params, &["sigma"], 1.5).clamp(0.3, 10.0);
            let threshold = opt_u32(params, &["threshold"], 5) as i32;
            let out = imageops::unsharpen(&rgba, sigma, threshold);
            save_filtered(params, path, orig_fmt, out, "sharpened")
        }
        "gamma-correction" => {
            let gamma = opt_f32(params, &["gamma"], 1.4);
            save_filtered(params, path, orig_fmt, apply_gamma(&rgba, gamma), "gamma")
        }
        "hue-shift" => {
            let degrees = opt_f32(params, &["degrees", "hue", "angle"], 90.0);
            save_filtered(params, path, orig_fmt, apply_hue_shift(&rgba, degrees), "hueshift")
        }
        "solarize-image" => {
            let threshold = opt_u32(params, &["threshold"], 128).min(255) as u8;
            save_filtered(params, path, orig_fmt, apply_solarize(&rgba, threshold), "solarized")
        }
        "image-color-blindness" => {
            let kind = opt_str(params, &["type", "deficiency", "mode"]).unwrap_or("deuteranopia");
            let out = apply_color_blindness(&rgba, kind)?;
            save_filtered(params, path, orig_fmt, out, kind)
        }
        "color-blindness-simulator" => {
            let types = ["protanopia", "deuteranopia", "tritanopia", "achromatopsia"];
            if let Some(kind) = opt_str(params, &["type", "deficiency"]) {
                let out = apply_color_blindness(&rgba, kind)?;
                return save_filtered(params, path, orig_fmt, out, kind);
            }
            // Generate a 2x2 simulation sheet comparing all 4 color vision deficiencies
            let (w, h) = rgba.dimensions();
            let mut sheet = RgbaImage::from_pixel(w * 2, h * 2, Rgba([20, 20, 24, 255]));
            let font = load_font(opt_str(params, &["font_path"]));
            for (idx, kind) in types.iter().enumerate() {
                let sim = apply_color_blindness(&rgba, kind)?;
                let gx = ((idx % 2) as u32) * w;
                let gy = ((idx / 2) as u32) * h;
                imageops::overlay(&mut sheet, &sim, gx as i64, gy as i64);
                draw_text(
                    &mut sheet,
                    kind,
                    gx as i32 + 12,
                    gy as i32 + 12,
                    (h as f32 * 0.05).clamp(12.0, 28.0),
                    Rgba([255, 255, 255, 255]),
                    Some((Rgba([0, 0, 0, 220]), 2)),
                    font.as_ref(),
                );
            }
            save_filtered(params, path, orig_fmt, sheet, "cb_sim")
        }
        "image-redact" => {
            let (w, h) = rgba.dimensions();
            let method = opt_str(params, &["method", "style"]).unwrap_or("black").to_ascii_lowercase();
            let color = opt_color(params, &["color"], Rgba([0, 0, 0, 255]))?;
            let block_size = opt_u32(params, &["block_size"], 14);
            let mut out = rgba.clone();

            let regions = params
                .get("regions")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_else(|| {
                    let x = opt_u32(params, &["x"], w / 4);
                    let y = opt_u32(params, &["y"], h / 4);
                    let rw = opt_u32(params, &["width"], (w / 2).max(1));
                    let rh = opt_u32(params, &["height"], (h / 2).max(1));
                    vec![json!({ "x": x, "y": y, "width": rw, "height": rh })]
                });

            for r in &regions {
                let rx = r.get("x").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let ry = r.get("y").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let rw = r.get("width").and_then(|v| v.as_u64()).unwrap_or(w as u64 / 3) as u32;
                let rh = r.get("height").and_then(|v| v.as_u64()).unwrap_or(h as u64 / 3) as u32;
                if method == "pixelate" || method == "mosaic" {
                    out = apply_pixelate_region(&out, block_size, rx, ry, rw, rh);
                } else if method == "blur" {
                    let x1 = (rx + rw).min(w);
                    let y1 = (ry + rh).min(h);
                    if x1 > rx && y1 > ry {
                        let sub = imageops::crop_imm(&out, rx, ry, x1 - rx, y1 - ry).to_image();
                        let blurred = imageops::blur(&sub, 8.0);
                        imageops::overlay(&mut out, &blurred, rx as i64, ry as i64);
                    }
                } else {
                    let x1 = (rx + rw).min(w);
                    let y1 = (ry + rh).min(h);
                    for py in ry..y1 {
                        for px in rx..x1 {
                            out.put_pixel(px, py, color);
                        }
                    }
                }
            }
            save_filtered(params, path, orig_fmt, out, "redacted")
        }
        "image-pixelate" => {
            let (w, h) = rgba.dimensions();
            let block_size = opt_u32(params, &["block_size", "size"], 12);
            let rx = opt_u32(params, &["x"], 0);
            let ry = opt_u32(params, &["y"], 0);
            let rw = opt_u32(params, &["width"], w);
            let rh = opt_u32(params, &["height"], h);
            let out = apply_pixelate_region(&rgba, block_size, rx, ry, rw, rh);
            save_filtered(params, path, orig_fmt, out, "pixelated")
        }
        "image-filters" => {
            let preset = opt_str(params, &["preset", "filter"]).unwrap_or("").to_ascii_lowercase();
            let mut out = match preset.as_str() {
                "vintage" => {
                    let s = apply_sepia(&rgba, 0.55);
                    apply_vignette(&s, 0.45, 0.5)
                }
                "noir" | "bw" => {
                    let g = apply_grayscale(&rgba);
                    apply_adjustments(&g, -0.02, 0.25, 1.0)
                }
                "vivid" => apply_adjustments(&rgba, 0.03, 0.15, 1.45),
                "cool" => apply_colorize(&rgba, Rgba([56, 189, 248, 255]), 0.22),
                "warm" => apply_colorize(&rgba, Rgba([251, 146, 60, 255]), 0.22),
                _ => rgba,
            };
            let brightness = opt_f32(params, &["brightness", "exposure"], 0.0).clamp(-1.0, 1.0);
            let contrast = opt_f32(params, &["contrast"], 0.0).clamp(-0.9, 0.9);
            let saturation = opt_f32(params, &["saturation"], 1.0).clamp(0.0, 3.0);
            if brightness.abs() > 1e-4 || contrast.abs() > 1e-4 || (saturation - 1.0).abs() > 1e-4 {
                out = apply_adjustments(&out, brightness, contrast, saturation);
            }
            save_filtered(params, path, orig_fmt, out, "filtered")
        }
        "image-effects" => {
            let effect = opt_str(params, &["effect", "type"]).unwrap_or("vignette").to_ascii_lowercase();
            let out = match effect.as_str() {
                "vignette" => apply_vignette(&rgba, opt_f32(params, &["strength"], 0.7), opt_f32(params, &["radius"], 0.45)),
                "grain" | "film-grain" => apply_film_grain(&rgba, opt_f32(params, &["amount"], 22.0), true),
                "sketch" => apply_sketch(&rgba, opt_f32(params, &["sigma"], 4.0)),
                "emboss" => apply_emboss(&rgba),
                "edge" | "edges" => apply_edge_detection(&rgba),
                "halftone" => apply_halftone(&rgba, opt_u32(params, &["dot_spacing"], 8), Rgba([15, 23, 42, 255]), Rgba([255, 255, 255, 255])),
                "solarize" => apply_solarize(&rgba, opt_u32(params, &["threshold"], 128).min(255) as u8),
                "pixelate" => {
                    let (w, h) = rgba.dimensions();
                    apply_pixelate_region(&rgba, opt_u32(params, &["block_size"], 12), 0, 0, w, h)
                }
                "glow" => {
                    let blurred = imageops::blur(&rgba, 6.0);
                    let mut out = rgba.clone();
                    for (dst, bl) in out.pixels_mut().zip(blurred.pixels()) {
                        for c in 0..3 {
                            dst[c] = clamp_u8(255.0 - ((255.0 - dst[c] as f32) * (255.0 - bl[c] as f32 * 0.45)) / 255.0);
                        }
                    }
                    out
                }
                other => {
                    return Err(KitError::UnsupportedFormat(format!(
                        "Unsupported image effect '{other}'"
                    )))
                }
            };
            save_filtered(params, path, orig_fmt, out, "effect")
        }
        "photo-editor" => {
            let mut work = img;
            if let Some(crop_val) = params.get("crop") {
                if crop_val.is_object() {
                    work = crop_dynamic(&work, crop_val)?;
                }
            }
            if let Some(angle) = params.get("rotate").and_then(|v| v.as_f64()) {
                work = rotate_dynamic(&work, angle as f32, Rgba([0, 0, 0, 0]));
            }
            if opt_bool(params, &["flip_horizontal"], false) {
                work = DynamicImage::ImageRgba8(imageops::flip_horizontal(&work.to_rgba8()));
            }
            if opt_bool(params, &["flip_vertical"], false) {
                work = DynamicImage::ImageRgba8(imageops::flip_vertical(&work.to_rgba8()));
            }
            if params.get("width").is_some() || params.get("height").is_some() {
                work = resize_dynamic(&work, params)?;
            }

            let mut edited = work.to_rgba8();
            let brightness = opt_f32(params, &["brightness", "exposure"], 0.0).clamp(-1.0, 1.0);
            let contrast = opt_f32(params, &["contrast"], 0.0).clamp(-0.9, 0.9);
            let saturation = opt_f32(params, &["saturation"], 1.0).clamp(0.0, 3.0);
            if brightness.abs() > 1e-4 || contrast.abs() > 1e-4 || (saturation - 1.0).abs() > 1e-4 {
                edited = apply_adjustments(&edited, brightness, contrast, saturation);
            }
            if let Some(gamma) = params.get("gamma").and_then(|v| v.as_f64()) {
                edited = apply_gamma(&edited, gamma as f32);
            }
            if let Some(hue) = params.get("hue_shift").and_then(|v| v.as_f64()) {
                edited = apply_hue_shift(&edited, hue as f32);
            }
            if let Some(filter) = opt_str(params, &["filter"]) {
                edited = match filter.to_ascii_lowercase().as_str() {
                    "grayscale" => apply_grayscale(&edited),
                    "sepia" => apply_sepia(&edited, 0.9),
                    "invert" => apply_invert(&edited),
                    "sketch" => apply_sketch(&edited, 4.0),
                    "vignette" => apply_vignette(&edited, 0.65, 0.45),
                    _ => edited,
                };
            }
            if let Some(txt) = opt_str(params, &["text", "overlay_text"]) {
                let font = load_font(opt_str(params, &["font_path"]));
                let (ew, eh) = edited.dimensions();
                let size = opt_f32(params, &["text_size"], (eh as f32 * 0.06).clamp(14.0, 72.0));
                let color = opt_color(params, &["text_color"], Rgba([255, 255, 255, 255]))?;
                let tx = opt_u32(params, &["text_x"], (ew / 12).max(10)) as i32;
                let ty = opt_u32(params, &["text_y"], (eh * 4 / 5).max(10)) as i32;
                draw_text(&mut edited, txt, tx, ty, size, color, Some((Rgba([0, 0, 0, 180]), 2)), font.as_ref());
            }

            save_filtered(params, path, orig_fmt, edited, "edited")
        }
        other => Err(KitError::UnsupportedFormat(format!(
            "Unknown filter mode: {other}"
        ))),
    }
}
