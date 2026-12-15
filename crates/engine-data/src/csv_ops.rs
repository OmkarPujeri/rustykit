use std::collections::{BTreeMap, HashMap, HashSet};

use rustykit_core::{KitError, KitResult};
use serde_json::{json, Map, Value};

use crate::{get_bool, get_opt_str, get_str, json_ops::sql_literal};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "csv-studio" => csv_studio(params),
        "csv-to-json" => csv_to_json(params),
        "tsv-to-csv" => tsv_to_csv(params),
        "csv-to-tsv" => csv_to_tsv(params),
        "csv-delimiter-converter" => csv_delimiter_converter(params),
        "csv-validator" => csv_validator(params),
        "csv-formatter" => csv_formatter(params),
        "csv-analyzer" => csv_analyzer(params),
        "csv-cleaner" => csv_cleaner(params),
        "csv-chart" => csv_chart(params),
        "csv-duplicates" => csv_duplicates(params),
        "csv-missing" => csv_missing(params),
        "csv-split-column" => csv_split_column(params),
        "csv-merge-columns" => csv_merge_columns(params),
        "csv-sort-filter" => csv_sort_filter(params),
        "csv-to-sql" => csv_to_sql(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported CSV mode: {mode}"
        ))),
    }
}

fn parse_delimiter(s: Option<&str>, default: u8) -> u8 {
    match s {
        Some("\\t") | Some("tab") | Some("TAB") => b'\t',
        Some(v) if !v.is_empty() => v.as_bytes()[0],
        _ => default,
    }
}

struct ParsedCsv {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    has_headers: bool,
}

fn read_csv_data(input: &str, delimiter: u8, has_headers: bool) -> KitResult<ParsedCsv> {
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(has_headers)
        .flexible(true)
        .from_reader(input.as_bytes());

    let headers: Vec<String> = if has_headers {
        rdr.headers()
            .map_err(|e| KitError::ParseError(format!("Failed to parse CSV headers: {e}")))?
            .iter()
            .map(|s| s.to_string())
            .collect()
    } else {
        Vec::new()
    };

    let mut rows: Vec<Vec<String>> = Vec::new();
    for rec in rdr.records() {
        let r = rec.map_err(|e| KitError::ParseError(format!("Failed to parse CSV row: {e}")))?;
        rows.push(r.iter().map(|s| s.to_string()).collect());
    }

    let final_headers = if !headers.is_empty() {
        headers
    } else if let Some(first) = rows.first() {
        (0..first.len()).map(|i| format!("col_{}", i + 1)).collect()
    } else {
        Vec::new()
    };

    Ok(ParsedCsv {
        headers: final_headers,
        rows,
        has_headers,
    })
}

fn write_csv_data(headers: &[String], rows: &[Vec<String>], delimiter: u8) -> KitResult<String> {
    let mut wtr = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .from_writer(Vec::new());
    if !headers.is_empty() {
        wtr.write_record(headers)
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    }
    for row in rows {
        wtr.write_record(row)
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    }
    let bytes = wtr
        .into_inner()
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    String::from_utf8(bytes).map_err(|e| KitError::ExecutionFailed(e.to_string()))
}

fn parse_typed_cell(s: &str, infer_types: bool) -> Value {
    if !infer_types {
        return Value::String(s.to_string());
    }
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Value::Null;
    }
    if trimmed.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if trimmed.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    if let Ok(i) = trimmed.parse::<i64>() {
        return json!(i);
    }
    if let Ok(f) = trimmed.parse::<f64>() {
        if f.is_finite() {
            return json!(f);
        }
    }
    Value::String(s.to_string())
}

fn resolve_col_index(headers: &[String], col_spec: &str) -> KitResult<usize> {
    if let Some(pos) = headers.iter().position(|h| h == col_spec) {
        return Ok(pos);
    }
    if let Ok(idx) = col_spec.parse::<usize>() {
        if idx < headers.len() {
            return Ok(idx);
        }
    }
    Err(KitError::InvalidInput(format!(
        "Column '{col_spec}' not found in headers: {:?}",
        headers
    )))
}

