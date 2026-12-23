pub mod builder;
pub mod external;
pub mod office;
pub mod ops;

use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rayon::prelude::*;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

pub use builder::{
    generate_business_pdf_bytes, html_to_pdf_bytes, images_to_pdf_bytes, markdown_to_pdf_bytes,
    text_to_pdf_bytes, A4_HEIGHT, A4_WIDTH,
};
pub use external::{
    discover_qpdf, discover_rasterizer, discover_soffice, rasterize_pdf_pages, require_qpdf,
    RenderedPage,
};
pub use ops::{
    annotate_or_sign_pdf, bates_pdf, booklet_pdf, compress_pdf, compress_pdf_with_level,
    crop_or_margin_pdf, delete_blank_pages_pdf, extract_embedded_images, extract_text_pages,
    header_footer_pdf, inspect_pdf, interleave_pdfs, load_doc, merge_pdfs, n_up_pdf,
    page_numbers_pdf, parse_page_range, redact_vector_regions, remove_metadata_pdf,
    resize_pdf_pages, rotate_pages_pdf, select_pages_pdf, split_pdf, text_pages_to_csv,
    watermark_pdf, ExtractedImage, PageMetadata, PdfInspection,
};

pub const SUPPORTED_MODES: &[&str] = &[
    "images-to-pdf",
    "pdf-to-images",
    "pdf-images",
    "pdf-merge",
    "pdf-compress",
    "pdf-split",
    "pdf-to-text",
    "pdf-redact",
    "pdf-editor",
    "pdf-studio",
    "pdf-viewer",
    "pdf-extract",
    "pdf-delete-pages",
    "pdf-reorder",
    "pdf-rotate",
    "pdf-duplicate",
    "pdf-reverse",
    "pdf-organizer",
    "pdf-annotate",
    "pdf-sign",
    "pdf-inspector",
    "pdf-remove-metadata",
    "pdf-size-analyzer",
    "pdf-watermark",
    "pdf-page-numbers",
    "pdf-screenshot",
    "pdf-delete-blank",
    "pdf-compare",
    "pdf-header-footer",
    "pdf-add-date",
    "pdf-bates",
    "pdf-flatten",
    "pdf-structure",
    "pdf-page-counter",
    "pdf-page-dimensions",
    "pdf-version",
    "pdf-fonts",
    "pdf-attachments",
    "pdf-color-space",
    "text-to-pdf",
    "markdown-to-pdf",
    "docx-to-pdf",
    "pptx-to-pdf",
    "html-to-pdf",
    "pdf-word-counter",
    "pdf-to-html",
    "pdf-presentation",
    "pdf-to-webp",
    "pdf-to-jpg",
    "pdf-to-png",
    "pdf-extract-odd-even",
    "pdf-unlock",
    "pdf-protect",
    "pdf-change-password",
    "pdf-restrict",
    "pdf-n-up",
    "pdf-booklet",
    "pdf-crop",
    "pdf-resize",
    "pdf-margins",
    "pdf-interleave",
    "pdf-to-markdown",
    "pdf-to-excel",
    "invoice-generator",
    "receipt-generator",
    "quote-generator",
    "purchase-order",
    "proforma-invoice",
    "bill-generator",
    "expense-report",
    "packing-slip",
    "credit-note",
];

pub fn supported_modes() -> &'static [&'static str] {
    SUPPORTED_MODES
}

fn str_param<'a>(params: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = params.get(*k).and_then(|v| v.as_str()) {
            if !s.trim().is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn bool_param(params: &Value, keys: &[&str], default: bool) -> bool {
    for k in keys {
        if let Some(v) = params.get(*k).and_then(|v| v.as_bool()) {
            return v;
        }
    }
    default
}

fn f32_param(params: &Value, keys: &[&str], default: f32) -> f32 {
    for k in keys {
        if let Some(v) = params.get(*k).and_then(|v| v.as_f64()) {
            return v as f32;
        }
    }
    default
}

fn u64_param(params: &Value, keys: &[&str], default: u64) -> u64 {
    for k in keys {
        if let Some(v) = params.get(*k).and_then(|v| v.as_u64()) {
            return v;
        }
    }
    default
}

fn decode_b64(b64: &str) -> KitResult<Vec<u8>> {
    let payload = b64.split_once(',').map(|(_, p)| p).unwrap_or(b64);
    B64.decode(payload.trim())
        .map_err(|e| KitError::InvalidInput(format!("Invalid base64 input: {e}")))
}

fn read_primary_bytes(params: &Value) -> KitResult<Vec<u8>> {
    if let Some(path) = str_param(params, &["input_path", "path", "file_path"]) {
        return std::fs::read(path).map_err(|e| {
            KitError::InvalidInput(format!("Failed to read PDF file '{path}': {e}"))
        });
    }
    if let Some(b64) = str_param(params, &["input_base64", "base64", "data"]) {
        return decode_b64(b64);
    }
    Err(KitError::InvalidInput(
        "Missing required 'input_path' or 'input_base64' parameter".to_string(),
    ))
}

fn read_multi_bytes(params: &Value) -> KitResult<Vec<Vec<u8>>> {
    let mut inputs = Vec::new();
    if let Some(arr) = params
        .get("input_paths")
        .or_else(|| params.get("inputs"))
        .or_else(|| params.get("files"))
        .and_then(|v| v.as_array())
    {
        for item in arr {
            if let Some(p) = item.as_str() {
                let bytes = std::fs::read(p).map_err(|e| {
                    KitError::InvalidInput(format!("Failed to read input file '{p}': {e}"))
                })?;
                inputs.push(bytes);
            }
        }
    }
    if let Some(arr) = params
        .get("input_base64_list")
        .or_else(|| params.get("images"))
        .and_then(|v| v.as_array())
    {
        for item in arr {
            if let Some(b64) = item.as_str() {
                inputs.push(decode_b64(b64)?);
            }
        }
    }
    if inputs.is_empty() {
        if let Ok(single) = read_primary_bytes(params) {
            inputs.push(single);
        }
    }
    if inputs.is_empty() {
        return Err(KitError::InvalidInput(
            "Missing required 'input_paths' or 'input_base64_list' parameter".to_string(),
        ));
    }
    Ok(inputs)
}

fn parse_u32_list(params: &Value, keys: &[&str], total_pages: usize) -> KitResult<Vec<u32>> {
    for k in keys {
        if let Some(val) = params.get(*k) {
            if let Some(arr) = val.as_array() {
                let mut out = Vec::with_capacity(arr.len());
                for item in arr {
                    let p = item.as_u64().ok_or_else(|| {
                        KitError::InvalidInput(format!("Expected integer page number in '{k}'"))
                    })? as u32;
                    if p == 0 || p as usize > total_pages {
                        return Err(KitError::InvalidInput(format!(
                            "Page {p} is out of bounds (1..={total_pages})"
                        )));
                    }
                    out.push(p);
                }
                return Ok(out);
            }
            if let Some(s) = val.as_str() {
                return parse_page_range(s, total_pages);
            }
        }
    }
    Err(KitError::InvalidInput(format!(
        "Missing required page list parameter ({})",
        keys.join(" / ")
    )))
}

