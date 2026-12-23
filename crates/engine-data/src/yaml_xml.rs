use std::io::Cursor;

use quick_xml::events::Event;
use quick_xml::{Reader, Writer};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::{get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "yaml-formatter" => yaml_formatter(params),
        "xml-formatter" => xml_formatter(params),
        "xml-validator" => xml_validator(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported YAML/XML mode: {mode}"
        ))),
    }
}

fn yaml_formatter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "yaml", "data", "text"])?;
    let docs: Vec<serde_yaml_ng::Value> = input
        .split("\n---")
        .filter(|part| !part.trim().is_empty())
        .map(|part| {
            let cleaned = part.strip_prefix("---").unwrap_or(part);
            serde_yaml_ng::from_str::<serde_yaml_ng::Value>(cleaned)
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| KitError::ParseError(format!("Invalid YAML: {e}")))?;

    if docs.is_empty() {
        return Ok(json!({ "output": "", "valid": true, "documents": 0 }));
    }

    let mut formatted_docs = Vec::with_capacity(docs.len());
    for doc in &docs {
        let s = serde_yaml_ng::to_string(doc)
            .map_err(|e| KitError::ExecutionFailed(format!("Failed to format YAML: {e}")))?;
        formatted_docs.push(s.trim_end().to_string());
    }
    let output = if formatted_docs.len() == 1 {
        formatted_docs.remove(0)
    } else {
        formatted_docs.join("\n---\n")
    };

    Ok(json!({
        "output": output,
        "valid": true,
        "documents": docs.len(),
    }))
}

fn xml_formatter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "xml", "data", "text"])?;
    let indent = get_usize(params, &["indent", "spaces"], 2);
    let mut reader = Reader::from_str(input);
    reader.config_mut().trim_text(true);

    let mut writer = if indent == 0 {
        Writer::new(Cursor::new(Vec::new()))
    } else {
        Writer::new_with_indent(Cursor::new(Vec::new()), b' ', indent)
    };

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Eof) => break,
            Ok(ev) => {
                writer
                    .write_event(ev)
                    .map_err(|e| KitError::ExecutionFailed(format!("XML write failed: {e}")))?;
            }
            Err(e) => {
                return Err(KitError::ParseError(format!(
                    "Invalid XML at byte position {}: {e}",
                    reader.error_position()
                )));
            }
        }
        buf.clear();
    }

    let result = writer.into_inner().into_inner();
    let output = String::from_utf8(result)
        .map_err(|e| KitError::ExecutionFailed(format!("UTF-8 error: {e}")))?;
    Ok(json!({
        "output": output,
        "valid": true,
        "bytes": output.len(),
    }))
}

fn xml_validator(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "xml", "data", "text"])?;
    let mut reader = Reader::from_str(input);
    let mut buf = Vec::new();
    let mut elements = 0usize;
    let mut root_tag: Option<String> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                elements += 1;
                if root_tag.is_none() {
                    root_tag = Some(String::from_utf8_lossy(e.name().as_ref()).to_string());
                }
            }
            Ok(Event::Empty(e)) => {
                elements += 1;
                if root_tag.is_none() {
                    root_tag = Some(String::from_utf8_lossy(e.name().as_ref()).to_string());
                }
            }
            Ok(_) => {}
            Err(e) => {
                let pos = reader.error_position() as usize;
                let prefix = &input[..pos.min(input.len())];
                let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
                let col = prefix
                    .rsplit('\n')
                    .next()
                    .map(|l| l.chars().count() + 1)
                    .unwrap_or(1);
                return Ok(json!({
                    "valid": false,
                    "error": e.to_string(),
                    "line": line,
                    "column": col,
                    "position": pos,
                }));
            }
        }
        buf.clear();
    }

    Ok(json!({
        "valid": elements > 0,
        "error": if elements > 0 { Value::Null } else { Value::String("No XML elements found".to_string()) },
        "root_tag": root_tag,
        "element_count": elements,
    }))
}
