use std::fs;
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{DynamicImage, GenericImageView, ImageFormat, Rgba, RgbaImage};
use rustykit_core::KitResult;
use serde_json::{json, Value};

use crate::font::{draw_text, load_font, measure_text, wrap_lines};
use crate::transform::{apply_circle_crop_rgba, apply_rounded_corners_rgba};
use crate::util::{
    blend_pixel, format_extension, image_result, load_image, opt_bool, opt_color, opt_f32,
    opt_str, opt_str_allow_empty, opt_u32, parse_format_str, req_paths, req_str,
    resolve_output_path, rgba_to_hex, save_image, write_zip_from_files,
};

fn fill_linear_gradient(w: u32, h: u32, c1: Rgba<u8>, c2: Rgba<u8>, angle_deg: f32) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    let rad = angle_deg.to_radians();
    let dx = rad.cos();
    let dy = rad.sin();
    let denom = (dx.abs() + dy.abs()).max(1e-4);

    for y in 0..h {
        let ny = y as f32 / h.max(1) as f32 - 0.5;
        for x in 0..w {
            let nx = x as f32 / w.max(1) as f32 - 0.5;
            let t = ((nx * dx + ny * dy) / denom + 0.5).clamp(0.0, 1.0);
            let lerp = |a: u8, b: u8| -> u8 { (a as f32 * (1.0 - t) + b as f32 * t).round() as u8 };
            img.put_pixel(
                x,
                y,
                Rgba([
                    lerp(c1[0], c2[0]),
                    lerp(c1[1], c2[1]),
                    lerp(c1[2], c2[2]),
                    lerp(c1[3], c2[3]),
                ]),
            );
        }
    }
    img
}

fn fill_rounded_rect(
    canvas: &mut RgbaImage,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    radius: f32,
    color: Rgba<u8>,
) {
    let (cw, ch) = canvas.dimensions();
    let r = radius.min(w as f32 / 2.0).min(h as f32 / 2.0).max(0.0);
    for py in 0..h {
        let cy = y + py as i32;
        if cy < 0 || cy >= ch as i32 {
            continue;
        }
        let fy = py as f32 + 0.5;
        for px in 0..w {
            let cx = x + px as i32;
            if cx < 0 || cx >= cw as i32 {
                continue;
            }
            let fx = px as f32 + 0.5;
            let cov = if r > 0.0 {
                let rx = if fx < r {
                    r
                } else if fx > w as f32 - r {
                    w as f32 - r
                } else {
                    fx
                };
                let ry = if fy < r {
                    r
                } else if fy > h as f32 - r {
                    h as f32 - r
                } else {
                    fy
                };
                let d = ((fx - rx).powi(2) + (fy - ry).powi(2)).sqrt();
                (r + 0.5 - d).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if cov > 0.0 {
                let a = (color[3] as f32 * cov).round() as u8;
                let dst = *canvas.get_pixel(cx as u32, cy as u32);
                canvas.put_pixel(
                    cx as u32,
                    cy as u32,
                    blend_pixel(dst, Rgba([color[0], color[1], color[2], a])),
                );
            }
        }
    }
}

fn fill_circle(canvas: &mut RgbaImage, cx: f32, cy: f32, radius: f32, color: Rgba<u8>) {
    let (cw, ch) = canvas.dimensions();
    let x0 = (cx - radius - 1.0).floor().max(0.0) as u32;
    let y0 = (cy - radius - 1.0).floor().max(0.0) as u32;
    let x1 = (cx + radius + 1.0).ceil().min(cw as f32) as u32;
    let y1 = (cy + radius + 1.0).ceil().min(ch as f32) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let cov = (radius + 0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                let a = (color[3] as f32 * cov).round() as u8;
                let dst = *canvas.get_pixel(x, y);
                canvas.put_pixel(x, y, blend_pixel(dst, Rgba([color[0], color[1], color[2], a])));
            }
        }
    }
}

fn draw_drop_shadow(
    canvas: &mut RgbaImage,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    radius: f32,
    spread: u32,
    alpha: u8,
) {
    let pad = spread + 16;
    let sw = w + pad * 2;
    let sh = h + pad * 2;
    let mut shadow = RgbaImage::from_pixel(sw, sh, Rgba([0, 0, 0, 0]));
    fill_rounded_rect(
        &mut shadow,
        pad as i32,
        pad as i32 + 6,
        w,
        h,
        radius,
        Rgba([8, 12, 24, alpha]),
    );
    let blurred = imageops::blur(&shadow, (spread as f32 * 0.45).max(4.0));
    imageops::overlay(canvas, &blurred, (x - pad as i32) as i64, (y - pad as i32) as i64);
}

fn overlay_alpha(dst: &mut RgbaImage, src: &RgbaImage, ox: i32, oy: i32, opacity: f32) {
    let (dw, dh) = dst.dimensions();
    let (sw, sh) = src.dimensions();
    let op = opacity.clamp(0.0, 1.0);
    for y in 0..sh {
        let dy = oy + y as i32;
        if dy < 0 || dy >= dh as i32 {
            continue;
        }
        for x in 0..sw {
            let dx = ox + x as i32;
            if dx < 0 || dx >= dw as i32 {
                continue;
            }
            let mut sp = *src.get_pixel(x, y);
            sp[3] = ((sp[3] as f32) * op).round() as u8;
            if sp[3] > 0 {
                let dp = *dst.get_pixel(dx as u32, dy as u32);
                dst.put_pixel(dx as u32, dy as u32, blend_pixel(dp, sp));
            }
        }
    }
}

fn save_composed(
    params: &Value,
    out_path: &Path,
    canvas: RgbaImage,
    fmt_override: Option<ImageFormat>,
) -> KitResult<Value> {
    let dyn_img = DynamicImage::ImageRgba8(canvas);
    let fmt = fmt_override.unwrap_or_else(|| {
        opt_str(params, &["format"])
            .and_then(|s| parse_format_str(s).ok())
            .unwrap_or(ImageFormat::Png)
    });
    let quality = opt_u32(params, &["quality"], 92).clamp(1, 100) as u8;
    let bg = opt_color(params, &["bg_color", "background"], Rgba([255, 255, 255, 255]))?;
    let (saved_fmt, bytes_out) = save_image(&dyn_img, out_path, Some(fmt), quality, bg)?;
    image_result(params, out_path, &dyn_img, saved_fmt, bytes_out)
}

