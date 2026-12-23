use std::collections::{BTreeMap, BTreeSet};

use rustykit_core::{KitError, KitResult};
use serde_json::{json, Map, Value};

use crate::{get_bool, get_opt_str, get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "json-studio" => json_studio(params),
        "json-formatter" => json_formatter(params),
        "json-minifier" => json_minifier(params),
        "json-validator" => json_validator(params),
        "json-viewer" => json_viewer(params),
        "json-diff" => json_diff(params),
        "json-sort-keys" => json_sort_keys(params),
        "json-flatten" => json_flatten(params),
        "json-unflatten" => json_unflatten(params),
        "json-escape" => json_escape(params),
        "json-unescape" => json_unescape(params),
        "json-path" => json_path(params),
        "json-to-typescript" => json_to_typescript(params),
        "json-schema" => json_schema(params),
        "json-to-csv" => json_to_csv(params),
        "json-to-sql" => json_to_sql(params),
        "yaml-json" => yaml_json(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported JSON mode: {mode}"
        ))),
    }
}

fn parse_json_input(params: &Value) -> KitResult<Value> {
    if let Some(s) = get_opt_str(params, &["input", "json", "data", "text"]) {
        serde_json::from_str::<Value>(s).map_err(|e| {
            KitError::ParseError(format!(
                "Invalid JSON at line {}, column {}: {}",
                e.line(),
                e.column(),
                e
            ))
        })
    } else if let Some(v) = params.get("input").or_else(|| params.get("data")) {
        if !v.is_null() {
            return Ok(v.clone());
        }
        Err(KitError::InvalidInput("Missing JSON input".to_string()))
    } else {
        Err(KitError::InvalidInput("Missing JSON input".to_string()))
    }
}

fn format_with_indent(val: &Value, indent: usize) -> KitResult<String> {
    if indent == 0 {
        return serde_json::to_string(val).map_err(|e| KitError::ExecutionFailed(e.to_string()));
    }
    let indent_bytes = " ".repeat(indent).into_bytes();
    let mut buf = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(&indent_bytes);
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, formatter);
    serde::Serialize::serialize(val, &mut ser)
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    String::from_utf8(buf).map_err(|e| KitError::ExecutionFailed(e.to_string()))
}

fn json_studio(params: &Value) -> KitResult<Value> {
    let action = get_opt_str(params, &["action", "operation"]).unwrap_or("format");
    match action {
        "minify" => json_minifier(params),
        "validate" => json_validator(params),
        "view" | "tree" => json_viewer(params),
        "sort" | "sort_keys" => json_sort_keys(params),
        "flatten" => json_flatten(params),
        "unflatten" => json_unflatten(params),
        _ => {
            let val = parse_json_input(params)?;
            let indent = get_usize(params, &["indent", "spaces"], 2);
            let sort = get_bool(params, &["sort_keys", "sort"], false);
            let processed = if sort {
                sort_value_keys(&val, true)
            } else {
                val.clone()
            };
            let formatted = format_with_indent(&processed, indent)?;
            let minified = serde_json::to_string(&processed)
                .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
            let stats = compute_tree_stats(&processed);
            Ok(json!({
                "valid": true,
                "output": formatted,
                "minified": minified,
                "parsed": processed,
                "stats": stats,
            }))
        }
    }
}

fn json_formatter(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    let indent = get_usize(params, &["indent", "spaces"], 2);
    let formatted = format_with_indent(&val, indent)?;
    Ok(json!({
        "output": formatted,
        "valid": true,
        "bytes": formatted.len(),
    }))
}

fn json_minifier(params: &Value) -> KitResult<Value> {
    let raw = get_opt_str(params, &["input", "json", "data", "text"]);
    let val = parse_json_input(params)?;
    let minified =
        serde_json::to_string(&val).map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    let original_bytes = raw.map(|s| s.len()).unwrap_or(minified.len());
    let saved = original_bytes.saturating_sub(minified.len());
    Ok(json!({
        "output": minified,
        "original_bytes": original_bytes,
        "minified_bytes": minified.len(),
        "saved_bytes": saved,
    }))
}

