use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rustykit_core::{
    locate_binary, managed_bin_dir, BinarySource, DetectionResult, EngineId, KitError, KitResult,
    PipelineOutput, PipelineStep, ToolDefinition, ToolRegistry,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

pub fn dispatch_tool(slug: &str, params: Value) -> KitResult<Value> {
    let registry = ToolRegistry::global();
    let tool = registry
        .get(slug)
        .ok_or_else(|| KitError::InvalidInput(format!("Unknown tool slug: {slug}")))?;

    match tool.engine {
        EngineId::Detect => engine_detect::execute(&tool.mode, params),
        EngineId::Data => engine_data::execute(&tool.mode, params),
        EngineId::Dev => engine_dev::execute(&tool.mode, params),
        EngineId::Text => engine_text::execute(&tool.mode, params),
        EngineId::Crypto => engine_crypto::execute(&tool.mode, params),
        EngineId::Image => engine_image::execute(&tool.mode, params),
        EngineId::Pdf => engine_pdf::execute(&tool.mode, params),
        EngineId::Archive => engine_archive::execute(&tool.mode, params),
        EngineId::Barcodes => engine_barcodes::execute(&tool.mode, params),
        EngineId::Media => engine_media::execute(&tool.mode, params),
        EngineId::Calc => engine_calc::execute(&tool.mode, params),
        EngineId::Cad => engine_cad::execute(&tool.mode, params),
        EngineId::WebPlayground => Ok(json!({
            "mode": tool.mode,
            "interactive": true,
            "note": "Executed directly inside the interactive desktop studio canvas"
        })),
    }
}

pub fn execute_pipeline_sync(
    input_paths: Vec<String>,
    steps: Vec<PipelineStep>,
    output_dir: Option<String>,
) -> KitResult<PipelineOutput> {
    if steps.is_empty() {
        return Err(KitError::InvalidInput(
            "Pipeline requires at least one step".to_string(),
        ));
    }

    let out_base: PathBuf = match output_dir {
        Some(dir) if !dir.trim().is_empty() => PathBuf::from(dir),
        _ => std::env::temp_dir().join("rustykit-pipeline"),
    };
    std::fs::create_dir_all(&out_base)?;

    let mut current_paths = input_paths;
    let mut current_text: Option<String> = None;
    let mut step_logs = Vec::with_capacity(steps.len());

    for (idx, step) in steps.iter().enumerate() {
        let mut merged = match &step.params {
            Value::Object(map) => map.clone(),
            _ => Map::new(),
        };

        if !current_paths.is_empty() {
            merged
                .entry("paths".to_string())
                .or_insert_with(|| json!(current_paths));
            merged
                .entry("input_paths".to_string())
                .or_insert_with(|| json!(current_paths));
            if let Some(first) = current_paths.first() {
                merged
                    .entry("path".to_string())
                    .or_insert_with(|| json!(first));
                merged
                    .entry("input_path".to_string())
                    .or_insert_with(|| json!(first));
            }
        }
        if let Some(ref txt) = current_text {
            merged
                .entry("input".to_string())
                .or_insert_with(|| json!(txt));
            merged
                .entry("text".to_string())
                .or_insert_with(|| json!(txt));
        }

        let step_dir = out_base.join(format!("step-{:02}-{}", idx + 1, step.tool_slug));
        std::fs::create_dir_all(&step_dir)?;
        merged
            .entry("output_dir".to_string())
            .or_insert_with(|| json!(step_dir.to_string_lossy()));

        if !merged.contains_key("output_path") {
            let ext = infer_output_ext(&step.tool_slug, current_paths.first().map(String::as_str));
            let out_file = step_dir.join(format!("output.{ext}"));
            merged.insert(
                "output_path".to_string(),
                json!(out_file.to_string_lossy()),
            );
        }

        let result = dispatch_tool(&step.tool_slug, Value::Object(merged))?;

        let mut next_paths = Vec::new();
        if let Some(p) = result.get("output_path").and_then(Value::as_str) {
            if !p.is_empty() && Path::new(p).exists() {
                next_paths.push(p.to_string());
            }
        }
        if let Some(arr) = result.get("output_paths").and_then(Value::as_array) {
            for item in arr {
                if let Some(p) = item.as_str() {
                    if !p.is_empty() && Path::new(p).exists() {
                        next_paths.push(p.to_string());
                    }
                }
            }
        }
        if !next_paths.is_empty() {
            current_paths = next_paths;
        }
        if let Some(out_txt) = result
            .get("output")
            .or_else(|| result.get("text"))
            .or_else(|| result.get("content"))
            .and_then(Value::as_str)
        {
            current_text = Some(out_txt.to_string());
        }

        step_logs.push(format!(
            "Step {} ({}) completed -> {} output path(s)",
            idx + 1,
            step.tool_slug,
            current_paths.len()
        ));
    }

    Ok(PipelineOutput {
        summary: format!(
            "Completed {} pipeline step(s) with {} output file(s)",
            steps.len(),
            current_paths.len()
        ),
        output_paths: current_paths,
        step_logs,
    })
}

fn infer_output_ext(slug: &str, first_input: Option<&str>) -> &'static str {
    if slug.contains("pdf") {
        "pdf"
    } else if slug.contains("zip") {
        "zip"
    } else if slug.contains("gif") {
        "gif"
    } else if slug.contains("wav") || slug.contains("audio") {
        "wav"
    } else if slug.contains("webp") {
        "webp"
    } else if slug.contains("jpg") || slug.contains("jpeg") {
        "jpg"
    } else if slug.contains("png") {
        "png"
    } else if slug.contains("svg") {
        "svg"
    } else if let Some(p) = first_input {
        match Path::new(p)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref()
        {
            Some("png") => "png",
            Some("jpg") | Some("jpeg") => "jpg",
            Some("webp") => "webp",
            Some("pdf") => "pdf",
            Some("zip") => "zip",
            Some("wav") => "wav",
            Some("mp4") => "mp4",
            _ => "out",
        }
    } else {
        "out"
    }
}

