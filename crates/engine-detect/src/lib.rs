use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use rustykit_core::{
    DetectionResult, InputKind, KitError, KitResult, SuggestedPipeline, ToolRegistry,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const STAGE1_LIMIT: usize = 8 * 1024;
const STAGE3_LIMIT: usize = 64 * 1024;

/// Inspect a local file on disk using the 3-stage smart detector.
pub fn detect_file(path: &Path) -> KitResult<DetectionResult> {
    if !path.exists() {
        return Err(KitError::InvalidInput(format!(
            "File does not exist: {}",
            path.display()
        )));
    }
    let meta = std::fs::metadata(path)?;
    if meta.is_dir() {
        return Err(KitError::InvalidInput(format!(
            "Path is a directory, not a file: {}",
            path.display()
        )));
    }

    let file = File::open(path)?;
    let byte_size = meta.len();
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut head = Vec::with_capacity(STAGE3_LIMIT.min(byte_size as usize));
    let mut buf = [0u8; 8192];

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        if head.len() < STAGE3_LIMIT {
            let take = (STAGE3_LIMIT - head.len()).min(n);
            head.extend_from_slice(&buf[..take]);
        }
    }

    let sha256 = hex::encode(hasher.finalize());
    let source_name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());

    detect_internal(
        source_name,
        Some(path.display().to_string()),
        byte_size,
        &head,
        sha256,
        || read_zip_entries_from_file(path),
    )
}

/// Inspect an in-memory byte slice using the 3-stage smart detector.
pub fn detect_bytes(name: &str, bytes: &[u8]) -> KitResult<DetectionResult> {
    let sha256 = hex::encode(Sha256::digest(bytes));
    let head = &bytes[..bytes.len().min(STAGE3_LIMIT)];
    detect_internal(
        name.to_string(),
        None,
        bytes.len() as u64,
        head,
        sha256,
        || read_zip_entries_from_slice(bytes),
    )
}

/// Inspect UTF-8 text directly using Stage 3 structural probes.
pub fn detect_text(name: &str, text: &str) -> KitResult<DetectionResult> {
    let bytes = text.as_bytes();
    let sha256 = hex::encode(Sha256::digest(bytes));
    let bounded = truncate_utf8(text, STAGE3_LIMIT);
    let (kind, mime, label, confidence, mut details) = probe_text_structure(bounded);
    details.push(format!("SHA-256: {sha256}"));

    Ok(build_result(
        name.to_string(),
        None,
        bytes.len() as u64,
        kind,
        mime,
        label,
        "stage3-text",
        confidence,
        format_magic_hex(bytes),
        details,
    ))
}

/// Execute a Detect engine mode (`file-inspector`, `file-type-detector`, `folder-inspector`).
pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        "file-inspector" | "file-type-detector" => execute_file_detect(&params),
        "folder-inspector" => execute_folder_inspector(&params),
        other => Err(KitError::UnsupportedFormat(format!(
            "Unsupported detect mode: {other}"
        ))),
    }
}

fn execute_file_detect(params: &Value) -> KitResult<Value> {
    if let Some(paths) = params.get("paths").and_then(|v| v.as_array()) {
        let mut results = Vec::with_capacity(paths.len());
        for p in paths {
            let path_str = p.as_str().ok_or_else(|| {
                KitError::InvalidInput("Each item in 'paths' must be a string".to_string())
            })?;
            let det = detect_file(Path::new(path_str))?;
            results.push(detection_to_json(&det)?);
        }
        return Ok(json!({
            "count": results.len(),
            "files": results,
        }));
    }

    if let Some(path_str) = params.get("path").and_then(|v| v.as_str()) {
        let det = detect_file(Path::new(path_str))?;
        return detection_to_json(&det);
    }

    if let Some(text) = params.get("text").and_then(|v| v.as_str()) {
        let name = params
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("input.txt");
        let det = detect_text(name, text)?;
        return detection_to_json(&det);
    }

    Err(KitError::InvalidInput(
        "Expected 'path', 'paths', or 'text' parameter".to_string(),
    ))
}