fn json_validator(params: &Value) -> KitResult<Value> {
    let raw = get_str(params, &["input", "json", "data", "text"])?;
    match serde_json::from_str::<Value>(raw) {
        Ok(val) => {
            let stats = compute_tree_stats(&val);
            Ok(json!({
                "valid": true,
                "error": Value::Null,
                "line": Value::Null,
                "column": Value::Null,
                "root_type": value_type_name(&val),
                "stats": stats,
            }))
        }
        Err(e) => Ok(json!({
            "valid": false,
            "error": e.to_string(),
            "line": e.line(),
            "column": e.column(),
        })),
    }
}

fn value_type_name(val: &Value) -> &'static str {
    match val {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[derive(Default)]
struct TreeStats {
    nodes: usize,
    objects: usize,
    arrays: usize,
    keys: usize,
    primitives: usize,
    max_depth: usize,
}

fn walk_stats(val: &Value, depth: usize, stats: &mut TreeStats) {
    stats.nodes += 1;
    if depth > stats.max_depth {
        stats.max_depth = depth;
    }
    match val {
        Value::Object(map) => {
            stats.objects += 1;
            stats.keys += map.len();
            for v in map.values() {
                walk_stats(v, depth + 1, stats);
            }
        }
        Value::Array(arr) => {
            stats.arrays += 1;
            for v in arr {
                walk_stats(v, depth + 1, stats);
            }
        }
        _ => {
            stats.primitives += 1;
        }
    }
}

fn compute_tree_stats(val: &Value) -> Value {
    let mut stats = TreeStats::default();
    walk_stats(val, 1, &mut stats);
    json!({
        "nodes": stats.nodes,
        "objects": stats.objects,
        "arrays": stats.arrays,
        "keys": stats.keys,
        "primitives": stats.primitives,
        "max_depth": stats.max_depth,
    })
}

fn json_viewer(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    let stats = compute_tree_stats(&val);
    Ok(json!({
        "parsed": val,
        "root_type": value_type_name(&val),
        "stats": stats,
    }))
}

#[derive(Debug, Clone)]
struct DiffEntry {
    path: String,
    kind: &'static str,
    left: Value,
    right: Value,
}

fn diff_values(left: &Value, right: &Value, path: &str, out: &mut Vec<DiffEntry>) {
    if left == right {
        return;
    }
    match (left, right) {
        (Value::Object(lmap), Value::Object(rmap)) => {
            let mut all_keys = BTreeSet::new();
            for k in lmap.keys() {
                all_keys.insert(k);
            }
            for k in rmap.keys() {
                all_keys.insert(k);
            }
            for k in all_keys {
                let child_path = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match (lmap.get(k), rmap.get(k)) {
                    (Some(lv), Some(rv)) => diff_values(lv, rv, &child_path, out),
                    (Some(lv), None) => out.push(DiffEntry {
                        path: child_path,
                        kind: "removed",
                        left: lv.clone(),
                        right: Value::Null,
                    }),
                    (None, Some(rv)) => out.push(DiffEntry {
                        path: child_path,
                        kind: "added",
                        left: Value::Null,
                        right: rv.clone(),
                    }),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(larr), Value::Array(rarr)) => {
            let max_len = larr.len().max(rarr.len());
            for i in 0..max_len {
                let child_path = format!("{path}[{i}]");
                match (larr.get(i), rarr.get(i)) {
                    (Some(lv), Some(rv)) => diff_values(lv, rv, &child_path, out),
                    (Some(lv), None) => out.push(DiffEntry {
                        path: child_path,
                        kind: "removed",
                        left: lv.clone(),
                        right: Value::Null,
                    }),
                    (None, Some(rv)) => out.push(DiffEntry {
                        path: child_path,
                        kind: "added",
                        left: Value::Null,
                        right: rv.clone(),
                    }),
                    (None, None) => {}
                }
            }
        }
        _ => out.push(DiffEntry {
            path: if path.is_empty() {
                "$".to_string()
            } else {
                path.to_string()
            },
            kind: "changed",
            left: left.clone(),
            right: right.clone(),
        }),
    }
}

fn json_diff(params: &Value) -> KitResult<Value> {
    let left_raw = get_str(params, &["input", "left", "a"])?;
    let right_raw = get_str(params, &["compare_to", "right", "b", "target"])?;
    let left: Value = serde_json::from_str(left_raw)
        .map_err(|e| KitError::ParseError(format!("Invalid left JSON: {e}")))?;
    let right: Value = serde_json::from_str(right_raw)
        .map_err(|e| KitError::ParseError(format!("Invalid compare_to JSON: {e}")))?;

    let mut diffs = Vec::new();
    diff_values(&left, &right, "", &mut diffs);

    let added = diffs.iter().filter(|d| d.kind == "added").count();
    let removed = diffs.iter().filter(|d| d.kind == "removed").count();
    let changed = diffs.iter().filter(|d| d.kind == "changed").count();

    let entries: Vec<Value> = diffs
        .into_iter()
        .map(|d| {
            json!({
                "path": d.path,
                "kind": d.kind,
                "left": d.left,
                "right": d.right,
            })
        })
        .collect();

    Ok(json!({
        "equal": entries.is_empty(),
        "total_differences": entries.len(),
        "added": added,
        "removed": removed,
        "changed": changed,
        "differences": entries,
    }))
}

fn sort_value_keys(val: &Value, ascending: bool) -> Value {
    match val {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            if ascending {
                keys.sort();
            } else {
                keys.sort_by(|a, b| b.cmp(a));
            }
            let mut out = Map::new();
            for k in keys {
                out.insert(k.clone(), sort_value_keys(&map[k], ascending));
            }
            Value::Object(out)
        }
        Value::Array(arr) => {
            Value::Array(arr.iter().map(|v| sort_value_keys(v, ascending)).collect())
        }
        other => other.clone(),
    }
}

fn json_sort_keys(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    let order = get_opt_str(params, &["order", "direction"]).unwrap_or("asc");
    let ascending = !order.eq_ignore_ascii_case("desc") && !order.eq_ignore_ascii_case("descending");
    let sorted = sort_value_keys(&val, ascending);
    let indent = get_usize(params, &["indent", "spaces"], 2);
    let output = format_with_indent(&sorted, indent)?;
    Ok(json!({
        "output": output,
        "order": if ascending { "asc" } else { "desc" },
        "parsed": sorted,
    }))
}

fn flatten_value(val: &Value, prefix: &str, sep: &str, out: &mut Map<String, Value>) {
    match val {
        Value::Object(map) => {
            if map.is_empty() && !prefix.is_empty() {
                out.insert(prefix.to_string(), Value::Object(Map::new()));
            } else {
                for (k, v) in map {
                    let next = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}{sep}{k}")
                    };
                    flatten_value(v, &next, sep, out);
                }
            }
        }
        Value::Array(arr) => {
            if arr.is_empty() && !prefix.is_empty() {
                out.insert(prefix.to_string(), Value::Array(Vec::new()));
            } else {
                for (idx, v) in arr.iter().enumerate() {
                    let next = if prefix.is_empty() {
                        idx.to_string()
                    } else {
                        format!("{prefix}{sep}{idx}")
                    };
                    flatten_value(v, &next, sep, out);
                }
            }
        }
        other => {
            if prefix.is_empty() {
                out.insert("value".to_string(), other.clone());
            } else {
                out.insert(prefix.to_string(), other.clone());
            }
        }
    }
}