pub fn image_split(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();

    let rows = opt_u32(params, &["rows"], 2).clamp(1, 64);
    let cols = opt_u32(params, &["cols", "columns"], 2).clamp(1, 64);

    let out_dir = opt_str(params, &["output_dir"])
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let parent = path.parent().unwrap_or_else(|| Path::new("."));
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "img".into());
            parent.join(format!("{stem}_tiles"))
        });
    fs::create_dir_all(&out_dir)?;

    let out_fmt = opt_str(params, &["format"])
        .map(parse_format_str)
        .transpose()?
        .unwrap_or(orig_fmt);
    let ext = format_extension(out_fmt);

    let tile_w = (w / cols).max(1);
    let tile_h = (h / rows).max(1);
    let mut tiles = Vec::new();
    let mut zip_entries = Vec::new();

    for r in 0..rows {
        for c in 0..cols {
            let x0 = c * tile_w;
            let y0 = r * tile_h;
            let tw = if c + 1 == cols { w.saturating_sub(x0) } else { tile_w };
            let th = if r + 1 == rows { h.saturating_sub(y0) } else { tile_h };
            if tw == 0 || th == 0 {
                continue;
            }
            let tile = DynamicImage::ImageRgba8(imageops::crop_imm(&rgba, x0, y0, tw, th).to_image());
            let name = format!("tile_{}_{}.{}", r + 1, c + 1, ext);
            let tile_path = out_dir.join(&name);
            save_image(&tile, &tile_path, Some(out_fmt), 92, Rgba([255, 255, 255, 255]))?;
            tiles.push(json!({
                "row": r,
                "col": c,
                "width": tw,
                "height": th,
                "path": tile_path.to_string_lossy(),
            }));
            zip_entries.push((name, tile_path));
        }
    }

    let zip_bytes = if let Some(zp) = opt_str(params, &["output_zip"]) {
        Some(write_zip_from_files(Path::new(zp), &zip_entries)?)
    } else {
        None
    };

    Ok(json!({
        "output_dir": out_dir.to_string_lossy(),
        "output_zip": opt_str(params, &["output_zip"]),
        "zip_bytes": zip_bytes,
        "rows": rows,
        "cols": cols,
        "tile_count": tiles.len(),
        "tiles": tiles,
    }))
}

pub fn image_combine(params: &Value, forced_layout: Option<&str>) -> KitResult<Value> {
    let paths = req_paths(params)?;
    let layout = forced_layout
        .unwrap_or_else(|| opt_str(params, &["layout", "direction"]).unwrap_or("horizontal"))
        .to_ascii_lowercase();
    let gap = opt_u32(params, &["gap", "spacing"], 0);
    let bg = opt_color(params, &["bg_color", "background"], Rgba([255, 255, 255, 0]))?;

    let mut imgs = Vec::with_capacity(paths.len());
    for p in &paths {
        let (im, _) = load_image(p)?;
        imgs.push(im.to_rgba8());
    }

    let canvas = match layout.as_str() {
        "vertical" | "v" => {
            let max_w = imgs.iter().map(|i| i.width()).max().unwrap_or(1);
            let total_h: u32 = imgs.iter().map(|i| i.height()).sum::<u32>()
                + gap * (imgs.len().saturating_sub(1) as u32);
            let mut out = RgbaImage::from_pixel(max_w, total_h.max(1), bg);
            let mut y = 0i64;
            for im in &imgs {
                let x = ((max_w - im.width()) / 2) as i64;
                imageops::overlay(&mut out, im, x, y);
                y += im.height() as i64 + gap as i64;
            }
            out
        }
        "grid" => {
            let cols = opt_u32(params, &["cols", "columns"], (imgs.len() as f32).sqrt().ceil() as u32).max(1);
            let rows = ((imgs.len() as u32) + cols - 1) / cols;
            let cell_w = imgs.iter().map(|i| i.width()).max().unwrap_or(1);
            let cell_h = imgs.iter().map(|i| i.height()).max().unwrap_or(1);
            let cw = cols * cell_w + gap * cols.saturating_sub(1);
            let ch = rows * cell_h + gap * rows.saturating_sub(1);
            let mut out = RgbaImage::from_pixel(cw.max(1), ch.max(1), bg);
            for (idx, im) in imgs.iter().enumerate() {
                let r = idx as u32 / cols;
                let c = idx as u32 % cols;
                let x = (c * (cell_w + gap) + (cell_w - im.width()) / 2) as i64;
                let y = (r * (cell_h + gap) + (cell_h - im.height()) / 2) as i64;
                imageops::overlay(&mut out, im, x, y);
            }
            out
        }
        _ => {
            let total_w: u32 = imgs.iter().map(|i| i.width()).sum::<u32>()
                + gap * (imgs.len().saturating_sub(1) as u32);
            let max_h = imgs.iter().map(|i| i.height()).max().unwrap_or(1);
            let mut out = RgbaImage::from_pixel(total_w.max(1), max_h, bg);
            let mut x = 0i64;
            for im in &imgs {
                let y = ((max_h - im.height()) / 2) as i64;
                imageops::overlay(&mut out, im, x, y);
                x += im.width() as i64 + gap as i64;
            }
            out
        }
    };

    let out_path = resolve_output_path(params, &paths[0], "combined", "png");
    save_composed(params, &out_path, canvas, None)
}

pub fn contact_sheet(params: &Value) -> KitResult<Value> {
    let paths = req_paths(params)?;
    let cols = opt_u32(params, &["cols", "columns"], 4).max(1);
    let thumb_size = opt_u32(params, &["thumb_size", "cell_size"], 240).clamp(48, 1024);
    let padding = opt_u32(params, &["padding", "gap"], 20);
    let bg = opt_color(params, &["bg_color", "background"], Rgba([24, 24, 27, 255]))?;
    let label_color = opt_color(params, &["label_color", "text_color"], Rgba([244, 244, 245, 255]))?;
    let show_labels = opt_bool(params, &["show_labels"], true);
    let font = load_font(opt_str(params, &["font_path"]));

    let label_h = if show_labels { 28 } else { 0 };
    let rows = ((paths.len() as u32) + cols - 1) / cols;
    let cw = padding + cols * (thumb_size + padding);
    let ch = padding + rows * (thumb_size + label_h + padding);
    let mut canvas = RgbaImage::from_pixel(cw, ch, bg);

    for (idx, p) in paths.iter().enumerate() {
        let (im, _) = load_image(p)?;
        let thumb = im.thumbnail(thumb_size, thumb_size).to_rgba8();
        let r = idx as u32 / cols;
        let c = idx as u32 % cols;
        let cell_x = padding + c * (thumb_size + padding);
        let cell_y = padding + r * (thumb_size + label_h + padding);

        fill_rounded_rect(
            &mut canvas,
            cell_x as i32,
            cell_y as i32,
            thumb_size,
            thumb_size,
            8.0,
            Rgba([39, 39, 42, 255]),
        );
        let ox = cell_x + (thumb_size - thumb.width()) / 2;
        let oy = cell_y + (thumb_size - thumb.height()) / 2;
        imageops::overlay(&mut canvas, &thumb, ox as i64, oy as i64);

        if show_labels {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            draw_text(
                &mut canvas,
                &name,
                cell_x as i32,
                (cell_y + thumb_size + 6) as i32,
                14.0,
                label_color,
                None,
                font.as_ref(),
            );
        }
    }

    let out_path = resolve_output_path(params, &paths[0], "contact_sheet", "png");
    save_composed(params, &out_path, canvas, Some(ImageFormat::Png))
}

