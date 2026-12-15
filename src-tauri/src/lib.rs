use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rustykit_core::{
    DetectionResult, EngineId, KitError, KitResult, PipelineOutput, PipelineStep, ToolDefinition,
    ToolRegistry,
};
use serde::Deserialize;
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
            detect_path,
            detect_text,
            execute_tool,
            run_pipeline,
            save_base64_file,
            save_base64_files_to_dir,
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
}