fn json_flatten(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    let sep = get_opt_str(params, &["separator", "delimiter"]).unwrap_or(".");
    let mut flat = Map::new();
    flatten_value(&val, "", sep, &mut flat);
    let flat_val = Value::Object(flat);
    let indent = get_usize(params, &["indent", "spaces"], 2);
    let output = format_with_indent(&flat_val, indent)?;
    Ok(json!({
        "output": output,
        "parsed": flat_val,
    }))
}

fn insert_unflattened(target: &mut Value, parts: &[&str], value: Value) -> KitResult<()> {
    if parts.is_empty() {
        *target = value;
        return Ok(());
    }
    let key = parts[0];
    let rest = &parts[1..];
    if let Ok(idx) = key.parse::<usize>() {
        if !target.is_array() {
            if target.is_null() || target.as_object().is_some_and(|m| m.is_empty()) {
                *target = Value::Array(Vec::new());
            } else {
                // Fallback to object key if mixed with non-numeric keys
                let map = target
                    .as_object_mut()
                    .ok_or_else(|| KitError::InvalidInput("Key path conflict".to_string()))?;
                let entry = map.entry(key.to_string()).or_insert(Value::Null);
                return insert_unflattened(entry, rest, value);
            }
        }
        if let Some(arr) = target.as_array_mut() {
            if idx >= arr.len() {
                arr.resize(idx + 1, Value::Null);
            }
            if rest.is_empty() {
                arr[idx] = value;
            } else {
                insert_unflattened(&mut arr[idx], rest, value)?;
            }
            return Ok(());
        }
    }

    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let map = target
        .as_object_mut()
        .ok_or_else(|| KitError::InvalidInput("Expected object container".to_string()))?;
    if rest.is_empty() {
        map.insert(key.to_string(), value);
        Ok(())
    } else {
        let entry = map.entry(key.to_string()).or_insert(Value::Null);
        insert_unflattened(entry, rest, value)
    }
}