fn execute_folder_inspector(params: &Value) -> KitResult<Value> {
    let recursive = params
        .get("recursive")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let mut targets: Vec<PathBuf> = Vec::new();
    if let Some(path_str) = params.get("path").and_then(|v| v.as_str()) {
        targets.push(PathBuf::from(path_str));
    }
    if let Some(arr) = params.get("paths").and_then(|v| v.as_array()) {
        for item in arr {
            let s = item.as_str().ok_or_else(|| {
                KitError::InvalidInput("Each item in 'paths' must be a string".to_string())
            })?;
            targets.push(PathBuf::from(s));
        }
    }

    if targets.is_empty() {
        return Err(KitError::InvalidInput(
            "folder-inspector requires 'path' or 'paths'".to_string(),
        ));
    }

    let mut file_paths = Vec::new();
    for target in &targets {
        if !target.exists() {
            return Err(KitError::InvalidInput(format!(
                "Path does not exist: {}",
                target.display()
            )));
        }
        collect_files(target, recursive, &mut file_paths)?;
    }
    file_paths.sort();
    file_paths.dedup();

    let mut files = Vec::with_capacity(file_paths.len());
    let mut total_bytes: u64 = 0;
    let mut type_summary: BTreeMap<String, usize> = BTreeMap::new();

    for file_path in &file_paths {
        let det = detect_file(file_path)?;
        total_bytes += det.byte_size;
        *type_summary.entry(det.format_label.clone()).or_insert(0) += 1;
        files.push(detection_to_json(&det)?);
    }

    Ok(json!({
        "root": params.get("path").and_then(|v| v.as_str()),
        "file_count": files.len(),
        "total_bytes": total_bytes,
        "type_summary": type_summary,
        "files": files,
    }))
}

fn collect_files(path: &Path, recursive: bool, out: &mut Vec<PathBuf>) -> KitResult<()> {
    let meta = std::fs::metadata(path)?;
    if meta.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    if meta.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let child = entry.path();
            let child_meta = entry.metadata()?;
            if child_meta.is_file() {
                out.push(child);
            } else if child_meta.is_dir() && recursive {
                collect_files(&child, true, out)?;
            }
        }
    }
    Ok(())
}

fn detection_to_json(det: &DetectionResult) -> KitResult<Value> {
    let mut val = serde_json::to_value(det)
        .map_err(|e| KitError::ExecutionFailed(format!("Serialization error: {e}")))?;
    if let Some(sha) = det.details.iter().find_map(|d| d.strip_prefix("SHA-256: ")) {
        if let Some(obj) = val.as_object_mut() {
            obj.insert("sha256".to_string(), Value::String(sha.to_string()));
        }
    }
    Ok(val)
}

fn detect_internal<F>(
    source_name: String,
    path: Option<String>,
    byte_size: u64,
    head: &[u8],
    sha256: String,
    zip_entries_fn: F,
) -> KitResult<DetectionResult>
where
    F: FnOnce() -> Option<Vec<String>>,
{
    let magic_hex = format_magic_hex(head);
    let head_8k = &head[..head.len().min(STAGE1_LIMIT)];

    // Stage 1: Custom magic checks
    if let Some((kind, mime, label, confidence, mut details)) = stage1_custom_magic(head_8k) {
        details.push(format!("SHA-256: {sha256}"));
        return Ok(build_result(
            source_name,
            path,
            byte_size,
            kind,
            mime,
            label,
            "stage1-magic",
            confidence,
            magic_hex,
            details,
        ));
    }

    // Stage 2: ZIP container inspection
    if is_zip_magic(head_8k) {
        let entries = zip_entries_fn();
        let (kind, mime, label, confidence, mut details) = stage2_zip_container(entries);
        details.push(format!("SHA-256: {sha256}"));
        return Ok(build_result(
            source_name,
            path,
            byte_size,
            kind,
            mime,
            label,
            "stage2-zip-container",
            confidence,
            magic_hex,
            details,
        ));
    }

    // Stage 1b: `infer` magic byte inspection
    if let Some(info) = infer::get(head_8k) {
        // Defer text-based matches (like xml/html) to Stage 3 for deeper structural accuracy
        if info.matcher_type() != infer::MatcherType::Text {
            let mime = info.mime_type();
            if mime == "application/zip" {
                let entries = zip_entries_fn();
                let (kind, zip_mime, label, confidence, mut details) =
                    stage2_zip_container(entries);
                details.push(format!("SHA-256: {sha256}"));
                return Ok(build_result(
                    source_name,
                    path,
                    byte_size,
                    kind,
                    zip_mime,
                    label,
                    "stage2-zip-container",
                    confidence,
                    magic_hex,
                    details,
                ));
            }

            let kind = map_infer_kind(info.matcher_type(), mime);
            let label = format!("{} ({})", info.extension().to_uppercase(), mime);
            let details = vec![
                format!("Matched magic signature via infer (.{})", info.extension()),
                format!("SHA-256: {sha256}"),
            ];
            return Ok(build_result(
                source_name,
                path,
                byte_size,
                kind,
                mime,
                &label,
                "stage1-magic",
                0.96,
                magic_hex,
                details,
            ));
        }
    }

    // Stage 3: Bounded UTF-8 structural probe on first 64KB
    if let Some(text) = decode_bounded_utf8(head) {
        let (kind, mime, label, confidence, mut details) = probe_text_structure(text);
        details.push(format!("SHA-256: {sha256}"));
        return Ok(build_result(
            source_name,
            path,
            byte_size,
            kind,
            mime,
            label,
            "stage3-text",
            confidence,
            magic_hex,
            details,
        ));
    }

    // Fallback binary
    Ok(build_result(
        source_name,
        path,
        byte_size,
        InputKind::AnyFile,
        "application/octet-stream",
        "Binary Data",
        "stage1-magic",
        0.50,
        magic_hex,
        vec![
            "Unrecognized binary format".to_string(),
            format!("SHA-256: {sha256}"),
        ],
    ))
}

