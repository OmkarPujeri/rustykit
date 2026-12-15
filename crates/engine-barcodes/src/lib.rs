use std::io::Cursor;
use std::path::Path;

use barcoders::sym::{code128::Code128, code39::Code39, ean13::EAN13, ean8::EAN8, tf::TF};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use image::{ImageFormat, Rgb, RgbImage};
use qrcode::{Color as QrColor, EcLevel, QrCode};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

/// Execute a Barcodes engine mode:
/// `qr-generator`, `wifi-qr`, `vcard-qr`, `barcode-generator`,
/// `ean-barcode`, `upc-barcode`, `qr-scanner`.
pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        "qr-generator" => execute_qr_generator(&params),
        "wifi-qr" => execute_wifi_qr(&params),
        "vcard-qr" => execute_vcard_qr(&params),
        "barcode-generator" => execute_barcode_generator(&params),
        "ean-barcode" => execute_ean_barcode(&params),
        "upc-barcode" => execute_upc_barcode(&params),
        "qr-scanner" => execute_qr_scanner(&params),
        other => Err(KitError::UnsupportedFormat(format!(
            "Unsupported barcodes mode: {other}"
        ))),
    }
}

/// Build a standard Wi-Fi QR payload (`WIFI:T:<enc>;S:<ssid>;P:<pass>;H:<hidden>;;`).
pub fn build_wifi_payload(ssid: &str, password: &str, encryption: &str, hidden: bool) -> String {
    let enc = match encryption.to_ascii_uppercase().as_str() {
        "WEP" => "WEP",
        "NONE" | "NOPASS" | "OPEN" => "nopass",
        _ => {
            if password.is_empty() && encryption.is_empty() {
                "nopass"
            } else {
                "WPA"
            }
        }
    };
    let esc_ssid = escape_wifi_field(ssid);
    let esc_pass = escape_wifi_field(password);
    format!("WIFI:T:{enc};S:{esc_ssid};P:{esc_pass};H:{hidden};;")
}

fn escape_wifi_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' | ';' | ',' | ':' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Build a vCard 3.0 payload string from contact fields.
#[allow(clippy::too_many_arguments)]
pub fn build_vcard_payload(
    full_name: &str,
    first_name: Option<&str>,
    last_name: Option<&str>,
    phone: Option<&str>,
    email: Option<&str>,
    company: Option<&str>,
    title: Option<&str>,
    url: Option<&str>,
    address: Option<&str>,
) -> String {
    let mut lines = vec![
        "BEGIN:VCARD".to_string(),
        "VERSION:3.0".to_string(),
        format!("FN:{full_name}"),
    ];

    let (first, last) = match (first_name, last_name) {
        (Some(f), Some(l)) => (f.to_string(), l.to_string()),
        _ => {
            let mut parts = full_name.split_whitespace();
            let f = parts.next().unwrap_or("").to_string();
            let l = parts.collect::<Vec<_>>().join(" ");
            (f, l)
        }
    };
    lines.push(format!("N:{last};{first};;;"));

    if let Some(org) = company.filter(|s| !s.is_empty()) {
        lines.push(format!("ORG:{org}"));
    }
    if let Some(t) = title.filter(|s| !s.is_empty()) {
        lines.push(format!("TITLE:{t}"));
    }
    if let Some(tel) = phone.filter(|s| !s.is_empty()) {
        lines.push(format!("TEL;TYPE=CELL:{tel}"));
    }
    if let Some(em) = email.filter(|s| !s.is_empty()) {
        lines.push(format!("EMAIL:{em}"));
    }
    if let Some(u) = url.filter(|s| !s.is_empty()) {
        lines.push(format!("URL:{u}"));
    }
    if let Some(adr) = address.filter(|s| !s.is_empty()) {
        lines.push(format!("ADR:;;{adr};;;;"));
    }
    lines.push("END:VCARD".to_string());
    lines.join("\n")
}

/// Compute GS1 Mod-10 check digit for EAN-8 / EAN-13 / UPC-A.
pub fn compute_gs1_check_digit(digits_without_check: &str) -> KitResult<u8> {
    if !digits_without_check.bytes().all(|b| b.is_ascii_digit()) {
        return Err(KitError::InvalidInput(
            "Barcode input must contain only ASCII digits".to_string(),
        ));
    }
    let mut sum: u32 = 0;
    for (idx_from_right, ch) in digits_without_check.bytes().rev().enumerate() {
        let digit = (ch - b'0') as u32;
        let weight = if idx_from_right % 2 == 0 { 3 } else { 1 };
        sum += digit * weight;
    }
    Ok(((10 - (sum % 10)) % 10) as u8)
}