pub fn sprite_sheet_generator(params: &Value) -> KitResult<Value> {
    let paths = req_paths(params)?;
    let cols = opt_u32(params, &["cols", "columns"], (paths.len() as f32).sqrt().ceil() as u32).max(1);
    let padding = opt_u32(params, &["padding"], 0);

    let mut imgs = Vec::with_capacity(paths.len());
    for p in &paths {
        let (im, _) = load_image(p)?;
        imgs.push(im.to_rgba8());
    }

    let cell_w = opt_u32(params, &["frame_width"], imgs.iter().map(|i| i.width()).max().unwrap_or(1));
    let cell_h = opt_u32(params, &["frame_height"], imgs.iter().map(|i| i.height()).max().unwrap_or(1));
    let rows = ((imgs.len() as u32) + cols - 1) / cols;
    let cw = cols * cell_w + padding * cols.saturating_sub(1);
    let ch = rows * cell_h + padding * rows.saturating_sub(1);
    let mut canvas = RgbaImage::from_pixel(cw.max(1), ch.max(1), Rgba([0, 0, 0, 0]));

    let mut atlas = Vec::with_capacity(imgs.len());
    for (idx, im) in imgs.iter().enumerate() {
        let r = idx as u32 / cols;
        let c = idx as u32 % cols;
        let x = c * (cell_w + padding);
        let y = r * (cell_h + padding);
        let resized = if im.dimensions() != (cell_w, cell_h) {
            imageops::resize(im, cell_w, cell_h, FilterType::Lanczos3)
        } else {
            im.clone()
        };
        imageops::overlay(&mut canvas, &resized, x as i64, y as i64);
        let name = paths[idx]
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("frame_{idx}"));
        atlas.push(json!({
            "name": name,
            "x": x,
            "y": y,
            "width": cell_w,
            "height": cell_h,
        }));
    }

    let out_path = resolve_output_path(params, &paths[0], "spritesheet", "png");
    let mut res = save_composed(params, &out_path, canvas, Some(ImageFormat::Png))?;
    res["frames"] = json!(atlas);
    res["cols"] = json!(cols);
    res["rows"] = json!(rows);
    Ok(res)
}

fn frame_with_backdrop(
    shot: &RgbaImage,
    padding: u32,
    radius: f32,
    c1: Rgba<u8>,
    c2: Rgba<u8>,
    angle: f32,
) -> RgbaImage {
    let (sw, sh) = shot.dimensions();
    let cw = sw + padding * 2;
    let ch = sh + padding * 2;
    let mut canvas = fill_linear_gradient(cw, ch, c1, c2, angle);
    let rounded = apply_rounded_corners_rgba(shot, radius);
    draw_drop_shadow(&mut canvas, padding as i32, padding as i32, sw, sh, radius, 24, 110);
    imageops::overlay(&mut canvas, &rounded, padding as i64, padding as i64);
    canvas
}

pub fn screenshot_studio(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let padding = opt_u32(params, &["padding"], 64);
    let radius = opt_f32(params, &["radius"], 16.0);
    let c1 = opt_color(params, &["color1", "bg_color"], Rgba([99, 102, 241, 255]))?;
    let c2 = opt_color(params, &["color2"], Rgba([236, 72, 153, 255]))?;
    let angle = opt_f32(params, &["angle"], 135.0);

    let canvas = frame_with_backdrop(&img.to_rgba8(), padding, radius, c1, c2, angle);
    let out_path = resolve_output_path(params, path, "studio", "png");
    save_composed(params, &out_path, canvas, Some(ImageFormat::Png))
}

