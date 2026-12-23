use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::thread;

use base64::Engine as _;
use rustykit_lib::dispatch_tool;
use serde_json::{json, Value};

fn ensure_output_bytes(val: &Value, b64_field: &str, dest: &Path) -> Vec<u8> {
    if let Some(p_str) = val.get("output_path").and_then(|v| v.as_str()) {
        let p = Path::new(p_str);
        if p.is_file() {
            if p != dest {
                fs::copy(p, dest).expect("copy output file");
            }
            return fs::read(dest).expect("read output file");
        }
    }
    let raw = val
        .get(b64_field)
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| panic!("missing both output_path and base64 field '{b64_field}' in {val}"));
    let clean = raw.split(";base64,").last().unwrap_or(raw).trim();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(clean)
        .unwrap_or_else(|e| panic!("invalid base64 in '{b64_field}': {e}"));
    fs::write(dest, &bytes).expect("write decoded output");
    bytes
}

fn save_b64_field(val: &Value, field: &str, dest: &Path) -> Vec<u8> {
    ensure_output_bytes(val, field, dest)
}

fn check_qpdf(pdf_path: &Path, label: &str) {
    let out = Command::new("qpdf")
        .args(["--check"])
        .arg(pdf_path)
        .output()
        .expect("run qpdf --check");
    assert!(
        out.status.success(),
        "qpdf --check FAILED for {label} ({}):\nstdout: {}\nstderr: {}",
        pdf_path.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn pdfinfo_pages(pdf_path: &Path) -> usize {
    let out = Command::new("pdfinfo")
        .arg(pdf_path)
        .output()
        .expect("run pdfinfo");
    assert!(
        out.status.success(),
        "pdfinfo FAILED for {}:\n{}",
        pdf_path.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Pages:") {
            return rest.trim().parse::<usize>().expect("parse Pages count");
        }
    }
    panic!("Pages: line not found in pdfinfo output:\n{text}");
}

fn ffprobe_json(path: &Path) -> Value {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()
        .expect("run ffprobe");
    assert!(
        out.status.success(),
        "ffprobe FAILED for {}:\n{}",
        path.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("parse ffprobe json")
}

fn img_dims(path: &Path) -> (u64, u64) {
    let res = dispatch_tool("image-dimensions", json!({ "input_path": path.to_string_lossy() }))
        .expect("image-dimensions");
    (
        res["width"].as_u64().expect("width"),
        res["height"].as_u64().expect("height"),
    )
}

#[test]
fn deep_audit_pdf_suite_with_qpdf_and_pdfinfo() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    // Build a 4-page PDF with real colorful raster images (realistic heavy PDF).
    let img_a = root.join("page_a.png");
    let img_b = root.join("page_b.png");
    dispatch_tool(
        "background-generator",
        json!({ "width": 800, "height": 1000, "type": "gradient", "color1": "#e85d2a", "color2": "#1d4ed8", "output_path": img_a.to_string_lossy() }),
    )
    .unwrap();
    dispatch_tool(
        "mesh-gradient-generator",
        json!({ "width": 800, "height": 1000, "output_path": img_b.to_string_lossy() }),
    )
    .unwrap();

    let heavy_pdf = root.join("heavy_4p.pdf");
    let merge_res = dispatch_tool(
        "images-to-pdf",
        json!({
            "input_paths": [img_a.to_string_lossy(), img_b.to_string_lossy(), img_a.to_string_lossy(), img_b.to_string_lossy()],
            "fit_a4": true,
            "output_path": heavy_pdf.to_string_lossy()
        }),
    )
    .unwrap();
    assert!(merge_res["page_count"].as_u64().unwrap() == 4);
    check_qpdf(&heavy_pdf, "images-to-pdf");
    assert_eq!(pdfinfo_pages(&heavy_pdf), 4);

    // Test all 3 compression levels.
    for level in ["recommended", "extreme", "lossless"] {
        let out_pdf = root.join(format!("compressed_{level}.pdf"));
        let res = dispatch_tool(
            "pdf-compress",
            json!({ "input_path": heavy_pdf.to_string_lossy(), "level": level, "output_path": out_pdf.to_string_lossy() }),
        )
        .unwrap();
        let bytes = save_b64_field(&res, "pdf_base64", &out_pdf);
        assert!(!bytes.is_empty());
        check_qpdf(&out_pdf, &format!("pdf-compress ({level})"));
        assert_eq!(pdfinfo_pages(&out_pdf), 4, "page count preserved on {level}");
    }

    // Split by custom ranges.
    let split_res = dispatch_tool(
        "pdf-split",
        json!({ "input_path": heavy_pdf.to_string_lossy(), "mode": "ranges", "ranges": "1-2, 4" }),
    )
    .unwrap();
    let parts = split_res["parts"].as_array().expect("parts array");
    assert_eq!(parts.len(), 2, "expected 2 split parts for '1-2, 4'");
    let p1 = root.join("split_1.pdf");
    let p2 = root.join("split_2.pdf");
    save_b64_field(&parts[0], "base64", &p1);
    save_b64_field(&parts[1], "base64", &p2);
    check_qpdf(&p1, "split part 1");
    check_qpdf(&p2, "split part 2");
    assert_eq!(pdfinfo_pages(&p1), 2);
    assert_eq!(pdfinfo_pages(&p2), 1);

    // Protect -> Unlock round-trip with qpdf.
    let protected = root.join("protected.pdf");
    let prot_res = dispatch_tool(
        "pdf-protect",
        json!({ "input_path": heavy_pdf.to_string_lossy(), "user_password": "secret-user-123", "owner_password": "secret-owner-456", "output_path": protected.to_string_lossy() }),
    )
    .unwrap();
    save_b64_field(&prot_res, "pdf_base64", &protected);
    let info_enc = Command::new("pdfinfo").arg(&protected).output().unwrap();
    assert!(!info_enc.status.success(), "protected PDF should require password for pdfinfo");

    let unlocked = root.join("unlocked.pdf");
    let unl_res = dispatch_tool(
        "pdf-unlock",
        json!({ "input_path": protected.to_string_lossy(), "password": "secret-user-123", "output_path": unlocked.to_string_lossy() }),
    )
    .unwrap();
    save_b64_field(&unl_res, "pdf_base64", &unlocked);
    check_qpdf(&unlocked, "pdf-unlock");
    assert_eq!(pdfinfo_pages(&unlocked), 4);

    // Verify pdf-to-png renders all 4 pages via pdftoppm and each decodes with valid dims.
    let raster = dispatch_tool(
        "pdf-to-png",
        json!({ "input_path": heavy_pdf.to_string_lossy(), "dpi": 72 }),
    )
    .unwrap();
    let pages = raster["pages"].as_array().expect("rendered pages");
    assert_eq!(pages.len(), 4, "pdftoppm must render all 4 pages");
    for (idx, page) in pages.iter().enumerate() {
        let png = root.join(format!("page_{idx}.png"));
        let bytes = save_b64_field(page, "base64", &png);
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        let (w, h) = img_dims(&png);
        assert!(w > 100 && h > 100, "rendered page {idx} dims too small: {w}x{h}");
    }

    // Verify structural validity of manipulation tools + dynamic pdf-add-date.
    let text_pdf = root.join("text.pdf");
    dispatch_tool(
        "text-to-pdf",
        json!({ "text": "Audit test document content.", "output_path": text_pdf.to_string_lossy() }),
    )
    .unwrap();
    for (slug, extra) in [
        ("pdf-rotate", json!({ "degrees": 90 })),
        ("pdf-crop", json!({ "margin": 18 })),
        ("pdf-watermark", json!({ "text": "CONFIDENTIAL" })),
        ("pdf-page-numbers", json!({ "start": 1 })),
        ("pdf-header-footer", json!({ "header": "rustyKit", "footer": "Page" })),
        ("pdf-add-date", json!({})),
        ("pdf-bates", json!({ "prefix": "RK-" })),
        ("pdf-reverse", json!({})),
        ("pdf-n-up", json!({ "n": 2 })),
        ("pdf-booklet", json!({})),
        ("pdf-flatten", json!({ "dpi": 72 })),
    ] {
        let mut p = extra;
        let out_p = root.join(format!("{slug}.pdf"));
        p["input_path"] = json!(heavy_pdf.to_string_lossy());
        p["output_path"] = json!(out_p.to_string_lossy());
        let res = dispatch_tool(slug, p).unwrap_or_else(|e| panic!("{slug} failed: {e}"));
        save_b64_field(&res, "pdf_base64", &out_p);
        check_qpdf(&out_p, slug);
    }

    // Verify business PDFs pass qpdf --check.
    for slug in ["invoice-generator", "bill-generator", "credit-note", "expense-report", "packing-slip"] {
        let out_p = root.join(format!("{slug}.pdf"));
        let res = dispatch_tool(
            slug,
            json!({
                "document_number": "INV-2026-001",
                "from_name": "rustyKit Labs",
                "to_name": "Acme Corp",
                "items": [{ "name": "Pro License", "quantity": 2, "rate": 49.0 }],
                "tax_rate": 10.0,
                "output_path": out_p.to_string_lossy()
            }),
        )
        .unwrap();
        save_b64_field(&res, "pdf_base64", &out_p);
        check_qpdf(&out_p, slug);
        assert_eq!(pdfinfo_pages(&out_p), 1);
    }

    // Negative test: malformed PDF fails cleanly without panic.
    let bad_pdf = root.join("bad.pdf");
    fs::write(&bad_pdf, b"definitely not a pdf file").unwrap();
    assert!(dispatch_tool("pdf-inspector", json!({ "input_path": bad_pdf.to_string_lossy() })).is_err());
}

#[test]
fn deep_audit_image_suite_roundtrips_and_dims() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    let src = root.join("gradient_600x400.png");
    dispatch_tool(
        "background-generator",
        json!({ "width": 600, "height": 400, "type": "gradient", "color1": "#e85d2a", "color2": "#3b82f6", "output_path": src.to_string_lossy() }),
    )
    .unwrap();
    assert_eq!(img_dims(&src), (600, 400));

    // Format conversion chain preserves exact dimensions.
    for fmt in ["jpg", "webp", "bmp", "tiff", "png"] {
        let out = root.join(format!("conv.{fmt}"));
        dispatch_tool(
            "image-convert",
            json!({ "input_path": src.to_string_lossy(), "format": fmt, "quality": 85, "output_path": out.to_string_lossy() }),
        )
        .unwrap_or_else(|e| panic!("image-convert to {fmt} failed: {e}"));
        assert!(fs::metadata(&out).unwrap().len() > 0);
        assert_eq!(img_dims(&out), (600, 400), "dims mismatch for {fmt}");
    }

    // Resize keeps aspect ratio.
    let resized = root.join("resized.png");
    dispatch_tool(
        "image-resize",
        json!({ "input_path": src.to_string_lossy(), "width": 300, "keep_aspect": true, "output_path": resized.to_string_lossy() }),
    )
    .unwrap();
    assert_eq!(img_dims(&resized), (300, 200));

    // Crop exact dimensions.
    let cropped = root.join("cropped.png");
    dispatch_tool(
        "image-crop",
        json!({ "input_path": src.to_string_lossy(), "x": 20, "y": 20, "width": 250, "height": 180, "output_path": cropped.to_string_lossy() }),
    )
    .unwrap();
    assert_eq!(img_dims(&cropped), (250, 180));

    // Rotate 90° swaps width/height.
    let rotated = root.join("rotated.png");
    dispatch_tool(
        "image-rotate",
        json!({ "input_path": src.to_string_lossy(), "degrees": 90, "output_path": rotated.to_string_lossy() }),
    )
    .unwrap();
    assert_eq!(img_dims(&rotated), (400, 600));

    // SVG optimize -> rasterize preserves requested dimensions.
    let svg = r##"<?xml version="1.0"?><!-- strip me --><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><metadata>meta</metadata><rect width="100" height="100" fill="#e85d2a"/></svg>"##;
    let opt = dispatch_tool("svg-optimizer", json!({ "input": svg })).unwrap();
    let clean_svg = opt["output"].as_str().unwrap();
    assert!(!clean_svg.contains("strip me"));
    assert!(!clean_svg.contains("meta"));
    let svg_png = root.join("svg.png");
    dispatch_tool(
        "svg-to-png",
        json!({ "input": clean_svg, "width": 256, "height": 256, "output_path": svg_png.to_string_lossy() }),
    )
    .unwrap();
    assert_eq!(img_dims(&svg_png), (256, 256));

    // GIF maker -> GIF frames round-trip count.
    let gif = root.join("anim.gif");
    dispatch_tool(
        "gif-maker",
        json!({ "paths": [src.to_string_lossy(), resized.to_string_lossy(), cropped.to_string_lossy()], "delay_ms": 100, "output_path": gif.to_string_lossy() }),
    )
    .unwrap();
    let frames = dispatch_tool("gif-frames", json!({ "path": gif.to_string_lossy(), "input_path": gif.to_string_lossy() })).unwrap();
    assert_eq!(frames["frame_count"].as_u64().unwrap(), 3);
}