fn csv_studio(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let has_headers = get_bool(params, &["has_headers"], true);
    let parsed = read_csv_data(input, delimiter, has_headers)?;
    let formatted = write_csv_data(
        if parsed.has_headers {
            &parsed.headers
        } else {
            &[]
        },
        &parsed.rows,
        delimiter,
    )?;
    Ok(json!({
        "headers": parsed.headers,
        "rows": parsed.rows,
        "row_count": parsed.rows.len(),
        "column_count": parsed.headers.len(),
        "output": formatted,
    }))
}

fn csv_to_json(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let has_headers = get_bool(params, &["has_headers"], true);
    let infer_types = get_bool(params, &["infer_types", "typed"], true);
    let parsed = read_csv_data(input, delimiter, has_headers)?;

    let records: Vec<Value> = parsed
        .rows
        .iter()
        .map(|row| {
            let mut obj = Map::new();
            for (i, h) in parsed.headers.iter().enumerate() {
                let val = row
                    .get(i)
                    .map(|c| parse_typed_cell(c, infer_types))
                    .unwrap_or(Value::Null);
                obj.insert(h.clone(), val);
            }
            Value::Object(obj)
        })
        .collect();

    let output = serde_json::to_string_pretty(&records)
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    Ok(json!({
        "output": output,
        "records": records,
        "row_count": parsed.rows.len(),
        "headers": parsed.headers,
    }))
}

fn convert_delimiter(params: &Value, from_default: u8, to_default: u8) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "tsv", "data", "text"])?;
    let from_delim = parse_delimiter(
        get_opt_str(params, &["from_delimiter", "source_delimiter"]),
        from_default,
    );
    let to_delim = parse_delimiter(
        get_opt_str(params, &["to_delimiter", "target_delimiter", "delimiter"]),
        to_default,
    );
    let has_headers = get_bool(params, &["has_headers"], true);
    let parsed = read_csv_data(input, from_delim, has_headers)?;
    let hdrs: &[String] = if parsed.has_headers {
        &parsed.headers
    } else {
        &[]
    };
    let output = write_csv_data(hdrs, &parsed.rows, to_delim)?;
    Ok(json!({
        "output": output,
        "row_count": parsed.rows.len(),
        "column_count": parsed.headers.len(),
    }))
}

fn tsv_to_csv(params: &Value) -> KitResult<Value> {
    convert_delimiter(params, b'\t', b',')
}

fn csv_to_tsv(params: &Value) -> KitResult<Value> {
    convert_delimiter(params, b',', b'\t')
}

fn csv_delimiter_converter(params: &Value) -> KitResult<Value> {
    convert_delimiter(params, b',', b';')
}

fn csv_validator(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(false)
        .from_reader(input.as_bytes());

    let headers = match rdr.headers() {
        Ok(h) => h.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        Err(e) => {
            return Ok(json!({
                "valid": false,
                "errors": [format!("Header parse error: {e}")],
                "row_count": 0,
            }));
        }
    };

    let expected_cols = headers.len();
    let mut errors = Vec::new();
    let mut row_count = 0usize;
    for (idx, res) in rdr.records().enumerate() {
        match res {
            Ok(rec) => {
                row_count += 1;
                if rec.len() != expected_cols {
                    errors.push(format!(
                        "Row {} has {} columns (expected {expected_cols})",
                        idx + 2,
                        rec.len()
                    ));
                }
            }
            Err(e) => {
                errors.push(format!("Row {}: {e}", idx + 2));
            }
        }
    }

    Ok(json!({
        "valid": errors.is_empty(),
        "errors": errors,
        "headers": headers,
        "column_count": expected_cols,
        "row_count": row_count,
    }))
}