pub fn mockup_frame(mode: &str, params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, _) = load_image(path)?;
    let shot = img.to_rgba8();
    let (sw, sh) = shot.dimensions();
    let padding = opt_u32(params, &["padding"], 56);
    let c1 = opt_color(params, &["color1", "bg_color"], Rgba([15, 23, 42, 255]))?;
    let c2 = opt_color(params, &["color2"], Rgba([49, 46, 129, 255]))?;
    let dark = opt_bool(params, &["dark"], true);
    let title = opt_str(params, &["title", "url"]).unwrap_or(if mode == "browser-mockup" { "https://rustykit.dev" } else { "RustyKit" });
    let font = load_font(opt_str(params, &["font_path"]));

    let canvas = match mode {
        "macos-window-frame" | "browser-mockup" => {
            let bar_h = if mode == "browser-mockup" { 52 } else { 40 };
            let win_w = sw;
            let win_h = sh + bar_h;
            let mut win = RgbaImage::from_pixel(win_w, win_h, Rgba([0, 0, 0, 0]));
            let bar_bg = if dark { Rgba([30, 41, 59, 255]) } else { Rgba([241, 245, 249, 255]) };
            let text_col = if dark { Rgba([226, 232, 240, 255]) } else { Rgba([30, 41, 59, 255]) };
            fill_rounded_rect(&mut win, 0, 0, win_w, win_h, 12.0, bar_bg);
            imageops::overlay(&mut win, &shot, 0, bar_h as i64);

            // Traffic lights
            fill_circle(&mut win, 22.0, bar_h as f32 / 2.0, 6.5, Rgba([255, 95, 86, 255]));
            fill_circle(&mut win, 42.0, bar_h as f32 / 2.0, 6.5, Rgba([255, 189, 46, 255]));
            fill_circle(&mut win, 62.0, bar_h as f32 / 2.0, 6.5, Rgba([39, 201, 63, 255]));

            if mode == "browser-mockup" {
                let url_w = (win_w / 2).max(120).min(win_w.saturating_sub(160));
                let url_x = ((win_w - url_w) / 2) as i32;
                let url_bg = if dark { Rgba([15, 23, 42, 255]) } else { Rgba([226, 232, 240, 255]) };
                fill_rounded_rect(&mut win, url_x, 10, url_w, 32, 8.0, url_bg);
                draw_text(&mut win, title, url_x + 12, 19, 13.0, text_col, None, font.as_ref());
            } else {
                let (tw, _) = measure_text(title, 14.0, font.as_ref());
                draw_text(
                    &mut win,
                    title,
                    ((win_w as i32 - tw as i32) / 2).max(80),
                    13,
                    14.0,
                    text_col,
                    None,
                    font.as_ref(),
                );
            }
            let win_rounded = apply_rounded_corners_rgba(&win, 12.0);
            frame_with_backdrop(&win_rounded, padding, 12.0, c1, c2, 135.0)
        }
        "windows-window-frame" => {
            let bar_h = 36u32;
            let win_w = sw + 4;
            let win_h = sh + bar_h + 2;
            let mut win = RgbaImage::from_pixel(win_w, win_h, Rgba([32, 32, 36, 255]));
            imageops::overlay(&mut win, &shot, 2, bar_h as i64);
            draw_text(&mut win, title, 14, 11, 13.0, Rgba([240, 240, 245, 255]), None, font.as_ref());
            draw_text(&mut win, "-  []  X", (win_w as i32 - 84).max(80), 11, 13.0, Rgba([200, 200, 210, 255]), None, font.as_ref());
            let win_rounded = apply_rounded_corners_rgba(&win, 8.0);
            frame_with_backdrop(&win_rounded, padding, 8.0, c1, c2, 135.0)
        }
        "phone-mockup" => {
            let bezel = 18u32;
            let pw = sw + bezel * 2;
            let ph = sh + bezel * 2 + 24;
            let mut phone = RgbaImage::from_pixel(pw, ph, Rgba([0, 0, 0, 0]));
            fill_rounded_rect(&mut phone, 0, 0, pw, ph, 44.0, Rgba([24, 24, 27, 255]));
            fill_rounded_rect(&mut phone, 4, 4, pw - 8, ph - 8, 40.0, Rgba([39, 39, 42, 255]));
            let screen = apply_rounded_corners_rgba(&shot, 28.0);
            imageops::overlay(&mut phone, &screen, bezel as i64, (bezel + 12) as i64);
            // Dynamic Island pill
            let pill_w = (sw / 3).clamp(60, 140);
            fill_rounded_rect(
                &mut phone,
                ((pw - pill_w) / 2) as i32,
                (bezel + 18) as i32,
                pill_w,
                18,
                9.0,
                Rgba([10, 10, 12, 255]),
            );
            frame_with_backdrop(&phone, padding, 44.0, c1, c2, 135.0)
        }
        "laptop-mockup" => {
            let bezel = 22u32;
            let lid_w = sw + bezel * 2;
            let lid_h = sh + bezel * 2;
            let base_w = (lid_w as f32 * 1.14).round() as u32;
            let base_h = 26u32;
            let total_h = lid_h + base_h;
            let mut laptop = RgbaImage::from_pixel(base_w, total_h, Rgba([0, 0, 0, 0]));
            let lid_x = ((base_w - lid_w) / 2) as i32;
            fill_rounded_rect(&mut laptop, lid_x, 0, lid_w, lid_h, 16.0, Rgba([24, 24, 27, 255]));
            imageops::overlay(&mut laptop, &shot, (lid_x + bezel as i32) as i64, bezel as i64);
            fill_circle(&mut laptop, base_w as f32 / 2.0, bezel as f32 / 2.0, 3.5, Rgba([63, 63, 70, 255]));
            fill_rounded_rect(&mut laptop, 0, lid_h as i32 - 2, base_w, base_h, 10.0, Rgba([161, 161, 170, 255]));
            fill_rounded_rect(
                &mut laptop,
                ((base_w - base_w / 6) / 2) as i32,
                lid_h as i32 - 2,
                base_w / 6,
                8,
                4.0,
                Rgba([113, 113, 122, 255]),
            );
            let cw = base_w + padding * 2;
            let ch = total_h + padding * 2;
            let mut canvas = fill_linear_gradient(cw, ch, c1, c2, 135.0);
            imageops::overlay(&mut canvas, &laptop, padding as i64, padding as i64);
            canvas
        }
        _ => shot,
    };

    let out_path = resolve_output_path(params, path, "mockup", "png");
    save_composed(params, &out_path, canvas, Some(ImageFormat::Png))
}

pub fn image_watermark(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let mut canvas = img.to_rgba8();
    let (w, h) = canvas.dimensions();
    let opacity = opt_f32(params, &["opacity"], 0.35).clamp(0.02, 1.0);
    let position = opt_str(params, &["position"]).unwrap_or("bottom-right").to_ascii_lowercase();
    let tile = opt_bool(params, &["tile"], position == "tile");

    if let Some(logo_path) = opt_str(params, &["logo_path", "watermark_path"]) {
        let (logo_img, _) = load_image(Path::new(logo_path))?;
        let max_lw = (w / 4).max(32);
        let logo = logo_img.thumbnail(max_lw, max_lw).to_rgba8();
        let (lw, lh) = logo.dimensions();
        if tile {
            let step_x = lw + 60;
            let step_y = lh + 60;
            let mut y = 20u32;
            while y < h {
                let mut x = 20u32;
                while x < w {
                    overlay_alpha(&mut canvas, &logo, x as i32, y as i32, opacity);
                    x += step_x;
                }
                y += step_y;
            }
        } else {
            let (ox, oy) = match position.as_str() {
                "center" => (((w as i32 - lw as i32) / 2), ((h as i32 - lh as i32) / 2)),
                "top-left" => (24, 24),
                "top-right" => (w as i32 - lw as i32 - 24, 24),
                "bottom-left" => (24, h as i32 - lh as i32 - 24),
                _ => (w as i32 - lw as i32 - 24, h as i32 - lh as i32 - 24),
            };
            overlay_alpha(&mut canvas, &logo, ox, oy, opacity);
        }
    } else {
        let text = opt_str(params, &["text", "watermark"]).unwrap_or("RustyKit");
        let font = load_font(opt_str(params, &["font_path"]));
        let size = opt_f32(params, &["size"], (h as f32 * 0.055).clamp(14.0, 96.0));
        let mut color = opt_color(params, &["color"], Rgba([255, 255, 255, 255]))?;
        color[3] = (opacity * 255.0).round() as u8;
        let (tw, th) = measure_text(text, size, font.as_ref());

        if tile {
            let sx = tw + 80;
            let sy = th + 60;
            let mut y = 24u32;
            while y < h {
                let mut x = 24u32;
                while x < w {
                    draw_text(&mut canvas, text, x as i32, y as i32, size, color, None, font.as_ref());
                    x += sx;
                }
                y += sy;
            }
        } else {
            let (ox, oy) = match position.as_str() {
                "center" => (((w as i32 - tw as i32) / 2), ((h as i32 - th as i32) / 2)),
                "top-left" => (24, 24),
                "top-right" => (w as i32 - tw as i32 - 24, 24),
                "bottom-left" => (24, h as i32 - th as i32 - 24),
                _ => (w as i32 - tw as i32 - 24, h as i32 - th as i32 - 24),
            };
            draw_text(&mut canvas, text, ox, oy, size, color, None, font.as_ref());
        }
    }

    let out_path = resolve_output_path(params, path, "watermarked", format_extension(orig_fmt));
    save_composed(params, &out_path, canvas, Some(orig_fmt))
}