#[test]
fn deep_audit_media_suite_with_ffprobe() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    let wav = root.join("stereo.wav");
    dispatch_tool(
        "binaural-beats",
        json!({ "base_freq": 220, "beat_freq": 10, "duration_secs": 1.2, "output_path": wav.to_string_lossy() }),
    )
    .unwrap();
    let wav_info = ffprobe_json(&wav);
    let wav_dur: f64 = wav_info["format"]["duration"].as_str().unwrap().parse().unwrap();
    assert!((wav_dur - 1.2).abs() < 0.1, "expected ~1.2s WAV, got {wav_dur}");

    // Audio format conversions validated by ffprobe.
    let ffmpeg_encoders = Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    for fmt in ["mp3", "m4a", "flac", "ogg"] {
        if fmt == "ogg" && !ffmpeg_encoders.contains("libvorbis") {
            eprintln!("skipping ogg conversion check: ffmpeg build lacks libvorbis");
            continue;
        }
        let out = root.join(format!("audio.{fmt}"));
        let res = dispatch_tool(
            "audio-converter",
            json!({ "input_path": wav.to_string_lossy(), "format": fmt, "output_path": out.to_string_lossy() }),
        )
        .unwrap_or_else(|e| panic!("audio-converter to {fmt} failed: {e}"));
        save_b64_field(&res, "output_base64", &out);
        let info = ffprobe_json(&out);
        assert!(info["streams"].as_array().unwrap().len() >= 1, "no stream in {fmt}");
    }

    // Audio trim duration check.
    let trimmed = root.join("trimmed.wav");
    dispatch_tool(
        "audio-trimmer",
        json!({ "input_path": wav.to_string_lossy(), "start_secs": 0.2, "end_secs": 0.8, "output_path": trimmed.to_string_lossy() }),
    )
    .unwrap();
    let td: f64 = ffprobe_json(&trimmed)["format"]["duration"].as_str().unwrap().parse().unwrap();
    assert!((td - 0.6).abs() < 0.08, "expected ~0.6s trimmed WAV, got {td}");

    // Stereo -> Mono reduces channels to 1.
    let mono = root.join("mono.wav");
    dispatch_tool(
        "stereo-to-mono",
        json!({ "input_path": wav.to_string_lossy(), "output_path": mono.to_string_lossy() }),
    )
    .unwrap();
    assert_eq!(ffprobe_json(&mono)["streams"][0]["channels"].as_u64().unwrap(), 1);

    // Real 320x240 MP4 clip via ffmpeg.
    let mp4 = root.join("clip.mp4");
    let status = Command::new("ffmpeg")
        .args([
            "-y", "-v", "error",
            "-f", "lavfi", "-i", "testsrc=size=320x240:rate=15:duration=1.2",
            "-f", "lavfi", "-i", "sine=frequency=440:duration=1.2",
            "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest",
        ])
        .arg(&mp4)
        .status()
        .expect("generate test mp4");
    assert!(status.success());

    let resized = root.join("clip_160x120.mp4");
    let r = dispatch_tool(
        "video-resize",
        json!({ "input_path": mp4.to_string_lossy(), "width": 160, "height": 120, "output_path": resized.to_string_lossy() }),
    )
    .unwrap();
    save_b64_field(&r, "output_base64", &resized);
    let r_info = ffprobe_json(&resized);
    assert_eq!(r_info["streams"][0]["width"].as_u64().unwrap(), 160);
    assert_eq!(r_info["streams"][0]["height"].as_u64().unwrap(), 120);

    let muted = root.join("clip_muted.mp4");
    let m = dispatch_tool(
        "mute-video",
        json!({ "input_path": mp4.to_string_lossy(), "output_path": muted.to_string_lossy() }),
    )
    .unwrap();
    save_b64_field(&m, "output_base64", &muted);
    let m_streams = ffprobe_json(&muted)["streams"].as_array().unwrap().clone();
    assert!(
        m_streams.iter().all(|s| s["codec_type"].as_str() != Some("audio")),
        "mute-video must strip all audio streams"
    );

    let gif_out = root.join("clip.gif");
    let g = dispatch_tool(
        "video-to-gif",
        json!({ "input_path": mp4.to_string_lossy(), "fps": 6, "width": 160, "output_path": gif_out.to_string_lossy() }),
    )
    .unwrap();
    let gif_bytes = save_b64_field(&g, "output_base64", &gif_out);
    assert!(gif_bytes.starts_with(b"GIF8"));
}