#[derive(Debug, Clone, Serialize)]
struct RuntimeDepStatus {
    id: String,
    label: String,
    summary: String,
    available: bool,
    partial_fallback: bool,
    source: String,
    path: Option<String>,
    affected_tools: Vec<String>,
    install_mac: String,
    install_win: String,
}

#[derive(Debug, Clone, Serialize)]
struct RuntimeStatus {
    platform: String,
    managed_bin_dir: String,
    native_audio_decode: bool,
    native_office_pdf: bool,
    dependencies: Vec<RuntimeDepStatus>,
}

fn source_label(src: BinarySource) -> &'static str {
    match src {
        BinarySource::Override => "override",
        BinarySource::Bundled => "bundled",
        BinarySource::Managed => "managed",
        BinarySource::System => "system",
    }
}

fn build_runtime_status() -> RuntimeStatus {
    let dir = managed_bin_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let qpdf_lookup = locate_binary("qpdf");
    let raster_lookup = locate_binary("pdftoppm")
        .or_else(|| locate_binary("mutool"))
        .or_else(|| locate_binary("gs"))
        .or_else(|| locate_binary("sips"));
    let raster_is_sips_only = raster_lookup
        .as_ref()
        .map(|l| l.name == "sips")
        .unwrap_or(false);
    let ffmpeg_lookup = locate_binary("ffmpeg");
    let ffprobe_lookup = locate_binary("ffprobe");

    let deps = vec![
        RuntimeDepStatus {
            id: "qpdf".into(),
            label: "qpdf".into(),
            summary: "AES-256 PDF password protection, unlocking, and permission restrictions.".into(),
            available: qpdf_lookup.is_some(),
            partial_fallback: false,
            source: qpdf_lookup.as_ref().map(|l| source_label(l.source)).unwrap_or("missing").into(),
            path: qpdf_lookup.map(|l| l.path.to_string_lossy().into_owned()),
            affected_tools: vec![
                "pdf-protect".into(),
                "pdf-unlock".into(),
                "pdf-change-password".into(),
                "pdf-restrict".into(),
            ],
            install_mac: "brew install qpdf".into(),
            install_win: "winget install QPDF.QPDF".into(),
        },
        RuntimeDepStatus {
            id: "pdftoppm".into(),
            label: "PDF Rasterizer (Poppler / MuPDF)".into(),
            summary: if raster_is_sips_only {
                "macOS sips detected (single-page PDFs only). Install Poppler for multi-page rendering.".into()
            } else {
                "Multi-page PDF → PNG/JPG/WebP rendering, flatten, redact, and viewer thumbnails.".into()
            },
            available: raster_lookup.is_some() && !raster_is_sips_only,
            partial_fallback: raster_is_sips_only,
            source: raster_lookup.as_ref().map(|l| source_label(l.source)).unwrap_or("missing").into(),
            path: raster_lookup.map(|l| l.path.to_string_lossy().into_owned()),
            affected_tools: vec![
                "pdf-to-images".into(),
                "pdf-to-png".into(),
                "pdf-to-jpg".into(),
                "pdf-to-webp".into(),
                "pdf-screenshot".into(),
                "pdf-presentation".into(),
                "pdf-flatten".into(),
                "pdf-redact".into(),
                "pdf-viewer".into(),
            ],
            install_mac: "brew install poppler".into(),
            install_win: "choco install poppler".into(),
        },
        RuntimeDepStatus {
            id: "ffmpeg".into(),
            label: "FFmpeg".into(),
            summary: "Video tools and compressed audio encoding (MP3/M4A/AAC/OGG/FLAC). Audio DSP already decodes MP3/M4A/FLAC/OGG natively in Rust.".into(),
            available: ffmpeg_lookup.is_some(),
            partial_fallback: true,
            source: ffmpeg_lookup.as_ref().map(|l| source_label(l.source)).unwrap_or("missing").into(),
            path: ffmpeg_lookup.as_ref().map(|l| l.path.to_string_lossy().into_owned()),
            affected_tools: vec![
                "video-inspector".into(),
                "video-compress".into(),
                "video-resize".into(),
                "video-trim".into(),
                "mute-video".into(),
                "video-crop".into(),
                "video-rotate".into(),
                "video-speed".into(),
                "video-converter".into(),
                "extract-audio".into(),
                "video-to-gif".into(),
                "gif-maker-media".into(),
                "video-frames".into(),
                "video-thumbnails".into(),
                "audio-converter".into(),
            ],
            install_mac: "brew install ffmpeg".into(),
            install_win: "winget install Gyan.FFmpeg".into(),
        },
        RuntimeDepStatus {
            id: "ffprobe".into(),
            label: "FFprobe".into(),
            summary: "Fast structured video stream metadata inspection (falls back to ffmpeg stderr).".into(),
            available: ffprobe_lookup.is_some(),
            partial_fallback: ffmpeg_lookup.is_some(),
            source: ffprobe_lookup.as_ref().map(|l| source_label(l.source)).unwrap_or("missing").into(),
            path: ffprobe_lookup.map(|l| l.path.to_string_lossy().into_owned()),
            affected_tools: vec!["video-inspector".into()],
            install_mac: "brew install ffmpeg".into(),
            install_win: "winget install Gyan.FFmpeg".into(),
        },
    ];

    RuntimeStatus {
        platform: std::env::consts::OS.to_string(),
        managed_bin_dir: dir,
        native_audio_decode: true,
        native_office_pdf: true,
        dependencies: deps,
    }
}