pub fn meme_generator(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let mut canvas = img.to_rgba8();
    let (w, h) = canvas.dimensions();
    let font = load_font(opt_str(params, &["font_path"]));
    let top_text = opt_str_allow_empty(params, &["top_text"]).unwrap_or("").to_uppercase();
    let bottom_text = opt_str_allow_empty(params, &["bottom_text"]).unwrap_or("").to_uppercase();
    let size = opt_f32(params, &["font_size", "size"], (h as f32 * 0.09).clamp(18.0, 96.0));
    let white = Rgba([255, 255, 255, 255]);
    let black = Rgba([0, 0, 0, 255]);
    let stroke_w = ((size / 14.0).round() as i32).max(2);

    if !top_text.is_empty() {
        let lines = wrap_lines(&top_text, w.saturating_sub(32), size, font.as_ref());
        for (i, line) in lines.iter().enumerate() {
            let (tw, _) = measure_text(line, size, font.as_ref());
            let tx = ((w as i32 - tw as i32) / 2).max(8);
            let ty = 16 + (i as i32) * (size as i32 + 6);
            draw_text(&mut canvas, line, tx, ty, size, white, Some((black, stroke_w)), font.as_ref());
        }
    }

    if !bottom_text.is_empty() {
        let lines = wrap_lines(&bottom_text, w.saturating_sub(32), size, font.as_ref());
        let total_h = lines.len() as i32 * (size as i32 + 6);
        let start_y = (h as i32 - total_h - 14).max(10);
        for (i, line) in lines.iter().enumerate() {
            let (tw, _) = measure_text(line, size, font.as_ref());
            let tx = ((w as i32 - tw as i32) / 2).max(8);
            let ty = start_y + (i as i32) * (size as i32 + 6);
            draw_text(&mut canvas, line, tx, ty, size, white, Some((black, stroke_w)), font.as_ref());
        }
    }

    let out_path = resolve_output_path(params, path, "meme", format_extension(orig_fmt));
    save_composed(params, &out_path, canvas, Some(orig_fmt))
}

pub fn add_caption(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let caption = req_str(params, &["caption", "text"])?;
    let font = load_font(opt_str(params, &["font_path"]));
    let size = opt_f32(params, &["font_size", "size"], (w as f32 * 0.04).clamp(14.0, 48.0));
    let bg = opt_color(params, &["bg_color", "bar_color"], Rgba([15, 23, 42, 255]))?;
    let text_col = opt_color(params, &["text_color", "color"], Rgba([248, 250, 252, 255]))?;
    let position = opt_str(params, &["position"]).unwrap_or("bottom").to_ascii_lowercase();

    let lines = wrap_lines(&caption, w.saturating_sub(40), size, font.as_ref());
    let line_h = (size * 1.35).ceil() as u32;
    let bar_h = (lines.len() as u32 * line_h + 24).max(44);
    let mut canvas = RgbaImage::from_pixel(w, h + bar_h, bg);

    let (img_y, text_start_y) = if position == "top" {
        (bar_h as i64, 12i32)
    } else {
        (0i64, h as i32 + 12)
    };
    imageops::overlay(&mut canvas, &rgba, 0, img_y);

    for (i, line) in lines.iter().enumerate() {
        let (tw, _) = measure_text(line, size, font.as_ref());
        let tx = ((w as i32 - tw as i32) / 2).max(16);
        let ty = text_start_y + (i as i32) * (line_h as i32);
        draw_text(&mut canvas, line, tx, ty, size, text_col, None, font.as_ref());
    }

    let out_path = resolve_output_path(params, path, "captioned", format_extension(orig_fmt));
    save_composed(params, &out_path, canvas, Some(orig_fmt))
}

pub fn add_text_to_image(params: &Value) -> KitResult<Value> {
    let path_str = req_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    let (img, orig_fmt) = load_image(path)?;
    let mut canvas = img.to_rgba8();
    let (w, h) = canvas.dimensions();
    let text = req_str(params, &["text"])?;
    let font = load_font(opt_str(params, &["font_path"]));
    let size = opt_f32(params, &["font_size", "size"], (h as f32 * 0.07).clamp(14.0, 120.0));
    let color = opt_color(params, &["color", "text_color"], Rgba([255, 255, 255, 255]))?;
    let shadow = opt_bool(params, &["shadow"], true);
    let (tw, th) = measure_text(&text, size, font.as_ref());

    let x = params
        .get("x")
        .and_then(|v| v.as_i64())
        .map(|n| n as i32)
        .unwrap_or_else(|| ((w as i32 - tw as i32) / 2).max(8));
    let y = params
        .get("y")
        .and_then(|v| v.as_i64())
        .map(|n| n as i32)
        .unwrap_or_else(|| ((h as i32 - th as i32) / 2).max(8));

    let stroke = shadow.then_some((Rgba([0, 0, 0, 180]), 2));
    draw_text(&mut canvas, &text, x, y, size, color, stroke, font.as_ref());

    let out_path = resolve_output_path(params, path, "text", format_extension(orig_fmt));
    save_composed(params, &out_path, canvas, Some(orig_fmt))
}

pub fn placeholder_image(params: &Value) -> KitResult<Value> {
    let w = opt_u32(params, &["width"], 800).clamp(16, 4096);
    let h = opt_u32(params, &["height"], 600).clamp(16, 4096);
    let bg = opt_color(params, &["bg_color", "background"], Rgba([203, 213, 225, 255]))?;
    let fg = opt_color(params, &["text_color", "color"], Rgba([51, 65, 85, 255]))?;
    let default_label = format!("{w}x{h}");
    let label = opt_str(params, &["text", "label"]).unwrap_or(&default_label);
    let fmt_str = opt_str(params, &["format"]).unwrap_or("png").to_ascii_lowercase();

    if fmt_str == "svg" {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><rect width=\"100%\" height=\"100%\" fill=\"{}\"/><text x=\"50%\" y=\"50%\" dominant-baseline=\"middle\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"{}\" fill=\"{}\">{}</text></svg>",
            rgba_to_hex(bg),
            (w.min(h) / 10).max(16),
            rgba_to_hex(fg),
            label
        );
        if let Some(out) = opt_str(params, &["output_path"]) {
            if let Some(parent) = Path::new(out).parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent)?;
            }
            fs::write(out, &svg)?;
        }
        return Ok(json!({
            "width": w,
            "height": h,
            "format": "svg",
            "svg": svg,
            "output_path": opt_str(params, &["output_path"]),
        }));
    }

    let mut canvas = RgbaImage::from_pixel(w, h, bg);
    let font = load_font(opt_str(params, &["font_path"]));
    let size = (w.min(h) as f32 * 0.14).clamp(14.0, 96.0);
    let (tw, th) = measure_text(label, size, font.as_ref());
    draw_text(
        &mut canvas,
        label,
        ((w as i32 - tw as i32) / 2).max(4),
        ((h as i32 - th as i32) / 2).max(4),
        size,
        fg,
        None,
        font.as_ref(),
    );

    let out_path = opt_str(params, &["output_path"])
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("placeholder_{w}x{h}.png")));
    save_composed(params, &out_path, canvas, None)
}