fn execute_qr_generator(params: &Value) -> KitResult<Value> {
    let data = params
        .get("data")
        .or_else(|| params.get("text"))
        .or_else(|| params.get("input"))
        .or_else(|| params.get("content"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| KitError::InvalidInput("Missing required 'data' parameter".to_string()))?;

    render_qr_response(data, params, None)
}

fn execute_wifi_qr(params: &Value) -> KitResult<Value> {
    let ssid = params
        .get("ssid")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| KitError::InvalidInput("Missing required 'ssid' parameter".to_string()))?;
    let password = params
        .get("password")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let encryption = params
        .get("encryption")
        .and_then(|v| v.as_str())
        .unwrap_or(if password.is_empty() { "nopass" } else { "WPA" });
    let hidden = params
        .get("hidden")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let payload = build_wifi_payload(ssid, password, encryption, hidden);
    render_qr_response(&payload, params, Some(("payload", json!(payload))))
}

fn execute_vcard_qr(params: &Value) -> KitResult<Value> {
    let first = params.get("first_name").and_then(|v| v.as_str());
    let last = params.get("last_name").and_then(|v| v.as_str());
    let full_name_owned: String;
    let full_name = if let Some(n) = params
        .get("name")
        .or_else(|| params.get("full_name"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        n
    } else if first.is_some() || last.is_some() {
        full_name_owned = format!("{} {}", first.unwrap_or(""), last.unwrap_or(""))
            .trim()
            .to_string();
        if full_name_owned.is_empty() {
            return Err(KitError::InvalidInput(
                "vCard QR requires 'name' or 'first_name'/'last_name'".to_string(),
            ));
        }
        &full_name_owned
    } else {
        return Err(KitError::InvalidInput(
            "vCard QR requires 'name' or 'first_name'/'last_name'".to_string(),
        ));
    };

    let payload = build_vcard_payload(
        full_name,
        first,
        last,
        params.get("phone").and_then(|v| v.as_str()),
        params.get("email").and_then(|v| v.as_str()),
        params
            .get("company")
            .or_else(|| params.get("org"))
            .and_then(|v| v.as_str()),
        params.get("title").and_then(|v| v.as_str()),
        params
            .get("url")
            .or_else(|| params.get("website"))
            .and_then(|v| v.as_str()),
        params.get("address").and_then(|v| v.as_str()),
    );

    render_qr_response(&payload, params, Some(("payload", json!(payload))))
}

fn render_qr_response(
    data: &str,
    params: &Value,
    extra: Option<(&str, Value)>,
) -> KitResult<Value> {
    let ec = match params
        .get("ec_level")
        .and_then(|v| v.as_str())
        .unwrap_or("M")
        .to_ascii_uppercase()
        .as_str()
    {
        "L" => EcLevel::L,
        "Q" => EcLevel::Q,
        "H" => EcLevel::H,
        _ => EcLevel::M,
    };

    let module_size = params
        .get("module_size")
        .or_else(|| params.get("size"))
        .and_then(|v| v.as_u64())
        .map(|v| (v as u32).clamp(2, 40))
        .unwrap_or(8);
    let quiet_zone = params
        .get("quiet_zone")
        .or_else(|| params.get("margin"))
        .and_then(|v| v.as_u64())
        .map(|v| (v as u32).clamp(0, 16))
        .unwrap_or(4);
    let dark_hex = params
        .get("dark_color")
        .and_then(|v| v.as_str())
        .unwrap_or("#000000");
    let light_hex = params
        .get("light_color")
        .and_then(|v| v.as_str())
        .unwrap_or("#FFFFFF");

    let dark_rgb = parse_hex_rgb(dark_hex)?;
    let light_rgb = parse_hex_rgb(light_hex)?;

    let code = QrCode::with_error_correction_level(data.as_bytes(), ec)
        .map_err(|e| KitError::ExecutionFailed(format!("QR generation failed: {e}")))?;

    let modules = code.width() as u32;
    let total_modules = modules + quiet_zone * 2;
    let px_size = total_modules * module_size;
    let colors = code.to_colors();

    // Build crisp SVG
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total_modules} {total_modules}\" width=\"{px_size}\" height=\"{px_size}\" shape-rendering=\"crispEdges\">\n"
    );
    svg.push_str(&format!(
        "  <rect width=\"100%\" height=\"100%\" fill=\"{light_hex}\"/>\n"
    ));
    svg.push_str(&format!("  <path fill=\"{dark_hex}\" d=\""));
    for y in 0..modules {
        for x in 0..modules {
            if colors[(y * modules + x) as usize] == QrColor::Dark {
                let sx = x + quiet_zone;
                let sy = y + quiet_zone;
                svg.push_str(&format!("M{sx},{sy}h1v1h-1z"));
            }
        }
    }
    svg.push_str("\"/>\n</svg>");

    // Build PNG raster
    let mut img = RgbImage::from_pixel(px_size, px_size, Rgb(light_rgb));
    for y in 0..modules {
        for x in 0..modules {
            if colors[(y * modules + x) as usize] == QrColor::Dark {
                let px_x0 = (x + quiet_zone) * module_size;
                let px_y0 = (y + quiet_zone) * module_size;
                for dy in 0..module_size {
                    for dx in 0..module_size {
                        img.put_pixel(px_x0 + dx, px_y0 + dy, Rgb(dark_rgb));
                    }
                }
            }
        }
    }

    let png_bytes = encode_png(&img)?;
    let png_base64 = B64.encode(&png_bytes);
    let png_data_uri = format!("data:image/png;base64,{png_base64}");

    let written_path = maybe_write_output(params, &svg, &png_bytes)?;

    let mut out = json!({
        "data": data,
        "modules": modules,
        "width": px_size,
        "height": px_size,
        "svg": svg,
        "png_base64": png_base64,
        "png_data_uri": png_data_uri,
        "output_path": written_path,
    });
    if let Some((k, v)) = extra {
        if let Some(obj) = out.as_object_mut() {
            obj.insert(k.to_string(), v);
        }
    }
    Ok(out)
}