#[test]
fn deep_audit_crypto_barcodes_data_archive_and_http() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    // Canonical NIST hash vectors.
    let h = dispatch_tool("hash-generator", json!({ "input": "abc", "algorithm": "all" })).unwrap();
    assert_eq!(h["md5"], "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(h["sha256"], "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

    // Authenticated text encryption round-trip + wrong passphrase rejection.
    let secret_msg = "rustyKit audit 🔒\nline 2 — नमस्ते";
    let enc = dispatch_tool("encrypt-text", json!({ "text": secret_msg, "passphrase": "strong-audit-password" })).unwrap();
    let ct = enc["ciphertext"].as_str().unwrap();
    let dec = dispatch_tool("decrypt-text", json!({ "ciphertext": ct, "passphrase": "strong-audit-password" })).unwrap();
    assert_eq!(dec["plaintext"], secret_msg);
    assert!(dispatch_tool("decrypt-text", json!({ "ciphertext": ct, "passphrase": "wrong-password" })).is_err());

    // 256 KB binary file encryption round-trip.
    let raw_file = root.join("payload.bin");
    let raw_bytes: Vec<u8> = (0..262_144).map(|i| (i * 31 % 256) as u8).collect();
    fs::write(&raw_file, &raw_bytes).unwrap();
    let enc_file = root.join("payload.enc");
    let dec_file = root.join("payload.dec");
    dispatch_tool("encrypt-file", json!({ "input_path": raw_file.to_string_lossy(), "output_path": enc_file.to_string_lossy(), "passphrase": "pw" })).unwrap();
    dispatch_tool("decrypt-file", json!({ "input_path": enc_file.to_string_lossy(), "output_path": dec_file.to_string_lossy(), "passphrase": "pw" })).unwrap();
    assert_eq!(fs::read(&dec_file).unwrap(), raw_bytes);

    // QR generate -> scan exact round-trip.
    let qr_payload = "https://rustykit.dev/audit?ok=1";
    let qr_png = root.join("qr.png");
    dispatch_tool("qr-generator", json!({ "data": qr_payload, "output_path": qr_png.to_string_lossy() })).unwrap();
    let scanned = dispatch_tool("qr-scanner", json!({ "path": qr_png.to_string_lossy(), "input_path": qr_png.to_string_lossy() })).unwrap();
    let scanned_str = scanned.to_string();
    assert!(scanned_str.contains(qr_payload), "QR scan did not contain original payload: {scanned_str}");

    // Messy CSV -> Clean -> JSON round-trip.
    let messy_csv = " Name , Role , Score \n\"Ada, Lovelace\",engineer,100\n\"Ada, Lovelace\",engineer,100\n\nGrace,admiral,99\n";
    let cleaned = dispatch_tool(
        "csv-cleaner",
        json!({ "input": messy_csv, "has_headers": true, "trim": true, "drop_empty_rows": true, "normalize_headers": true, "dedupe": true }),
    )
    .unwrap();
    let clean_csv = cleaned["output"].as_str().or_else(|| cleaned["csv"].as_str()).unwrap_or("");
    let as_json = dispatch_tool("csv-to-json", json!({ "input": clean_csv, "has_headers": true, "infer_types": true })).unwrap();
    let records = as_json["records"].as_array().or_else(|| as_json["rows"].as_array()).or_else(|| as_json["data"].as_array());
    assert!(records.map(|r| r.len() == 2).unwrap_or(false), "expected 2 deduped CSV rows, got {as_json}");

    // JSON flatten -> unflatten round-trip.
    let nested = json!({ "user": { "name": "Ada", "scores": [1, 2] }, "active": true });
    let flat = dispatch_tool("json-flatten", json!({ "input": nested.to_string() })).unwrap();
    let flat_str = flat["output"].as_str().unwrap();
    let unflat = dispatch_tool("json-unflatten", json!({ "input": flat_str })).unwrap();
    let round: Value = serde_json::from_str(unflat["output"].as_str().unwrap()).unwrap();
    assert_eq!(round["user"]["name"], "Ada");
    assert_eq!(round["active"], true);

    // JWT sign -> decode verify + wrong secret rejection.
    let jwt = dispatch_tool("jwt-generator", json!({ "payload": { "sub": "audit-user", "role": "admin" }, "secret": "s3cr3t" })).unwrap();
    let token = jwt["token"].as_str().unwrap();
    let ok_dec = dispatch_tool("jwt-decoder", json!({ "input": token, "secret": "s3cr3t" })).unwrap();
    assert_eq!(ok_dec["signature_verified"], true);
    assert_eq!(ok_dec["payload"]["sub"], "audit-user");
    let bad_dec = dispatch_tool("jwt-decoder", json!({ "input": token, "secret": "wrong" })).unwrap();
    assert_eq!(bad_dec["signature_verified"], false);

    // ZIP create -> list -> extract round-trip (including Unicode filename).
    let uni_file = root.join("notes-café.txt");
    let uni_text = "unicode archive test — 🚀";
    fs::write(&uni_file, uni_text).unwrap();
    let zip_path = root.join("bundle.zip");
    dispatch_tool("zip-create", json!({ "paths": [uni_file.to_string_lossy()], "output_path": zip_path.to_string_lossy() })).unwrap();
    let listed = dispatch_tool("zip-browser", json!({ "path": zip_path.to_string_lossy(), "input_path": zip_path.to_string_lossy(), "action": "list" })).unwrap();
    assert!(listed.to_string().contains("notes-café.txt"));
    let extract_dir = root.join("unzipped");
    dispatch_tool("zip-tool", json!({ "path": zip_path.to_string_lossy(), "input_path": zip_path.to_string_lossy(), "action": "extract", "output_dir": extract_dir.to_string_lossy() })).unwrap();
    assert_eq!(fs::read_to_string(extract_dir.join("notes-café.txt")).unwrap(), uni_text);

    // http-client live test against strictly local 127.0.0.1 mock server.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let body = r#"{"ok":true,"source":"local-mock"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });
    let http_res = dispatch_tool("http-client", json!({ "method": "GET", "url": format!("http://{addr}/ping") })).unwrap();
    handle.join().unwrap();
    assert_eq!(http_res["status"], 200);
    assert!(http_res["body"].as_str().unwrap_or("").contains("local-mock"));
    assert!(dispatch_tool("http-client", json!({ "url": "file:///etc/passwd" })).is_err());
    assert!(dispatch_tool("http-client", json!({ "url": "ftp://example.com" })).is_err());
}

