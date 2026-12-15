pub mod batch;
pub mod compose;
pub mod convert;
pub mod cutout;
pub mod filters;
mod font;
pub mod inspect;
pub mod transform;
mod util;

use image::ImageFormat;
use rustykit_core::{KitError, KitResult};
use serde_json::Value;

/// Execute any image inspection, transformation, conversion, filter, cutout, composition, or batch mode.
pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        // Inspect & Metadata
        "image-metadata" | "exif-viewer" => inspect::image_metadata(&params),
        "image-dimensions" => inspect::image_dimensions(&params),
        "image-viewer" => inspect::image_viewer(&params),
        "image-compare" => inspect::image_compare(&params),
        "remove-metadata" | "exif-remover" => inspect::remove_metadata(&params),

        // Transform & Optimize
        "image-compress" => transform::image_compress(&params, false),
        "image-optimizer" => transform::image_compress(&params, true),
        "image-resize" => transform::image_resize(&params),
        "image-crop" => transform::image_crop(&params),
        "image-rotate" => transform::image_rotate(&params),
        "image-flip" => transform::image_flip(&params),
        "image-transform" => transform::image_transform(&params),
        "image-border" => transform::image_border(&params),
        "rounded-corners" => transform::rounded_corners(&params),
        "circle-crop" => transform::circle_crop(&params),

        // Format Conversion & Icons
        "image-convert" => convert::image_convert(&params, None),
        "jpg-to-png" | "webp-to-png" | "avif-to-png" | "bmp-to-png" | "gif-to-png" => {
            convert::image_convert(&params, Some(ImageFormat::Png))
        }
        "png-to-jpg" | "webp-to-jpg" | "avif-to-jpg" => {
            convert::image_convert(&params, Some(ImageFormat::Jpeg))
        }
        "jpg-to-webp" | "png-to-webp" => {
            convert::image_convert(&params, Some(ImageFormat::WebP))
        }
        "gif-frames" => convert::gif_frames(&params),
        "gif-maker" => convert::gif_maker(&params),
        "svg-to-png" => convert::svg_to_png(&params),
        "image-to-ico" => convert::image_to_ico(&params),
        "favicon-generator" => convert::favicon_generator(&params),
        "text-favicon" => convert::text_favicon(&params),
        "app-icon-generator" => convert::app_icon_generator(&params),
        "image-to-base64" => convert::image_to_base64(&params),
        "image-to-ascii" => convert::image_to_ascii(&params),

        // Filters & Effects
        "photo-editor"
        | "image-filters"
        | "image-effects"
        | "grayscale-image"
        | "sepia-filter"
        | "invert-image"
        | "duotone-generator"
        | "posterize-image"
        | "threshold-image"
        | "emboss-image"
        | "edge-detection"
        | "photo-to-sketch"
        | "halftone-generator"
        | "pixel-art-maker"
        | "colorize-image"
        | "vignette-effect"
        | "film-grain"
        | "blur-image"
        | "sharpen-image"
        | "gamma-correction"
        | "hue-shift"
        | "solarize-image"
        | "image-color-blindness"
        | "color-blindness-simulator"
        | "image-redact"
        | "image-pixelate" => filters::execute_filter(mode, &params),

        // Cutouts & Color
        "remove-background" => cutout::remove_background(&params),
        "remove-white-background" => cutout::remove_white_background(&params),
        "signature-extractor" => cutout::signature_extractor(&params),
        "green-screen-remover" => cutout::green_screen_remover(&params),
        "color-extractor" => cutout::color_extractor(&params),
        "image-palette" => cutout::image_palette(&params),

        // Composition, Mockups, Generators & Social
        "image-split" => compose::image_split(&params),
        "image-combine" => compose::image_combine(&params, None),
        "screenshot-stitch-vertical" => compose::image_combine(&params, Some("vertical")),
        "screenshot-stitch-horizontal" => compose::image_combine(&params, Some("horizontal")),
        "contact-sheet" => compose::contact_sheet(&params),
        "sprite-sheet-generator" => compose::sprite_sheet_generator(&params),
        "screenshot-studio" => compose::screenshot_studio(&params),
        "browser-mockup"
        | "macos-window-frame"
        | "windows-window-frame"
        | "phone-mockup"
        | "laptop-mockup" => compose::mockup_frame(mode, &params),
        "image-watermark" => compose::image_watermark(&params),
        "meme-generator" => compose::meme_generator(&params),
        "add-caption" => compose::add_caption(&params),
        "add-text-to-image" => compose::add_text_to_image(&params),
        "placeholder-image" => compose::placeholder_image(&params),
        "background-generator" => compose::background_generator(&params),
        "mesh-gradient-generator" => compose::mesh_gradient_generator(&params),
        "pattern-generator" => compose::pattern_generator(&params, false),
        "css-pattern-generator" => compose::pattern_generator(&params, true),
        "noise-texture-generator" => compose::noise_texture_generator(&params),
        "code-to-image" => compose::code_to_image(&params),
        "og-image-maker"
        | "social-image-maker"
        | "youtube-thumbnail-image"
        | "social-image-resizer"
        | "instagram-post-image"
        | "instagram-story-image"
        | "x-post-image"
        | "x-header-image"
        | "linkedin-post-image"
        | "linkedin-banner-image"
        | "youtube-banner-image"
        | "profile-picture-maker" => compose::social_card_maker(mode, &params),

        // Batch (rayon parallel)
        "batch-images"
        | "batch-resize"
        | "batch-convert"
        | "batch-compress"
        | "batch-rotate"
        | "batch-crop" => batch::execute_batch(mode, &params),

        other => Err(KitError::UnsupportedFormat(format!(
            "Unknown image mode: {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageReader, Rgba, RgbaImage};
    use rustykit_core::{EngineId, ToolRegistry};
    use serde_json::json;
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    fn make_sample_png(path: &Path, w: u32, h: u32) {
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let r = ((x * 255) / w.max(1)) as u8;
                let g = ((y * 255) / h.max(1)) as u8;
                let b = if (x / 10 + y / 10) % 2 == 0 { 200 } else { 40 };
                img.put_pixel(x, y, Rgba([r, g, b, 255]));
            }
        }
        img.save(path).unwrap();
    }

    #[test]
    fn supports_all_110_catalog_image_modes() {
        let reg = ToolRegistry::global();
        let image_tools = reg.by_engine(EngineId::Image);
        assert_eq!(image_tools.len(), 110);
        let dir = tempdir().unwrap();
        let tmp_out = dir.path().join("probe_out.bin");
        for tool in image_tools {
            // Confirm dispatch recognizes the mode (either succeeds with defaults or returns InvalidInput, NOT UnsupportedFormat("Unknown image mode..."))
            if let Err(err) = execute(&tool.mode, json!({ "output_path": tmp_out.to_string_lossy() })) {
                let msg = err.to_string();
                assert!(
                    !msg.starts_with("Unsupported format: Unknown image mode"),
                    "Mode '{}' was not dispatched!",
                    tool.mode
                );
            }
        }
    }

    #[test]
    fn inspect_compare_and_metadata_strip() {
        let dir = tempdir().unwrap();
        let a = dir.path().join("a.png");
        let b = dir.path().join("b.png");
        make_sample_png(&a, 80, 60);
        make_sample_png(&b, 80, 60);

        let dims = execute("image-dimensions", json!({ "path": a.to_str().unwrap() })).unwrap();
        assert_eq!(dims["width"], 80);
        assert_eq!(dims["height"], 60);
        assert_eq!(dims["aspect_ratio"], "4:3");

        let viewer = execute("image-viewer", json!({ "path": a.to_str().unwrap() })).unwrap();
        assert!(viewer["preview_data_uri"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"));

        let cmp = execute(
            "image-compare",
            json!({
                "path": a.to_str().unwrap(),
                "second_path": b.to_str().unwrap(),
            }),
        )
        .unwrap();
        assert_eq!(cmp["identical"], true);
        assert_eq!(cmp["diff_pixels"], 0);

        let clean_out = dir.path().join("clean.jpg");
        let clean = execute(
            "remove-metadata",
            json!({
                "path": a.to_str().unwrap(),
                "output_path": clean_out.to_str().unwrap(),
                "format": "jpg"
            }),
        )
        .unwrap();
        assert_eq!(clean["exif_tags_remaining"], 0);
        assert!(clean_out.is_file());
    }

    #[test]
    fn transform_resize_crop_rotate_flip_border_round_circle() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("src.png");
        make_sample_png(&src, 100, 60);

        let resized_p = dir.path().join("resized.png");
        let r = execute(
            "image-resize",
            json!({ "path": src.to_str().unwrap(), "width": 50, "output_path": resized_p.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(r["width"], 50);
        assert_eq!(r["height"], 30);

        let cropped_p = dir.path().join("cropped.png");
        let c = execute(
            "image-crop",
            json!({ "path": src.to_str().unwrap(), "aspect_ratio": "1:1", "output_path": cropped_p.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(c["width"], 60);
        assert_eq!(c["height"], 60);

        let rot_p = dir.path().join("rot90.png");
        let rot = execute(
            "image-rotate",
            json!({ "path": src.to_str().unwrap(), "angle": 90, "output_path": rot_p.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(rot["width"], 60);
        assert_eq!(rot["height"], 100);

        let flip_p = dir.path().join("flip.png");
        execute(
            "image-flip",
            json!({ "path": src.to_str().unwrap(), "direction": "both", "output_path": flip_p.to_str().unwrap() }),
        )
        .unwrap();
        assert!(flip_p.is_file());

        let border_p = dir.path().join("border.png");
        let b = execute(
            "image-border",
            json!({ "path": src.to_str().unwrap(), "border_width": 10, "color": "#FF0000", "output_path": border_p.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(b["width"], 120);
        assert_eq!(b["height"], 80);

        let round_p = dir.path().join("round.png");
        execute(
            "rounded-corners",
            json!({ "path": src.to_str().unwrap(), "radius": 15, "output_path": round_p.to_str().unwrap() }),
        )
        .unwrap();
        let round_img = ImageReader::open(&round_p).unwrap().decode().unwrap().to_rgba8();
        assert_eq!(round_img.get_pixel(0, 0)[3], 0);

        let circ_p = dir.path().join("circle.png");
        let circ = execute(
            "circle-crop",
            json!({ "path": src.to_str().unwrap(), "size": 64, "output_path": circ_p.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(circ["width"], 64);
        assert_eq!(circ["height"], 64);
    }

    #[test]
    fn convert_svg_ico_gif_base64_ascii() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("icon.png");
        make_sample_png(&src, 64, 64);

        let jpg_p = dir.path().join("out.jpg");
        let j = execute(
            "png-to-jpg",
            json!({ "path": src.to_str().unwrap(), "output_path": jpg_p.to_str().unwrap(), "quality": 85 }),
        )
        .unwrap();
        assert_eq!(j["format"], "jpg");

        let webp_p = dir.path().join("out.webp");
        let w = execute(
            "png-to-webp",
            json!({ "path": src.to_str().unwrap(), "output_path": webp_p.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(w["format"], "webp");

        let ico_p = dir.path().join("out.ico");
        let ico_res = execute(
            "image-to-ico",
            json!({ "path": src.to_str().unwrap(), "output_path": ico_p.to_str().unwrap(), "sizes": [16, 32] }),
        )
        .unwrap();
        assert_eq!(ico_res["format"], "ico");
        assert!(ico_p.is_file());

        let svg_out = dir.path().join("svg.png");
        let svg_res = execute(
            "svg-to-png",
            json!({
                "svg": "<svg xmlns='http://www.w3.org/2000/svg' width='50' height='50'><circle cx='25' cy='25' r='20' fill='#ef4444'/></svg>",
                "width": 100,
                "height": 100,
                "output_path": svg_out.to_str().unwrap()
            }),
        )
        .unwrap();
        assert_eq!(svg_res["width"], 100);
        assert_eq!(svg_res["height"], 100);

        // GIF maker + GIF frames roundtrip
        let f1 = dir.path().join("f1.png");
        let f2 = dir.path().join("f2.png");
        make_sample_png(&f1, 40, 40);
        make_sample_png(&f2, 40, 40);
        let gif_p = dir.path().join("anim.gif");
        let gm = execute(
            "gif-maker",
            json!({
                "paths": [f1.to_str().unwrap(), f2.to_str().unwrap()],
                "output_path": gif_p.to_str().unwrap(),
                "delay_ms": 100
            }),
        )
        .unwrap();
        assert_eq!(gm["frame_count"], 2);

        let frames_dir = dir.path().join("frames");
        let gf = execute(
            "gif-frames",
            json!({ "path": gif_p.to_str().unwrap(), "output_dir": frames_dir.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(gf["frame_count"], 2);

        let b64 = execute("image-to-base64", json!({ "path": src.to_str().unwrap() })).unwrap();
        assert!(b64["data_uri"].as_str().unwrap().starts_with("data:image/png;base64,"));

        let ascii = execute("image-to-ascii", json!({ "path": src.to_str().unwrap(), "width": 20 })).unwrap();
        assert_eq!(ascii["columns"], 20);
        assert!(!ascii["ascii"].as_str().unwrap().is_empty());
    }

    #[test]
    fn filters_and_cutouts_and_palette() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("photo.png");
        make_sample_png(&src, 64, 64);

        for mode in [
            "grayscale-image",
            "sepia-filter",
            "invert-image",
            "duotone-generator",
            "posterize-image",
            "threshold-image",
            "emboss-image",
            "edge-detection",
            "photo-to-sketch",
            "halftone-generator",
            "pixel-art-maker",
            "colorize-image",
            "vignette-effect",
            "film-grain",
            "blur-image",
            "sharpen-image",
            "gamma-correction",
            "hue-shift",
            "solarize-image",
            "image-color-blindness",
            "color-blindness-simulator",
            "image-redact",
            "image-pixelate",
            "image-filters",
            "image-effects",
        ] {
            let out = dir.path().join(format!("{mode}.png"));
            let res = execute(mode, json!({ "path": src.to_str().unwrap(), "output_path": out.to_str().unwrap() })).unwrap();
            assert!(Path::new(res["output_path"].as_str().unwrap()).is_file(), "failed {mode}");
        }

        // Green screen cutout test
        let gs = dir.path().join("green.png");
        let mut gimg = RgbaImage::from_pixel(40, 40, Rgba([0, 255, 0, 255]));
        for y in 10..30 {
            for x in 10..30 {
                gimg.put_pixel(x, y, Rgba([220, 40, 40, 255]));
            }
        }
        gimg.save(&gs).unwrap();
        let gs_out = dir.path().join("green_cutout.png");
        execute(
            "green-screen-remover",
            json!({ "path": gs.to_str().unwrap(), "output_path": gs_out.to_str().unwrap() }),
        )
        .unwrap();
        let gs_res = ImageReader::open(&gs_out).unwrap().decode().unwrap().to_rgba8();
        assert_eq!(gs_res.get_pixel(0, 0)[3], 0);
        assert_eq!(gs_res.get_pixel(20, 20)[3], 255);

        let pal = execute("image-palette", json!({ "path": src.to_str().unwrap(), "count": 4 })).unwrap();
        assert!(!pal["palette"].as_array().unwrap().is_empty());

        let ce = execute("color-extractor", json!({ "path": gs.to_str().unwrap(), "x": 20, "y": 20 })).unwrap();
        assert_eq!(ce["hex"], "#DC2828");
    }

    #[test]
    fn compose_mockups_social_code_and_batch_rayon() {
        let dir = tempdir().unwrap();
        let s1 = dir.path().join("s1.png");
        let s2 = dir.path().join("s2.png");
        make_sample_png(&s1, 120, 80);
        make_sample_png(&s2, 120, 80);

        let split_dir = dir.path().join("split");
        let sp = execute(
            "image-split",
            json!({ "path": s1.to_str().unwrap(), "rows": 2, "cols": 2, "output_dir": split_dir.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(sp["tile_count"], 4);

        let comb_p = dir.path().join("combined.png");
        let comb = execute(
            "screenshot-stitch-vertical",
            json!({ "paths": [s1.to_str().unwrap(), s2.to_str().unwrap()], "output_path": comb_p.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(comb["width"], 120);
        assert_eq!(comb["height"], 160);

        let mac_p = dir.path().join("mac.png");
        execute(
            "macos-window-frame",
            json!({ "path": s1.to_str().unwrap(), "title": "RustyKit", "output_path": mac_p.to_str().unwrap() }),
        )
        .unwrap();
        assert!(mac_p.is_file());

        let og_p = dir.path().join("og.png");
        let og = execute(
            "og-image-maker",
            json!({ "title": "RustyKit Native", "subtitle": "Fast local tools", "output_path": og_p.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(og["width"], 1200);
        assert_eq!(og["height"], 630);

        let code_p = dir.path().join("code.png");
        execute(
            "code-to-image",
            json!({ "code": "fn main() {\n    println!(\"hello\");\n}", "output_path": code_p.to_str().unwrap() }),
        )
        .unwrap();
        assert!(code_p.is_file());

        let css_pat = execute("css-pattern-generator", json!({ "pattern": "dots" })).unwrap();
        assert!(css_pat["css"].as_str().unwrap().contains("radial-gradient"));

        let batch_dir = dir.path().join("batch_out");
        let batch_zip = dir.path().join("batch.zip");
        let batch = execute(
            "batch-resize",
            json!({
                "paths": [s1.to_str().unwrap(), s2.to_str().unwrap()],
                "width": 60,
                "height": 40,
                "format": "jpg",
                "output_dir": batch_dir.to_str().unwrap(),
                "output_zip": batch_zip.to_str().unwrap()
            }),
        )
        .unwrap();
        assert_eq!(batch["count"], 2);
        assert!(batch_zip.is_file());
        assert!(fs::metadata(&batch_zip).unwrap().len() > 100);
    }
}
