use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use image::ImageFormat;
use rustykit_core::{KitError, KitResult};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RasterizerKind {
    Pdftoppm,
    Mutool,
    Ghostscript,
    Sips,
}

#[derive(Debug, Clone, Serialize)]
pub struct RenderedPage {
    pub page: usize,
    pub format: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_size: usize,
    pub path: Option<String>,
    pub base64: String,
}

fn find_binary(name: &str) -> Option<PathBuf> {
    let bin_name = if cfg!(windows) && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let mut candidates = Vec::new();
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            candidates.push(dir.join(&bin_name));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(&home).join(".local/bin").join(&bin_name));
    }
    candidates.push(PathBuf::from("/opt/homebrew/bin").join(&bin_name));
    candidates.push(PathBuf::from("/usr/local/bin").join(&bin_name));
    candidates.push(PathBuf::from("/usr/bin").join(&bin_name));
    candidates.into_iter().find(|p| p.is_file())
}

pub fn discover_qpdf() -> Option<PathBuf> {
    find_binary("qpdf")
}

pub fn require_qpdf() -> KitResult<PathBuf> {
    discover_qpdf().ok_or_else(|| {
        KitError::ExternalToolMissing(
            "qpdf is required for PDF encryption/decryption; install via `brew install qpdf` or bundle qpdf sidecar".to_string(),
        )
    })
}

pub fn discover_rasterizer() -> Option<(RasterizerKind, PathBuf)> {
    if let Some(p) = find_binary("pdftoppm") {
        return Some((RasterizerKind::Pdftoppm, p));
    }
    if let Some(p) = find_binary("mutool") {
        return Some((RasterizerKind::Mutool, p));
    }
    if let Some(p) = find_binary("gs") {
        return Some((RasterizerKind::Ghostscript, p));
    }
    if let Some(p) = find_binary("sips") {
        return Some((RasterizerKind::Sips, p));
    }
    None
}

pub fn discover_soffice() -> Option<PathBuf> {
    if let Some(p) = find_binary("soffice").or_else(|| find_binary("libreoffice")) {
        return Some(p);
    }
    let mac_app = PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice");
    if mac_app.is_file() {
        return Some(mac_app);
    }
    None
}

pub fn run_qpdf_protect(
    input_pdf: &[u8],
    user_password: &str,
    owner_password: &str,
    allow_print: bool,
    allow_modify: bool,
    allow_extract: bool,
) -> KitResult<Vec<u8>> {
    if user_password.contains(['\n', '\r']) || owner_password.contains(['\n', '\r']) {
        return Err(KitError::InvalidInput(
            "PDF passwords cannot contain newline characters".to_string(),
        ));
    }
    let qpdf = require_qpdf()?;
    let in_tmp = tempfile::Builder::new().suffix(".pdf").tempfile()?;
    let out_tmp = tempfile::Builder::new().suffix(".pdf").tempfile()?;
    std::fs::write(in_tmp.path(), input_pdf)?;

    let print_flag = if allow_print { "full" } else { "none" };
    let modify_flag = if allow_modify { "all" } else { "none" };
    let extract_flag = if allow_extract { "y" } else { "n" };

    // Pass encryption arguments via stdin (`@-`) so passwords are never exposed in OS argv (`ps`).
    let mut child = Command::new(&qpdf)
        .arg("@-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| KitError::ExecutionFailed(format!("Failed running qpdf: {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        let arg_lines = [
            "--encrypt".to_string(),
            user_password.to_string(),
            owner_password.to_string(),
            "256".to_string(),
            format!("--print={print_flag}"),
            format!("--modify={modify_flag}"),
            format!("--extract={extract_flag}"),
            "--".to_string(),
            in_tmp.path().to_string_lossy().into_owned(),
            out_tmp.path().to_string_lossy().into_owned(),
        ];
        stdin
            .write_all(arg_lines.join("\n").as_bytes())
            .map_err(|e| KitError::ExecutionFailed(format!("Failed writing qpdf stdin: {e}")))?;
    }

    let out = child
        .wait_with_output()
        .map_err(|e| KitError::ExecutionFailed(format!("Failed waiting for qpdf: {e}")))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(KitError::ExecutionFailed(format!("qpdf failed: {stderr}")));
    }
    std::fs::read(out_tmp.path()).map_err(KitError::Io)
}