fn json_unflatten(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    let sep = get_opt_str(params, &["separator", "delimiter"]).unwrap_or(".");
    let obj = val.as_object().ok_or_else(|| {
        KitError::InvalidInput("json-unflatten requires a flat JSON object".to_string())
    })?;
    let mut root = Value::Object(Map::new());
    // Sort keys by length/lexically so array indices expand cleanly
    let mut keys: Vec<&String> = obj.keys().collect();
    keys.sort();
    for k in keys {
        let parts: Vec<&str> = k.split(sep).collect();
        insert_unflattened(&mut root, &parts, obj[k].clone())?;
    }
    let indent = get_usize(params, &["indent", "spaces"], 2);
    let output = format_with_indent(&root, indent)?;
    Ok(json!({
        "output": output,
        "parsed": root,
    }))
}

fn json_escape(params: &Value) -> KitResult<Value> {
    let raw = get_str(params, &["input", "text", "json"])?;
    let escaped = serde_json::to_string(raw)
        .map_err(|e| KitError::ExecutionFailed(format!("Failed to escape: {e}")))?;
    let strip_quotes = get_bool(params, &["strip_quotes"], false);
    let output = if strip_quotes && escaped.len() >= 2 {
        escaped[1..escaped.len() - 1].to_string()
    } else {
        escaped
    };
    Ok(json!({ "output": output }))
}

fn json_unescape(params: &Value) -> KitResult<Value> {
    let raw = get_str(params, &["input", "text", "json"])?;
    let trimmed = raw.trim();
    let candidate = if trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed.to_string()
    } else {
        format!("\"{trimmed}\"")
    };
    let unescaped: String = serde_json::from_str(&candidate)
        .map_err(|e| KitError::ParseError(format!("Invalid escaped JSON string: {e}")))?;
    Ok(json!({ "output": unescaped }))
}

#[derive(Debug, Clone)]
enum PathToken {
    Key(String),
    Index(usize),
    Wildcard,
    RecursiveKey(String),
}