fn csv_formatter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let parsed = read_csv_data(input, delimiter, true)?;
    let align = get_bool(params, &["align", "pretty_table"], false);

    let canonical = write_csv_data(&parsed.headers, &parsed.rows, delimiter)?;
    if align {
        let mut widths: Vec<usize> = parsed.headers.iter().map(|h| h.chars().count()).collect();
        for row in &parsed.rows {
            for (i, cell) in row.iter().enumerate() {
                if i < widths.len() {
                    widths[i] = widths[i].max(cell.chars().count());
                }
            }
        }
        let format_row = |cells: &[String]| -> String {
            cells
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let w = widths.get(i).copied().unwrap_or(0);
                    format!("{c:w$}")
                })
                .collect::<Vec<_>>()
                .join(" | ")
        };
        let mut lines = Vec::new();
        lines.push(format_row(&parsed.headers));
        let sep: Vec<String> = widths.iter().map(|&w| "-".repeat(w.max(1))).collect();
        lines.push(sep.join("-+-"));
        for row in &parsed.rows {
            lines.push(format_row(row));
        }
        return Ok(json!({
            "output": lines.join("\n"),
            "csv": canonical,
            "row_count": parsed.rows.len(),
        }));
    }

    Ok(json!({
        "output": canonical,
        "row_count": parsed.rows.len(),
        "column_count": parsed.headers.len(),
    }))
}

fn csv_analyzer(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let parsed = read_csv_data(input, delimiter, true)?;

    let mut columns = Vec::new();
    for (col_idx, name) in parsed.headers.iter().enumerate() {
        let mut non_empty = 0usize;
        let mut empty = 0usize;
        let mut unique = HashSet::new();
        let mut nums = Vec::new();

        for row in &parsed.rows {
            let cell = row.get(col_idx).map(|s| s.trim()).unwrap_or("");
            if cell.is_empty() {
                empty += 1;
            } else {
                non_empty += 1;
                unique.insert(cell.to_string());
                if let Ok(n) = cell.parse::<f64>() {
                    if n.is_finite() {
                        nums.push(n);
                    }
                }
            }
        }

        let is_numeric = non_empty > 0 && nums.len() == non_empty;
        let numeric_stats = if !nums.is_empty() {
            let sum: f64 = nums.iter().sum();
            let mean = sum / nums.len() as f64;
            let min = nums.iter().cloned().fold(f64::INFINITY, f64::min);
            let max = nums.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            Some(json!({
                "min": min,
                "max": max,
                "sum": sum,
                "mean": mean,
            }))
        } else {
            None
        };

        columns.push(json!({
            "name": name,
            "index": col_idx,
            "non_empty": non_empty,
            "missing": empty,
            "unique_count": unique.len(),
            "inferred_type": if is_numeric { "number" } else { "string" },
            "numeric_stats": numeric_stats,
        }));
    }

    Ok(json!({
        "row_count": parsed.rows.len(),
        "column_count": parsed.headers.len(),
        "headers": parsed.headers,
        "columns": columns,
    }))
}

fn csv_cleaner(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let trim_cells = get_bool(params, &["trim"], true);
    let drop_empty_rows = get_bool(params, &["drop_empty_rows"], true);
    let dedupe = get_bool(params, &["deduplicate", "dedupe"], false);
    let normalize_headers = get_bool(params, &["normalize_headers"], false);

    let parsed = read_csv_data(input, delimiter, true)?;
    let headers: Vec<String> = parsed
        .headers
        .iter()
        .map(|h| {
            let t = if trim_cells { h.trim() } else { h.as_str() };
            if normalize_headers {
                t.to_lowercase().replace(' ', "_")
            } else {
                t.to_string()
            }
        })
        .collect();

    let mut seen = HashSet::new();
    let mut cleaned_rows = Vec::new();
    let mut removed_empty = 0usize;
    let mut removed_dupes = 0usize;

    for row in parsed.rows {
        let mut r: Vec<String> = row
            .into_iter()
            .map(|c| {
                if trim_cells {
                    c.trim().to_string()
                } else {
                    c
                }
            })
            .collect();
        if r.len() < headers.len() {
            r.resize(headers.len(), String::new());
        }
        if drop_empty_rows && r.iter().all(|c| c.is_empty()) {
            removed_empty += 1;
            continue;
        }
        if dedupe && !seen.insert(r.clone()) {
            removed_dupes += 1;
            continue;
        }
        cleaned_rows.push(r);
    }

    let output = write_csv_data(&headers, &cleaned_rows, delimiter)?;
    Ok(json!({
        "output": output,
        "headers": headers,
        "row_count": cleaned_rows.len(),
        "removed_empty_rows": removed_empty,
        "removed_duplicates": removed_dupes,
    }))
}