pub fn run_qpdf_unlock(input_pdf: &[u8], password: &str) -> KitResult<Vec<u8>> {
    let qpdf = require_qpdf()?;
    let in_tmp = tempfile::Builder::new().suffix(".pdf").tempfile()?;
    let out_tmp = tempfile::Builder::new().suffix(".pdf").tempfile()?;
    std::fs::write(in_tmp.path(), input_pdf)?;

    // Pass password via stdin (`--password-file=-`) so it is never exposed in OS argv (`ps`).
    let mut child = Command::new(&qpdf)
        .arg("--password-file=-")
        .arg("--decrypt")
        .arg("--")
        .arg(in_tmp.path())
        .arg(out_tmp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| KitError::ExecutionFailed(format!("Failed running qpdf: {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(password.as_bytes())
            .map_err(|e| KitError::ExecutionFailed(format!("Failed writing qpdf password: {e}")))?;
    }

    let out = child
        .wait_with_output()
        .map_err(|e| KitError::ExecutionFailed(format!("Failed waiting for qpdf: {e}")))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(KitError::ExecutionFailed(format!(
            "qpdf decrypt failed: {stderr}"
        )));
    }
    std::fs::read(out_tmp.path()).map_err(KitError::Io)
}

pub fn run_qpdf_change_password(
    input_pdf: &[u8],
    current_password: &str,
    new_user_password: &str,
    new_owner_password: &str,
) -> KitResult<Vec<u8>> {
    let unlocked = run_qpdf_unlock(input_pdf, current_password)?;
    run_qpdf_protect(
        &unlocked,
        new_user_password,
        new_owner_password,
        true,
        true,
        true,
    )
}

fn encode_image_bytes(png_bytes: &[u8], format: &str) -> KitResult<(Vec<u8>, u32, u32, &'static str)> {
    let img = image::load_from_memory(png_bytes)
        .map_err(|e| KitError::ExecutionFailed(format!("Failed decoding rasterized page: {e}")))?;
    let w = img.width();
    let h = img.height();

    let (img_fmt, mime) = match format {
        "jpg" | "jpeg" => (ImageFormat::Jpeg, "image/jpeg"),
        "webp" => (ImageFormat::WebP, "image/webp"),
        _ => return Ok((png_bytes.to_vec(), w, h, "image/png")),
    };

    let mut out = std::io::Cursor::new(Vec::new());
    if img_fmt == ImageFormat::Jpeg {
        let rgb = img.to_rgb8();
        rgb.write_to(&mut out, img_fmt).map_err(|e| {
            KitError::ExecutionFailed(format!("Failed encoding JPEG page: {e}"))
        })?;
    } else {
        img.write_to(&mut out, img_fmt).map_err(|e| {
            KitError::ExecutionFailed(format!("Failed encoding {format} page: {e}"))
        })?;
    }
    Ok((out.into_inner(), w, h, mime))
}

pub fn rasterize_pdf_pages(
    pdf_bytes: &[u8],
    page_count: usize,
    format: &str,
    dpi: u32,
    output_dir: Option<&Path>,
) -> KitResult<Vec<RenderedPage>> {
    let (kind, bin) = discover_rasterizer().ok_or_else(|| {
        KitError::ExternalToolMissing(
            "A PDF rasterizer (`pdftoppm`, `mutool`, or `gs`) is required to render PDF pages to images; install poppler (`brew install poppler`) or mupdf".to_string(),
        )
    })?;

    if kind == RasterizerKind::Sips && page_count > 1 {
        return Err(KitError::ExternalToolMissing(
            "macOS `sips` only renders single-page PDFs; install `pdftoppm` (`brew install poppler`) or `mutool` for multi-page PDF rasterization".to_string(),
        ));
    }

    let in_tmp = tempfile::Builder::new().suffix(".pdf").tempfile()?;
    std::fs::write(in_tmp.path(), pdf_bytes)?;

    let work_dir = tempfile::tempdir()?;
    let png_dir = work_dir.path();

    match kind {
        RasterizerKind::Pdftoppm => {
            let prefix = png_dir.join("page");
            let out = Command::new(&bin)
                .args(["-png", "-r", &dpi.clamp(36, 600).to_string()])
                .arg(in_tmp.path())
                .arg(&prefix)
                .output()
                .map_err(|e| KitError::ExecutionFailed(format!("Failed running pdftoppm: {e}")))?;
            if !out.status.success() {
                return Err(KitError::ExecutionFailed(format!(
                    "pdftoppm failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                )));
            }
        }
        RasterizerKind::Mutool => {
            let pattern = png_dir.join("page-%04d.png");
            let out = Command::new(&bin)
                .args(["draw", "-r", &dpi.clamp(36, 600).to_string(), "-o"])
                .arg(&pattern)
                .arg(in_tmp.path())
                .output()
                .map_err(|e| KitError::ExecutionFailed(format!("Failed running mutool: {e}")))?;
            if !out.status.success() {
                return Err(KitError::ExecutionFailed(format!(
                    "mutool failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                )));
            }
        }
        RasterizerKind::Ghostscript => {
            let pattern = png_dir.join("page-%04d.png");
            let out = Command::new(&bin)
                .args([
                    "-dSAFER",
                    "-dBATCH",
                    "-dNOPAUSE",
                    "-sDEVICE=png16m",
                    &format!("-r{}", dpi.clamp(36, 600)),
                    &format!("-sOutputFile={}", pattern.display()),
                ])
                .arg(in_tmp.path())
                .output()
                .map_err(|e| KitError::ExecutionFailed(format!("Failed running gs: {e}")))?;
            if !out.status.success() {
                return Err(KitError::ExecutionFailed(format!(
                    "gs failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                )));
            }
        }
        RasterizerKind::Sips => {
            let single = png_dir.join("page-0001.png");
            let out = Command::new(&bin)
                .args(["-s", "format", "png"])
                .arg(in_tmp.path())
                .arg("--out")
                .arg(&single)
                .output()
                .map_err(|e| KitError::ExecutionFailed(format!("Failed running sips: {e}")))?;
            if !out.status.success() || !single.is_file() {
                return Err(KitError::ExternalToolMissing(
                    "macOS `sips` could not rasterize this PDF; install `pdftoppm` (`brew install poppler`)".to_string(),
                ));
            }
        }
    }

    let mut png_files: Vec<PathBuf> = std::fs::read_dir(png_dir)?
        .filter_map(|e| e.ok().map(|d| d.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("png"))
        .collect();
    png_files.sort();

    if png_files.is_empty() {
        return Err(KitError::ExecutionFailed(
            "PDF rasterizer produced no output images".to_string(),
        ));
    }

    if let Some(dir) = output_dir {
        std::fs::create_dir_all(dir)?;
    }

    let norm_fmt = match format.to_lowercase().as_str() {
        "jpg" | "jpeg" => "jpg",
        "webp" => "webp",
        _ => "png",
    };

    let mut rendered = Vec::with_capacity(png_files.len());
    for (idx, png_path) in png_files.into_iter().enumerate() {
        let png_bytes = std::fs::read(&png_path)?;
        let (final_bytes, width, height, mime) = encode_image_bytes(&png_bytes, norm_fmt)?;
        let saved_path = if let Some(dir) = output_dir {
            let p = dir.join(format!("page_{:04}.{norm_fmt}", idx + 1));
            std::fs::write(&p, &final_bytes)?;
            Some(p.to_string_lossy().to_string())
        } else {
            None
        };
        rendered.push(RenderedPage {
            page: idx + 1,
            format: norm_fmt.to_string(),
            mime_type: mime.to_string(),
            width,
            height,
            byte_size: final_bytes.len(),
            path: saved_path,
            base64: B64.encode(&final_bytes),
        });
    }

    Ok(rendered)
}

fn decode_xml_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#10;", "\n")
        .replace("&#13;", "")
        .replace("&#9;", "\t")
}

fn extract_tag_runs(xml: &str, open_tag: &str, close_tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = xml;
    while let Some(start) = cursor.find(open_tag) {
        let after_open = &cursor[start + open_tag.len()..];
        let Some(gt) = after_open.find('>') else {
            break;
        };
        // Skip self-closing tags like <w:t/>
        if gt > 0 && after_open.as_bytes()[gt - 1] == b'/' {
            cursor = &after_open[gt + 1..];
            continue;
        }
        let body_start = &after_open[gt + 1..];
        let Some(end) = body_start.find(close_tag) else {
            break;
        };
        let raw = &body_start[..end];
        if !raw.is_empty() {
            out.push(decode_xml_entities(raw));
        }
        cursor = &body_start[end + close_tag.len()..];
    }
    out
}

fn extract_office_text(input_path: &Path) -> KitResult<String> {
    use std::io::Read;
    let file = std::fs::File::open(input_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| KitError::InvalidInput(format!("Not a valid Office ZIP container: {e}")))?;

    let ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let mut sections: Vec<String> = Vec::new();

    if ext == "pptx" || archive.by_name("ppt/presentation.xml").is_ok() {
        let mut slide_names: Vec<(usize, String)> = Vec::new();
        for i in 0..archive.len() {
            if let Ok(entry) = archive.by_index(i) {
                let name = entry.name().to_string();
                if let Some(rest) = name.strip_prefix("ppt/slides/slide") {
                    if let Some(num_str) = rest.strip_suffix(".xml") {
                        if let Ok(num) = num_str.parse::<usize>() {
                            slide_names.push((num, name));
                        }
                    }
                }
            }
        }
        slide_names.sort_by_key(|(n, _)| *n);
        for (num, name) in slide_names {
            if let Ok(mut entry) = archive.by_name(&name) {
                let mut xml = String::new();
                let _ = entry.read_to_string(&mut xml);
                let runs = extract_tag_runs(&xml, "<a:t", "</a:t>");
                if !runs.is_empty() {
                    sections.push(format!("Slide {num}\n{}", runs.join("\n")));
                }
            }
        }
    } else if let Ok(mut doc_xml) = archive.by_name("word/document.xml") {
        let mut xml = String::new();
        let _ = doc_xml.read_to_string(&mut xml);
        for para in xml.split("</w:p>") {
            let runs = extract_tag_runs(para, "<w:t", "</w:t>");
            let line = runs.join("").trim().to_string();
            if !line.is_empty() {
                sections.push(line);
            }
        }
    } else {
        return Err(KitError::UnsupportedFormat(
            "Only .docx and .pptx Office XML containers are supported without LibreOffice"
                .to_string(),
        ));
    }

    if sections.is_empty() {
        return Ok("(No extractable text found in document)".to_string());
    }
    Ok(sections.join("\n\n"))
}

/// Converts DOCX/PPTX to PDF. Uses LibreOffice (`soffice`) when available for full
/// visual fidelity, otherwise falls back to native pure-Rust XML text extraction → PDF.
/// Returns `(pdf_bytes, converter_used)`.
pub fn office_to_pdf(input_path: &Path) -> KitResult<(Vec<u8>, &'static str)> {
    if !input_path.is_file() {
        return Err(KitError::InvalidInput(format!(
            "Input office file does not exist: {}",
            input_path.display()
        )));
    }

    if let Some(soffice) = discover_soffice() {
        let out_dir = tempfile::tempdir()?;
        let out = Command::new(&soffice)
            .args(["--headless", "--convert-to", "pdf", "--outdir"])
            .arg(out_dir.path())
            .arg(input_path)
            .output()
            .map_err(|e| KitError::ExecutionFailed(format!("Failed running LibreOffice: {e}")))?;

        if !out.status.success() {
            return Err(KitError::ExecutionFailed(format!(
                "LibreOffice conversion failed: {}",
                String::from_utf8_lossy(&out.stderr)
            )));
        }

        let pdf_file = std::fs::read_dir(out_dir.path())?
            .filter_map(|e| e.ok().map(|d| d.path()))
            .find(|p| p.extension().and_then(|e| e.to_str()) == Some("pdf"))
            .ok_or_else(|| {
                KitError::ExecutionFailed("LibreOffice produced no PDF output".to_string())
            })?;

        let bytes = std::fs::read(pdf_file).map_err(KitError::Io)?;
        return Ok((bytes, "libreoffice"));
    }

    let extracted = extract_office_text(input_path)?;
    let title = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.replace('_', " "));
    let bytes = crate::builder::text_to_pdf_bytes(&extracted, title.as_deref(), 10.5)?;
    Ok((bytes, "native_text_fallback"))
}