fn parse_json_path(expr: &str) -> KitResult<Vec<PathToken>> {
    let s = expr.trim();
    if s.is_empty() {
        return Err(KitError::InvalidInput("Empty JSONPath expression".to_string()));
    }
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    if chars[0] == '$' {
        i += 1;
    }
    let mut tokens = Vec::new();
    while i < chars.len() {
        if chars[i] == '.' {
            if i + 1 < chars.len() && chars[i + 1] == '.' {
                i += 2;
                if i < chars.len() && chars[i] == '[' {
                    continue;
                }
                let start = i;
                while i < chars.len() && chars[i] != '.' && chars[i] != '[' {
                    i += 1;
                }
                let key: String = chars[start..i].iter().collect();
                if key.is_empty() {
                    return Err(KitError::InvalidInput(format!(
                        "Invalid recursive descent in path: {expr}"
                    )));
                }
                tokens.push(PathToken::RecursiveKey(key));
            } else {
                i += 1;
                if i < chars.len() && chars[i] == '*' {
                    tokens.push(PathToken::Wildcard);
                    i += 1;
                } else {
                    let start = i;
                    while i < chars.len() && chars[i] != '.' && chars[i] != '[' {
                        i += 1;
                    }
                    let key: String = chars[start..i].iter().collect();
                    if key.is_empty() {
                        return Err(KitError::InvalidInput(format!(
                            "Empty key after '.' in path: {expr}"
                        )));
                    }
                    tokens.push(PathToken::Key(key));
                }
            }
        } else if chars[i] == '[' {
            i += 1;
            let start = i;
            while i < chars.len() && chars[i] != ']' {
                i += 1;
            }
            if i >= chars.len() {
                return Err(KitError::InvalidInput(format!(
                    "Unclosed '[' in path: {expr}"
                )));
            }
            let inner: String = chars[start..i].iter().collect();
            i += 1; // skip ']'
            let trimmed = inner.trim();
            if trimmed == "*" {
                tokens.push(PathToken::Wildcard);
            } else if (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
                || (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
            {
                tokens.push(PathToken::Key(trimmed[1..trimmed.len() - 1].to_string()));
            } else if let Ok(idx) = trimmed.parse::<usize>() {
                tokens.push(PathToken::Index(idx));
            } else {
                return Err(KitError::InvalidInput(format!(
                    "Unsupported bracket token '[{trimmed}]' in path: {expr}"
                )));
            }
        } else {
            // Allow bare leading key without leading `$` or `.`
            let start = i;
            while i < chars.len() && chars[i] != '.' && chars[i] != '[' {
                i += 1;
            }
            let key: String = chars[start..i].iter().collect();
            tokens.push(PathToken::Key(key));
        }
    }
    Ok(tokens)
}

fn collect_recursive<'a>(val: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match val {
        Value::Object(map) => {
            if let Some(found) = map.get(key) {
                out.push(found);
            }
            for v in map.values() {
                collect_recursive(v, key, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_recursive(v, key, out);
            }
        }
        _ => {}
    }
}

fn eval_json_path<'a>(root: &'a Value, tokens: &[PathToken]) -> Vec<&'a Value> {
    let mut current = vec![root];
    for tok in tokens {
        let mut next = Vec::new();
        for node in current {
            match tok {
                PathToken::Key(k) => {
                    if let Value::Object(map) = node {
                        if let Some(v) = map.get(k) {
                            next.push(v);
                        }
                    }
                }
                PathToken::Index(idx) => {
                    if let Value::Array(arr) = node {
                        if let Some(v) = arr.get(*idx) {
                            next.push(v);
                        }
                    }
                }
                PathToken::Wildcard => match node {
                    Value::Array(arr) => next.extend(arr.iter()),
                    Value::Object(map) => next.extend(map.values()),
                    _ => {}
                },
                PathToken::RecursiveKey(k) => {
                    collect_recursive(node, k, &mut next);
                }
            }
        }
        current = next;
    }
    current
}

fn json_path(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    let path_str = get_str(params, &["path", "query", "expression"])?;
    let tokens = parse_json_path(path_str)?;
    let matches: Vec<Value> = eval_json_path(&val, &tokens).into_iter().cloned().collect();
    let count = matches.len();
    let output = format_with_indent(&Value::Array(matches.clone()), 2)?;
    Ok(json!({
        "path": path_str,
        "count": count,
        "matches": matches,
        "output": output,
    }))
}