fn csv_chart(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let parsed = read_csv_data(input, delimiter, true)?;
    if parsed.headers.is_empty() {
        return Err(KitError::InvalidInput("CSV has no columns".to_string()));
    }

    let label_col = get_opt_str(params, &["label_column", "x_column", "x"])
        .map(|c| resolve_col_index(&parsed.headers, c))
        .transpose()?
        .unwrap_or(0);

    let value_cols: Vec<usize> = if let Some(arr) = params
        .get("value_columns")
        .or_else(|| params.get("y_columns"))
        .and_then(|v| v.as_array())
    {
        arr.iter()
            .filter_map(|v| v.as_str())
            .map(|c| resolve_col_index(&parsed.headers, c))
            .collect::<KitResult<Vec<_>>>()?
    } else if let Some(col) = get_opt_str(params, &["value_column", "y_column", "y"]) {
        vec![resolve_col_index(&parsed.headers, col)?]
    } else {
        // Auto-detect numeric columns other than label_col
        (0..parsed.headers.len())
            .filter(|&idx| {
                idx != label_col
                    && !parsed.rows.is_empty()
                    && parsed.rows.iter().any(|r| {
                        r.get(idx)
                            .and_then(|s| s.trim().parse::<f64>().ok())
                            .is_some()
                    })
            })
            .collect()
    };

    let labels: Vec<String> = parsed
        .rows
        .iter()
        .map(|r| r.get(label_col).cloned().unwrap_or_default())
        .collect();

    let series: Vec<Value> = value_cols
        .iter()
        .map(|&col_idx| {
            let data: Vec<Option<f64>> = parsed
                .rows
                .iter()
                .map(|r| r.get(col_idx).and_then(|s| s.trim().parse::<f64>().ok()))
                .collect();
            json!({
                "name": parsed.headers[col_idx],
                "data": data,
            })
        })
        .collect();

    Ok(json!({
        "label_column": parsed.headers[label_col],
        "labels": labels,
        "series": series,
    }))
}

fn csv_duplicates(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let action = get_opt_str(params, &["action"]).unwrap_or("remove");
    let parsed = read_csv_data(input, delimiter, true)?;

    let key_indices: Vec<usize> = if let Some(cols) = params.get("columns").and_then(|v| v.as_array())
    {
        cols.iter()
            .filter_map(|v| v.as_str())
            .map(|c| resolve_col_index(&parsed.headers, c))
            .collect::<KitResult<Vec<_>>>()?
    } else if let Some(col) = get_opt_str(params, &["column"]) {
        vec![resolve_col_index(&parsed.headers, col)?]
    } else {
        (0..parsed.headers.len()).collect()
    };

    let mut seen = HashSet::new();
    let mut unique_rows = Vec::new();
    let mut duplicate_rows = Vec::new();

    for row in parsed.rows {
        let key: Vec<String> = key_indices
            .iter()
            .map(|&i| row.get(i).cloned().unwrap_or_default())
            .collect();
        if seen.insert(key) {
            unique_rows.push(row);
        } else {
            duplicate_rows.push(row);
        }
    }

    let out_rows = if action == "find" || action == "show" {
        &duplicate_rows
    } else {
        &unique_rows
    };
    let output = write_csv_data(&parsed.headers, out_rows, delimiter)?;

    Ok(json!({
        "output": output,
        "unique_count": unique_rows.len(),
        "duplicate_count": duplicate_rows.len(),
        "duplicates": duplicate_rows,
    }))
}