fn execute_barcode_generator(params: &Value) -> KitResult<Value> {
    let data = params
        .get("data")
        .or_else(|| params.get("text"))
        .or_else(|| params.get("input"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| KitError::InvalidInput("Missing required 'data' parameter".to_string()))?;

    let format_name = params
        .get("format")
        .or_else(|| params.get("symbology"))
        .and_then(|v| v.as_str())
        .unwrap_or("code128")
        .to_ascii_lowercase();

    let encoded: Vec<u8> = match format_name.as_str() {
        "code128" | "code-128" => {
            // barcoders Code128 expects character-set prefix ('À'=A, 'Ɓ'=B, 'Ć'=C).
            let prefixed = if data.starts_with('À') || data.starts_with('Ɓ') || data.starts_with('Ć')
            {
                data.to_string()
            } else {
                format!("Ɓ{data}")
            };
            let bc = Code128::new(prefixed)
                .map_err(|e| KitError::InvalidInput(format!("Code128 error: {e}")))?;
            bc.encode()
        }
        "code39" | "code-39" => {
            let upper = data.to_ascii_uppercase();
            let bc = Code39::new(upper)
                .map_err(|e| KitError::InvalidInput(format!("Code39 error: {e}")))?;
            bc.encode()
        }
        "itf" | "interleaved2of5" | "i2of5" => {
            if !data.bytes().all(|b| b.is_ascii_digit()) || data.len() % 2 != 0 {
                return Err(KitError::InvalidInput(
                    "ITF barcode requires an even number of ASCII digits".to_string(),
                ));
            }
            let bc = TF::interleaved(data)
                .map_err(|e| KitError::InvalidInput(format!("ITF error: {e}")))?;
            bc.encode()
        }
        other => {
            return Err(KitError::UnsupportedFormat(format!(
                "Unsupported barcode format '{other}'. Supported: code128, code39, itf"
            )));
        }
    };

    render_1d_barcode(&encoded, data, &format_name, params, None)
}

fn execute_ean_barcode(params: &Value) -> KitResult<Value> {
    let raw = params
        .get("data")
        .or_else(|| params.get("code"))
        .or_else(|| params.get("text"))
        .or_else(|| params.get("input"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| KitError::InvalidInput("Missing required 'data' parameter".to_string()))?;

    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(KitError::InvalidInput(
            "EAN barcode data must contain only digits".to_string(),
        ));
    }

    let variant = params
        .get("variant")
        .and_then(|v| v.as_str())
        .map(|s| s.to_ascii_lowercase());

    let is_ean8 = variant.as_deref() == Some("ean8")
        || variant.as_deref() == Some("ean-8")
        || raw.len() == 7
        || raw.len() == 8;

    if is_ean8 {
        let full_code = normalize_gs1_code(raw, 7, "EAN-8")?;
        let bc = EAN8::new(&full_code)
            .map_err(|e| KitError::InvalidInput(format!("EAN-8 error: {e}")))?;
        let encoded = bc.encode();
        let check = full_code.as_bytes()[7] - b'0';
        render_1d_barcode(
            &encoded,
            &full_code,
            "ean8",
            params,
            Some(("check_digit", json!(check))),
        )
    } else {
        let full_code = normalize_gs1_code(raw, 12, "EAN-13")?;
        let bc = EAN13::new(&full_code)
            .map_err(|e| KitError::InvalidInput(format!("EAN-13 error: {e}")))?;
        let encoded = bc.encode();
        let check = full_code.as_bytes()[12] - b'0';
        render_1d_barcode(
            &encoded,
            &full_code,
            "ean13",
            params,
            Some(("check_digit", json!(check))),
        )
    }
}

fn execute_upc_barcode(params: &Value) -> KitResult<Value> {
    let raw = params
        .get("data")
        .or_else(|| params.get("code"))
        .or_else(|| params.get("text"))
        .or_else(|| params.get("input"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| KitError::InvalidInput("Missing required 'data' parameter".to_string()))?;

    let full_upc = normalize_gs1_code(raw, 11, "UPC-A")?;
    let check = full_upc.as_bytes()[11] - b'0';

    // UPC-A is mathematically identical to EAN-13 with a leading '0'.
    let ean13_equiv = format!("0{full_upc}");
    let bc = EAN13::new(&ean13_equiv)
        .map_err(|e| KitError::InvalidInput(format!("UPC-A error: {e}")))?;
    let encoded = bc.encode();

    render_1d_barcode(
        &encoded,
        &full_upc,
        "upca",
        params,
        Some(("check_digit", json!(check))),
    )
}

fn normalize_gs1_code(raw: &str, payload_len: usize, label: &str) -> KitResult<String> {
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(KitError::InvalidInput(format!(
            "{label} requires numeric digits only"
        )));
    }
    if raw.len() == payload_len {
        let check = compute_gs1_check_digit(raw)?;
        Ok(format!("{raw}{check}"))
    } else if raw.len() == payload_len + 1 {
        let (body, check_part) = raw.split_at(payload_len);
        let expected = compute_gs1_check_digit(body)?;
        let actual = check_part.as_bytes()[0] - b'0';
        if actual != expected {
            return Err(KitError::InvalidInput(format!(
                "Invalid {label} check digit: expected {expected}, got {actual}"
            )));
        }
        Ok(raw.to_string())
    } else {
        Err(KitError::InvalidInput(format!(
            "{label} requires {} or {} digits, got {}",
            payload_len,
            payload_len + 1,
            raw.len()
        )))
    }
}

fn render_1d_barcode(
    bars: &[u8],
    label: &str,
    symbology: &str,
    params: &Value,
    extra: Option<(&str, Value)>,
) -> KitResult<Value> {
    let bar_width = params
        .get("bar_width")
        .and_then(|v| v.as_u64())
        .map(|v| (v as u32).clamp(1, 10))
        .unwrap_or(2);
    let height = params
        .get("height")
        .and_then(|v| v.as_u64())
        .map(|v| (v as u32).clamp(24, 400))
        .unwrap_or(80);
    let quiet = params
        .get("quiet_zone")
        .and_then(|v| v.as_u64())
        .map(|v| (v as u32).clamp(0, 40))
        .unwrap_or(10);
    let include_text = params
        .get("include_text")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let total_units = bars.len() as u32 + quiet * 2;
    let px_width = total_units * bar_width;
    let text_pad = if include_text { 20 } else { 0 };
    let px_height = height + text_pad;

    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {px_width} {px_height}\" width=\"{px_width}\" height=\"{px_height}\" shape-rendering=\"crispEdges\">\n"
    );
    svg.push_str("  <rect width=\"100%\" height=\"100%\" fill=\"#FFFFFF\"/>\n");
    svg.push_str("  <path fill=\"#000000\" d=\"");

    // Coalesce contiguous 1-bits into wider bars for compact SVG
    let mut i = 0usize;
    while i < bars.len() {
        if bars[i] == 1 {
            let start = i;
            while i < bars.len() && bars[i] == 1 {
                i += 1;
            }
            let x = (start as u32 + quiet) * bar_width;
            let w = (i - start) as u32 * bar_width;
            svg.push_str(&format!("M{x},0h{w}v{height}h-{w}z"));
        } else {
            i += 1;
        }
    }
    svg.push_str("\"/>\n");

    if include_text {
        let escaped = escape_xml_text(label);
        let cx = px_width / 2;
        let ty = height + 15;
        svg.push_str(&format!(
            "  <text x=\"{cx}\" y=\"{ty}\" text-anchor=\"middle\" font-family=\"monospace\" font-size=\"13\" fill=\"#000000\">{escaped}</text>\n"
        ));
    }
    svg.push_str("</svg>");

    // Raster PNG
    let mut img = RgbImage::from_pixel(px_width, px_height, Rgb([255, 255, 255]));
    for (idx, &bit) in bars.iter().enumerate() {
        if bit == 1 {
            let x0 = (idx as u32 + quiet) * bar_width;
            for y in 0..height {
                for dx in 0..bar_width {
                    img.put_pixel(x0 + dx, y, Rgb([0, 0, 0]));
                }
            }
        }
    }

    let png_bytes = encode_png(&img)?;
    let png_base64 = B64.encode(&png_bytes);
    let png_data_uri = format!("data:image/png;base64,{png_base64}");
    let written_path = maybe_write_output(params, &svg, &png_bytes)?;

    let mut out = json!({
        "symbology": symbology,
        "code": label,
        "width": px_width,
        "height": px_height,
        "svg": svg,
        "png_base64": png_base64,
        "png_data_uri": png_data_uri,
        "output_path": written_path,
    });
    if let Some((k, v)) = extra {
        if let Some(obj) = out.as_object_mut() {
            obj.insert(k.to_string(), v);
        }
    }
    Ok(out)
}