#[tauri::command]
fn get_runtime_status() -> RuntimeStatus {
    build_runtime_status()
}

#[tauri::command]
async fn open_managed_bin_dir() -> Result<String, String> {
    let dir = managed_bin_dir().ok_or_else(|| "Could not determine user app-data directory".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed creating bin directory: {e}"))?;
    let path_str = dir.to_string_lossy().into_owned();
    reveal_in_folder(path_str.clone()).await?;
    Ok(path_str)
}

#[tauri::command]
async fn import_runtime_binary(dep_id: String, source_path: String) -> Result<RuntimeStatus, String> {
    let allowed = ["qpdf", "pdftoppm", "mutool", "gs", "ffmpeg", "ffprobe"];
    if !allowed.contains(&dep_id.as_str()) {
        return Err(format!("Unsupported runtime binary id: '{dep_id}'"));
    }
    let src = PathBuf::from(&source_path);
    if !src.is_file() {
        return Err(format!("Selected file does not exist: {source_path}"));
    }
    let dir = managed_bin_dir().ok_or_else(|| "Could not determine user app-data directory".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed creating bin directory: {e}"))?;

    let target_name = if cfg!(windows) && !dep_id.ends_with(".exe") {
        format!("{dep_id}.exe")
    } else {
        dep_id
    };
    let dest = dir.join(target_name);
    std::fs::copy(&src, &dest).map_err(|e| format!("Failed copying binary: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&dest).map_err(|e| e.to_string())?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&dest, perms).map_err(|e| e.to_string())?;
    }

    Ok(build_runtime_status())
}

#[tauri::command]
fn list_tools() -> Vec<ToolDefinition> {
    ToolRegistry::global().all().to_vec()
}

#[tauri::command]
async fn detect_path(path: String) -> Result<DetectionResult, String> {
    tauri::async_runtime::spawn_blocking(move || engine_detect::detect_file(Path::new(&path)))
        .await
        .map_err(|e| format!("Detection task failed: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn detect_text(name: String, text: String) -> Result<DetectionResult, String> {
    tauri::async_runtime::spawn_blocking(move || engine_detect::detect_text(&name, &text))
        .await
        .map_err(|e| format!("Detection task failed: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn execute_tool(slug: String, params: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || dispatch_tool(&slug, params))
        .await
        .map_err(|e| format!("Tool execution task failed: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn run_pipeline(
    input_paths: Vec<String>,
    steps: Vec<PipelineStep>,
    output_dir: Option<String>,
) -> Result<PipelineOutput, String> {
    tauri::async_runtime::spawn_blocking(move || {
        execute_pipeline_sync(input_paths, steps, output_dir)
    })
    .await
    .map_err(|e| format!("Pipeline task failed: {e}"))?
    .map_err(|e| e.to_string())
}

#[derive(Debug, Deserialize)]
struct NamedBase64File {
    filename: String,
    base64: String,
}

#[derive(Debug, Deserialize)]
struct NamedSourceFile {
    filename: String,
    source: String,
}

fn decode_b64_payload(raw: &str) -> Result<Vec<u8>, String> {
    let cleaned = raw
        .split_once(";base64,")
        .map(|(_, rest)| rest)
        .unwrap_or(raw)
        .trim();
    B64.decode(cleaned)
        .map_err(|e| format!("Invalid base64 payload: {e}"))
}

fn sanitize_filename(name: &str, fallback_idx: usize) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .trim();
    let cleaned: String = base
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | '\0' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        format!("output_{}.bin", fallback_idx + 1)
    } else {
        cleaned
    }
}

#[tauri::command]
async fn save_base64_file(path: String, base64_data: String) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = decode_b64_payload(&base64_data)?;
        let out_path = PathBuf::from(&path);
        if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&out_path, &bytes).map_err(|e| e.to_string())?;
        Ok(bytes.len() as u64)
    })
    .await
    .map_err(|e| format!("Save task failed: {e}"))?
}

#[tauri::command]
async fn save_base64_files_to_dir(
    dir: String,
    files: Vec<NamedBase64File>,
) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let out_dir = PathBuf::from(&dir);
        std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
        let mut saved = Vec::with_capacity(files.len());
        for (idx, f) in files.iter().enumerate() {
            let bytes = decode_b64_payload(&f.base64)?;
            let safe_name = sanitize_filename(&f.filename, idx);
            let target = out_dir.join(safe_name);
            std::fs::write(&target, &bytes).map_err(|e| e.to_string())?;
            saved.push(target.to_string_lossy().into_owned());
        }
        Ok(saved)
    })
    .await
    .map_err(|e| format!("Batch save task failed: {e}"))?
}