fn csv_missing(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let strategy = get_opt_str(params, &["strategy", "action"]).unwrap_or("report");
    let fill_value = get_opt_str(params, &["fill_value", "fill"]).unwrap_or("");
    let parsed = read_csv_data(input, delimiter, true)?;

    let mut missing_by_col: BTreeMap<String, usize> = BTreeMap::new();
    for h in &parsed.headers {
        missing_by_col.insert(h.clone(), 0);
    }

    let mut total_missing = 0usize;
    let mut out_rows = Vec::new();
    for row in parsed.rows {
        let mut r = row.clone();
        if r.len() < parsed.headers.len() {
            r.resize(parsed.headers.len(), String::new());
        }
        let mut row_has_missing = false;
        for (i, h) in parsed.headers.iter().enumerate() {
            if r[i].trim().is_empty() {
                row_has_missing = true;
                total_missing += 1;
                *missing_by_col.entry(h.clone()).or_insert(0) += 1;
                if strategy == "fill" {
                    r[i] = fill_value.to_string();
                }
            }
        }
        if strategy == "drop_rows" && row_has_missing {
            continue;
        }
        out_rows.push(r);
    }

    let output = write_csv_data(&parsed.headers, &out_rows, delimiter)?;
    Ok(json!({
        "output": output,
        "total_missing": total_missing,
        "missing_by_column": missing_by_col,
        "row_count": out_rows.len(),
    }))
}

fn csv_split_column(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let col = get_str(params, &["column", "target"])?;
    let split_sep = get_opt_str(params, &["split_by", "separator"]).unwrap_or(" ");
    let parsed = read_csv_data(input, delimiter, true)?;
    let col_idx = resolve_col_index(&parsed.headers, col)?;

    let new_names: Vec<String> = params
        .get("new_columns")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let mut max_parts = 2usize;
    let split_values: Vec<Vec<String>> = parsed
        .rows
        .iter()
        .map(|row| {
            let val = row.get(col_idx).map(|s| s.as_str()).unwrap_or("");
            let parts: Vec<String> = val.split(split_sep).map(|s| s.trim().to_string()).collect();
            if parts.len() > max_parts {
                max_parts = parts.len();
            }
            parts
        })
        .collect();
    if !new_names.is_empty() {
        max_parts = max_parts.max(new_names.len());
    }

    let mut new_headers = parsed.headers.clone();
    new_headers.remove(col_idx);
    for i in 0..max_parts {
        let name = new_names
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("{}_{}", parsed.headers[col_idx], i + 1));
        new_headers.insert(col_idx + i, name);
    }

    let mut new_rows = Vec::with_capacity(parsed.rows.len());
    for (row, parts) in parsed.rows.iter().zip(split_values.iter()) {
        let mut r = row.clone();
        if col_idx < r.len() {
            r.remove(col_idx);
        }
        for i in 0..max_parts {
            let val = parts.get(i).cloned().unwrap_or_default();
            r.insert(col_idx + i, val);
        }
        new_rows.push(r);
    }

    let output = write_csv_data(&new_headers, &new_rows, delimiter)?;
    Ok(json!({
        "output": output,
        "headers": new_headers,
        "row_count": new_rows.len(),
    }))
}

fn csv_merge_columns(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let join_with = get_opt_str(params, &["join_with", "separator"]).unwrap_or(" ");
    let new_col = get_opt_str(params, &["new_column", "target"]).unwrap_or("merged");
    let drop_source = get_bool(params, &["drop_source"], true);
    let parsed = read_csv_data(input, delimiter, true)?;

    let cols_arr = params
        .get("columns")
        .and_then(|v| v.as_array())
        .ok_or_else(|| KitError::InvalidInput("Missing 'columns' array".to_string()))?;
    let indices: Vec<usize> = cols_arr
        .iter()
        .filter_map(|v| v.as_str())
        .map(|c| resolve_col_index(&parsed.headers, c))
        .collect::<KitResult<Vec<_>>>()?;
    if indices.is_empty() {
        return Err(KitError::InvalidInput(
            "'columns' array must not be empty".to_string(),
        ));
    }

    let drop_set: HashSet<usize> = if drop_source {
        indices.iter().copied().collect()
    } else {
        HashSet::new()
    };

    let mut new_headers: Vec<String> = parsed
        .headers
        .iter()
        .enumerate()
        .filter(|(i, _)| !drop_set.contains(i))
        .map(|(_, h)| h.clone())
        .collect();
    new_headers.push(new_col.to_string());

    let mut new_rows = Vec::with_capacity(parsed.rows.len());
    for row in &parsed.rows {
        let merged = indices
            .iter()
            .map(|&i| row.get(i).cloned().unwrap_or_default())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(join_with);
        let mut r: Vec<String> = row
            .iter()
            .enumerate()
            .filter(|(i, _)| !drop_set.contains(i))
            .map(|(_, v)| v.clone())
            .collect();
        r.push(merged);
        new_rows.push(r);
    }

    let output = write_csv_data(&new_headers, &new_rows, delimiter)?;
    Ok(json!({
        "output": output,
        "headers": new_headers,
        "row_count": new_rows.len(),
    }))
}