fn execute_qr_scanner(params: &Value) -> KitResult<Value> {
    let img = if let Some(path_str) = params.get("path").and_then(|v| v.as_str()) {
        let p = Path::new(path_str);
        if !p.exists() {
            return Err(KitError::InvalidInput(format!(
                "Image file does not exist: {}",
                p.display()
            )));
        }
        image::open(p)
            .map_err(|e| KitError::ParseError(format!("Failed opening image: {e}")))?
    } else if let Some(b64_raw) = params
        .get("image_base64")
        .or_else(|| params.get("base64"))
        .and_then(|v| v.as_str())
    {
        let cleaned = b64_raw
            .split_once(";base64,")
            .map(|(_, rest)| rest)
            .unwrap_or(b64_raw)
            .trim();
        let bytes = B64
            .decode(cleaned)
            .map_err(|e| KitError::ParseError(format!("Invalid base64 image: {e}")))?;
        image::load_from_memory(&bytes)
            .map_err(|e| KitError::ParseError(format!("Failed decoding image bytes: {e}")))?
    } else {
        return Err(KitError::InvalidInput(
            "qr-scanner requires 'path' or 'image_base64'".to_string(),
        ));
    };

    let luma = img.to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(luma);
    let grids = prepared.detect_grids();

    let mut results = Vec::new();
    for grid in grids {
        if let Ok((meta, content)) = grid.decode() {
            let bounds: Vec<[i32; 2]> = grid.bounds.iter().map(|pt| [pt.x, pt.y]).collect();
            results.push(json!({
                "text": content,
                "version": meta.version.0,
                "ecc_level": format!("{:?}", meta.ecc_level),
                "bounds": bounds,
            }));
        }
    }

    let combined = results
        .iter()
        .filter_map(|r| r.get("text").and_then(|v| v.as_str()))
        .collect::<Vec<_>>()
        .join("\n");

    Ok(json!({
        "count": results.len(),
        "text": combined,
        "results": results,
    }))
}