/// Copy an engine-produced temp/output file to a user-chosen destination
/// without round-tripping its bytes through base64 IPC.
#[tauri::command]
async fn save_file_from_path(source: String, dest: String) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(&source);
        if !src.is_file() {
            return Err(format!("Source file does not exist: {source}"));
        }
        let dst = PathBuf::from(&dest);
        if let Some(parent) = dst.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
        Ok(std::fs::metadata(&dst).map(|m| m.len()).unwrap_or(0))
    })
    .await
    .map_err(|e| format!("Save task failed: {e}"))?
}

#[tauri::command]
async fn save_files_from_paths_to_dir(
    dir: String,
    files: Vec<NamedSourceFile>,
) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let out_dir = PathBuf::from(&dir);
        std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
        let mut saved = Vec::with_capacity(files.len());
        for (idx, f) in files.iter().enumerate() {
            let src = PathBuf::from(&f.source);
            if !src.is_file() {
                return Err(format!("Source file does not exist: {}", f.source));
            }
            let safe_name = sanitize_filename(&f.filename, idx);
            let target = out_dir.join(safe_name);
            std::fs::copy(&src, &target).map_err(|e| e.to_string())?;
            saved.push(target.to_string_lossy().into_owned());
        }
        Ok(saved)
    })
    .await
    .map_err(|e| format!("Batch save task failed: {e}"))?
}

