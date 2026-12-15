use std::collections::BTreeMap;

use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Map, Value};
use sqlformat::{FormatOptions, Indent, QueryParams};

use crate::json_ops::sql_literal;
use crate::{get_bool, get_opt_str, get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "sql-formatter" => sql_formatter(params),
        "sql-minifier" => sql_minifier(params),
        "sql-insert-generator" => sql_insert_generator(params),
        "sql-in-clause" => sql_in_clause(params),
        "statistics-calculator" => statistics_calculator(params),
        "standard-deviation" => standard_deviation(params),
        "percentile-calculator" => percentile_calculator(params),
        "average-calculator" => average_calculator(params),
        "weighted-average" => weighted_average(params),
        "mock-data-generator" => mock_data_generator(params),
        "mock-json" => mock_json(params),
        "mock-csv" => mock_csv(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported SQL/Stats/Mock mode: {mode}"
        ))),
    }
}

fn sql_formatter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "sql", "query", "text"])?;
    let indent_spaces = get_usize(params, &["indent", "spaces"], 2) as u8;
    let uppercase = get_bool(params, &["uppercase"], true);
    let options = FormatOptions {
        indent: Indent::Spaces(indent_spaces),
        uppercase: Some(uppercase),
        lines_between_queries: 1,
        ..FormatOptions::default()
    };
    let formatted = sqlformat::format(input, &QueryParams::None, &options);
    Ok(json!({
        "output": formatted,
    }))
}

fn sql_minifier(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "sql", "query", "text"])?;
    // Strip `-- ...` line comments and `/* ... */` block comments outside quotes, collapse whitespace.
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut prev_space = false;

    while i < chars.len() {
        let c = chars[i];
        if !in_single && !in_double {
            if c == '-' && i + 1 < chars.len() && chars[i + 1] == '-' {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
                continue;
            }
            if c.is_whitespace() {
                if !prev_space && !out.is_empty() {
                    out.push(' ');
                    prev_space = true;
                }
                i += 1;
                continue;
            }
        }
        if c == '\'' && !in_double {
            in_single = !in_single;
        } else if c == '"' && !in_single {
            in_double = !in_double;
        }
        out.push(c);
        prev_space = false;
        i += 1;
    }

    let minified = out.trim().to_string();
    Ok(json!({
        "output": minified.clone(),
        "original_bytes": input.len(),
        "minified_bytes": minified.len(),
    }))
}

fn sql_insert_generator(params: &Value) -> KitResult<Value> {
    let table = get_opt_str(params, &["table", "table_name"]).unwrap_or("records");
    let rows_val = if let Some(arr) = params.get("rows").and_then(|v| v.as_array()) {
        arr.clone()
    } else if let Some(s) = get_opt_str(params, &["input", "json", "data"]) {
        let parsed: Value = serde_json::from_str(s)
            .map_err(|e| KitError::ParseError(format!("Invalid JSON rows: {e}")))?;
        match parsed {
            Value::Array(a) => a,
            Value::Object(_) => vec![parsed],
            _ => {
                return Err(KitError::InvalidInput(
                    "Expected JSON object or array for sql-insert-generator".to_string(),
                ))
            }
        }
    } else if let Some(cols) = params.get("columns").and_then(|v| v.as_array()) {
        let mut obj = Map::new();
        for c in cols {
            if let Some(name) = c.as_str() {
                obj.insert(name.to_string(), Value::String(format!("sample_{name}")));
            }
        }
        vec![Value::Object(obj)]
    } else {
        return Err(KitError::InvalidInput(
            "Provide 'rows', 'input' JSON, or 'columns'".to_string(),
        ));
    };

    let mut cols = Vec::new();
    for r in &rows_val {
        if let Some(map) = r.as_object() {
            for k in map.keys() {
                if !cols.contains(k) {
                    cols.push(k.clone());
                }
            }
        }
    }
    if cols.is_empty() {
        return Err(KitError::InvalidInput("No columns found".to_string()));
    }

    let col_list = cols.join(", ");
    let batch = get_bool(params, &["batch", "multi_row"], false);
    if batch {
        let tuples: Vec<String> = rows_val
            .iter()
            .map(|r| {
                let map = r.as_object();
                let vals: Vec<String> = cols
                    .iter()
                    .map(|c| {
                        map.and_then(|m| m.get(c))
                            .map(sql_literal)
                            .unwrap_or_else(|| "NULL".to_string())
                    })
                    .collect();
                format!("({})", vals.join(", "))
            })
            .collect();
        let output = format!("INSERT INTO {table} ({col_list}) VALUES\n  {};", tuples.join(",\n  "));
        return Ok(json!({ "output": output, "table": table, "rows": rows_val.len() }));
    }

    let stmts: Vec<String> = rows_val
        .iter()
        .map(|r| {
            let map = r.as_object();
            let vals: Vec<String> = cols
                .iter()
                .map(|c| {
                    map.and_then(|m| m.get(c))
                        .map(sql_literal)
                        .unwrap_or_else(|| "NULL".to_string())
                })
                .collect();
            format!("INSERT INTO {table} ({col_list}) VALUES ({});", vals.join(", "))
        })
        .collect();

    Ok(json!({
        "output": stmts.join("\n"),
        "table": table,
        "rows": rows_val.len(),
    }))
}