pub fn background_generator(params: &Value) -> KitResult<Value> {
    let w = opt_u32(params, &["width"], 1200).clamp(16, 4096);
    let h = opt_u32(params, &["height"], 800).clamp(16, 4096);
    let kind = opt_str(params, &["style", "type"]).unwrap_or("gradient").to_ascii_lowercase();
    let c1 = opt_color(params, &["color1", "bg_color"], Rgba([59, 130, 246, 255]))?;
    let c2 = opt_color(params, &["color2"], Rgba([147, 51, 234, 255]))?;
    let angle = opt_f32(params, &["angle"], 135.0);

    let canvas = if kind == "solid" {
        RgbaImage::from_pixel(w, h, c1)
    } else {
        fill_linear_gradient(w, h, c1, c2, angle)
    };

    let css = if kind == "solid" {
        format!("background: {};", rgba_to_hex(c1))
    } else {
        format!(
            "background: linear-gradient({}deg, {}, {});",
            angle as i32,
            rgba_to_hex(c1),
            rgba_to_hex(c2)
        )
    };

    let out_path = opt_str(params, &["output_path"])
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("background.png"));
    let mut res = save_composed(params, &out_path, canvas, None)?;
    res["css"] = json!(css);
    Ok(res)
}

pub fn mesh_gradient_generator(params: &Value) -> KitResult<Value> {
    let w = opt_u32(params, &["width"], 1200).clamp(16, 4096);
    let h = opt_u32(params, &["height"], 800).clamp(16, 4096);
    let c1 = opt_color(params, &["color1"], Rgba([99, 102, 241, 255]))?;
    let c2 = opt_color(params, &["color2"], Rgba([236, 72, 153, 255]))?;
    let c3 = opt_color(params, &["color3"], Rgba([20, 184, 166, 255]))?;
    let c4 = opt_color(params, &["color4"], Rgba([245, 158, 11, 255]))?;

    let anchors = [
        (0.15f32, 0.20f32, c1),
        (0.85f32, 0.22f32, c2),
        (0.22f32, 0.82f32, c3),
        (0.82f32, 0.80f32, c4),
    ];

    let mut canvas = RgbaImage::new(w, h);
    for y in 0..h {
        let ny = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let nx = x as f32 / w.max(1) as f32;
            let mut w_sum = 0.0f32;
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            for &(ax, ay, col) in &anchors {
                let d2 = (nx - ax).powi(2) + (ny - ay).powi(2) + 0.04;
                let weight = 1.0 / (d2 * d2);
                w_sum += weight;
                r += col[0] as f32 * weight;
                g += col[1] as f32 * weight;
                b += col[2] as f32 * weight;
            }
            canvas.put_pixel(
                x,
                y,
                Rgba([
                    (r / w_sum).round().clamp(0.0, 255.0) as u8,
                    (g / w_sum).round().clamp(0.0, 255.0) as u8,
                    (b / w_sum).round().clamp(0.0, 255.0) as u8,
                    255,
                ]),
            );
        }
    }

    let css = format!(
        "background-color: {}; background-image: radial-gradient(at 15% 20%, {} 0px, transparent 55%), radial-gradient(at 85% 22%, {} 0px, transparent 55%), radial-gradient(at 22% 82%, {} 0px, transparent 55%), radial-gradient(at 82% 80%, {} 0px, transparent 55%);",
        rgba_to_hex(c1),
        rgba_to_hex(c1),
        rgba_to_hex(c2),
        rgba_to_hex(c3),
        rgba_to_hex(c4)
    );

    let out_path = opt_str(params, &["output_path"])
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("mesh_gradient.png"));
    let mut res = save_composed(params, &out_path, canvas, None)?;
    res["css"] = json!(css);
    Ok(res)
}

pub fn pattern_generator(params: &Value, css_only_mode: bool) -> KitResult<Value> {
    let w = opt_u32(params, &["width"], 512).clamp(16, 2048);
    let h = opt_u32(params, &["height"], 512).clamp(16, 2048);
    let pattern = opt_str(params, &["pattern", "type"]).unwrap_or("dots").to_ascii_lowercase();
    let spacing = opt_u32(params, &["spacing", "size"], 32).clamp(6, 256);
    let fg = opt_color(params, &["fg_color", "color"], Rgba([99, 102, 241, 255]))?;
    let bg = opt_color(params, &["bg_color", "background"], Rgba([15, 23, 42, 255]))?;

    let css = match pattern.as_str() {
        "grid" => format!(
            "background-color: {}; background-image: linear-gradient(to right, {} 1px, transparent 1px), linear-gradient(to bottom, {} 1px, transparent 1px); background-size: {}px {}px;",
            rgba_to_hex(bg), rgba_to_hex(fg), rgba_to_hex(fg), spacing, spacing
        ),
        "stripes" | "diagonal" => format!(
            "background: repeating-linear-gradient(45deg, {}, {} 10px, {} 10px, {} 20px);",
            rgba_to_hex(bg), rgba_to_hex(bg), rgba_to_hex(fg), rgba_to_hex(fg)
        ),
        "checker" => format!(
            "background-color: {}; background-image: conic-gradient({} 90deg, transparent 90deg 180deg, {} 180deg 270deg, transparent 270deg); background-size: {}px {}px;",
            rgba_to_hex(bg), rgba_to_hex(fg), rgba_to_hex(fg), spacing, spacing
        ),
        _ => format!(
            "background-color: {}; background-image: radial-gradient({} 2px, transparent 2px); background-size: {}px {}px;",
            rgba_to_hex(bg), rgba_to_hex(fg), spacing, spacing
        ),
    };

    if css_only_mode && opt_str(params, &["output_path"]).is_none() {
        return Ok(json!({
            "pattern": pattern,
            "spacing": spacing,
            "fg_color": rgba_to_hex(fg),
            "bg_color": rgba_to_hex(bg),
            "css": css,
        }));
    }

    let mut canvas = RgbaImage::from_pixel(w, h, bg);
    for y in 0..h {
        for x in 0..w {
            let draw_fg = match pattern.as_str() {
                "grid" => (x % spacing) < 2 || (y % spacing) < 2,
                "stripes" => ((x + y) / (spacing / 2).max(1)) % 2 == 0,
                "checker" => ((x / spacing) + (y / spacing)) % 2 == 0,
                _ => {
                    let cx = (x % spacing) as f32 - spacing as f32 / 2.0;
                    let cy = (y % spacing) as f32 - spacing as f32 / 2.0;
                    (cx * cx + cy * cy).sqrt() <= (spacing as f32 * 0.16).max(2.0)
                }
            };
            if draw_fg {
                canvas.put_pixel(x, y, fg);
            }
        }
    }

    let out_path = opt_str(params, &["output_path"])
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("pattern.png"));
    let mut res = save_composed(params, &out_path, canvas, None)?;
    res["css"] = json!(css);
    res["pattern"] = json!(pattern);
    Ok(res)
}