fn finalize_pdf_output(
    mode: &str,
    pdf_bytes: Vec<u8>,
    params: &Value,
    extra: Value,
) -> KitResult<Value> {
    let out_path = str_param(params, &["output_path", "out_path"]);
    if let Some(path) = out_path {
        if let Some(parent) = Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(KitError::Io)?;
            }
        }
        std::fs::write(path, &pdf_bytes).map_err(KitError::Io)?;
    }

    let page_count = load_doc(&pdf_bytes)
        .map(|d| d.get_pages().len())
        .unwrap_or(0);
    let include_b64 = bool_param(params, &["include_base64", "return_base64"], out_path.is_none());

    let mut obj = serde_json::Map::new();
    obj.insert("mode".into(), json!(mode));
    obj.insert("format".into(), json!("pdf"));
    obj.insert("mime_type".into(), json!("application/pdf"));
    obj.insert("byte_size".into(), json!(pdf_bytes.len()));
    obj.insert("page_count".into(), json!(page_count));
    if let Some(p) = out_path {
        obj.insert("output_path".into(), json!(p));
    }
    if include_b64 {
        obj.insert("output_base64".into(), json!(B64.encode(&pdf_bytes)));
    }
    if let Value::Object(extra_map) = extra {
        for (k, v) in extra_map {
            obj.insert(k, v);
        }
    }
    Ok(Value::Object(obj))
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        // ---- Creation & Business Generators ----
        "images-to-pdf" => {
            let imgs = read_multi_bytes(&params)?;
            let fit_a4 = bool_param(&params, &["fit_a4", "a4"], true);
            let pdf = images_to_pdf_bytes(&imgs, fit_a4)?;
            finalize_pdf_output(mode, pdf, &params, json!({ "image_count": imgs.len() }))
        }
        "text-to-pdf" => {
            let text = str_param(&params, &["text", "content", "input_text"])
                .map(|s| s.to_string())
                .or_else(|| {
                    str_param(&params, &["input_path", "path"])
                        .and_then(|p| std::fs::read_to_string(p).ok())
                })
                .ok_or_else(|| {
                    KitError::InvalidInput("Missing 'text' or 'input_path' for text-to-pdf".into())
                })?;
            let title = str_param(&params, &["title"]);
            let font_size = f32_param(&params, &["font_size"], 11.0);
            let pdf = text_to_pdf_bytes(&text, title, font_size)?;
            finalize_pdf_output(mode, pdf, &params, json!({}))
        }
        "markdown-to-pdf" => {
            let md = str_param(&params, &["markdown", "text", "content"])
                .map(|s| s.to_string())
                .or_else(|| {
                    str_param(&params, &["input_path", "path"])
                        .and_then(|p| std::fs::read_to_string(p).ok())
                })
                .ok_or_else(|| {
                    KitError::InvalidInput(
                        "Missing 'markdown' or 'input_path' for markdown-to-pdf".into(),
                    )
                })?;
            let title = str_param(&params, &["title"]);
            let pdf = markdown_to_pdf_bytes(&md, title)?;
            finalize_pdf_output(mode, pdf, &params, json!({}))
        }
        "html-to-pdf" => {
            let html = str_param(&params, &["html", "text", "content"])
                .map(|s| s.to_string())
                .or_else(|| {
                    str_param(&params, &["input_path", "path"])
                        .and_then(|p| std::fs::read_to_string(p).ok())
                })
                .ok_or_else(|| {
                    KitError::InvalidInput("Missing 'html' or 'input_path' for html-to-pdf".into())
                })?;
            let title = str_param(&params, &["title"]);
            let pdf = html_to_pdf_bytes(&html, title)?;
            finalize_pdf_output(mode, pdf, &params, json!({}))
        }
        "docx-to-pdf" | "pptx-to-pdf" => {
            let path = str_param(&params, &["input_path", "path", "file_path"]).ok_or_else(|| {
                KitError::InvalidInput(format!("Missing 'input_path' for {mode}"))
            })?;
            let (pdf, converter) = external::office_to_pdf(Path::new(path))?;
            let note = match converter {
                "office2pdf" => Some("Converted offline with pure-Rust office2pdf (Typst engine). Install LibreOffice for pixel-exact Word/PowerPoint fidelity on complex layouts."),
                "native_office_renderer" => Some("Converted offline with rustyKit's fallback Office renderer (headings, lists, tables & images). Install LibreOffice for pixel-exact Word/PowerPoint fidelity."),
                _ => None,
            };
            finalize_pdf_output(
                mode,
                pdf,
                &params,
                json!({ "converter": converter, "note": note }),
            )
        }
        "invoice-generator"
        | "receipt-generator"
        | "quote-generator"
        | "purchase-order"
        | "proforma-invoice"
        | "bill-generator"
        | "expense-report"
        | "packing-slip"
        | "credit-note" => {
            let pdf = generate_business_pdf_bytes(mode, &params)?;
            finalize_pdf_output(mode, pdf, &params, json!({ "document_type": mode }))
        }

        // ---- Inspection & Viewer ----
        "pdf-inspector"
        | "pdf-size-analyzer"
        | "pdf-structure"
        | "pdf-page-counter"
        | "pdf-page-dimensions"
        | "pdf-version"
        | "pdf-fonts"
        | "pdf-attachments"
        | "pdf-color-space" => {
            let bytes = read_primary_bytes(&params)?;
            let inspection = inspect_pdf(&bytes)?;
            Ok(json!({
                "mode": mode,
                "inspection": inspection
            }))
        }
        "pdf-viewer" => {
            let bytes = read_primary_bytes(&params)?;
            let inspection = inspect_pdf(&bytes)?;
            let embedded_images = extract_embedded_images(&bytes, 16)?;
            let dpi = u64_param(&params, &["dpi"], 96) as u32;
            let rendered_pages = if bool_param(&params, &["render_pages"], false) {
                rasterize_pdf_pages(&bytes, inspection.page_count, "png", dpi, None).ok()
            } else {
                None
            };
            Ok(json!({
                "mode": mode,
                "inspection": inspection,
                "embedded_images": embedded_images,
                "rendered_pages": rendered_pages
            }))
        }
        "pdf-compare" => {
            let bytes_a = read_primary_bytes(&params)?;
            let insp_a = inspect_pdf(&bytes_a)?;
            let bytes_b = if let Some(p2) = str_param(&params, &["compare_path", "second_path"]) {
                Some(std::fs::read(p2).map_err(|e| {
                    KitError::InvalidInput(format!("Failed reading compare file '{p2}': {e}"))
                })?)
            } else if let Some(b2) = str_param(&params, &["compare_base64", "second_base64"]) {
                Some(decode_b64(b2)?)
            } else {
                None
            };

            if let Some(b) = bytes_b {
                let insp_b = inspect_pdf(&b)?;
                let page_diff = insp_b.page_count as isize - insp_a.page_count as isize;
                let byte_diff = insp_b.byte_size as isize - insp_a.byte_size as isize;
                let word_diff = insp_b.total_words as isize - insp_a.total_words as isize;
                Ok(json!({
                    "mode": mode,
                    "left": insp_a,
                    "right": insp_b,
                    "diff": {
                        "page_count_delta": page_diff,
                        "byte_size_delta": byte_diff,
                        "total_words_delta": word_diff,
                        "title_changed": insp_a.title != insp_b.title,
                        "author_changed": insp_a.author != insp_b.author,
                    }
                }))
            } else {
                Ok(json!({
                    "mode": mode,
                    "left": insp_a
                }))
            }
        }
        "pdf-studio" => {
            if let Some(action) =
                str_param(&params, &["action", "operation", "sub_mode"]).map(str::to_string)
            {
                if action != "pdf-studio" && SUPPORTED_MODES.contains(&action.as_str()) {
                    return execute(&action, params);
                }
            }
            let bytes = read_primary_bytes(&params)?;
            let inspection = inspect_pdf(&bytes)?;
            let embedded_images = extract_embedded_images(&bytes, 12)?;
            Ok(json!({
                "mode": mode,
                "inspection": inspection,
                "embedded_images": embedded_images
            }))
        }

        // ---- Page & Document Manipulation ----
        "pdf-merge" => {
            let inputs = read_multi_bytes(&params)?;
            let merged = merge_pdfs(&inputs)?;
            finalize_pdf_output(mode, merged, &params, json!({ "merged_files": inputs.len() }))
        }
        "pdf-interleave" => {
            let inputs = read_multi_bytes(&params)?;
            let out = interleave_pdfs(&inputs)?;
            finalize_pdf_output(mode, out, &params, json!({ "source_files": inputs.len() }))
        }
        "pdf-split" => {
            let bytes = read_primary_bytes(&params)?;
            let split_mode = str_param(&params, &["split_mode"]).unwrap_or("");
            let ranges_vec: Option<Vec<String>> = if split_mode == "every" || split_mode == "chunks" {
                None
            } else {
                params.get("ranges").and_then(|v| {
                    if let Some(arr) = v.as_array() {
                        let list: Vec<String> = arr
                            .iter()
                            .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                            .filter(|s| !s.is_empty())
                            .collect();
                        if list.is_empty() { None } else { Some(list) }
                    } else if let Some(s) = v.as_str() {
                        let list: Vec<String> = s
                            .split(',')
                            .map(|part| part.trim().to_string())
                            .filter(|part| !part.is_empty())
                            .collect();
                        if list.is_empty() { None } else { Some(list) }
                    } else {
                        None
                    }
                })
            };
            let pages_per_file = if split_mode == "every" {
                Some(1)
            } else if split_mode == "ranges" {
                None
            } else {
                params
                    .get("pages_per_file")
                    .or_else(|| params.get("chunk_size"))
                    .and_then(|v| v.as_u64())
                    .map(|n| n as usize)
            };
            let parts = split_pdf(&bytes, ranges_vec.as_deref(), pages_per_file)?;

            let out_dir = str_param(&params, &["output_dir"]).map(PathBuf::from);
            if let Some(ref dir) = out_dir {
                std::fs::create_dir_all(dir).map_err(KitError::Io)?;
            }

            let files: Vec<Value> = parts
                .into_par_iter()
                .map(|(name, part_bytes)| -> KitResult<Value> {
                    let count = load_doc(&part_bytes).map(|d| d.get_pages().len()).unwrap_or(0);
                    let saved = if let Some(ref dir) = out_dir {
                        let p = dir.join(&name);
                        std::fs::write(&p, &part_bytes).map_err(KitError::Io)?;
                        Some(p.to_string_lossy().to_string())
                    } else {
                        None
                    };
                    Ok(json!({
                        "filename": name,
                        "page_count": count,
                        "byte_size": part_bytes.len(),
                        "path": saved,
                        "base64": B64.encode(&part_bytes),
                    }))
                })
                .collect::<KitResult<_>>()?;

            Ok(json!({
                "mode": mode,
                "part_count": files.len(),
                "parts": files
            }))
        }
        "pdf-extract" => {
            let bytes = read_primary_bytes(&params)?;
            let doc = load_doc(&bytes)?;
            let total = doc.get_pages().len();
            let pages = parse_u32_list(&params, &["pages", "range", "page_range"], total)?;
            let out = select_pages_pdf(&bytes, &pages)?;
            finalize_pdf_output(mode, out, &params, json!({ "extracted_pages": pages }))
        }
        "pdf-delete-pages" => {
            let bytes = read_primary_bytes(&params)?;
            let doc = load_doc(&bytes)?;
            let all_pages: Vec<u32> = doc.get_pages().keys().copied().collect();
            let total = all_pages.len();
            let keep = if params.get("keep_pages").is_some() {
                parse_u32_list(&params, &["keep_pages"], total)?
            } else {
                let to_delete = parse_u32_list(&params, &["pages", "delete_pages", "range"], total)?;
                all_pages
                    .into_iter()
                    .filter(|p| !to_delete.contains(p))
                    .collect()
            };
            let out = select_pages_pdf(&bytes, &keep)?;
            finalize_pdf_output(mode, out, &params, json!({ "kept_pages": keep }))
        }
        "pdf-delete-blank" => {
            let bytes = read_primary_bytes(&params)?;
            let doc = load_doc(&bytes)?;
            let total = doc.get_pages().len();
            let keep_opt = if params.get("keep_pages").is_some() || params.get("pages").is_some() {
                Some(parse_u32_list(&params, &["keep_pages", "pages"], total)?)
            } else {
                None
            };
            let (out, removed) = delete_blank_pages_pdf(&bytes, keep_opt.as_deref())?;
            finalize_pdf_output(mode, out, &params, json!({ "removed_pages": removed }))
        }
        "pdf-reorder" | "pdf-organizer" => {
            let bytes = read_primary_bytes(&params)?;
            let doc = load_doc(&bytes)?;
            let total = doc.get_pages().len();
            let order = parse_u32_list(&params, &["order", "pages", "sequence"], total)?;
            let out = select_pages_pdf(&bytes, &order)?;
            finalize_pdf_output(mode, out, &params, json!({ "page_order": order }))
        }
        "pdf-rotate" => {
            let bytes = read_primary_bytes(&params)?;
            let degrees = params
                .get("degrees")
                .or_else(|| params.get("angle"))
                .or_else(|| params.get("rotate"))
                .and_then(|v| v.as_i64())
                .unwrap_or(90);
            let target_pages = if params.get("pages").is_some() {
                let total = load_doc(&bytes)?.get_pages().len();
                Some(parse_u32_list(&params, &["pages"], total)?)
            } else {
                None
            };
            let out = rotate_pages_pdf(&bytes, degrees, target_pages.as_deref())?;
            finalize_pdf_output(mode, out, &params, json!({ "degrees": degrees }))
        }
        "pdf-duplicate" => {
            let bytes = read_primary_bytes(&params)?;
            let doc = load_doc(&bytes)?;
            let copies = u64_param(&params, &["copies"], 2).clamp(2, 20) as usize;
            let mut order = Vec::new();
            for p in doc.get_pages().keys().copied() {
                for _ in 0..copies {
                    order.push(p);
                }
            }
            let out = select_pages_pdf(&bytes, &order)?;
            finalize_pdf_output(mode, out, &params, json!({ "copies": copies }))
        }
        "pdf-reverse" => {
            let bytes = read_primary_bytes(&params)?;
            let doc = load_doc(&bytes)?;
            let order: Vec<u32> = doc.get_pages().keys().copied().rev().collect();
            let out = select_pages_pdf(&bytes, &order)?;
            finalize_pdf_output(mode, out, &params, json!({}))
        }
        "pdf-extract-odd-even" => {
            let bytes = read_primary_bytes(&params)?;
            let doc = load_doc(&bytes)?;
            let parity = str_param(&params, &["parity", "selection", "which"]).unwrap_or("odd");
            let keep_even = parity.eq_ignore_ascii_case("even");
            let selected: Vec<u32> = doc
                .get_pages()
                .keys()
                .copied()
                .filter(|&p| if keep_even { p % 2 == 0 } else { p % 2 == 1 })
                .collect();
            let out = select_pages_pdf(&bytes, &selected)?;
            finalize_pdf_output(
                mode,
                out,
                &params,
                json!({ "parity": if keep_even { "even" } else { "odd" }, "extracted_pages": selected }),
            )
        }
        "pdf-remove-metadata" => {
            let bytes = read_primary_bytes(&params)?;
            let out = remove_metadata_pdf(&bytes)?;
            finalize_pdf_output(mode, out, &params, json!({ "metadata_cleared": true }))
        }
        "pdf-compress" => {
            let bytes = read_primary_bytes(&params)?;
            let level = str_param(&params, &["level", "compression", "preset"]).unwrap_or("recommended");
            let strip = bool_param(&params, &["strip_metadata", "remove_metadata"], false);
            let (out, images_optimized, already_optimized) =
                compress_pdf_with_level(&bytes, level, strip)?;
            let orig_size = bytes.len();
            let new_size = out.len();
            finalize_pdf_output(
                mode,
                out,
                &params,
                json!({
                    "level": level,
                    "original_bytes": orig_size,
                    "compressed_bytes": new_size,
                    "images_optimized": images_optimized,
                    "already_optimized": already_optimized,
                }),
            )
        }

        // ---- Geometry / Box Manipulation ----
        "pdf-crop" => {
            let bytes = read_primary_bytes(&params)?;
            let explicit_box = if let Some(arr) = params.get("box").and_then(|v| v.as_array()) {
                if arr.len() == 4 {
                    Some([
                        arr[0].as_f64().unwrap_or(0.0) as f32,
                        arr[1].as_f64().unwrap_or(0.0) as f32,
                        arr[2].as_f64().unwrap_or(A4_WIDTH as f64) as f32,
                        arr[3].as_f64().unwrap_or(A4_HEIGHT as f64) as f32,
                    ])
                } else {
                    None
                }
            } else {
                None
            };
            let uniform = f32_param(&params, &["margin", "crop"], 24.0);
            let left = f32_param(&params, &["left"], uniform);
            let bottom = f32_param(&params, &["bottom"], uniform);
            let right = f32_param(&params, &["right"], uniform);
            let top = f32_param(&params, &["top"], uniform);
            let out = crop_or_margin_pdf(&bytes, [-left, -bottom, -right, -top], explicit_box)?;
            finalize_pdf_output(mode, out, &params, json!({}))
        }
        "pdf-margins" => {
            let bytes = read_primary_bytes(&params)?;
            let uniform = f32_param(&params, &["margin", "padding"], 40.0);
            let left = f32_param(&params, &["left"], uniform);
            let bottom = f32_param(&params, &["bottom"], uniform);
            let right = f32_param(&params, &["right"], uniform);
            let top = f32_param(&params, &["top"], uniform);
            let out = crop_or_margin_pdf(&bytes, [left, bottom, right, top], None)?;
            finalize_pdf_output(mode, out, &params, json!({ "margin_pt": uniform }))
        }
        "pdf-resize" => {
            let bytes = read_primary_bytes(&params)?;
            let preset = str_param(&params, &["page_size", "size", "preset"]).unwrap_or("");
            let (w, h) = match preset.to_uppercase().as_str() {
                "A4" => (A4_WIDTH, A4_HEIGHT),
                "LETTER" => (612.0, 792.0),
                "LEGAL" => (612.0, 1008.0),
                "A3" => (841.89, 1190.55),
                "A5" => (419.53, 595.28),
                _ => (
                    f32_param(&params, &["width", "width_pt"], A4_WIDTH),
                    f32_param(&params, &["height", "height_pt"], A4_HEIGHT),
                ),
            };
            let out = resize_pdf_pages(&bytes, w, h)?;
            finalize_pdf_output(mode, out, &params, json!({ "width_pt": w, "height_pt": h }))
        }
        "pdf-n-up" => {
            let bytes = read_primary_bytes(&params)?;
            let n = u64_param(&params, &["n", "pages_per_sheet"], 2) as usize;
            let landscape = bool_param(&params, &["landscape"], n == 2 || n == 6);
            let out = n_up_pdf(&bytes, n, landscape)?;
            finalize_pdf_output(mode, out, &params, json!({ "n_up": n }))
        }
        "pdf-booklet" => {
            let bytes = read_primary_bytes(&params)?;
            let out = booklet_pdf(&bytes)?;
            finalize_pdf_output(mode, out, &params, json!({ "layout": "booklet_2up" }))
        }

        // ---- Stamping & Vector Content Streams ----
        "pdf-watermark" => {
            let bytes = read_primary_bytes(&params)?;
            let text = str_param(&params, &["text", "watermark"]).unwrap_or("CONFIDENTIAL");
            let font_size = f32_param(&params, &["font_size", "size"], 48.0);
            let out = watermark_pdf(&bytes, text, font_size)?;
            finalize_pdf_output(mode, out, &params, json!({ "watermark": text }))
        }
        "pdf-page-numbers" => {
            let bytes = read_primary_bytes(&params)?;
            let fmt = str_param(&params, &["format", "template"]);
            let start = u64_param(&params, &["start", "start_at"], 1) as usize;
            let out = page_numbers_pdf(&bytes, fmt, start)?;
            finalize_pdf_output(mode, out, &params, json!({}))
        }
        "pdf-header-footer" | "pdf-add-date" => {
            let bytes = read_primary_bytes(&params)?;
            let header = str_param(&params, &["header"]);
            let footer = str_param(&params, &["footer"]);
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            let date_owned = if mode == "pdf-add-date" {
                str_param(&params, &["date", "date_text"])
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string())
                    .or(Some(today))
            } else {
                str_param(&params, &["date", "date_text"])
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string())
            };
            let date = date_owned.as_deref();
            let out = header_footer_pdf(&bytes, header, footer, date)?;
            finalize_pdf_output(mode, out, &params, json!({}))
        }
        "pdf-bates" => {
            let bytes = read_primary_bytes(&params)?;
            let prefix = str_param(&params, &["prefix"]).unwrap_or("BATES-");
            let start = u64_param(&params, &["start", "start_number"], 1) as usize;
            let digits = u64_param(&params, &["digits", "pad"], 6) as usize;
            let date = str_param(&params, &["date"]);
            let out = bates_pdf(&bytes, prefix, start, digits, date)?;
            finalize_pdf_output(mode, out, &params, json!({ "prefix": prefix, "start": start }))
        }
        "pdf-annotate" => {
            let bytes = read_primary_bytes(&params)?;
            let text = str_param(&params, &["text", "note", "annotation"]).unwrap_or("Annotation");
            let page = params.get("page").and_then(|v| v.as_u64()).map(|p| p as usize);
            let x = params.get("x").and_then(|v| v.as_f64()).map(|v| v as f32);
            let y = params.get("y").and_then(|v| v.as_f64()).map(|v| v as f32);
            let out = annotate_or_sign_pdf(&bytes, text, page, x, y, false)?;
            finalize_pdf_output(mode, out, &params, json!({}))
        }
        "pdf-sign" => {
            let bytes = read_primary_bytes(&params)?;
            let text = str_param(&params, &["signature", "text", "name"]).unwrap_or("Signed");
            let page = params.get("page").and_then(|v| v.as_u64()).map(|p| p as usize);
            let x = params.get("x").and_then(|v| v.as_f64()).map(|v| v as f32);
            let y = params.get("y").and_then(|v| v.as_f64()).map(|v| v as f32);
            let out = annotate_or_sign_pdf(&bytes, text, page, x, y, true)?;
            finalize_pdf_output(mode, out, &params, json!({ "signature": text }))
        }
        "pdf-editor" => {
            let mut bytes = read_primary_bytes(&params)?;
            if let Some(deg) = params.get("rotate").and_then(|v| v.as_i64()) {
                bytes = rotate_pages_pdf(&bytes, deg, None)?;
            }
            if let Some(wm) = str_param(&params, &["watermark"]) {
                bytes = watermark_pdf(&bytes, wm, 44.0)?;
            }
            if str_param(&params, &["header", "footer", "date"]).is_some() {
                bytes = header_footer_pdf(
                    &bytes,
                    str_param(&params, &["header"]),
                    str_param(&params, &["footer"]),
                    str_param(&params, &["date"]),
                )?;
            }
            if let Some(sig) = str_param(&params, &["signature"]) {
                bytes = annotate_or_sign_pdf(&bytes, sig, None, None, None, true)?;
            }
            if let Some(note) = str_param(&params, &["text", "annotation", "note"]) {
                bytes = annotate_or_sign_pdf(&bytes, note, None, None, None, false)?;
            }
            if bool_param(&params, &["page_numbers"], false) {
                bytes = page_numbers_pdf(&bytes, None, 1)?;
            }
            finalize_pdf_output(mode, bytes, &params, json!({}))
        }

        // ---- Extraction FROM PDF ----
        "pdf-to-text" => {
            let bytes = read_primary_bytes(&params)?;
            let pages = extract_text_pages(&bytes)?;
            let full_text = pages
                .iter()
                .map(|(_, t)| t.as_str())
                .collect::<Vec<_>>()
                .join("\n\n");
            let total_words = full_text.split_whitespace().count();
            let total_chars = full_text.chars().count();
            let page_items: Vec<Value> = pages
                .iter()
                .map(|(p, t)| {
                    json!({
                        "page": p,
                        "text": t,
                        "words": t.split_whitespace().count(),
                        "chars": t.chars().count(),
                    })
                })
                .collect();
            Ok(json!({
                "mode": mode,
                "page_count": page_items.len(),
                "total_words": total_words,
                "total_chars": total_chars,
                "text": full_text,
                "pages": page_items,
            }))
        }
        "pdf-word-counter" => {
            let bytes = read_primary_bytes(&params)?;
            let pages = extract_text_pages(&bytes)?;
            let full_text = pages
                .iter()
                .map(|(_, t)| t.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let total_words = full_text.split_whitespace().count();
            let total_chars = full_text.chars().count();
            let non_ws_chars = full_text.chars().filter(|c| !c.is_whitespace()).count();
            let total_lines = full_text.lines().count();
            Ok(json!({
                "mode": mode,
                "page_count": pages.len(),
                "total_words": total_words,
                "total_chars": total_chars,
                "non_whitespace_chars": non_ws_chars,
                "total_lines": total_lines,
            }))
        }
        "pdf-to-markdown" => {
            let bytes = read_primary_bytes(&params)?;
            let pages = extract_text_pages(&bytes)?;
            let mut md = String::new();
            for (p, text) in &pages {
                md.push_str(&format!("## Page {p}\n\n{}\n\n", text.trim()));
            }
            Ok(json!({
                "mode": mode,
                "page_count": pages.len(),
                "markdown": md.trim_end(),
            }))
        }
        "pdf-to-html" => {
            let bytes = read_primary_bytes(&params)?;
            let pages = extract_text_pages(&bytes)?;
            let mut html = String::from("<!DOCTYPE html>\n<html>\n<body>\n");
            for (p, text) in &pages {
                html.push_str(&format!("  <section data-page=\"{p}\">\n    <h2>Page {p}</h2>\n"));
                for line in text.lines() {
                    let t = line.trim();
                    if !t.is_empty() {
                        html.push_str(&format!("    <p>{}</p>\n", html_escape(t)));
                    }
                }
                html.push_str("  </section>\n");
            }
            html.push_str("</body>\n</html>");
            Ok(json!({
                "mode": mode,
                "page_count": pages.len(),
                "html": html,
            }))
        }
        "pdf-to-excel" => {
            let bytes = read_primary_bytes(&params)?;
            let pages = extract_text_pages(&bytes)?;
            let fmt = str_param(&params, &["format", "delimiter"]).unwrap_or("csv");
            let delim = if fmt.eq_ignore_ascii_case("tsv") || fmt == "\t" {
                '\t'
            } else {
                ','
            };
            let csv = text_pages_to_csv(&pages, delim);
            if let Some(out_path) = str_param(&params, &["output_path", "out_path"]) {
                std::fs::write(out_path, csv.as_bytes()).map_err(KitError::Io)?;
            }
            Ok(json!({
                "mode": mode,
                "format": if delim == '\t' { "tsv" } else { "csv" },
                "page_count": pages.len(),
                "row_count": csv.lines().count(),
                "content": csv,
            }))
        }
        "pdf-images" => {
            let bytes = read_primary_bytes(&params)?;
            let limit = u64_param(&params, &["limit", "max_images"], 100) as usize;
            let images = extract_embedded_images(&bytes, limit)?;
            if let Some(dir) = str_param(&params, &["output_dir"]) {
                std::fs::create_dir_all(dir).map_err(KitError::Io)?;
                for (idx, img) in images.iter().enumerate() {
                    if let Ok(raw) = B64.decode(&img.base64) {
                        let p = Path::new(dir).join(format!("img_{:03}.{}", idx + 1, img.format));
                        let _ = std::fs::write(p, raw);
                    }
                }
            }
            Ok(json!({
                "mode": mode,
                "image_count": images.len(),
                "images": images,
            }))
        }

        // ---- Encryption / Decryption / Permissions via qpdf ----
        "pdf-protect" => {
            let bytes = read_primary_bytes(&params)?;
            let user_pw = str_param(&params, &["user_password", "password"]).unwrap_or("");
            let owner_pw =
                str_param(&params, &["owner_password", "password", "user_password"]).unwrap_or("");
            if user_pw.is_empty() && owner_pw.is_empty() {
                return Err(KitError::InvalidInput(
                    "Provide 'password' / 'user_password' or 'owner_password'".to_string(),
                ));
            }
            let allow_print = bool_param(&params, &["allow_print"], true);
            let allow_modify = bool_param(&params, &["allow_modify"], false);
            let allow_extract = bool_param(&params, &["allow_extract"], true);
            let out = external::run_qpdf_protect(
                &bytes,
                user_pw,
                owner_pw,
                allow_print,
                allow_modify,
                allow_extract,
            )?;
            finalize_pdf_output(mode, out, &params, json!({ "encrypted": true }))
        }
        "pdf-unlock" => {
            let bytes = read_primary_bytes(&params)?;
            let pw = str_param(&params, &["password", "user_password", "owner_password"]).unwrap_or("");
            let out = external::run_qpdf_unlock(&bytes, pw)?;
            finalize_pdf_output(mode, out, &params, json!({ "unlocked": true }))
        }
        "pdf-change-password" => {
            let bytes = read_primary_bytes(&params)?;
            let cur_pw = str_param(&params, &["current_password", "old_password", "password"]).unwrap_or("");
            let new_pw = str_param(&params, &["new_password", "new_user_password"]).ok_or_else(|| {
                KitError::InvalidInput("Missing 'new_password'".to_string())
            })?;
            let new_owner = str_param(&params, &["new_owner_password"]).unwrap_or(new_pw);
            let out = external::run_qpdf_change_password(&bytes, cur_pw, new_pw, new_owner)?;
            finalize_pdf_output(mode, out, &params, json!({ "password_changed": true }))
        }
        "pdf-restrict" => {
            let bytes = read_primary_bytes(&params)?;
            let owner_pw = str_param(&params, &["owner_password", "password"]).ok_or_else(|| {
                KitError::InvalidInput("Missing 'owner_password' or 'password'".to_string())
            })?;
            let user_pw = str_param(&params, &["user_password"]).unwrap_or("");
            let allow_print = bool_param(&params, &["allow_print"], false);
            let allow_modify = bool_param(&params, &["allow_modify"], false);
            let allow_extract = bool_param(&params, &["allow_extract"], false);
            let out = external::run_qpdf_protect(
                &bytes,
                user_pw,
                owner_pw,
                allow_print,
                allow_modify,
                allow_extract,
            )?;
            finalize_pdf_output(mode, out, &params, json!({ "restricted": true }))
        }

        // ---- Rasterization / Screenshot / Presentation / Flatten / Redact ----
        "pdf-to-images" | "pdf-to-png" | "pdf-to-jpg" | "pdf-to-webp" | "pdf-screenshot"
        | "pdf-presentation" => {
            let bytes = read_primary_bytes(&params)?;
            let doc = load_doc(&bytes)?;
            let page_count = doc.get_pages().len();
            let default_fmt = match mode {
                "pdf-to-jpg" => "jpg",
                "pdf-to-webp" => "webp",
                _ => "png",
            };
            let fmt = str_param(&params, &["format", "output_format"]).unwrap_or(default_fmt);
            let dpi = u64_param(&params, &["dpi"], 150) as u32;
            let out_dir = str_param(&params, &["output_dir"]).map(PathBuf::from);
            let pages = rasterize_pdf_pages(&bytes, page_count, fmt, dpi, out_dir.as_deref())?;
            Ok(json!({
                "mode": mode,
                "format": fmt,
                "page_count": pages.len(),
                "pages": pages,
            }))
        }
        "pdf-flatten" => {
            let bytes = read_primary_bytes(&params)?;
            let doc = load_doc(&bytes)?;
            let page_count = doc.get_pages().len();
            let dpi = u64_param(&params, &["dpi"], 150) as u32;
            let rendered = rasterize_pdf_pages(&bytes, page_count, "png", dpi, None)?;
            let imgs: Vec<Vec<u8>> = rendered
                .into_iter()
                .map(|r| B64.decode(&r.base64))
                .collect::<Result<_, _>>()
                .map_err(|e| KitError::ExecutionFailed(format!("Base64 decode error: {e}")))?;
            let flat_pdf = images_to_pdf_bytes(&imgs, false)?;
            finalize_pdf_output(mode, flat_pdf, &params, json!({ "flattened": true }))
        }
        "pdf-redact" => {
            let bytes = read_primary_bytes(&params)?;
            let mut regions = Vec::new();
            if let Some(arr) = params.get("regions").and_then(|v| v.as_array()) {
                for r in arr {
                    let page = r.get("page").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let x = r.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let y = r.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let w = r.get("width").and_then(|v| v.as_f64()).unwrap_or(100.0) as f32;
                    let h = r.get("height").and_then(|v| v.as_f64()).unwrap_or(20.0) as f32;
                    regions.push((page, x, y, w, h));
                }
            }
            let stamped = redact_vector_regions(&bytes, &regions)?;
            let vector_only = bool_param(&params, &["vector_only"], false);
            if vector_only {
                return finalize_pdf_output(
                    mode,
                    stamped,
                    &params,
                    json!({ "redacted_regions": regions.len(), "text_stripped": false }),
                );
            }
            let page_count = load_doc(&stamped)?.get_pages().len();
            let dpi = u64_param(&params, &["dpi"], 150) as u32;
            let rendered = rasterize_pdf_pages(&stamped, page_count, "png", dpi, None)?;
            let imgs: Vec<Vec<u8>> = rendered
                .into_iter()
                .map(|r| B64.decode(&r.base64))
                .collect::<Result<_, _>>()
                .map_err(|e| KitError::ExecutionFailed(format!("Base64 decode error: {e}")))?;
            let flat = images_to_pdf_bytes(&imgs, false)?;
            finalize_pdf_output(
                mode,
                flat,
                &params,
                json!({ "redacted_regions": regions.len(), "text_stripped": true }),
            )
        }

        other => Err(KitError::InvalidInput(format!(
            "Unknown engine-pdf mode: '{other}'"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    #[test]
    fn all_72_pdf_modes_registered() {
        assert_eq!(SUPPORTED_MODES.len(), 72);
    }

    #[test]
    fn text_markdown_html_to_pdf_and_extract_text() {
        let txt_res = execute(
            "text-to-pdf",
            json!({
                "title": "RustyKit Sample",
                "text": "Hello PDF World!\nSecond line of text for extraction verification."
            }),
        )
        .unwrap();
        let pdf_b64 = txt_res["output_base64"].as_str().unwrap();
        assert_eq!(txt_res["page_count"], 1);

        let extracted = execute("pdf-to-text", json!({ "input_base64": pdf_b64 })).unwrap();
        let text = extracted["text"].as_str().unwrap();
        assert!(text.contains("Hello PDF World!"));
        assert!(extracted["total_words"].as_u64().unwrap() >= 8);

        let wc = execute("pdf-word-counter", json!({ "input_base64": pdf_b64 })).unwrap();
        assert!(wc["total_words"].as_u64().unwrap() >= 8);

        let md_res = execute(
            "markdown-to-pdf",
            json!({ "markdown": "# Heading One\n\n- Bullet item\n\n> Quote block\n\n```\nlet x = 1;\n```" }),
        )
        .unwrap();
        assert!(md_res["byte_size"].as_u64().unwrap() > 500);

        let html_res = execute(
            "html-to-pdf",
            json!({ "html": "<h1>Title</h1><p>Paragraph &amp; entities</p><ul><li>One</li></ul>" }),
        )
        .unwrap();
        assert!(html_res["byte_size"].as_u64().unwrap() > 500);
    }

    #[test]
    fn business_pdf_generators_produce_valid_vector_pdfs() {
        let items = json!([
            { "name": "Consulting Hours", "description": "Architecture & Rust systems", "quantity": 10, "rate": 150.0 },
            { "name": "Hosting Setup", "quantity": 1, "rate": 250.0 }
        ]);
        for slug in [
            "invoice-generator",
            "receipt-generator",
            "quote-generator",
            "purchase-order",
            "proforma-invoice",
            "bill-generator",
            "expense-report",
            "packing-slip",
            "credit-note",
        ] {
            let res = execute(
                slug,
                json!({
                    "document_number": "DOC-2026-099",
                    "from_name": "Mindle Pvt Ltd",
                    "to_name": "Acme Corp",
                    "items": items,
                    "tax_rate": 18.0,
                    "discount": 50.0,
                    "notes": "Thank you for your business."
                }),
            )
            .unwrap();
            assert_eq!(res["page_count"], 1, "business doc {slug} failed");
            let extracted = execute(
                "pdf-to-text",
                json!({ "input_base64": res["output_base64"] }),
            )
            .unwrap();
            let txt = extracted["text"].as_str().unwrap();
            assert!(
                txt.contains("Mindle Pvt Ltd") && txt.contains("Consulting Hours"),
                "business doc {slug} missing expected vector text: {txt}"
            );
        }
    }

    #[test]
    fn merge_split_extract_reorder_rotate_reverse_duplicate_interleave() {
        let p1 = execute("text-to-pdf", json!({ "text": "Alpha Page One" })).unwrap()["output_base64"]
            .as_str()
            .unwrap()
            .to_string();
        let p2 = execute("text-to-pdf", json!({ "text": "Beta Page Two" })).unwrap()["output_base64"]
            .as_str()
            .unwrap()
            .to_string();

        // Merge
        let merged = execute("pdf-merge", json!({ "input_base64_list": [&p1, &p2] })).unwrap();
        assert_eq!(merged["page_count"], 2);
        let merged_b64 = merged["output_base64"].as_str().unwrap();

        // Split burst
        let split = execute("pdf-split", json!({ "input_base64": merged_b64 })).unwrap();
        assert_eq!(split["part_count"], 2);

        // Extract page 2
        let ext2 = execute("pdf-extract", json!({ "input_base64": merged_b64, "pages": [2] })).unwrap();
        assert_eq!(ext2["page_count"], 1);
        let ext2_txt = execute("pdf-to-text", json!({ "input_base64": ext2["output_base64"] })).unwrap();
        assert!(ext2_txt["text"].as_str().unwrap().contains("Beta Page Two"));

        // Reverse
        let rev = execute("pdf-reverse", json!({ "input_base64": merged_b64 })).unwrap();
        let rev_txt = execute("pdf-to-text", json!({ "input_base64": rev["output_base64"] })).unwrap();
        let p1_txt = rev_txt["pages"][0]["text"].as_str().unwrap();
        assert!(p1_txt.contains("Beta Page Two"));

        // Duplicate
        let dup = execute("pdf-duplicate", json!({ "input_base64": merged_b64 })).unwrap();
        assert_eq!(dup["page_count"], 4);

        // Odd/Even
        let even = execute("pdf-extract-odd-even", json!({ "input_base64": dup["output_base64"], "parity": "even" })).unwrap();
        assert_eq!(even["page_count"], 2);

        // Rotate
        let rot = execute("pdf-rotate", json!({ "input_base64": merged_b64, "degrees": 90 })).unwrap();
        let insp = execute("pdf-inspector", json!({ "input_base64": rot["output_base64"] })).unwrap();
        assert_eq!(insp["inspection"]["pages"][0]["rotation"], 90);

        // Interleave
        let inter = execute("pdf-interleave", json!({ "input_base64_list": [&p1, &p2] })).unwrap();
        assert_eq!(inter["page_count"], 2);
    }

    #[test]
    fn stamps_boxes_metadata_images_and_viewer() {
        // Create a tiny PNG image and convert to PDF, then extract images & inspect via pdf-viewer
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(32, 24, |x, y| {
            Rgb([(x * 7) as u8, (y * 10) as u8, 180])
        });
        let mut png_bytes = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png_bytes, image::ImageFormat::Png).unwrap();
        let img_b64 = B64.encode(png_bytes.into_inner());

        let img_pdf = execute("images-to-pdf", json!({ "images": [img_b64] })).unwrap();
        assert_eq!(img_pdf["page_count"], 1);
        let img_pdf_b64 = img_pdf["output_base64"].as_str().unwrap();

        let viewer = execute("pdf-viewer", json!({ "input_base64": img_pdf_b64 })).unwrap();
        assert_eq!(viewer["inspection"]["page_count"], 1);
        assert_eq!(viewer["embedded_images"].as_array().unwrap().len(), 1);

        let extracted_imgs = execute("pdf-images", json!({ "input_base64": img_pdf_b64 })).unwrap();
        assert_eq!(extracted_imgs["image_count"], 1);

        // Stamp watermark, page numbers, header/footer, bates, sign, margins, n-up
        let base_pdf = execute("text-to-pdf", json!({ "text": "Contract Clause A\nContract Clause B" })).unwrap();
        let b64 = base_pdf["output_base64"].as_str().unwrap();

        let wm = execute("pdf-watermark", json!({ "input_base64": b64, "text": "DRAFT" })).unwrap();
        let pn = execute("pdf-page-numbers", json!({ "input_base64": wm["output_base64"] })).unwrap();
        let hf = execute("pdf-header-footer", json!({ "input_base64": pn["output_base64"], "header": "Confidential", "footer": "Acme" })).unwrap();
        let bates = execute("pdf-bates", json!({ "input_base64": hf["output_base64"], "prefix": "LEG-" })).unwrap();
        let signed = execute("pdf-sign", json!({ "input_base64": bates["output_base64"], "signature": "Omkar Pujeri" })).unwrap();

        let txt = execute("pdf-to-text", json!({ "input_base64": signed["output_base64"] })).unwrap();
        let s = txt["text"].as_str().unwrap();
        assert!(s.contains("DRAFT") && s.contains("LEG-000001") && s.contains("Omkar Pujeri"));

        // Margins & Resize & N-up
        let marg = execute("pdf-margins", json!({ "input_base64": b64, "margin": 40.0 })).unwrap();
        let insp_m = execute("pdf-inspector", json!({ "input_base64": marg["output_base64"] })).unwrap();
        let w_m = insp_m["inspection"]["pages"][0]["width_pt"].as_f64().unwrap();
        assert!((w_m - (A4_WIDTH as f64 + 80.0)).abs() < 0.5);

        let nup = execute("pdf-n-up", json!({ "input_base64": b64, "n": 2 })).unwrap();
        assert_eq!(nup["page_count"], 1);

        // Remove metadata
        let clean = execute("pdf-remove-metadata", json!({ "input_base64": b64 })).unwrap();
        let insp_c = execute("pdf-inspector", json!({ "input_base64": clean["output_base64"] })).unwrap();
        assert!(insp_c["inspection"]["title"].is_null());

        // CSV / Excel extraction
        let tbl_pdf = execute("text-to-pdf", json!({ "text": "Name  Age  City\nAlice  30  Pune\nBob  25  NYC" })).unwrap();
        let csv = execute("pdf-to-excel", json!({ "input_base64": tbl_pdf["output_base64"] })).unwrap();
        assert!(csv["content"].as_str().unwrap().contains("Alice,30,Pune"));
    }

    #[test]
    fn compress_real_image_pdf_reduces_size_and_stays_valid() {
        // Build a real high-res image PDF (like a scanned doc or presentation export)
        let mut img = image::RgbImage::new(1200, 900);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgb([
                ((x * 255) / 1200) as u8,
                ((y * 255) / 900) as u8,
                (((x + y) / 4) % 256) as u8,
            ]);
        }
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .unwrap();

        let src_pdf = images_to_pdf_bytes(&[png_bytes.clone(), png_bytes], true).unwrap();
        let orig_len = src_pdf.len();
        assert!(orig_len > 20_000, "Expected realistic multi-page image PDF");

        let res = execute(
            "pdf-compress",
            json!({
                "input_base64": B64.encode(&src_pdf),
                "level": "extreme",
                "strip_metadata": false
            }),
        )
        .unwrap();

        let out_bytes = B64.decode(res["output_base64"].as_str().unwrap()).unwrap();
        assert!(out_bytes.starts_with(b"%PDF-"), "Must start with valid %PDF header");
        assert!(out_bytes.len() > 500, "Compressed PDF must NEVER be empty/wiped");
        assert!(
            out_bytes.len() < orig_len,
            "Extreme compression should shrink image-heavy PDF ({} vs {})",
            out_bytes.len(),
            orig_len
        );
        assert_eq!(res["page_count"], 2, "Must preserve all pages");
        assert!(res["images_optimized"].as_u64().unwrap() >= 1);

        // Reload with lopdf to guarantee structure is 100% valid
        let reloaded = load_doc(&out_bytes).unwrap();
        assert_eq!(reloaded.get_pages().len(), 2);
    }

    #[test]
    fn qpdf_protection_returns_clear_error_or_encrypts() {
        let base_pdf = execute("text-to-pdf", json!({ "text": "Secret Memo" })).unwrap();
        let b64 = base_pdf["output_base64"].as_str().unwrap();
        let res = execute("pdf-protect", json!({ "input_base64": b64, "password": "pass" }));
        if discover_qpdf().is_none() {
            assert!(matches!(res.unwrap_err(), KitError::ExternalToolMissing(_)));
        } else {
            assert!(res.is_ok());
        }
    }

    #[test]
    fn native_office_renderer_handles_headings_tables_bullets_and_images() {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let dir = tempfile::tempdir().unwrap();
        let mut png_bytes = Vec::new();
        let img = image::RgbImage::from_fn(32, 24, |x, y| {
            image::Rgb([(x * 7) as u8, (y * 10) as u8, 180])
        });
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .unwrap();

        // 1. Rich DOCX with heading, bold paragraph, bullet list, table, and embedded image
        let docx_path = dir.path().join("rich.docx");
        {
            let file = std::fs::File::create(&docx_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = SimpleFileOptions::default();

            zw.start_file("[Content_Types].xml", opts).unwrap();
            zw.write_all(b"<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"></Types>").unwrap();

            zw.start_file("word/_rels/document.xml.rels", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/></Relationships>"#).unwrap();

            zw.start_file("word/media/image1.png", opts).unwrap();
            zw.write_all(&png_bytes).unwrap();

            zw.start_file("word/document.xml", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>
                <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Quarterly Report</w:t></w:r></w:p>
                <w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Executive Summary &amp; Highlights</w:t></w:r></w:p>
                <w:p><w:pPr><w:numPr/></w:pPr><w:r><w:t>Offline pure-Rust rendering works cleanly</w:t></w:r></w:p>
                <w:tbl>
                    <w:tr><w:tc><w:p><w:r><w:t>Metric</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Value</w:t></w:r></w:p></w:tc></w:tr>
                    <w:tr><w:tc><w:p><w:r><w:t>Tools</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>547</w:t></w:r></w:p></w:tc></w:tr>
                </w:tbl>
                <w:p><w:r><w:drawing><a:blip r:embed="rId1"/></w:drawing></w:r></w:p>
            </w:body></w:document>"#).unwrap();
            zw.finish().unwrap();
        }

        let docx_pdf = crate::office::office_to_pdf_native(&docx_path).unwrap();
        assert!(docx_pdf.starts_with(b"%PDF-"));
        let docx_doc = load_doc(&docx_pdf).unwrap();
        assert_eq!(docx_doc.get_pages().len(), 1);
        let has_image_xobj = docx_doc.objects.values().any(|obj| {
            obj.as_stream()
                .ok()
                .and_then(|s| s.dict.get(b"Subtype").ok())
                .and_then(|v| v.as_name().ok())
                == Some(b"Image")
        });
        assert!(has_image_xobj, "DOCX PDF should embed image XObject");

        // 2. Two-slide PPTX with heading, bullet, table, and embedded image on slide 2
        let pptx_path = dir.path().join("deck.pptx");
        {
            let file = std::fs::File::create(&pptx_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = SimpleFileOptions::default();

            zw.start_file("ppt/presentation.xml", opts).unwrap();
            zw.write_all(b"<p:presentation/>").unwrap();

            zw.start_file("ppt/slides/slide1.xml", opts).unwrap();
            zw.write_all(br#"<p:sld><a:p><a:t>Intro Slide</a:t></a:p><a:p><a:t>Point one</a:t></a:p></p:sld>"#).unwrap();

            zw.start_file("ppt/slides/_rels/slide2.xml.rels", opts).unwrap();
            zw.write_all(br#"<Relationships><Relationship Id="rId1" Target="../media/pic1.png"/></Relationships>"#).unwrap();

            zw.start_file("ppt/media/pic1.png", opts).unwrap();
            zw.write_all(&png_bytes).unwrap();

            zw.start_file("ppt/slides/slide2.xml", opts).unwrap();
            zw.write_all(br#"<p:sld><a:p><a:t>Summary Slide</a:t></a:p><a:tbl><a:tr><a:tc><a:p><a:t>ColA</a:t></a:p></a:tc><a:tc><a:p><a:t>ColB</a:t></a:p></a:tc></a:tr></a:tbl><a:blip r:embed="rId1"/></p:sld>"#).unwrap();
            zw.finish().unwrap();
        }

        let pptx_pdf = crate::office::office_to_pdf_native(&pptx_path).unwrap();
        assert!(pptx_pdf.starts_with(b"%PDF-"));
        let pptx_doc = load_doc(&pptx_pdf).unwrap();
        assert_eq!(pptx_doc.get_pages().len(), 2, "PPTX should render 1 PDF page per slide");

        // Validate both PDFs with qpdf --check and rasterize via pdftoppm when available
        if let Some(qpdf_bin) = discover_qpdf() {
            for (name, pdf_bytes) in [("docx", &docx_pdf), ("pptx", &pptx_pdf)] {
                let pdf_path = dir.path().join(format!("{name}.pdf"));
                std::fs::write(&pdf_path, pdf_bytes).unwrap();
                let chk = std::process::Command::new(&qpdf_bin)
                    .args(["--check"])
                    .arg(&pdf_path)
                    .output()
                    .unwrap();
                assert!(
                    chk.status.success(),
                    "qpdf --check failed on {name} PDF: stdout={} stderr={}",
                    String::from_utf8_lossy(&chk.stdout),
                    String::from_utf8_lossy(&chk.stderr)
                );
            }
        }
        if let Ok(out_dir) = std::env::var("RUSTYKIT_OFFICE_CHECK_DIR") {
            let out_p = PathBuf::from(out_dir);
            std::fs::create_dir_all(&out_p).unwrap();
            std::fs::write(out_p.join("rich_docx.pdf"), &docx_pdf).unwrap();
            std::fs::write(out_p.join("deck_pptx.pdf"), &pptx_pdf).unwrap();
            if let Some(pdftoppm) = rustykit_core::find_binary("pdftoppm") {
                for name in ["rich_docx", "deck_pptx"] {
                    let st = std::process::Command::new(&pdftoppm)
                        .args(["-png", "-r", "120"])
                        .arg(out_p.join(format!("{name}.pdf")))
                        .arg(out_p.join(name))
                        .status()
                        .unwrap();
                    assert!(st.success(), "pdftoppm failed on {name}");
                }
            }
        }
    }

    #[test]
    fn office2pdf_converts_minimal_docx_and_pptx_offline() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let opts = zip::write::SimpleFileOptions::default();

        let docx_path = dir.path().join("sample.docx");
        {
            let f = std::fs::File::create(&docx_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("[Content_Types].xml", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).unwrap();
            zw.start_file("_rels/.rels", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).unwrap();
            zw.start_file("word/_rels/document.xml.rels", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#).unwrap();
            zw.start_file("word/document.xml", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Hello from office2pdf DOCX</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
            zw.finish().unwrap();
        }
        let docx_res = office2pdf::convert(&docx_path).expect("office2pdf should convert DOCX");
        assert!(docx_res.pdf.starts_with(b"%PDF-"));
        let docx_doc = load_doc(&docx_res.pdf).unwrap();
        assert!(!docx_doc.get_pages().is_empty());

        let pptx_path = dir.path().join("sample.pptx");
        {
            let f = std::fs::File::create(&pptx_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("[Content_Types].xml", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/slides/slide1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/></Types>"#).unwrap();
            zw.start_file("_rels/.rels", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#).unwrap();
            zw.start_file("ppt/presentation.xml", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:sldSz cx="9144000" cy="6858000"/><p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst></p:presentation>"#).unwrap();
            zw.start_file("ppt/_rels/presentation.xml.rels", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/></Relationships>"#).unwrap();
            zw.start_file("ppt/slides/slide1.xml", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="457200" y="274638"/><a:ext cx="8229600" cy="1143000"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Hello from office2pdf PPTX</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#).unwrap();
            zw.start_file("ppt/slides/_rels/slide1.xml.rels", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#).unwrap();
            zw.finish().unwrap();
        }
        let pptx_res = office2pdf::convert(&pptx_path).expect("office2pdf should convert PPTX");
        assert!(pptx_res.pdf.starts_with(b"%PDF-"));
        let pptx_doc = load_doc(&pptx_res.pdf).unwrap();
        assert_eq!(pptx_doc.get_pages().len(), 1);
    }
}