fn encode_png(img: &RgbImage) -> KitResult<Vec<u8>> {
    let mut cursor = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img.clone())
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| KitError::ExecutionFailed(format!("PNG encoding error: {e}")))?;
    Ok(cursor.into_inner())
}

fn maybe_write_output(params: &Value, svg: &str, png_bytes: &[u8]) -> KitResult<Option<String>> {
    let Some(out_str) = params.get("output_path").and_then(|v| v.as_str()) else {
        return Ok(None);
    };
    let out_path = Path::new(out_str);
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    if out_path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    {
        std::fs::write(out_path, svg.as_bytes())?;
    } else {
        std::fs::write(out_path, png_bytes)?;
    }
    Ok(Some(out_str.to_string()))
}

fn parse_hex_rgb(hex: &str) -> KitResult<[u8; 3]> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return Err(KitError::InvalidInput(format!(
            "Invalid hex color '{hex}'; expected #RRGGBB"
        )));
    }
    let r = u8::from_str_radix(&h[0..2], 16)
        .map_err(|_| KitError::InvalidInput(format!("Invalid hex color '{hex}'")))?;
    let g = u8::from_str_radix(&h[2..4], 16)
        .map_err(|_| KitError::InvalidInput(format!("Invalid hex color '{hex}'")))?;
    let b = u8::from_str_radix(&h[4..6], 16)
        .map_err(|_| KitError::InvalidInput(format!("Invalid hex color '{hex}'")))?;
    Ok([r, g, b])
}