fn stage1_custom_magic(
    head: &[u8],
) -> Option<(InputKind, &'static str, &'static str, f32, Vec<String>)> {
    if head.starts_with(b"RKENC1") {
        return Some((
            InputKind::Encrypted,
            "application/x-rustykit-encrypted",
            "rustyKit Encrypted File (RKENC1)",
            1.0,
            vec!["Detected RKENC1 encrypted container header".to_string()],
        ));
    }
    if head.starts_with(b"%PDF") {
        return Some((
            InputKind::Pdf,
            "application/pdf",
            "PDF Document",
            0.99,
            vec!["Detected %PDF magic header".to_string()],
        ));
    }
    if head.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some((
            InputKind::Image,
            "image/png",
            "PNG Image",
            0.99,
            vec!["Detected PNG magic header".to_string()],
        ));
    }
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some((
            InputKind::Image,
            "image/jpeg",
            "JPEG Image",
            0.99,
            vec!["Detected JPEG SOI magic bytes".to_string()],
        ));
    }
    if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        return Some((
            InputKind::Image,
            "image/webp",
            "WebP Image",
            0.99,
            vec!["Detected RIFF/WEBP header".to_string()],
        ));
    }
    if head.len() >= 12
        && &head[4..8] == b"ftyp"
        && (&head[8..12] == b"avif" || &head[8..12] == b"avis")
    {
        return Some((
            InputKind::Image,
            "image/avif",
            "AVIF Image",
            0.99,
            vec!["Detected ISO BMFF ftypavif brand".to_string()],
        ));
    }

    // Custom Stage-1 UTF-8 prefix checks for SVG & DXF in first 8KB
    if let Some(text) = decode_bounded_utf8(head) {
        let trimmed = text.trim_start_matches('\u{FEFF}').trim_start();
        if looks_like_svg(trimmed) {
            return Some((
                InputKind::Svg,
                "image/svg+xml",
                "SVG Vector Image",
                0.98,
                vec!["Detected <svg root element in header".to_string()],
            ));
        }
        if looks_like_dxf(trimmed) {
            return Some((
                InputKind::Dxf,
                "application/dxf",
                "AutoCAD DXF Drawing",
                0.98,
                vec!["Detected DXF 0/SECTION header".to_string()],
            ));
        }
    }

    None
}

fn is_zip_magic(head: &[u8]) -> bool {
    head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06")
}

fn read_zip_entries_from_file(path: &Path) -> Option<Vec<String>> {
    let file = File::open(path).ok()?;
    let archive = zip::ZipArchive::new(BufReader::new(file)).ok()?;
    Some(archive.file_names().map(|s| s.to_string()).collect())
}

fn read_zip_entries_from_slice(bytes: &[u8]) -> Option<Vec<String>> {
    let cursor = std::io::Cursor::new(bytes);
    let archive = zip::ZipArchive::new(cursor).ok()?;
    Some(archive.file_names().map(|s| s.to_string()).collect())
}

fn stage2_zip_container(
    entries: Option<Vec<String>>,
) -> (InputKind, &'static str, &'static str, f32, Vec<String>) {
    let Some(names) = entries else {
        return (
            InputKind::Archive,
            "application/zip",
            "ZIP Archive",
            0.90,
            vec!["ZIP magic bytes detected (central directory unreadable)".to_string()],
        );
    };

    let count = names.len();
    let has_prefix = |prefix: &str| names.iter().any(|n| n.starts_with(prefix));
    let has_exact = |target: &str| names.iter().any(|n| n == target);

    if has_prefix("word/") {
        return (
            InputKind::Document,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "Microsoft Word Document (.docx)",
            0.99,
            vec![format!("ZIP container with word/ directory ({count} entries)")],
        );
    }
    if has_prefix("xl/") {
        return (
            InputKind::Spreadsheet,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "Microsoft Excel Spreadsheet (.xlsx)",
            0.99,
            vec![format!("ZIP container with xl/ directory ({count} entries)")],
        );
    }
    if has_prefix("ppt/") {
        return (
            InputKind::Document,
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "Microsoft PowerPoint Presentation (.pptx)",
            0.99,
            vec![format!("ZIP container with ppt/ directory ({count} entries)")],
        );
    }
    if has_exact("META-INF/container.xml") || has_exact("mimetype") {
        return (
            InputKind::Document,
            "application/epub+zip",
            "EPUB eBook (.epub)",
            0.98,
            vec![format!("ZIP container with EPUB metadata ({count} entries)")],
        );
    }
    if has_exact("AndroidManifest.xml") {
        return (
            InputKind::Archive,
            "application/vnd.android.package-archive",
            "Android Package (.apk)",
            0.99,
            vec![format!("ZIP container with AndroidManifest.xml ({count} entries)")],
        );
    }

    (
        InputKind::Archive,
        "application/zip",
        "ZIP Archive",
        0.97,
        vec![format!("Standard ZIP archive ({count} entries)")],
    )
}