fn to_pascal_case(s: &str) -> String {
    let mut out = String::new();
    for part in s.split(|c: char| !c.is_alphanumeric()) {
        if part.is_empty() {
            continue;
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    if out.is_empty() {
        "Generated".to_string()
    } else if out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("T{out}")
    } else {
        out
    }
}

fn infer_ts_type(
    val: &Value,
    hint_name: &str,
    interfaces: &mut BTreeMap<String, String>,
) -> String {
    match val {
        Value::Null => "null".to_string(),
        Value::Bool(_) => "boolean".to_string(),
        Value::Number(_) => "number".to_string(),
        Value::String(_) => "string".to_string(),
        Value::Array(arr) => {
            if arr.is_empty() {
                return "unknown[]".to_string();
            }
            let item_name = format!("{hint_name}Item");
            let mut item_types = BTreeSet::new();
            // Merge objects if all elements are objects
            if arr.iter().all(|v| v.is_object()) {
                let mut merged: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
                for item in arr {
                    if let Some(map) = item.as_object() {
                        for (k, v) in map {
                            merged.entry(k.clone()).or_default().push(v);
                        }
                    }
                }
                let iface_name = to_pascal_case(&item_name);
                let mut lines = Vec::new();
                for (k, vals) in &merged {
                    let optional = vals.len() < arr.len();
                    let mut field_types = BTreeSet::new();
                    for v in vals {
                        field_types.insert(infer_ts_type(v, k, interfaces));
                    }
                    let ty = field_types.into_iter().collect::<Vec<_>>().join(" | ");
                    let opt_mark = if optional { "?" } else { "" };
                    let safe_key = if k.chars().all(|c| c.is_alphanumeric() || c == '_')
                        && !k.chars().next().is_some_and(|c| c.is_ascii_digit())
                    {
                        k.clone()
                    } else {
                        format!("\"{k}\"")
                    };
                    lines.push(format!("  {safe_key}{opt_mark}: {ty};"));
                }
                interfaces.insert(
                    iface_name.clone(),
                    format!("export interface {iface_name} {{\n{}\n}}", lines.join("\n")),
                );
                return format!("{iface_name}[]");
            }
            for item in arr {
                item_types.insert(infer_ts_type(item, &item_name, interfaces));
            }
            let joined: Vec<String> = item_types.into_iter().collect();
            if joined.len() == 1 {
                format!("{}[]", joined[0])
            } else {
                format!("({})[]", joined.join(" | "))
            }
        }
        Value::Object(map) => {
            let iface_name = to_pascal_case(hint_name);
            let mut lines = Vec::new();
            for (k, v) in map {
                let field_ty = infer_ts_type(v, k, interfaces);
                let safe_key = if k.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && !k.chars().next().is_some_and(|c| c.is_ascii_digit())
                {
                    k.clone()
                } else {
                    format!("\"{k}\"")
                };
                lines.push(format!("  {safe_key}: {field_ty};"));
            }
            interfaces.insert(
                iface_name.clone(),
                format!("export interface {iface_name} {{\n{}\n}}", lines.join("\n")),
            );
            iface_name
        }
    }
}

fn json_to_typescript(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    let root_name = get_opt_str(params, &["root_name", "name", "interface_name"]).unwrap_or("Root");
    let mut interfaces = BTreeMap::new();
    let root_type = infer_ts_type(&val, root_name, &mut interfaces);
    let mut output_parts: Vec<String> = interfaces.values().cloned().collect();
    if !val.is_object() {
        let alias_name = to_pascal_case(root_name);
        output_parts.push(format!("export type {alias_name} = {root_type};"));
    }
    let output = output_parts.join("\n\n");
    Ok(json!({
        "output": output,
        "root_type": root_type,
        "interface_count": interfaces.len(),
    }))
}

fn infer_schema(val: &Value) -> Value {
    match val {
        Value::Null => json!({ "type": "null" }),
        Value::Bool(_) => json!({ "type": "boolean" }),
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() {
                json!({ "type": "integer" })
            } else {
                json!({ "type": "number" })
            }
        }
        Value::String(_) => json!({ "type": "string" }),
        Value::Array(arr) => {
            if let Some(first) = arr.first() {
                json!({
                    "type": "array",
                    "items": infer_schema(first)
                })
            } else {
                json!({ "type": "array" })
            }
        }
        Value::Object(map) => {
            let mut props = Map::new();
            let mut required = Vec::new();
            for (k, v) in map {
                props.insert(k.clone(), infer_schema(v));
                if !v.is_null() {
                    required.push(Value::String(k.clone()));
                }
            }
            json!({
                "type": "object",
                "properties": props,
                "required": required,
            })
        }
    }
}