fn build_minimal_exif_jpeg(base_jpg: &[u8]) -> Vec<u8> {
    // Minimal little-endian TIFF/EXIF APP1 block containing Make="rustyKit" (tag 0x010F).
    let make = b"rustyKitCam\0";
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II"); // Little endian
    tiff.extend_from_slice(&42u16.to_le_bytes()); // Magic 42
    tiff.extend_from_slice(&8u32.to_le_bytes()); // Offset to IFD0
    tiff.extend_from_slice(&1u16.to_le_bytes()); // 1 entry
    tiff.extend_from_slice(&0x010Fu16.to_le_bytes()); // Tag: Make
    tiff.extend_from_slice(&2u16.to_le_bytes()); // Type: ASCII
    tiff.extend_from_slice(&(make.len() as u32).to_le_bytes()); // Count
    tiff.extend_from_slice(&26u32.to_le_bytes()); // Value offset (8 + 2 + 12 + 4 = 26)
    tiff.extend_from_slice(&0u32.to_le_bytes()); // Next IFD offset = 0
    tiff.extend_from_slice(make);

    let mut app1 = Vec::new();
    app1.extend_from_slice(b"\xFF\xE1");
    let seg_len = (2 + 6 + tiff.len()) as u16;
    app1.extend_from_slice(&seg_len.to_be_bytes());
    app1.extend_from_slice(b"Exif\0\0");
    app1.extend_from_slice(&tiff);

    assert!(base_jpg.starts_with(b"\xFF\xD8"));
    let mut out = Vec::with_capacity(base_jpg.len() + app1.len());
    out.extend_from_slice(&base_jpg[..2]);
    out.extend_from_slice(&app1);
    out.extend_from_slice(&base_jpg[2..]);
    out
}