fn map_infer_kind(matcher: infer::MatcherType, mime: &str) -> InputKind {
    match matcher {
        infer::MatcherType::Image => InputKind::Image,
        infer::MatcherType::Audio => InputKind::Audio,
        infer::MatcherType::Video => InputKind::Video,
        infer::MatcherType::Font => InputKind::Font,
        infer::MatcherType::Archive => InputKind::Archive,
        infer::MatcherType::Doc => {
            if mime == "application/pdf" {
                InputKind::Pdf
            } else if mime.contains("spreadsheet") || mime.contains("excel") {
                InputKind::Spreadsheet
            } else {
                InputKind::Document
            }
        }
        infer::MatcherType::Book => InputKind::Document,
        _ => InputKind::AnyFile,
    }
}

fn decode_bounded_utf8(bytes: &[u8]) -> Option<&str> {
    if bytes.is_empty() {
        return Some("");
    }
    if bytes.contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Some(s),
        Err(err) => {
            let valid = err.valid_up_to();
            // Only treat an incomplete UTF-8 sequence right at the 64KB boundary as valid text
            if bytes.len() >= STAGE3_LIMIT && bytes.len() - valid <= 3 {
                std::str::from_utf8(&bytes[..valid]).ok()
            } else {
                None
            }
        }
    }
}