fn validate_against_schema(val: &Value, schema: &Value, path: &str, errors: &mut Vec<String>) {
    let Some(s_obj) = schema.as_object() else {
        return;
    };
    if let Some(expected_type) = s_obj.get("type").and_then(|v| v.as_str()) {
        let ok = match expected_type {
            "null" => val.is_null(),
            "boolean" => val.is_boolean(),
            "integer" => val.as_i64().is_some() || val.as_u64().is_some(),
            "number" => val.is_number(),
            "string" => val.is_string(),
            "array" => val.is_array(),
            "object" => val.is_object(),
            _ => true,
        };
        if !ok {
            errors.push(format!(
                "{path}: expected type '{expected_type}', got '{}'",
                value_type_name(val)
            ));
            return;
        }
    }

    if let Some(enum_vals) = s_obj.get("enum").and_then(|v| v.as_array()) {
        if !enum_vals.contains(val) {
            errors.push(format!("{path}: value not in enum"));
        }
    }

    if let Some(s) = val.as_str() {
        if let Some(min_len) = s_obj.get("minLength").and_then(|v| v.as_u64()) {
            if (s.chars().count() as u64) < min_len {
                errors.push(format!("{path}: string shorter than minLength {min_len}"));
            }
        }
        if let Some(max_len) = s_obj.get("maxLength").and_then(|v| v.as_u64()) {
            if (s.chars().count() as u64) > max_len {
                errors.push(format!("{path}: string longer than maxLength {max_len}"));
            }
        }
    }

    if let Some(n) = val.as_f64() {
        if let Some(min_v) = s_obj.get("minimum").and_then(|v| v.as_f64()) {
            if n < min_v {
                errors.push(format!("{path}: {n} < minimum {min_v}"));
            }
        }
        if let Some(max_v) = s_obj.get("maximum").and_then(|v| v.as_f64()) {
            if n > max_v {
                errors.push(format!("{path}: {n} > maximum {max_v}"));
            }
        }
    }

    if let Some(obj) = val.as_object() {
        if let Some(req) = s_obj.get("required").and_then(|v| v.as_array()) {
            for r in req {
                if let Some(rk) = r.as_str() {
                    if !obj.contains_key(rk) {
                        errors.push(format!("{path}: missing required property '{rk}'"));
                    }
                }
            }
        }
        if let Some(props) = s_obj.get("properties").and_then(|v| v.as_object()) {
            for (k, prop_schema) in props {
                if let Some(prop_val) = obj.get(k) {
                    let child_path = format!("{path}.{k}");
                    validate_against_schema(prop_val, prop_schema, &child_path, errors);
                }
            }
        }
    }

    if let Some(arr) = val.as_array() {
        if let Some(items_schema) = s_obj.get("items") {
            for (idx, item) in arr.iter().enumerate() {
                let child_path = format!("{path}[{idx}]");
                validate_against_schema(item, items_schema, &child_path, errors);
            }
        }
    }
}

fn json_schema(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    if let Some(schema_raw) = params.get("schema") {
        let schema_val = if let Some(s) = schema_raw.as_str() {
            serde_json::from_str::<Value>(s)
                .map_err(|e| KitError::ParseError(format!("Invalid schema JSON: {e}")))?
        } else {
            schema_raw.clone()
        };
        let mut errors = Vec::new();
        validate_against_schema(&val, &schema_val, "$", &mut errors);
        return Ok(json!({
            "mode": "validate",
            "valid": errors.is_empty(),
            "errors": errors,
            "schema": schema_val,
        }));
    }

    let mut schema = infer_schema(&val);
    if let Some(map) = schema.as_object_mut() {
        map.insert(
            "$schema".to_string(),
            Value::String("https://json-schema.org/draft/2020-12/schema".to_string()),
        );
    }
    let output = format_with_indent(&schema, 2)?;
    Ok(json!({
        "mode": "infer",
        "schema": schema,
        "output": output,
    }))
}