pub fn noise_texture_generator(params: &Value) -> KitResult<Value> {
    let w = opt_u32(params, &["width"], 512).clamp(16, 2048);
    let h = opt_u32(params, &["height"], 512).clamp(16, 2048);
    let base = opt_color(params, &["bg_color", "base_color"], Rgba([128, 128, 128, 255]))?;
    let intensity = opt_f32(params, &["intensity", "amount"], 35.0).clamp(1.0, 127.0);
    let monochrome = opt_bool(params, &["monochrome"], true);

    let mut canvas = RgbaImage::from_pixel(w, h, base);
    canvas = crate::filters::apply_film_grain(&canvas, intensity, monochrome);
    let out_path = opt_str(params, &["output_path"])
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("noise_texture.png"));
    save_composed(params, &out_path, canvas, Some(ImageFormat::Png))
}

pub fn code_to_image(params: &Value) -> KitResult<Value> {
    let code = req_str(params, &["code", "text"])?;
    let title = opt_str(params, &["title", "filename"]).unwrap_or("snippet.rs");
    let theme = opt_str(params, &["theme"]).unwrap_or("dracula").to_ascii_lowercase();
    let padding = opt_u32(params, &["padding"], 48);
    let show_line_numbers = opt_bool(params, &["line_numbers"], true);
    let font = load_font(opt_str(params, &["font_path"]));

    let (bg_card, fg_default, fg_kw, fg_str, fg_num, c1, c2) = if theme == "github-light" || theme == "light" {
        (
            Rgba([255, 255, 255, 255]),
            Rgba([36, 41, 47, 255]),
            Rgba([207, 34, 46, 255]),
            Rgba([10, 48, 105, 255]),
            Rgba([5, 80, 174, 255]),
            Rgba([191, 219, 254, 255]),
            Rgba([221, 214, 254, 255]),
        )
    } else {
        (
            Rgba([30, 31, 41, 255]),
            Rgba([248, 248, 242, 255]),
            Rgba([255, 121, 198, 255]),
            Rgba([241, 250, 140, 255]),
            Rgba([189, 147, 249, 255]),
            Rgba([99, 102, 241, 255]),
            Rgba([168, 85, 247, 255]),
        )
    };

    let lines: Vec<&str> = code.lines().collect();
    let font_size = 16.0f32;
    let line_h = 24u32;
    let max_line_px = lines
        .iter()
        .map(|l| measure_text(l, font_size, font.as_ref()).0)
        .max()
        .unwrap_or(200);
    let gutter = if show_line_numbers { 56 } else { 20 };
    let card_w = (gutter + max_line_px + 48).clamp(480, 2000);
    let card_h = (56 + (lines.len() as u32).max(1) * line_h + 24).clamp(200, 2400);

    let mut card = RgbaImage::from_pixel(card_w, card_h, Rgba([0, 0, 0, 0]));
    fill_rounded_rect(&mut card, 0, 0, card_w, card_h, 14.0, bg_card);
    fill_circle(&mut card, 24.0, 24.0, 6.5, Rgba([255, 95, 86, 255]));
    fill_circle(&mut card, 44.0, 24.0, 6.5, Rgba([255, 189, 46, 255]));
    fill_circle(&mut card, 64.0, 24.0, 6.5, Rgba([39, 201, 63, 255]));
    draw_text(&mut card, title, 88, 17, 13.0, Rgba([148, 163, 184, 255]), None, font.as_ref());

    let keywords = ["fn", "let", "mut", "pub", "use", "struct", "enum", "impl", "return", "if", "else", "for", "while", "const", "def", "function", "import", "export", "async", "await"];

    for (idx, line) in lines.iter().enumerate() {
        let y = 52 + (idx as i32) * (line_h as i32);
        if show_line_numbers {
            let num_s = format!("{:>3}", idx + 1);
            draw_text(&mut card, &num_s, 16, y, font_size, Rgba([100, 116, 139, 255]), None, font.as_ref());
        }
        let mut x = gutter as i32;
        if line.trim_start().starts_with("//") || line.trim_start().starts_with('#') {
            draw_text(&mut card, line, x, y, font_size, Rgba([120, 134, 155, 255]), None, font.as_ref());
            continue;
        }
        // Simple token highlighter preserving spaces
        let mut i = 0;
        let bytes = line.as_bytes();
        while i < bytes.len() {
            if bytes[i] == b' ' {
                let (sw, _) = measure_text(" ", font_size, font.as_ref());
                x += sw.max(6) as i32;
                i += 1;
            } else if bytes[i] == b'"' || bytes[i] == b'\'' {
                let quote = bytes[i];
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                if i < bytes.len() {
                    i += 1;
                }
                let tok = &line[start..i];
                draw_text(&mut card, tok, x, y, font_size, fg_str, None, font.as_ref());
                x += measure_text(tok, font_size, font.as_ref()).0 as i32;
            } else if bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let tok = &line[start..i];
                let col = if keywords.contains(&tok) {
                    fg_kw
                } else if tok.chars().all(|c| c.is_ascii_digit()) {
                    fg_num
                } else {
                    fg_default
                };
                draw_text(&mut card, tok, x, y, font_size, col, None, font.as_ref());
                x += measure_text(tok, font_size, font.as_ref()).0 as i32;
            } else {
                let start = i;
                i += 1;
                while i < bytes.len() && !bytes[i].is_ascii_alphanumeric() && bytes[i] != b' ' && bytes[i] != b'"' && bytes[i] != b'\'' && bytes[i] != b'_' {
                    i += 1;
                }
                let tok = &line[start..i];
                draw_text(&mut card, tok, x, y, font_size, fg_default, None, font.as_ref());
                x += measure_text(tok, font_size, font.as_ref()).0 as i32;
            }
        }
    }

    let card_rounded = apply_rounded_corners_rgba(&card, 14.0);
    let canvas = frame_with_backdrop(&card_rounded, padding, 14.0, c1, c2, 135.0);
    let out_path = opt_str(params, &["output_path"])
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("code_snippet.png"));
    save_composed(params, &out_path, canvas, Some(ImageFormat::Png))
}