fn truncate_utf8(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn probe_text_structure(
    raw: &str,
) -> (InputKind, &'static str, &'static str, f32, Vec<String>) {
    let text = raw.trim_start_matches('\u{FEFF}');
    let trimmed = text.trim();

    if trimmed.is_empty() {
        return (
            InputKind::Text,
            "text/plain",
            "Empty Text",
            0.80,
            vec!["Empty UTF-8 text input".to_string()],
        );
    }

    // 1. JSON / JSONL
    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && serde_json::from_str::<Value>(trimmed).is_ok()
    {
        return (
            InputKind::Json,
            "application/json",
            "JSON Data",
            0.98,
            vec!["Validated JSON structure".to_string()],
        );
    }
    if looks_like_jsonl(trimmed) {
        return (
            InputKind::Json,
            "application/x-ndjson",
            "JSON Lines (JSONL)",
            0.95,
            vec!["Multiple valid JSON lines detected".to_string()],
        );
    }

    // 2. SVG
    if looks_like_svg(trimmed) {
        return (
            InputKind::Svg,
            "image/svg+xml",
            "SVG Vector Image",
            0.97,
            vec!["Detected <svg markup".to_string()],
        );
    }

    // 3. HTML
    if looks_like_html(trimmed) {
        return (
            InputKind::Html,
            "text/html",
            "HTML Document",
            0.96,
            vec!["Detected HTML root structure".to_string()],
        );
    }

    // 4. XML
    if looks_like_xml(trimmed) {
        return (
            InputKind::Xml,
            "application/xml",
            "XML Document",
            0.94,
            vec!["Detected XML declaration or root tag".to_string()],
        );
    }

    // 5. DXF
    if looks_like_dxf(trimmed) {
        return (
            InputKind::Dxf,
            "application/dxf",
            "AutoCAD DXF Drawing",
            0.97,
            vec!["Detected DXF 0/SECTION structure".to_string()],
        );
    }

    // 6. JWT
    if looks_like_jwt(trimmed) {
        return (
            InputKind::Text,
            "application/jwt",
            "JSON Web Token (JWT)",
            0.95,
            vec!["Detected 3-segment base64url JWT token".to_string()],
        );
    }

    // 7. TSV / CSV
    if let Some(cols) = detect_delimited(trimmed, '\t') {
        return (
            InputKind::Tsv,
            "text/tab-separated-values",
            "TSV (Tab-Separated Values)",
            0.92,
            vec![format!("Consistent {cols}-column tab-delimited rows")],
        );
    }
    if let Some(cols) = detect_delimited(trimmed, ',') {
        return (
            InputKind::Csv,
            "text/csv",
            "CSV (Comma-Separated Values)",
            0.92,
            vec![format!("Consistent {cols}-column comma-delimited rows")],
        );
    }

    // 8. SQL
    if looks_like_sql(trimmed) {
        return (
            InputKind::Sql,
            "application/sql",
            "SQL Script",
            0.90,
            vec!["Detected SQL query/DDL keywords".to_string()],
        );
    }

    // 9. YAML
    if looks_like_yaml(trimmed) {
        return (
            InputKind::Yaml,
            "application/yaml",
            "YAML Document",
            0.88,
            vec!["Detected YAML document markers or key-value mapping".to_string()],
        );
    }

    // 10. Markdown
    if looks_like_markdown(trimmed) {
        return (
            InputKind::Markdown,
            "text/markdown",
            "Markdown Document",
            0.85,
            vec!["Detected Markdown formatting constructs".to_string()],
        );
    }

    // 11. Plain text
    let line_count = trimmed.lines().count();
    (
        InputKind::Text,
        "text/plain",
        "Plain Text",
        0.80,
        vec![format!("Valid UTF-8 text ({line_count} lines)")],
    )
}

fn looks_like_jsonl(trimmed: &str) -> bool {
    let lines: Vec<&str> = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(20)
        .collect();
    if lines.len() < 2 {
        return false;
    }
    lines.iter().all(|line| {
        (line.starts_with('{') || line.starts_with('['))
            && serde_json::from_str::<Value>(line).is_ok()
    })
}

fn looks_like_svg(trimmed: &str) -> bool {
    let lower = truncate_utf8(trimmed, 2048).to_ascii_lowercase();
    lower.starts_with("<svg")
        || ((lower.starts_with("<?xml") || lower.starts_with("<!doctype svg"))
            && lower.contains("<svg"))
}

fn looks_like_html(trimmed: &str) -> bool {
    let lower = truncate_utf8(trimmed, 1024).to_ascii_lowercase();
    lower.starts_with("<!doctype html")
        || lower.starts_with("<html")
        || (lower.contains("<html") && (lower.contains("<head") || lower.contains("<body")))
}

fn looks_like_xml(trimmed: &str) -> bool {
    let head = truncate_utf8(trimmed, 1024);
    let lower = head.to_ascii_lowercase();
    lower.starts_with("<?xml")
        || (trimmed.starts_with('<') && trimmed.contains("</") && !looks_like_html(trimmed))
}

fn looks_like_dxf(trimmed: &str) -> bool {
    let mut lines = trimmed.lines().map(str::trim);
    matches!((lines.next(), lines.next()), (Some("0"), Some("SECTION")))
}

fn looks_like_jwt(trimmed: &str) -> bool {
    if trimmed.contains(char::is_whitespace) {
        return false;
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty()) {
        return false;
    }
    let valid_b64url = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'=')
    };
    parts[0].starts_with("eyJ") && parts.iter().all(|p| valid_b64url(p))
}

fn detect_delimited(trimmed: &str, delim: char) -> Option<usize> {
    let lines: Vec<&str> = trimmed
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .take(25)
        .collect();
    if lines.len() < 2 {
        return None;
    }

    let first_cols = count_csv_columns(lines[0], delim);
    if first_cols < 2 {
        return None;
    }

    if lines[1..]
        .iter()
        .all(|line| count_csv_columns(line, delim) == first_cols)
    {
        Some(first_cols)
    } else {
        None
    }
}

fn count_csv_columns(line: &str, delim: char) -> usize {
    let mut count = 1usize;
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == delim && !in_quotes {
            count += 1;
        }
    }
    count
}

fn looks_like_sql(trimmed: &str) -> bool {
    let upper = truncate_utf8(trimmed, 1024).to_ascii_uppercase();
    let starts_sql = [
        "SELECT ",
        "INSERT INTO ",
        "UPDATE ",
        "DELETE FROM ",
        "CREATE TABLE ",
        "CREATE OR REPLACE ",
        "ALTER TABLE ",
        "DROP TABLE ",
        "WITH ",
    ]
    .iter()
    .any(|kw| upper.starts_with(kw));

    if starts_sql {
        return true;
    }

    (upper.contains("SELECT ") && upper.contains(" FROM "))
        || upper.contains("CREATE TABLE ")
        || upper.contains("INSERT INTO ")
}