#[tauri::command]
async fn reveal_in_folder(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err(format!("Path does not exist: {path}"));
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        if target.is_dir() {
            cmd.arg(&target);
        } else {
            cmd.arg("-R").arg(&target);
        }
        cmd.status().map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("explorer");
        if target.is_dir() {
            cmd.arg(&target);
        } else {
            cmd.arg(format!("/select,{}", target.display()));
        }
        cmd.status().map_err(|e| e.to_string())?;
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let open_dir = if target.is_dir() {
            target.as_path()
        } else {
            target.parent().unwrap_or(target.as_path())
        };
        std::process::Command::new("xdg-open")
            .arg(open_dir)
            .status()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            list_tools,
            get_runtime_status,
            open_managed_bin_dir,
            import_runtime_binary,
            detect_path,
            detect_text,
            execute_tool,
            run_pipeline,
            save_base64_file,
            save_base64_files_to_dir,
            save_file_from_path,
            save_files_from_paths_to_dir,
            reveal_in_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running rustyKit Tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_routes_across_core_engines() {
        let json_out = dispatch_tool("json-formatter", json!({ "input": "{\"a\":1}" })).unwrap();
        assert!(json_out["output"].as_str().unwrap().contains("\"a\": 1"));

        let b64_out = dispatch_tool("base64", json!({ "input": "hello" })).unwrap();
        assert_eq!(b64_out["output"], "aGVsbG8=");

        let wc_out = dispatch_tool("word-counter", json!({ "input": "one two three" })).unwrap();
        assert_eq!(wc_out["words"], 3);

        let hash_out = dispatch_tool("hash-generator", json!({ "text": "rustykit" })).unwrap();
        assert!(hash_out.is_object());
    }

    #[test]
    fn pipeline_chains_text_tools() {
        let out = execute_pipeline_sync(
            vec![],
            vec![
                PipelineStep {
                    tool_slug: "base64".to_string(),
                    params: json!({ "input": "rustykit-pipeline" }),
                },
                PipelineStep {
                    tool_slug: "base64-decode".to_string(),
                    params: json!({}),
                },
            ],
            None,
        )
        .unwrap();
        assert_eq!(out.step_logs.len(), 2);
    }

    #[test]
    fn runtime_status_reports_native_upgrades_and_deps() {
        let status = build_runtime_status();
        assert!(status.native_audio_decode);
        assert!(status.native_office_pdf);
        assert!(!status.managed_bin_dir.is_empty());
        let ids: Vec<&str> = status.dependencies.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, vec!["qpdf", "pdftoppm", "ffmpeg", "ffprobe"]);
        for dep in &status.dependencies {
            assert!(!dep.affected_tools.is_empty());
            assert!(!dep.install_mac.is_empty());
            assert!(!dep.install_win.is_empty());
        }
    }

    #[test]
    fn import_runtime_binary_rejects_disallowed_ids_and_missing_files() {
        let res_bad = tauri::async_runtime::block_on(import_runtime_binary(
            "rm -rf".to_string(),
            "/tmp/nope".to_string(),
        ));
        assert!(res_bad.unwrap_err().contains("Unsupported runtime binary id"));

        let res_missing = tauri::async_runtime::block_on(import_runtime_binary(
            "qpdf".to_string(),
            "/tmp/definitely-does-not-exist-rustykit-bin".to_string(),
        ));
        assert!(res_missing.unwrap_err().contains("does not exist"));
    }
}