fn sql_in_clause(params: &Value) -> KitResult<Value> {
    let column = get_opt_str(params, &["column", "field"]).unwrap_or("id");
    let quote_mode = get_opt_str(params, &["quote_mode", "type"]).unwrap_or("auto");
    let deduplicate = get_bool(params, &["deduplicate", "unique"], true);

    let items: Vec<String> = if let Some(arr) = params.get("values").and_then(|v| v.as_array()) {
        arr.iter()
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .collect()
    } else {
        let raw = get_str(params, &["input", "values", "text"])?;
        raw.split([',', '\n', ';', '\t'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };

    if items.is_empty() {
        return Err(KitError::InvalidInput("No values provided for IN clause".to_string()));
    }

    let mut clean_items = Vec::new();
    for item in items {
        if !deduplicate || !clean_items.contains(&item) {
            clean_items.push(item);
        }
    }

    let formatted_vals: Vec<String> = clean_items
        .iter()
        .map(|item| match quote_mode {
            "number" | "numeric" => item.clone(),
            "string" | "quote" => format!("'{}'", item.replace('\'', "''")),
            _ => {
                if item.parse::<f64>().is_ok() {
                    item.clone()
                } else {
                    format!("'{}'", item.replace('\'', "''"))
                }
            }
        })
        .collect();

    let in_expr = format!("{column} IN ({})", formatted_vals.join(", "));
    Ok(json!({
        "output": in_expr,
        "count": formatted_vals.len(),
        "values_only": format!("({})", formatted_vals.join(", ")),
    }))
}

fn parse_numbers(params: &Value) -> KitResult<Vec<f64>> {
    if let Some(arr) = params
        .get("numbers")
        .or_else(|| params.get("values"))
        .or_else(|| params.get("data"))
        .and_then(|v| v.as_array())
    {
        let mut nums = Vec::with_capacity(arr.len());
        for v in arr {
            if let Some(f) = v.as_f64() {
                if f.is_finite() {
                    nums.push(f);
                }
            } else if let Some(s) = v.as_str() {
                let f = s
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| KitError::InvalidInput(format!("Invalid number: '{s}'")))?;
                nums.push(f);
            }
        }
        if nums.is_empty() {
            return Err(KitError::InvalidInput("No valid numbers provided".to_string()));
        }
        return Ok(nums);
    }

    let raw = get_str(params, &["input", "numbers", "values", "text"])?;
    let mut nums = Vec::new();
    for tok in raw.split([',', '\n', ' ', '\t', ';']) {
        let t = tok.trim();
        if t.is_empty() {
            continue;
        }
        let f = t
            .parse::<f64>()
            .map_err(|_| KitError::InvalidInput(format!("Invalid number: '{t}'")))?;
        if f.is_finite() {
            nums.push(f);
        }
    }
    if nums.is_empty() {
        return Err(KitError::InvalidInput("No numbers provided".to_string()));
    }
    Ok(nums)
}

fn quantile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let clamped = p.clamp(0.0, 1.0);
    let pos = clamped * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

fn statistics_calculator(params: &Value) -> KitResult<Value> {
    let nums = parse_numbers(params)?;
    let n = nums.len();
    let sum: f64 = nums.iter().sum();
    let mean = sum / n as f64;

    let mut sorted = nums.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let min = sorted[0];
    let max = sorted[n - 1];
    let range = max - min;
    let median = quantile_sorted(&sorted, 0.5);
    let q1 = quantile_sorted(&sorted, 0.25);
    let q3 = quantile_sorted(&sorted, 0.75);
    let iqr = q3 - q1;

    let sq_diff_sum: f64 = nums.iter().map(|x| (x - mean).powi(2)).sum();
    let pop_var = sq_diff_sum / n as f64;
    let sample_var = if n > 1 {
        sq_diff_sum / (n - 1) as f64
    } else {
        0.0
    };

    // Mode(s)
    let mut freq: BTreeMap<String, usize> = BTreeMap::new();
    for &x in &nums {
        *freq.entry(format!("{x}")).or_insert(0) += 1;
    }
    let max_freq = freq.values().copied().max().unwrap_or(0);
    let modes: Vec<f64> = if max_freq > 1 {
        freq.into_iter()
            .filter(|(_, c)| *c == max_freq)
            .filter_map(|(k, _)| k.parse::<f64>().ok())
            .collect()
    } else {
        Vec::new()
    };

    Ok(json!({
        "count": n,
        "sum": sum,
        "mean": mean,
        "median": median,
        "modes": modes,
        "min": min,
        "max": max,
        "range": range,
        "q1": q1,
        "q3": q3,
        "iqr": iqr,
        "population_variance": pop_var,
        "sample_variance": sample_var,
        "population_std_dev": pop_var.sqrt(),
        "sample_std_dev": sample_var.sqrt(),
    }))
}

fn standard_deviation(params: &Value) -> KitResult<Value> {
    let nums = parse_numbers(params)?;
    let n = nums.len();
    let mean: f64 = nums.iter().sum::<f64>() / n as f64;
    let sq_sum: f64 = nums.iter().map(|x| (x - mean).powi(2)).sum();
    let pop_var = sq_sum / n as f64;
    let sample_var = if n > 1 { sq_sum / (n - 1) as f64 } else { 0.0 };
    let pop_sd = pop_var.sqrt();
    let sample_sd = sample_var.sqrt();

    Ok(json!({
        "count": n,
        "mean": mean,
        "population_variance": pop_var,
        "sample_variance": sample_var,
        "population_std_dev": pop_sd,
        "sample_std_dev": sample_sd,
        "standard_error": if n > 0 { sample_sd / (n as f64).sqrt() } else { 0.0 },
    }))
}

fn percentile_calculator(params: &Value) -> KitResult<Value> {
    let nums = parse_numbers(params)?;
    let mut sorted = nums;
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p = params
        .get("percentile")
        .or_else(|| params.get("p"))
        .and_then(|v| v.as_f64())
        .unwrap_or(95.0);
    if !(0.0..=100.0).contains(&p) {
        return Err(KitError::InvalidInput(
            "Percentile must be between 0 and 100".to_string(),
        ));
    }
    let value = quantile_sorted(&sorted, p / 100.0);
    Ok(json!({
        "percentile": p,
        "value": value,
        "p25": quantile_sorted(&sorted, 0.25),
        "p50": quantile_sorted(&sorted, 0.50),
        "p75": quantile_sorted(&sorted, 0.75),
        "p90": quantile_sorted(&sorted, 0.90),
        "p95": quantile_sorted(&sorted, 0.95),
        "p99": quantile_sorted(&sorted, 0.99),
        "count": sorted.len(),
    }))
}

fn average_calculator(params: &Value) -> KitResult<Value> {
    let nums = parse_numbers(params)?;
    let n = nums.len() as f64;
    let sum: f64 = nums.iter().sum();
    let arithmetic = sum / n;

    let geometric = if nums.iter().all(|&x| x > 0.0) {
        Some(
            (nums.iter().map(|x| x.ln()).sum::<f64>() / n)
                .exp(),
        )
    } else {
        None
    };

    let harmonic = if nums.iter().all(|&x| x != 0.0) {
        let inv_sum: f64 = nums.iter().map(|x| 1.0 / x).sum();
        if inv_sum != 0.0 {
            Some(n / inv_sum)
        } else {
            None
        }
    } else {
        None
    };

    let rms = (nums.iter().map(|x| x * x).sum::<f64>() / n).sqrt();

    Ok(json!({
        "count": nums.len(),
        "sum": sum,
        "arithmetic_mean": arithmetic,
        "geometric_mean": geometric,
        "harmonic_mean": harmonic,
        "rms": rms,
    }))
}

fn weighted_average(params: &Value) -> KitResult<Value> {
    let mut pairs: Vec<(f64, f64)> = Vec::new();
    if let Some(items) = params.get("items").and_then(|v| v.as_array()) {
        for item in items {
            let v = item
                .get("value")
                .and_then(|x| x.as_f64())
                .ok_or_else(|| KitError::InvalidInput("Item missing numeric 'value'".to_string()))?;
            let w = item
                .get("weight")
                .and_then(|x| x.as_f64())
                .ok_or_else(|| KitError::InvalidInput("Item missing numeric 'weight'".to_string()))?;
            pairs.push((v, w));
        }
    } else if let (Some(vals), Some(weights)) = (
        params.get("values").and_then(|v| v.as_array()),
        params.get("weights").and_then(|v| v.as_array()),
    ) {
        if vals.len() != weights.len() {
            return Err(KitError::InvalidInput(
                "'values' and 'weights' arrays must have equal length".to_string(),
            ));
        }
        for (v, w) in vals.iter().zip(weights.iter()) {
            let vf = v
                .as_f64()
                .ok_or_else(|| KitError::InvalidInput("Invalid numeric value".to_string()))?;
            let wf = w
                .as_f64()
                .ok_or_else(|| KitError::InvalidInput("Invalid numeric weight".to_string()))?;
            pairs.push((vf, wf));
        }
    } else {
        return Err(KitError::InvalidInput(
            "Provide 'items' ([{value, weight}]) or 'values' and 'weights' arrays".to_string(),
        ));
    }

    if pairs.is_empty() {
        return Err(KitError::InvalidInput("No items provided".to_string()));
    }
    let total_weight: f64 = pairs.iter().map(|(_, w)| *w).sum();
    if total_weight == 0.0 {
        return Err(KitError::InvalidInput(
            "Sum of weights cannot be zero".to_string(),
        ));
    }
    let weighted_sum: f64 = pairs.iter().map(|(v, w)| v * w).sum();
    let result = weighted_sum / total_weight;

    Ok(json!({
        "weighted_average": result,
        "weighted_sum": weighted_sum,
        "total_weight": total_weight,
        "count": pairs.len(),
    }))
}

fn generate_mock_records(params: &Value) -> KitResult<(Vec<String>, Vec<Map<String, Value>>)> {
    let count = get_usize(params, &["count", "rows"], 10).min(1000);
    let seed = params.get("seed").and_then(|v| v.as_u64());
    let mut rng: rand::rngs::StdRng = match seed {
        Some(s) => SeedableRng::seed_from_u64(s),
        None => SeedableRng::from_entropy(),
    };

    let first_names = [
        "Alice", "Bob", "Charlie", "Diana", "Ethan", "Fiona", "George", "Hannah", "Liam", "Maya",
        "Noah", "Priya",
    ];
    let last_names = [
        "Smith", "Johnson", "Patel", "Kim", "Garcia", "Brown", "Miller", "Davis", "Wilson", "Lee",
    ];
    let cities = [
        "San Francisco",
        "New York",
        "London",
        "Berlin",
        "Tokyo",
        "Bengaluru",
        "Toronto",
        "Sydney",
    ];
    let roles = ["Engineer", "Designer", "Analyst", "Manager", "Researcher"];
    let domains = ["example.com", "acme.dev", "mail.test", "rustykit.io"];

    let default_fields = vec![
        ("id".to_string(), "id".to_string()),
        ("name".to_string(), "name".to_string()),
        ("email".to_string(), "email".to_string()),
        ("age".to_string(), "age".to_string()),
        ("city".to_string(), "city".to_string()),
        ("active".to_string(), "bool".to_string()),
    ];

    let fields: Vec<(String, String)> = if let Some(schema) =
        params.get("fields").or_else(|| params.get("schema")).and_then(|v| v.as_array())
    {
        schema
            .iter()
            .filter_map(|f| {
                if let Some(s) = f.as_str() {
                    Some((s.to_string(), s.to_string()))
                } else if let Some(obj) = f.as_object() {
                    let name = obj.get("name")?.as_str()?.to_string();
                    let kind = obj
                        .get("type")
                        .and_then(|t| t.as_str())
                        .unwrap_or("string")
                        .to_string();
                    Some((name, kind))
                } else {
                    None
                }
            })
            .collect()
    } else {
        default_fields
    };

    let headers: Vec<String> = fields.iter().map(|(n, _)| n.clone()).collect();
    let mut records = Vec::with_capacity(count);

    for idx in 0..count {
        let mut obj = Map::new();
        let fn_pick = *first_names.choose(&mut rng).unwrap_or(&"Alice");
        let ln_pick = *last_names.choose(&mut rng).unwrap_or(&"Smith");
        for (name, kind) in &fields {
            let val = match kind.as_str() {
                "id" | "uuid" => json!(idx + 1),
                "first_name" => json!(fn_pick),
                "last_name" => json!(ln_pick),
                "name" | "full_name" => json!(format!("{fn_pick} {ln_pick}")),
                "email" => {
                    let dom = *domains.choose(&mut rng).unwrap_or(&"example.com");
                    json!(format!(
                        "{}.{}{}@{dom}",
                        fn_pick.to_lowercase(),
                        ln_pick.to_lowercase(),
                        idx + 1
                    ))
                }
                "age" => json!(rng.gen_range(18..=75)),
                "int" | "integer" | "number" => json!(rng.gen_range(1..=1000)),
                "float" | "price" | "amount" => {
                    let v = (rng.gen_range(100..=100000) as f64) / 100.0;
                    json!(v)
                }
                "bool" | "boolean" | "active" => json!(rng.gen_bool(0.7)),
                "city" => json!(*cities.choose(&mut rng).unwrap_or(&"London")),
                "role" | "job" => json!(*roles.choose(&mut rng).unwrap_or(&"Engineer")),
                "date" => json!(format!(
                    "2025-{:02}-{:02}",
                    rng.gen_range(1..=12),
                    rng.gen_range(1..=28)
                )),
                _ => json!(format!("{name}_{}", idx + 1)),
            };
            obj.insert(name.clone(), val);
        }
        records.push(obj);
    }

    Ok((headers, records))
}

fn mock_data_generator(params: &Value) -> KitResult<Value> {
    let format = get_opt_str(params, &["format"]).unwrap_or("json");
    if format.eq_ignore_ascii_case("csv") {
        mock_csv(params)
    } else {
        mock_json(params)
    }
}

fn mock_json(params: &Value) -> KitResult<Value> {
    let (_headers, records) = generate_mock_records(params)?;
    let arr: Vec<Value> = records.into_iter().map(Value::Object).collect();
    let output = serde_json::to_string_pretty(&arr)
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    Ok(json!({
        "output": output,
        "records": arr,
        "count": arr.len(),
    }))
}

fn mock_csv(params: &Value) -> KitResult<Value> {
    let (headers, records) = generate_mock_records(params)?;
    let mut wtr = csv::Writer::from_writer(Vec::new());
    wtr.write_record(&headers)
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    for rec in &records {
        let row: Vec<String> = headers
            .iter()
            .map(|h| match rec.get(h) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Null) | None => String::new(),
                Some(other) => other.to_string(),
            })
            .collect();
        wtr.write_record(&row)
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    }
    let bytes = wtr
        .into_inner()
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    let output = String::from_utf8(bytes).map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    Ok(json!({
        "output": output,
        "headers": headers,
        "count": records.len(),
    }))
}