fn looks_like_yaml(trimmed: &str) -> bool {
    if trimmed.starts_with("---\n") || trimmed.starts_with("---\r\n") {
        return true;
    }
    let mut kv_lines = 0usize;
    for line in trimmed.lines().take(30) {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if l.starts_with('{') || l.starts_with('<') {
            return false;
        }
        if let Some((key, _rest)) = l.split_once(':') {
            let key = key.trim_start_matches("- ").trim();
            if !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                kv_lines += 1;
            }
        }
    }
    kv_lines >= 2
}

fn looks_like_markdown(trimmed: &str) -> bool {
    let mut score = 0usize;
    for line in trimmed.lines().take(40) {
        let l = line.trim_start();
        if l.starts_with("# ") || l.starts_with("## ") || l.starts_with("### ") {
            score += 2;
        } else if l.starts_with("```") || l.starts_with("- [ ] ") || l.starts_with("- [x] ") {
            score += 2;
        } else if l.starts_with("> ") || l.starts_with("- ") || l.starts_with("* ") {
            score += 1;
        }
        if l.contains("](") || l.contains("**") {
            score += 1;
        }
    }
    score >= 2
}

fn format_magic_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take(16)
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[allow(clippy::too_many_arguments)]
fn build_result(
    source_name: String,
    path: Option<String>,
    byte_size: u64,
    detected_kind: InputKind,
    mime_type: &str,
    format_label: &str,
    stage: &str,
    confidence: f32,
    magic_hex: String,
    details: Vec<String>,
) -> DetectionResult {
    let mut suggested_tools = ToolRegistry::global().suggest_for_input(detected_kind, 12);
    let label_lower = format_label.to_lowercase();
    if label_lower.contains(".docx") || label_lower.contains(".doc") {
        suggested_tools.retain(|t| t.slug != "pptx-to-pdf");
    } else if label_lower.contains(".pptx") || label_lower.contains(".ppt") {
        suggested_tools.retain(|t| t.slug != "docx-to-pdf");
    } else if !label_lower.contains(".docx") && !label_lower.contains(".pptx") {
        suggested_tools.retain(|t| t.slug != "docx-to-pdf" && t.slug != "pptx-to-pdf");
    }
    suggested_tools.truncate(8);
    let suggested_pipelines = build_suggested_pipelines(detected_kind);

    DetectionResult {
        source_name,
        path,
        byte_size,
        detected_kind,
        mime_type: mime_type.to_string(),
        format_label: format_label.to_string(),
        stage: stage.to_string(),
        confidence,
        magic_hex,
        details,
        suggested_tools,
        suggested_pipelines,
    }
}