#[test]
fn deep_audit_messy_pdfs_office_and_exif() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    // 1. Scanned-style multi-page noisy image PDF (heavy uncompressed-like PNGs).
    let scan1 = root.join("scan1.png");
    let scan2 = root.join("scan2.png");
    dispatch_tool(
        "noise-texture-generator",
        json!({ "width": 900, "height": 1200, "monochrome": true, "output_path": scan1.to_string_lossy() }),
    )
    .unwrap();
    dispatch_tool(
        "background-generator",
        json!({ "width": 900, "height": 1200, "type": "gradient", "color1": "#111827", "color2": "#e85d2a", "output_path": scan2.to_string_lossy() }),
    )
    .unwrap();
    let scanned_pdf = root.join("scanned.pdf");
    dispatch_tool(
        "images-to-pdf",
        json!({ "input_paths": [scan1.to_string_lossy(), scan2.to_string_lossy()], "fit_a4": true, "output_path": scanned_pdf.to_string_lossy() }),
    )
    .unwrap();
    let orig_len = fs::metadata(&scanned_pdf).unwrap().len();
    for level in ["recommended", "extreme", "lossless"] {
        let out = root.join(format!("scan_{level}.pdf"));
        let res = dispatch_tool(
            "pdf-compress",
            json!({ "input_path": scanned_pdf.to_string_lossy(), "level": level, "output_path": out.to_string_lossy() }),
        )
        .unwrap();
        let bytes = ensure_output_bytes(&res, "pdf_base64", &out);
        check_qpdf(&out, &format!("scanned pdf-compress {level}"));
        assert_eq!(pdfinfo_pages(&out), 2);
        assert!(bytes.len() as u64 <= orig_len, "{level} must not bloat scanned PDF");
    }

    // 2. Owner-restricted PDF (empty user password, non-empty owner password).
    let owner_locked = root.join("owner_locked.pdf");
    let qpdf_status = Command::new("qpdf")
        .args(["--encrypt", "", "owner-secret", "256", "--"])
        .arg(&scanned_pdf)
        .arg(&owner_locked)
        .status()
        .expect("run qpdf owner encrypt");
    assert!(qpdf_status.success());
    let rot_out = root.join("owner_rotated.pdf");
    let rot_res = dispatch_tool(
        "pdf-rotate",
        json!({ "input_path": owner_locked.to_string_lossy(), "degrees": 90, "output_path": rot_out.to_string_lossy() }),
    )
    .expect("rustyKit should auto-unlock owner-restricted PDF");
    ensure_output_bytes(&rot_res, "pdf_base64", &rot_out);
    check_qpdf(&rot_out, "owner-locked auto-unlock rotate");
    assert_eq!(pdfinfo_pages(&rot_out), 2);

    // 3. Valid OOXML .docx container: detection precision + office2pdf conversion.
    let docx_path = root.join("report.docx");
    {
        let f = fs::File::create(&docx_path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opt = zip::write::SimpleFileOptions::default();
        z.start_file("[Content_Types].xml", opt).unwrap();
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).unwrap();
        z.start_file("_rels/.rels", opt).unwrap();
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).unwrap();
        z.start_file("word/_rels/document.xml.rels", opt).unwrap();
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#).unwrap();
        z.start_file("word/document.xml", opt).unwrap();
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Project Audit &amp; Summary</w:t></w:r></w:p><w:p><w:r><w:t>Second paragraph works offline.</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
        z.finish().unwrap();
    }
    let det = engine_detect::detect_file(&docx_path).unwrap();
    let slugs: Vec<String> = det.suggested_tools.into_iter().map(|s| s.slug).collect();
    assert!(slugs.contains(&"docx-to-pdf".to_string()), "docx should suggest docx-to-pdf: {slugs:?}");
    assert!(!slugs.contains(&"pptx-to-pdf".to_string()), "docx must NOT suggest pptx-to-pdf: {slugs:?}");
    let docx_pdf = root.join("report.pdf");
    let docx_res = dispatch_tool(
        "docx-to-pdf",
        json!({ "input_path": docx_path.to_string_lossy(), "output_path": docx_pdf.to_string_lossy() }),
    )
    .unwrap();
    ensure_output_bytes(&docx_res, "pdf_base64", &docx_pdf);
    check_qpdf(&docx_pdf, "docx-to-pdf fallback");
    assert_eq!(pdfinfo_pages(&docx_pdf), 1);

    // 4. Real EXIF-tagged JPEG: verify metadata detected -> stripped cleanly by exif-remover.
    let base_jpg = root.join("base.jpg");
    dispatch_tool(
        "image-convert",
        json!({ "input_path": scan2.to_string_lossy(), "format": "jpg", "quality": 85, "output_path": base_jpg.to_string_lossy() }),
    )
    .unwrap();
    let exif_jpg = root.join("camera_exif.jpg");
    fs::write(&exif_jpg, build_minimal_exif_jpeg(&fs::read(&base_jpg).unwrap())).unwrap();
    let before_meta = dispatch_tool("exif-viewer", json!({ "path": exif_jpg.to_string_lossy() })).unwrap();
    assert!(before_meta.to_string().contains("rustyKitCam"), "EXIF fixture should carry Make tag: {before_meta}");
    let stripped_jpg = root.join("camera_clean.jpg");
    dispatch_tool(
        "exif-remover",
        json!({ "path": exif_jpg.to_string_lossy(), "output_path": stripped_jpg.to_string_lossy() }),
    )
    .unwrap();
    let after_meta = dispatch_tool("exif-viewer", json!({ "path": stripped_jpg.to_string_lossy() })).unwrap();
    assert!(!after_meta.to_string().contains("rustyKitCam"), "exif-remover MUST strip EXIF Make tag: {after_meta}");

    // 5. Real PNG -> WebP -> AVIF -> JPG conversion chain + filters.
    let avif = root.join("out.avif");
    let webp = root.join("out.webp");
    dispatch_tool(
        "image-convert",
        json!({ "path": scan2.to_string_lossy(), "format": "webp", "quality": 80, "output_path": webp.to_string_lossy() }),
    )
    .unwrap();
    dispatch_tool(
        "image-convert",
        json!({ "path": webp.to_string_lossy(), "format": "avif", "quality": 60, "output_path": avif.to_string_lossy() }),
    )
    .unwrap();
    assert!(fs::metadata(&avif).unwrap().len() > 0);
    let filtered = root.join("filtered.png");
    dispatch_tool(
        "image-filters",
        json!({ "path": scan2.to_string_lossy(), "brightness": 10, "contrast": 15, "output_path": filtered.to_string_lossy() }),
    )
    .unwrap();
    assert_eq!(img_dims(&filtered), (900, 1200));
}