fn csv_sort_filter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let parsed = read_csv_data(input, delimiter, true)?;

    let mut rows = parsed.rows;

    // Optional filter
    if let Some(filter_col) = get_opt_str(params, &["filter_column"]) {
        let col_idx = resolve_col_index(&parsed.headers, filter_col)?;
        let op = get_opt_str(params, &["filter_op", "operator"]).unwrap_or("contains");
        let val = get_str(params, &["filter_value", "value"])?;

        rows.retain(|r| {
            let cell = r.get(col_idx).map(|s| s.as_str()).unwrap_or("");
            match op {
                "eq" | "equals" | "==" => cell == val,
                "ne" | "not_equals" | "!=" => cell != val,
                "starts_with" => cell.starts_with(val),
                "ends_with" => cell.ends_with(val),
                "gt" | ">" => cell
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .zip(val.trim().parse::<f64>().ok())
                    .is_some_and(|(a, b)| a > b),
                "lt" | "<" => cell
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .zip(val.trim().parse::<f64>().ok())
                    .is_some_and(|(a, b)| a < b),
                _ => cell.to_lowercase().contains(&val.to_lowercase()),
            }
        });
    }

    // Optional sort
    if let Some(sort_col) = get_opt_str(params, &["sort_column", "sort_by"]) {
        let col_idx = resolve_col_index(&parsed.headers, sort_col)?;
        let desc = get_opt_str(params, &["order", "direction"])
            .is_some_and(|d| d.eq_ignore_ascii_case("desc"));

        rows.sort_by(|a, b| {
            let ca = a.get(col_idx).map(|s| s.trim()).unwrap_or("");
            let cb = b.get(col_idx).map(|s| s.trim()).unwrap_or("");
            let ord = match (ca.parse::<f64>(), cb.parse::<f64>()) {
                (Ok(na), Ok(nb)) => na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal),
                _ => ca.cmp(cb),
            };
            if desc {
                ord.reverse()
            } else {
                ord
            }
        });
    }

    let output = write_csv_data(&parsed.headers, &rows, delimiter)?;
    Ok(json!({
        "output": output,
        "headers": parsed.headers,
        "row_count": rows.len(),
    }))
}

fn csv_to_sql(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "csv", "data", "text"])?;
    let delimiter = parse_delimiter(get_opt_str(params, &["delimiter"]), b',');
    let table = get_opt_str(params, &["table", "table_name"]).unwrap_or("records");
    let infer_types = get_bool(params, &["infer_types"], true);
    let parsed = read_csv_data(input, delimiter, true)?;

    let cols = parsed.headers.join(", ");
    let mut stmts = Vec::with_capacity(parsed.rows.len());
    let mut col_types: HashMap<usize, &'static str> = HashMap::new();
    for i in 0..parsed.headers.len() {
        col_types.insert(i, "TEXT");
    }

    for row in &parsed.rows {
        let vals: Vec<String> = (0..parsed.headers.len())
            .map(|i| {
                let cell = row.get(i).map(|s| s.as_str()).unwrap_or("");
                let val = parse_typed_cell(cell, infer_types);
                sql_literal(&val)
            })
            .collect();
        stmts.push(format!(
            "INSERT INTO {table} ({cols}) VALUES ({});",
            vals.join(", ")
        ));
    }

    Ok(json!({
        "output": stmts.join("\n"),
        "table": table,
        "statements": stmts.len(),
    }))
}