fn cell_to_string(val: &Value) -> String {
    match val {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn json_to_csv(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    let rows: Vec<Value> = match val {
        Value::Array(arr) => arr,
        Value::Object(_) => vec![val],
        _ => {
            return Err(KitError::InvalidInput(
                "json-to-csv requires a JSON object or array of objects".to_string(),
            ))
        }
    };
    let delimiter = get_opt_str(params, &["delimiter"])
        .and_then(|s| s.bytes().next())
        .unwrap_or(b',');

    let mut headers = Vec::new();
    let mut header_set = BTreeSet::new();
    for row in &rows {
        if let Some(map) = row.as_object() {
            for k in map.keys() {
                if header_set.insert(k.clone()) {
                    headers.push(k.clone());
                }
            }
        }
    }

    let mut wtr = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .from_writer(Vec::new());
    wtr.write_record(&headers)
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;

    for row in &rows {
        let record: Vec<String> = match row.as_object() {
            Some(map) => headers
                .iter()
                .map(|h| map.get(h).map(cell_to_string).unwrap_or_default())
                .collect(),
            None => vec![cell_to_string(row)],
        };
        wtr.write_record(&record)
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    }

    let bytes = wtr
        .into_inner()
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    let output = String::from_utf8(bytes).map_err(|e| KitError::ExecutionFailed(e.to_string()))?;

    Ok(json!({
        "output": output,
        "headers": headers,
        "row_count": rows.len(),
    }))
}

pub(crate) fn sql_literal(val: &Value) -> String {
    match val {
        Value::Null => "NULL".to_string(),
        Value::Bool(b) => {
            if *b {
                "TRUE".to_string()
            } else {
                "FALSE".to_string()
            }
        }
        Value::Number(n) => n.to_string(),
        Value::String(s) => format!("'{}'", s.replace('\'', "''")),
        other => format!(
            "'{}'",
            serde_json::to_string(other)
                .unwrap_or_default()
                .replace('\'', "''")
        ),
    }
}

fn json_to_sql(params: &Value) -> KitResult<Value> {
    let val = parse_json_input(params)?;
    let table = get_opt_str(params, &["table", "table_name"]).unwrap_or("records");
    let rows: Vec<Value> = match val {
        Value::Array(arr) => arr,
        Value::Object(_) => vec![val],
        _ => {
            return Err(KitError::InvalidInput(
                "json-to-sql requires a JSON object or array of objects".to_string(),
            ))
        }
    };
    if rows.is_empty() {
        return Ok(json!({ "output": "", "statements": 0 }));
    }

    let mut cols = Vec::new();
    let mut seen = BTreeSet::new();
    for r in &rows {
        if let Some(map) = r.as_object() {
            for k in map.keys() {
                if seen.insert(k.clone()) {
                    cols.push(k.clone());
                }
            }
        }
    }
    if cols.is_empty() {
        return Err(KitError::InvalidInput(
            "No object keys found to generate SQL INSERTs".to_string(),
        ));
    }

    let col_list = cols.join(", ");
    let mut stmts = Vec::with_capacity(rows.len());
    for r in &rows {
        let map = r.as_object();
        let vals: Vec<String> = cols
            .iter()
            .map(|c| {
                map.and_then(|m| m.get(c))
                    .map(sql_literal)
                    .unwrap_or_else(|| "NULL".to_string())
            })
            .collect();
        stmts.push(format!(
            "INSERT INTO {table} ({col_list}) VALUES ({});",
            vals.join(", ")
        ));
    }

    Ok(json!({
        "output": stmts.join("\n"),
        "table": table,
        "statements": stmts.len(),
    }))
}

fn yaml_json(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "data", "text"])?;
    let direction = get_opt_str(params, &["direction", "to", "target"]);
    let to_yaml = match direction {
        Some(d) if d.eq_ignore_ascii_case("yaml") || d.eq_ignore_ascii_case("json-to-yaml") => {
            true
        }
        Some(d) if d.eq_ignore_ascii_case("json") || d.eq_ignore_ascii_case("yaml-to-json") => {
            false
        }
        _ => {
            let trimmed = input.trim_start();
            trimmed.starts_with('{') || trimmed.starts_with('[')
        }
    };

    if to_yaml {
        let val: Value = serde_json::from_str(input)
            .map_err(|e| KitError::ParseError(format!("Invalid JSON input: {e}")))?;
        let yaml = serde_yaml_ng::to_string(&val)
            .map_err(|e| KitError::ExecutionFailed(format!("YAML serialization failed: {e}")))?;
        Ok(json!({
            "direction": "json-to-yaml",
            "output": yaml,
        }))
    } else {
        let val: Value = serde_yaml_ng::from_str(input)
            .map_err(|e| KitError::ParseError(format!("Invalid YAML input: {e}")))?;
        let indent = get_usize(params, &["indent", "spaces"], 2);
        let output = format_with_indent(&val, indent)?;
        Ok(json!({
            "direction": "yaml-to-json",
            "output": output,
            "parsed": val,
        }))
    }
}