fn escape_xml_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_generator_and_scanner_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let png_path = dir.path().join("hello_qr.png");
        let generated = execute(
            "qr-generator",
            json!({
                "data": "https://rustykit.dev/tools",
                "output_path": png_path.to_string_lossy(),
            }),
        )
        .unwrap();

        assert!(generated["svg"].as_str().unwrap().contains("<svg"));
        assert!(generated["png_data_uri"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"));
        assert!(png_path.exists());

        // Scan back from PNG file
        let scanned_file = execute(
            "qr-scanner",
            json!({ "path": png_path.to_string_lossy() }),
        )
        .unwrap();
        assert_eq!(scanned_file["count"], 1);
        assert_eq!(scanned_file["text"], "https://rustykit.dev/tools");

        // Scan back from base64 data URI
        let scanned_b64 = execute(
            "qr-scanner",
            json!({ "image_base64": generated["png_data_uri"].as_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(scanned_b64["text"], "https://rustykit.dev/tools");
    }

    #[test]
    fn wifi_and_vcard_qr_payloads_and_scan() {
        let wifi = execute(
            "wifi-qr",
            json!({
                "ssid": "StudioNet",
                "password": "secret123",
                "encryption": "WPA",
                "hidden": true,
            }),
        )
        .unwrap();
        assert_eq!(
            wifi["payload"],
            "WIFI:T:WPA;S:StudioNet;P:secret123;H:true;;"
        );
        let decoded_wifi = execute(
            "qr-scanner",
            json!({ "image_base64": wifi["png_base64"].as_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(
            decoded_wifi["text"],
            "WIFI:T:WPA;S:StudioNet;P:secret123;H:true;;"
        );

        let vcard = execute(
            "vcard-qr",
            json!({
                "name": "Ada Lovelace",
                "phone": "+1-555-0100",
                "email": "ada@analytical.org",
                "company": "Analytical Engines",
            }),
        )
        .unwrap();
        let payload = vcard["payload"].as_str().unwrap();
        assert!(payload.starts_with("BEGIN:VCARD"));
        assert!(payload.contains("FN:Ada Lovelace"));
        assert!(payload.ends_with("END:VCARD"));
    }

    #[test]
    fn barcode_1d_generators_and_check_digits() {
        let c128 = execute(
            "barcode-generator",
            json!({ "data": "RUSTYKIT-42", "format": "code128" }),
        )
        .unwrap();
        assert!(c128["svg"].as_str().unwrap().contains("<svg"));
        assert_eq!(c128["symbology"], "code128");

        let c39 = execute(
            "barcode-generator",
            json!({ "data": "ABC123", "format": "code39" }),
        )
        .unwrap();
        assert_eq!(c39["symbology"], "code39");

        let itf = execute(
            "barcode-generator",
            json!({ "data": "12345678", "format": "itf" }),
        )
        .unwrap();
        assert_eq!(itf["symbology"], "itf");

        // EAN-13 auto check digit: 400638133393 -> 4006381333931
        let ean13 = execute("ean-barcode", json!({ "data": "400638133393" })).unwrap();
        assert_eq!(ean13["code"], "4006381333931");
        assert_eq!(ean13["check_digit"], 1);

        // EAN-8 auto check digit: 9638507 -> 96385074
        let ean8 = execute("ean-barcode", json!({ "data": "9638507" })).unwrap();
        assert_eq!(ean8["code"], "96385074");
        assert_eq!(ean8["check_digit"], 4);

        // UPC-A auto check digit: 03600029145 -> 036000291452
        let upca = execute("upc-barcode", json!({ "data": "03600029145" })).unwrap();
        assert_eq!(upca["code"], "036000291452");
        assert_eq!(upca["check_digit"], 2);

        // Bad check digit rejected
        let bad_ean = execute("ean-barcode", json!({ "data": "4006381333939" })).unwrap_err();
        assert!(matches!(bad_ean, KitError::InvalidInput(_)));
    }
}