fn social_dimensions(mode: &str, params: &Value) -> (u32, u32) {
    if let (Some(w), Some(h)) = (
        params.get("width").and_then(|v| v.as_u64()),
        params.get("height").and_then(|v| v.as_u64()),
    ) {
        return ((w as u32).clamp(64, 4096), (h as u32).clamp(64, 4096));
    }
    match mode {
        "og-image-maker" => (1200, 630),
        "youtube-thumbnail-image" => (1280, 720),
        "instagram-post-image" => {
            if opt_str(params, &["variant"]).map(|s| s == "portrait").unwrap_or(false) {
                (1080, 1350)
            } else {
                (1080, 1080)
            }
        }
        "instagram-story-image" => (1080, 1920),
        "x-post-image" => (1600, 900),
        "x-header-image" => (1500, 500),
        "linkedin-post-image" => (1200, 627),
        "linkedin-banner-image" => (1584, 396),
        "youtube-banner-image" => (2560, 1440),
        "social-image-resizer" => match opt_str(params, &["preset", "platform"]).unwrap_or("og").to_ascii_lowercase().as_str() {
            "instagram-post" => (1080, 1080),
            "instagram-story" => (1080, 1920),
            "x-post" | "twitter-post" => (1600, 900),
            "x-header" | "twitter-header" => (1500, 500),
            "linkedin-post" => (1200, 627),
            "linkedin-banner" => (1584, 396),
            "youtube-thumbnail" => (1280, 720),
            "youtube-banner" => (2560, 1440),
            _ => (1200, 630),
        },
        _ => (1200, 630),
    }
}

pub fn social_card_maker(mode: &str, params: &Value) -> KitResult<Value> {
    if mode == "profile-picture-maker" {
        let size = opt_u32(params, &["size"], 800).clamp(64, 2048);
        let canvas = if let Some(path_str) = opt_str(params, &["path", "input_path"]) {
            let (img, _) = load_image(Path::new(path_str))?;
            let circled = apply_circle_crop_rgba(&img.to_rgba8());
            imageops::resize(&circled, size, size, FilterType::Lanczos3)
        } else {
            let initials = opt_str(params, &["initials", "text"]).unwrap_or("RK");
            let c1 = opt_color(params, &["color1", "bg_color"], Rgba([59, 130, 246, 255]))?;
            let c2 = opt_color(params, &["color2"], Rgba([139, 92, 246, 255]))?;
            let fg = opt_color(params, &["text_color", "color"], Rgba([255, 255, 255, 255]))?;
            let mut bg = fill_linear_gradient(size, size, c1, c2, 135.0);
            let font = load_font(opt_str(params, &["font_path"]));
            let fsize = (size as f32 * 0.36).max(24.0);
            let (tw, th) = measure_text(initials, fsize, font.as_ref());
            draw_text(
                &mut bg,
                initials,
                ((size as i32 - tw as i32) / 2).max(4),
                ((size as i32 - th as i32) / 2).max(4),
                fsize,
                fg,
                None,
                font.as_ref(),
            );
            apply_circle_crop_rgba(&bg)
        };
        let out_path = opt_str(params, &["output_path"])
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("profile_avatar.png"));
        return save_composed(params, &out_path, canvas, Some(ImageFormat::Png));
    }

    let (w, h) = social_dimensions(mode, params);
    if mode == "social-image-resizer" {
        let path_str = req_str(params, &["path", "input_path"])?;
        let path = Path::new(&path_str);
        let (img, _) = load_image(path)?;
        // Cover-crop cleanly to target social aspect ratio, then resize to exact preset dimensions
        let (iw, ih) = img.dimensions();
        let target_r = w as f64 / h as f64;
        let src_r = iw as f64 / ih as f64;
        let (cw, ch) = if src_r > target_r {
            (((ih as f64) * target_r).round().max(1.0) as u32, ih)
        } else {
            (iw, ((iw as f64) / target_r).round().max(1.0) as u32)
        };
        let cropped = imageops::crop_imm(&img.to_rgba8(), (iw - cw) / 2, (ih - ch) / 2, cw, ch).to_image();
        let resized = imageops::resize(&cropped, w, h, FilterType::Lanczos3);
        let out_path = resolve_output_path(params, path, "social", "png");
        return save_composed(params, &out_path, resized, None);
    }

    let c1 = opt_color(params, &["color1", "bg_color"], Rgba([15, 23, 42, 255]))?;
    let c2 = opt_color(params, &["color2"], Rgba([79, 70, 229, 255]))?;
    let mut canvas = fill_linear_gradient(w, h, c1, c2, 135.0);

    // Optional background photo overlay
    if let Some(bg_path) = opt_str(params, &["path", "input_path", "photo_path"]) {
        let (img, _) = load_image(Path::new(bg_path))?;
        let (iw, ih) = img.dimensions();
        let target_r = w as f64 / h as f64;
        let src_r = iw as f64 / ih as f64;
        let (cw, ch) = if src_r > target_r {
            (((ih as f64) * target_r).round().max(1.0) as u32, ih)
        } else {
            (iw, ((iw as f64) / target_r).round().max(1.0) as u32)
        };
        let cropped = imageops::crop_imm(&img.to_rgba8(), (iw - cw) / 2, (ih - ch) / 2, cw, ch).to_image();
        let scaled = imageops::resize(&cropped, w, h, FilterType::Lanczos3);
        let photo_opacity = opt_f32(params, &["photo_opacity"], 0.65);
        overlay_alpha(&mut canvas, &scaled, 0, 0, photo_opacity);
    }

    let font = load_font(opt_str(params, &["font_path"]));
    let text_col = opt_color(params, &["text_color", "color"], Rgba([255, 255, 255, 255]))?;
    let title = opt_str(params, &["title", "headline", "text"]).unwrap_or("");
    let subtitle = opt_str(params, &["subtitle", "description"]).unwrap_or("");
    let pad = (w as f32 * 0.07) as i32;

    if !title.is_empty() {
        let title_size = (h as f32 * 0.085).clamp(24.0, 96.0);
        let lines = wrap_lines(title, w.saturating_sub((pad * 2) as u32), title_size, font.as_ref());
        let line_h = (title_size * 1.25) as i32;
        let total_h = lines.len() as i32 * line_h;
        let mut y = ((h as i32 - total_h) / 2) - if subtitle.is_empty() { 0 } else { 24 };
        for line in &lines {
            draw_text(&mut canvas, line, pad, y, title_size, text_col, Some((Rgba([0, 0, 0, 140]), 2)), font.as_ref());
            y += line_h;
        }
        if !subtitle.is_empty() {
            let sub_size = (title_size * 0.48).clamp(16.0, 42.0);
            draw_text(
                &mut canvas,
                subtitle,
                pad,
                y + 10,
                sub_size,
                Rgba([226, 232, 240, 240]),
                None,
                font.as_ref(),
            );
        }
    }

    let out_path = opt_str(params, &["output_path"])
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("{mode}.png")));
    save_composed(params, &out_path, canvas, None)
}