fn build_suggested_pipelines(kind: InputKind) -> Vec<SuggestedPipeline> {
    match kind {
        InputKind::Image => vec![
            SuggestedPipeline {
                id: "image-clean-resize-pdf".to_string(),
                title: "Strip EXIF -> Resize -> Merge to PDF".to_string(),
                description: "Remove sensitive metadata, resize dimensions, and package into a PDF.".to_string(),
                steps: vec![
                    "remove-metadata".to_string(),
                    "image-resize".to_string(),
                    "images-to-pdf".to_string(),
                ],
            },
            SuggestedPipeline {
                id: "image-optimize-convert".to_string(),
                title: "Strip EXIF -> Compress -> Convert".to_string(),
                description: "Strip metadata and optimize image size for web delivery.".to_string(),
                steps: vec![
                    "remove-metadata".to_string(),
                    "image-compress".to_string(),
                    "image-convert".to_string(),
                ],
            },
        ],
        InputKind::Svg => vec![SuggestedPipeline {
            id: "svg-optimize-png".to_string(),
            title: "Optimize SVG -> Export PNG".to_string(),
            description: "Clean SVG markup and rasterize to a crisp PNG image.".to_string(),
            steps: vec!["svg-optimizer".to_string(), "svg-to-png".to_string()],
        }],
        InputKind::Pdf => vec![SuggestedPipeline {
            id: "pdf-sanitize-compress".to_string(),
            title: "Remove Metadata -> Compress".to_string(),
            description: "Strip document metadata and reduce PDF file size.".to_string(),
            steps: vec![
                "pdf-remove-metadata".to_string(),
                "pdf-compress".to_string(),
            ],
        }],
        InputKind::Csv | InputKind::Tsv => vec![SuggestedPipeline {
            id: "csv-clean-json".to_string(),
            title: "Clean -> Convert to JSON".to_string(),
            description: "Normalize tabular rows and convert cleanly into JSON.".to_string(),
            steps: vec!["csv-cleaner".to_string(), "csv-to-json".to_string()],
        }],
        InputKind::Json => vec![SuggestedPipeline {
            id: "json-validate-csv".to_string(),
            title: "Validate -> Format -> Convert to CSV".to_string(),
            description: "Verify JSON syntax, pretty-print, and export tabular records.".to_string(),
            steps: vec![
                "json-validator".to_string(),
                "json-formatter".to_string(),
                "json-to-csv".to_string(),
            ],
        }],
        InputKind::Archive => vec![SuggestedPipeline {
            id: "archive-browse-extract".to_string(),
            title: "Browse -> Extract Archive".to_string(),
            description: "Inspect archive contents safely before extracting.".to_string(),
            steps: vec!["zip-browser".to_string(), "zip-tool".to_string()],
        }],
        InputKind::Dxf => vec![SuggestedPipeline {
            id: "dxf-preview-pdf".to_string(),
            title: "Inspect CAD -> Export PDF".to_string(),
            description: "Preview DXF layers and bounding box, then export to PDF.".to_string(),
            steps: vec!["dxf-viewer".to_string(), "dxf-to-pdf".to_string()],
        }],
        InputKind::Encrypted => vec![SuggestedPipeline {
            id: "decrypt-inspect".to_string(),
            title: "Decrypt -> Inspect File".to_string(),
            description: "Decrypt the RKENC1 payload and auto-detect the inner file.".to_string(),
            steps: vec!["decrypt-file".to_string(), "file-inspector".to_string()],
        }],
        InputKind::Markdown => vec![SuggestedPipeline {
            id: "md-html-pdf".to_string(),
            title: "Markdown -> HTML -> PDF".to_string(),
            description: "Render Markdown into styled HTML and export to PDF.".to_string(),
            steps: vec!["markdown-to-html".to_string(), "html-to-pdf".to_string()],
        }],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let buf = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(buf);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            writer.start_file(*name, opts).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn stage1_detects_magic_formats() {
        let pdf = detect_bytes("doc.bin", b"%PDF-1.7\n...").unwrap();
        assert_eq!(pdf.detected_kind, InputKind::Pdf);
        assert_eq!(pdf.mime_type, "application/pdf");
        assert_eq!(pdf.stage, "stage1-magic");
        assert!(!pdf.suggested_tools.is_empty());
        assert!(!pdf.suggested_pipelines.is_empty());

        let png = detect_bytes("img.bin", b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR").unwrap();
        assert_eq!(png.detected_kind, InputKind::Image);
        assert_eq!(png.mime_type, "image/png");
        assert!(!png.suggested_pipelines.is_empty());

        let jpg = detect_bytes("pic.bin", &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]).unwrap();
        assert_eq!(jpg.detected_kind, InputKind::Image);
        assert_eq!(jpg.mime_type, "image/jpeg");

        let webp = detect_bytes("w.bin", b"RIFF\x24\x00\x00\x00WEBPVP8 ").unwrap();
        assert_eq!(webp.detected_kind, InputKind::Image);
        assert_eq!(webp.mime_type, "image/webp");

        let avif = detect_bytes("a.bin", b"\x00\x00\x00\x1cftypavif\x00\x00\x00\x00").unwrap();
        assert_eq!(avif.detected_kind, InputKind::Image);
        assert_eq!(avif.mime_type, "image/avif");

        let rkenc = detect_bytes("secret.rk", b"RKENC1\x01\x00payload").unwrap();
        assert_eq!(rkenc.detected_kind, InputKind::Encrypted);
        assert_eq!(rkenc.mime_type, "application/x-rustykit-encrypted");

        let svg = detect_bytes("icon.dat", b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>").unwrap();
        assert_eq!(svg.detected_kind, InputKind::Svg);

        let dxf = detect_bytes("cad.dat", b"0\r\nSECTION\r\n2\r\nENTITIES\r\n0\r\nENDSEC\r\n0\r\nEOF\r\n").unwrap();
        assert_eq!(dxf.detected_kind, InputKind::Dxf);
    }

    #[test]
    fn stage2_distinguishes_zip_containers() {
        let docx = make_zip(&[("[Content_Types].xml", b"<Types/>"), ("word/document.xml", b"<w:document/>")]);
        let res = detect_bytes("report.bin", &docx).unwrap();
        assert_eq!(res.detected_kind, InputKind::Document);
        assert_eq!(res.stage, "stage2-zip-container");
        assert!(res.format_label.contains(".docx"));

        let xlsx = make_zip(&[("xl/workbook.xml", b"<workbook/>")]);
        let res = detect_bytes("sheet.bin", &xlsx).unwrap();
        assert_eq!(res.detected_kind, InputKind::Spreadsheet);
        assert!(res.format_label.contains(".xlsx"));

        let pptx = make_zip(&[("ppt/presentation.xml", b"<p:presentation/>")]);
        let res = detect_bytes("deck.bin", &pptx).unwrap();
        assert_eq!(res.detected_kind, InputKind::Document);
        assert!(res.format_label.contains(".pptx"));

        let epub = make_zip(&[("mimetype", b"application/epub+zip"), ("META-INF/container.xml", b"<container/>")]);
        let res = detect_bytes("book.bin", &epub).unwrap();
        assert_eq!(res.detected_kind, InputKind::Document);
        assert!(res.format_label.contains(".epub"));

        let apk = make_zip(&[("AndroidManifest.xml", b"manifest"), ("classes.dex", b"dex")]);
        let res = detect_bytes("app.bin", &apk).unwrap();
        assert_eq!(res.detected_kind, InputKind::Archive);
        assert!(res.format_label.contains(".apk"));

        let plain_zip = make_zip(&[("hello.txt", b"hello")]);
        let res = detect_bytes("archive.bin", &plain_zip).unwrap();
        assert_eq!(res.detected_kind, InputKind::Archive);
        assert_eq!(res.mime_type, "application/zip");
    }

    #[test]
    fn stage3_detects_structured_text_formats() {
        let json_res = detect_text("data.txt", r#"{"hello": "world", "n": 42}"#).unwrap();
        assert_eq!(json_res.detected_kind, InputKind::Json);
        assert_eq!(json_res.stage, "stage3-text");

        let jsonl_res = detect_text("log.txt", "{\"a\":1}\n{\"a\":2}\n").unwrap();
        assert_eq!(jsonl_res.detected_kind, InputKind::Json);
        assert_eq!(jsonl_res.mime_type, "application/x-ndjson");

        let csv_res = detect_text("table.txt", "name,age,city\n\"Ada, L\",36,London\nBob,29,NYC\n").unwrap();
        assert_eq!(csv_res.detected_kind, InputKind::Csv);
        assert!(!csv_res.suggested_pipelines.is_empty());

        let tsv_res = detect_text("table.tsv", "id\tname\n1\tAlice\n2\tBob\n").unwrap();
        assert_eq!(tsv_res.detected_kind, InputKind::Tsv);

        let xml_res = detect_text("cfg.txt", "<?xml version=\"1.0\"?><root><item>1</item></root>").unwrap();
        assert_eq!(xml_res.detected_kind, InputKind::Xml);

        let html_res = detect_text("page.txt", "<!DOCTYPE html><html><body><h1>Hi</h1></body></html>").unwrap();
        assert_eq!(html_res.detected_kind, InputKind::Html);

        let yaml_res = detect_text("cfg.yml", "name: rustykit\nversion: 1.0\n").unwrap();
        assert_eq!(yaml_res.detected_kind, InputKind::Yaml);

        let sql_res = detect_text("query.sql", "SELECT id, name FROM users WHERE active = 1;").unwrap();
        assert_eq!(sql_res.detected_kind, InputKind::Sql);

        let jwt_res = detect_text(
            "token.txt",
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U",
        )
        .unwrap();
        assert_eq!(jwt_res.mime_type, "application/jwt");

        let md_res = detect_text("readme.md", "# Title\n\n- [ ] task\n\nVisit [site](https://example.com)").unwrap();
        assert_eq!(md_res.detected_kind, InputKind::Markdown);

        let plain_res = detect_text("note.txt", "Just a plain sentence without special structure.").unwrap();
        assert_eq!(plain_res.detected_kind, InputKind::Text);
        assert_eq!(plain_res.mime_type, "text/plain");
    }

    #[test]
    fn detect_file_and_execute_modes_work() {
        let dir = tempfile::tempdir().unwrap();
        let p1 = dir.path().join("sample.json");
        let p2 = dir.path().join("sub").join("data.csv");
        std::fs::create_dir_all(p2.parent().unwrap()).unwrap();
        std::fs::write(&p1, br#"{"ok": true}"#).unwrap();
        std::fs::write(&p2, b"col1,col2\n1,2\n3,4\n").unwrap();

        let det = detect_file(&p1).unwrap();
        assert_eq!(det.detected_kind, InputKind::Json);
        assert_eq!(det.source_name, "sample.json");
        assert!(det.details.iter().any(|d| d.starts_with("SHA-256: ")));

        let single = execute("file-inspector", json!({ "path": p1.to_string_lossy() })).unwrap();
        assert_eq!(single["detected_kind"], "Json");
        assert!(single["sha256"].as_str().unwrap().len() == 64);

        let type_det = execute("file-type-detector", json!({ "path": p2.to_string_lossy() })).unwrap();
        assert_eq!(type_det["detected_kind"], "Csv");

        let folder = execute("folder-inspector", json!({ "path": dir.path().to_string_lossy() })).unwrap();
        assert_eq!(folder["file_count"], 2);
        assert_eq!(folder["files"].as_array().unwrap().len(), 2);
    }
}
