mod encodings;
mod jwt_net;
mod regex_diff;

use chrono::{DateTime, TimeZone, Utc};
use cron::Schedule;
use rustykit_core::{KitError, KitResult};
use semver::{Version, VersionReq};
use serde_json::{json, Value};
use std::io::Read;
use std::str::FromStr;
use uuid::Uuid;

pub(crate) fn get_str<'a>(params: &'a Value, keys: &[&str]) -> KitResult<&'a str> {
    for k in keys {
        if let Some(s) = params.get(*k).and_then(Value::as_str) {
            return Ok(s);
        }
    }
    Err(KitError::InvalidInput(format!(
        "Missing required string parameter (expected one of: {})",
        keys.join(", ")
    )))
}

pub(crate) fn get_opt_str<'a>(params: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = params.get(*k).and_then(Value::as_str) {
            return Some(s);
        }
    }
    None
}

pub(crate) fn get_bool(params: &Value, keys: &[&str], default: bool) -> bool {
    for k in keys {
        if let Some(b) = params.get(*k).and_then(Value::as_bool) {
            return b;
        }
    }
    default
}

pub(crate) fn get_usize(params: &Value, keys: &[&str], default: usize) -> usize {
    for k in keys {
        if let Some(v) = params.get(*k).and_then(Value::as_u64) {
            return v as usize;
        }
    }
    default
}

fn get_f64(params: &Value, keys: &[&str], default: f64) -> f64 {
    for k in keys {
        if let Some(v) = params.get(*k).and_then(Value::as_f64) {
            return v;
        }
        if let Some(s) = params.get(*k).and_then(Value::as_str) {
            if let Ok(v) = s.trim().parse::<f64>() {
                return v;
            }
        }
    }
    default
}

pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        // Encodings
        "base64"
        | "base64-decode"
        | "base32-encoder"
        | "hex-encoder"
        | "hex-decoder"
        | "binary-converter"
        | "ascii-converter"
        | "octal-converter"
        | "unicode-converter"
        | "code-point-converter"
        | "unicode-inspector"
        | "url-encoder"
        | "url-decoder"
        | "html-entities"
        | "html-decode"
        | "rot13"
        | "morse-code" => encodings::handle(mode, &params),

        // JWT & Network / URLs
        "jwt-decoder"
        | "jwt-inspect"
        | "jwt-generator"
        | "subnet-calculator"
        | "cidr-splitter"
        | "ip-range-to-cidr"
        | "ipv6-calculator"
        | "ip-converter"
        | "url-parser"
        | "url-cleaner"
        | "utm-cleaner"
        | "utm-builder"
        | "query-string-builder"
        | "query-string-parser"
        | "github-url-parser" => jwt_net::handle(mode, &params),

        // Regex & Diff
        "regex-tester"
        | "regex-library"
        | "regex-match-extractor"
        | "regex-escape"
        | "regex-splitter"
        | "diff-checker"
        | "text-diff"
        | "markdown-diff" => regex_diff::handle(mode, &params),

        // IDs
        "uuid-generator" => uuid_generator(&params),
        "nanoid-generator" => nanoid_generator(&params),

        // Time / Cron / Chmod / SemVer
        "timestamp-converter" | "unix-timestamp" => timestamp_converter(&params),
        "cron-helper" => cron_helper(&params),
        "chmod-calculator" => chmod_calculator(&params),
        "semver-parser" => semver_parser(&params),
        "semver-calculator" => semver_calculator(&params),

        // HTTP & API codegen
        "http-client" => http_client(&params),
        "curl-generator" => request_codegen("curl", &params),
        "fetch-generator" => request_codegen("fetch", &params),
        "axios-generator" => request_codegen("axios", &params),
        "httpie-generator" => request_codegen("httpie", &params),
        "curl-converter" => curl_converter(&params),

        // References & Git
        "http-status" => http_status_lookup(&params),
        "http-headers-reference" => http_headers_ref(&params),
        "mime-lookup" => mime_lookup(&params),
        "ascii-table" => ascii_table(&params),
        "user-agent" => user_agent_parser(&params),
        "browser-info" | "keyboard-tester" => Ok(json!({
            "mode": mode,
            "interactive": true,
            "note": "Rendered directly in the desktop studio UI"
        })),
        "git-commands" => git_commands_ref(&params),
        "gitignore-generator" => gitignore_generator(&params),
        "conventional-commit" => conventional_commit(&params),
        "git-branch-name" => git_branch_name(&params),

        // Code formatters / minifiers
        "html-formatter" => html_format(&params),
        "html-minifier" => html_minify(&params),
        "css-formatter" => css_format(&params),
        "css-minifier" => css_minify(&params),

        // Case & text helpers registered under Dev
        "camel-case" | "pascal-case" | "snake-case" | "kebab-case" | "slug-generator"
        | "constant-case" | "dot-case" | "path-case" | "lowercase" | "uppercase"
        | "title-case" | "sentence-case" | "whitespace-visualizer" => {
            dev_case_transform(mode, &params)
        }

        // Numbers & Design/CSS/SVG utilities
        "number-base-converter" => number_base_converter(&params),
        "color-tools" | "palette-generator" => color_tools(&params),
        "contrast-checker" => contrast_checker(&params),
        "clamp-generator" | "responsive-font-calculator" => clamp_generator(&params),
        "px-to-rem" => px_to_rem(&params),
        "viewport-calculator" => viewport_calculator(&params),
        "grid-calculator" => grid_calculator(&params),
        "golden-ratio" => golden_ratio(&params),
        "spacing-calculator" | "type-scale" => scale_calculator(mode, &params),
        "gradient-generator"
        | "css-shadow"
        | "border-radius"
        | "text-shadow-generator"
        | "glassmorphism-generator"
        | "neumorphism-generator"
        | "neo-brutalism-generator"
        | "css-button-generator"
        | "css-blob-generator"
        | "css-noise-generator"
        | "font-pairing"
        | "font-inspector" => css_design_generator(mode, &params),
        "svg-tools" | "svg-optimizer" | "svg-inspector" => svg_utility(mode, &params),

        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported dev mode: {mode}"
        ))),
    }
}

fn uuid_generator(params: &Value) -> KitResult<Value> {
    let count = get_usize(params, &["count"], 5).clamp(1, 500);
    let version = get_opt_str(params, &["version"]).unwrap_or("v4");
    let uppercase = get_bool(params, &["uppercase"], false);
    let no_hyphens = get_bool(params, &["no_hyphens", "compact"], false);
    let mut ids = Vec::with_capacity(count);
    for _ in 0..count {
        let u = if version.eq_ignore_ascii_case("v7") {
            Uuid::now_v7()
        } else {
            Uuid::new_v4()
        };
        let mut s = if no_hyphens {
            u.simple().to_string()
        } else {
            u.to_string()
        };
        if uppercase {
            s = s.to_uppercase();
        }
        ids.push(s);
    }
    Ok(json!({
        "version": version,
        "count": ids.len(),
        "ids": ids,
        "output": ids.join("\n"),
    }))
}

fn nanoid_generator(params: &Value) -> KitResult<Value> {
    let count = get_usize(params, &["count"], 5).clamp(1, 500);
    let length = get_usize(params, &["length", "size"], 21).clamp(4, 128);
    let alphabet_str = get_opt_str(params, &["alphabet"]);
    let mut ids = Vec::with_capacity(count);
    if let Some(alpha) = alphabet_str.filter(|s| s.chars().count() >= 2) {
        let chars: Vec<char> = alpha.chars().collect();
        for _ in 0..count {
            ids.push(nanoid::nanoid!(length, &chars));
        }
    } else {
        for _ in 0..count {
            ids.push(nanoid::nanoid!(length));
        }
    }
    Ok(json!({
        "length": length,
        "count": ids.len(),
        "ids": ids,
        "output": ids.join("\n"),
    }))
}

fn timestamp_converter(params: &Value) -> KitResult<Value> {
    let input = get_opt_str(params, &["input", "timestamp", "value"])
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let dt: DateTime<Utc> = match input {
        None => Utc::now(),
        Some(raw) => {
            if let Ok(num) = raw.parse::<i64>() {
                if num.abs() > 1_000_000_000_000 {
                    Utc.timestamp_millis_opt(num)
                        .single()
                        .ok_or_else(|| KitError::InvalidInput("Out-of-range ms timestamp".into()))?
                } else {
                    Utc.timestamp_opt(num, 0)
                        .single()
                        .ok_or_else(|| KitError::InvalidInput("Out-of-range unix timestamp".into()))?
                }
            } else {
                DateTime::parse_from_rfc3339(raw)
                    .map(|d| d.with_timezone(&Utc))
                    .map_err(|e| KitError::ParseError(format!("Invalid timestamp/ISO date: {e}")))?
            }
        }
    };
    Ok(json!({
        "unix_seconds": dt.timestamp(),
        "unix_millis": dt.timestamp_millis(),
        "iso8601": dt.to_rfc3339(),
        "rfc2822": dt.to_rfc2822(),
        "utc_readable": dt.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
    }))
}

fn cron_helper(params: &Value) -> KitResult<Value> {
    let expr = get_str(params, &["expression", "cron", "input"])?.trim();
    let count = get_usize(params, &["count"], 5).clamp(1, 50);
    let parts: Vec<&str> = expr.split_whitespace().collect();
    let normalized = if parts.len() == 5 {
        format!("0 {expr}")
    } else {
        expr.to_string()
    };
    let schedule = Schedule::from_str(&normalized)
        .map_err(|e| KitError::ParseError(format!("Invalid cron expression '{expr}': {e}")))?;
    let next_runs: Vec<String> = schedule
        .upcoming(Utc)
        .take(count)
        .map(|d| d.to_rfc3339())
        .collect();
    Ok(json!({
        "expression": expr,
        "normalized": normalized,
        "valid": true,
        "next_runs": next_runs,
    }))
}

fn chmod_calculator(params: &Value) -> KitResult<Value> {
    let mode_str = get_opt_str(params, &["mode", "octal", "input"]).unwrap_or("755").trim();
    let val = u16::from_str_radix(mode_str.trim_start_matches('0'), 8)
        .or_else(|_| u16::from_str_radix(mode_str, 8))
        .map_err(|_| KitError::InvalidInput(format!("Invalid octal chmod mode: {mode_str}")))?;
    if val > 0o7777 {
        return Err(KitError::InvalidInput("chmod value must be <= 7777".into()));
    }
    let triad = |n: u16| -> String {
        format!(
            "{}{}{}",
            if n & 4 != 0 { 'r' } else { '-' },
            if n & 2 != 0 { 'w' } else { '-' },
            if n & 1 != 0 { 'x' } else { '-' },
        )
    };
    let owner = (val >> 6) & 7;
    let group = (val >> 3) & 7;
    let other = val & 7;
    let symbolic = format!("{}{}{}", triad(owner), triad(group), triad(other));
    Ok(json!({
        "octal": format!("{:03o}", val & 0o777),
        "symbolic": symbolic,
        "command": format!("chmod {:03o} <file>", val & 0o777),
        "owner": { "read": owner & 4 != 0, "write": owner & 2 != 0, "execute": owner & 1 != 0 },
        "group": { "read": group & 4 != 0, "write": group & 2 != 0, "execute": group & 1 != 0 },
        "other": { "read": other & 4 != 0, "write": other & 2 != 0, "execute": other & 1 != 0 },
    }))
}

fn semver_parser(params: &Value) -> KitResult<Value> {
    let raw = get_str(params, &["version", "input"])?.trim().trim_start_matches('v');
    let v = Version::parse(raw)
        .map_err(|e| KitError::ParseError(format!("Invalid SemVer '{raw}': {e}")))?;
    Ok(json!({
        "version": v.to_string(),
        "major": v.major,
        "minor": v.minor,
        "patch": v.patch,
        "pre": v.pre.as_str(),
        "build": v.build.as_str(),
        "next_major": format!("{}.0.0", v.major + 1),
        "next_minor": format!("{}.{}.0", v.major, v.minor + 1),
        "next_patch": format!("{}.{}.{}", v.major, v.minor, v.patch + 1),
    }))
}

fn semver_calculator(params: &Value) -> KitResult<Value> {
    let ver_raw = get_str(params, &["version", "input"])?.trim().trim_start_matches('v');
    let v = Version::parse(ver_raw)
        .map_err(|e| KitError::ParseError(format!("Invalid SemVer '{ver_raw}': {e}")))?;
    if let Some(req_raw) = get_opt_str(params, &["range", "requirement"]) {
        let req = VersionReq::parse(req_raw)
            .map_err(|e| KitError::ParseError(format!("Invalid SemVer range '{req_raw}': {e}")))?;
        return Ok(json!({
            "version": v.to_string(),
            "range": req_raw,
            "matches": req.matches(&v),
        }));
    }
    let bump = get_opt_str(params, &["bump"]).unwrap_or("patch");
    let next = match bump {
        "major" => Version::new(v.major + 1, 0, 0),
        "minor" => Version::new(v.major, v.minor + 1, 0),
        _ => Version::new(v.major, v.minor, v.patch + 1),
    };
    Ok(json!({
        "previous": v.to_string(),
        "bump": bump,
        "next": next.to_string(),
    }))
}

fn http_client(params: &Value) -> KitResult<Value> {
    let url = get_str(params, &["url"])?.trim();
    let parsed = url::Url::parse(url)
        .map_err(|e| KitError::InvalidInput(format!("Invalid URL '{url}': {e}")))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(KitError::InvalidInput(format!(
            "Unsupported URL scheme '{}': only http and https are allowed",
            parsed.scheme()
        )));
    }
    let method = get_opt_str(params, &["method"]).unwrap_or("GET").to_uppercase();
    let body = get_opt_str(params, &["body"]);
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    let m = reqwest::Method::from_bytes(method.as_bytes())
        .map_err(|e| KitError::InvalidInput(format!("Invalid HTTP method: {e}")))?;
    let mut req = client.request(m, parsed);
    if let Some(headers) = params.get("headers").and_then(Value::as_object) {
        for (k, v) in headers {
            if let Some(vs) = v.as_str() {
                req = req.header(k, vs);
            }
        }
    }
    if let Some(b) = body {
        req = req.body(b.to_string());
    }
    let started = std::time::Instant::now();
    let resp = req
        .send()
        .map_err(|e| KitError::ExecutionFailed(format!("HTTP request failed: {e}")))?;
    let status = resp.status().as_u16();
    let headers: serde_json::Map<String, Value> = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), Value::String(v.to_str().unwrap_or("").to_string())))
        .collect();
    const MAX_BODY_BYTES: u64 = 10 * 1024 * 1024;
    let mut limited = Vec::new();
    std::io::Read::take(resp, MAX_BODY_BYTES + 1)
        .read_to_end(&mut limited)
        .map_err(|e| KitError::ExecutionFailed(format!("Failed reading HTTP response: {e}")))?;
    let truncated = limited.len() as u64 > MAX_BODY_BYTES;
    if truncated {
        limited.truncate(MAX_BODY_BYTES as usize);
    }
    let text = String::from_utf8_lossy(&limited).into_owned();
    Ok(json!({
        "status": status,
        "elapsed_ms": started.elapsed().as_millis(),
        "headers": headers,
        "body": text,
        "truncated": truncated,
    }))
}

fn request_codegen(kind: &str, params: &Value) -> KitResult<Value> {
    let url = get_opt_str(params, &["url"]).unwrap_or("https://api.example.com/v1/items");
    let method = get_opt_str(params, &["method"]).unwrap_or("GET").to_uppercase();
    let body = get_opt_str(params, &["body"]).unwrap_or("");
    let output = match kind {
        "curl" => {
            let mut cmd = format!("curl -X {method} '{url}'");
            if !body.is_empty() {
                cmd.push_str(&format!(" -H 'Content-Type: application/json' -d '{body}'"));
            }
            cmd
        }
        "fetch" => format!(
            "const res = await fetch('{url}', {{\n  method: '{method}',\n  headers: {{ 'Content-Type': 'application/json' }},{}\n}});\nconst data = await res.json();",
            if body.is_empty() { String::new() } else { format!("\n  body: JSON.stringify({body}),") }
        ),
        "axios" => format!(
            "const {{ data }} = await axios({{\n  method: '{}',\n  url: '{url}',{}\n}});",
            method.to_lowercase(),
            if body.is_empty() { String::new() } else { format!("\n  data: {body},") }
        ),
        _ => format!("http {method} '{url}'"),
    };
    Ok(json!({ "target": kind, "output": output }))
}

fn curl_converter(params: &Value) -> KitResult<Value> {
    let curl = get_str(params, &["input", "curl"])?;
    let tokens: Vec<&str> = curl.split_whitespace().collect();
    let mut method = "GET".to_string();
    let mut url = String::new();
    for i in 0..tokens.len() {
        if tokens[i] == "-X" || tokens[i] == "--request" {
            if let Some(m) = tokens.get(i + 1) {
                method = m.trim_matches(&['\'', '"'][..]).to_uppercase();
            }
        } else if tokens[i].starts_with("http") || tokens[i].starts_with("'http") || tokens[i].starts_with("\"http") {
            url = tokens[i].trim_matches(&['\'', '"'][..]).to_string();
        }
    }
    Ok(json!({
        "method": method,
        "url": url,
        "fetch": format!("await fetch('{url}', {{ method: '{method}' }});"),
        "axios": format!("await axios({{ method: '{}', url: '{url}' }});", method.to_lowercase()),
        "python_requests": format!("requests.request('{method}', '{url}')"),
    }))
}

fn http_status_lookup(params: &Value) -> KitResult<Value> {
    let query = get_opt_str(params, &["code", "query", "input"]).unwrap_or("").to_lowercase();
    let codes = [
        (200, "OK", "Standard response for successful HTTP requests"),
        (201, "Created", "Request succeeded and a new resource was created"),
        (204, "No Content", "Server processed request with no response body"),
        (301, "Moved Permanently", "Resource permanently moved to new URI"),
        (302, "Found", "Temporary redirect"),
        (304, "Not Modified", "Cached resource is still valid"),
        (400, "Bad Request", "Malformed request syntax or invalid parameters"),
        (401, "Unauthorized", "Authentication required or failed"),
        (403, "Forbidden", "Authenticated but lacks permission"),
        (404, "Not Found", "Requested resource could not be found"),
        (409, "Conflict", "Request conflicts with current resource state"),
        (422, "Unprocessable Entity", "Validation error on semantic payload"),
        (429, "Too Many Requests", "Rate limit exceeded"),
        (500, "Internal Server Error", "Unexpected server condition"),
        (502, "Bad Gateway", "Invalid response from upstream server"),
        (503, "Service Unavailable", "Server temporarily overloaded or down"),
        (504, "Gateway Timeout", "Upstream server timed out"),
    ];
    let matches: Vec<Value> = codes
        .iter()
        .filter(|(c, name, desc)| {
            query.is_empty()
                || c.to_string().contains(&query)
                || name.to_lowercase().contains(&query)
                || desc.to_lowercase().contains(&query)
        })
        .map(|(c, name, desc)| json!({ "code": c, "name": name, "description": desc }))
        .collect();
    Ok(json!({ "count": matches.len(), "statuses": matches }))
}

fn http_headers_ref(params: &Value) -> KitResult<Value> {
    let q = get_opt_str(params, &["query", "input"]).unwrap_or("").to_lowercase();
    let headers = [
        ("Authorization", "Credentials for authenticating a user agent"),
        ("Cache-Control", "Directives for caching mechanisms in requests and responses"),
        ("Content-Type", "Media type of the resource"),
        ("Content-Security-Policy", "Controls resources the user agent is allowed to load"),
        ("ETag", "Identifier for a specific version of a resource"),
        ("Strict-Transport-Security", "Enforces HTTPS connections"),
        ("User-Agent", "Characteristic string identifying the client"),
    ];
    let items: Vec<Value> = headers
        .iter()
        .filter(|(h, d)| q.is_empty() || h.to_lowercase().contains(&q) || d.to_lowercase().contains(&q))
        .map(|(h, d)| json!({ "header": h, "description": d }))
        .collect();
    Ok(json!({ "headers": items }))
}

fn mime_lookup(params: &Value) -> KitResult<Value> {
    let q = get_opt_str(params, &["input", "extension", "query"]).unwrap_or("").trim().trim_start_matches('.').to_lowercase();
    let table = [
        ("json", "application/json"),
        ("pdf", "application/pdf"),
        ("png", "image/png"),
        ("jpg", "image/jpeg"),
        ("webp", "image/webp"),
        ("svg", "image/svg+xml"),
        ("csv", "text/csv"),
        ("html", "text/html"),
        ("css", "text/css"),
        ("js", "application/javascript"),
        ("wasm", "application/wasm"),
        ("zip", "application/zip"),
        ("mp4", "video/mp4"),
        ("mp3", "audio/mpeg"),
        ("wav", "audio/wav"),
        ("dxf", "image/vnd.dxf"),
    ];
    let items: Vec<Value> = table
        .iter()
        .filter(|(ext, mime)| q.is_empty() || ext.contains(&q) || mime.contains(&q))
        .map(|(ext, mime)| json!({ "extension": ext, "mime": mime }))
        .collect();
    Ok(json!({ "matches": items }))
}

fn ascii_table(_params: &Value) -> KitResult<Value> {
    let entries: Vec<Value> = (32u8..=126)
        .map(|c| {
            json!({
                "dec": c,
                "hex": format!("0x{:02X}", c),
                "bin": format!("{:08b}", c),
                "char": (c as char).to_string(),
            })
        })
        .collect();
    Ok(json!({ "count": entries.len(), "entries": entries }))
}

fn user_agent_parser(params: &Value) -> KitResult<Value> {
    let ua = get_str(params, &["input", "user_agent"])?;
    let os = if ua.contains("Mac OS X") {
        "macOS"
    } else if ua.contains("Windows") {
        "Windows"
    } else if ua.contains("Linux") {
        "Linux"
    } else if ua.contains("Android") {
        "Android"
    } else if ua.contains("iPhone") || ua.contains("iPad") {
        "iOS"
    } else {
        "Unknown"
    };
    let browser = if ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("Chrome/") {
        "Chrome"
    } else if ua.contains("Firefox/") {
        "Firefox"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        "Unknown"
    };
    Ok(json!({ "user_agent": ua, "os": os, "browser": browser }))
}

fn git_commands_ref(params: &Value) -> KitResult<Value> {
    let q = get_opt_str(params, &["query", "input"]).unwrap_or("").to_lowercase();
    let cmds = [
        ("git status -sb", "Compact working tree status"),
        ("git switch -c <branch>", "Create and switch to a new branch"),
        ("git rebase -i HEAD~3", "Interactive rebase last 3 commits"),
        ("git stash push -u", "Stash tracked and untracked changes"),
        ("git log --oneline --graph --all", "Visual commit graph"),
        ("git reset --soft HEAD~1", "Undo last commit keeping staged changes"),
    ];
    let items: Vec<Value> = cmds
        .iter()
        .filter(|(c, d)| q.is_empty() || c.to_lowercase().contains(&q) || d.to_lowercase().contains(&q))
        .map(|(c, d)| json!({ "command": c, "description": d }))
        .collect();
    Ok(json!({ "commands": items }))
}

fn gitignore_generator(params: &Value) -> KitResult<Value> {
    let stack = get_opt_str(params, &["stack", "template", "input"]).unwrap_or("rust,node");
    let mut lines = vec!["# Generated by rustyKit", ".DS_Store", "*.log", ".env", ".env.local"];
    let lower = stack.to_lowercase();
    if lower.contains("rust") {
        lines.extend(["/target", "Cargo.lock"]);
    }
    if lower.contains("node") || lower.contains("js") || lower.contains("ts") {
        lines.extend(["node_modules/", "dist/", ".vite/"]);
    }
    if lower.contains("python") {
        lines.extend(["__pycache__/", "*.pyc", ".venv/"]);
    }
    Ok(json!({ "output": lines.join("\n") }))
}

fn conventional_commit(params: &Value) -> KitResult<Value> {
    let kind = get_opt_str(params, &["type"]).unwrap_or("feat");
    let scope = get_opt_str(params, &["scope"]).unwrap_or("");
    let desc = get_opt_str(params, &["description", "message", "input"]).unwrap_or("update implementation");
    let breaking = get_bool(params, &["breaking"], false);
    let bang = if breaking { "!" } else { "" };
    let header = if scope.is_empty() {
        format!("{kind}{bang}: {desc}")
    } else {
        format!("{kind}({scope}){bang}: {desc}")
    };
    Ok(json!({ "output": header }))
}

fn git_branch_name(params: &Value) -> KitResult<Value> {
    let prefix = get_opt_str(params, &["prefix", "type"]).unwrap_or("feat");
    let title = get_str(params, &["title", "input"])?;
    let slug: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    Ok(json!({ "output": format!("{prefix}/{slug}") }))
}

fn html_format(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "html"])?;
    let formatted = input.replace("><", ">\n<");
    Ok(json!({ "output": formatted }))
}

fn html_minify(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "html"])?;
    let minified = input.split_whitespace().collect::<Vec<_>>().join(" ").replace("> <", "><");
    Ok(json!({ "output": minified, "saved_bytes": input.len().saturating_sub(minified.len()) }))
}

fn css_format(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "css"])?;
    let formatted = input
        .replace('{', " {\n  ")
        .replace(';', ";\n  ")
        .replace('}', "\n}\n");
    Ok(json!({ "output": formatted.trim().to_string() }))
}

fn css_minify(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "css"])?;
    let minified = input
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" { ", "{")
        .replace("; ", ";")
        .replace(": ", ":");
    Ok(json!({ "output": minified, "saved_bytes": input.len().saturating_sub(minified.len()) }))
}

fn split_words(s: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                words.push(cur.to_lowercase());
                cur.clear();
            }
        } else {
            if c.is_uppercase() && !cur.is_empty() && chars.get(i.saturating_sub(1)).is_some_and(|p| p.is_lowercase()) {
                words.push(cur.to_lowercase());
                cur.clear();
            }
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        words.push(cur.to_lowercase());
    }
    words
}

fn dev_case_transform(mode: &str, params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let words = split_words(input);
    let output = match mode {
        "camel-case" => words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                if i == 0 {
                    w.clone()
                } else {
                    let mut ch = w.chars();
                    match ch.next() {
                        Some(f) => format!("{}{}", f.to_uppercase(), ch.as_str()),
                        None => String::new(),
                    }
                }
            })
            .collect::<String>(),
        "pascal-case" => words
            .iter()
            .map(|w| {
                let mut ch = w.chars();
                match ch.next() {
                    Some(f) => format!("{}{}", f.to_uppercase(), ch.as_str()),
                    None => String::new(),
                }
            })
            .collect::<String>(),
        "snake-case" => words.join("_"),
        "kebab-case" | "slug-generator" => words.join("-"),
        "constant-case" => words.join("_").to_uppercase(),
        "dot-case" => words.join("."),
        "path-case" => words.join("/"),
        "lowercase" => input.to_lowercase(),
        "uppercase" => input.to_uppercase(),
        "title-case" => words
            .iter()
            .map(|w| {
                let mut ch = w.chars();
                match ch.next() {
                    Some(f) => format!("{}{}", f.to_uppercase(), ch.as_str()),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
        "sentence-case" => {
            let mut ch = input.trim().chars();
            match ch.next() {
                Some(f) => format!("{}{}", f.to_uppercase(), ch.as_str().to_lowercase()),
                None => String::new(),
            }
        }
        "whitespace-visualizer" => input.replace(' ', "·").replace('\t', "→").replace('\n', "↵\n"),
        _ => input.to_string(),
    };
    Ok(json!({ "output": output }))
}

fn number_base_converter(params: &Value) -> KitResult<Value> {
    let raw = get_str(params, &["input", "value"])?.trim();
    let from_base = get_usize(params, &["from_base"], 10).clamp(2, 36) as u32;
    let n = i128::from_str_radix(raw, from_base)
        .map_err(|e| KitError::ParseError(format!("Invalid base-{from_base} number '{raw}': {e}")))?;
    Ok(json!({
        "decimal": n.to_string(),
        "binary": format!("{:b}", n),
        "octal": format!("{:o}", n),
        "hex": format!("{:X}", n),
    }))
}

fn parse_hex_rgb(hex: &str) -> KitResult<(u8, u8, u8)> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return Err(KitError::InvalidInput(format!("Expected 6-digit hex color, got '{hex}'")));
    }
    let r = u8::from_str_radix(&s[0..2], 16).map_err(|_| KitError::InvalidInput("Bad hex R".into()))?;
    let g = u8::from_str_radix(&s[2..4], 16).map_err(|_| KitError::InvalidInput("Bad hex G".into()))?;
    let b = u8::from_str_radix(&s[4..6], 16).map_err(|_| KitError::InvalidInput("Bad hex B".into()))?;
    Ok((r, g, b))
}

fn color_tools(params: &Value) -> KitResult<Value> {
    let hex = get_opt_str(params, &["color", "hex", "input"]).unwrap_or("#EA580C");
    let (r, g, b) = parse_hex_rgb(hex)?;
    let comp = format!("#{:02X}{:02X}{:02X}", 255 - r, 255 - g, 255 - b);
    Ok(json!({
        "hex": format!("#{:02X}{:02X}{:02X}", r, g, b),
        "rgb": format!("rgb({r}, {g}, {b})"),
        "complementary": comp,
    }))
}

fn rel_lum(r: u8, g: u8, b: u8) -> f64 {
    let chan = |c: u8| {
        let v = c as f64 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * chan(r) + 0.7152 * chan(g) + 0.0722 * chan(b)
}

fn contrast_checker(params: &Value) -> KitResult<Value> {
    let fg = get_opt_str(params, &["foreground", "fg"]).unwrap_or("#FFFFFF");
    let bg = get_opt_str(params, &["background", "bg"]).unwrap_or("#0C0D10");
    let (r1, g1, b1) = parse_hex_rgb(fg)?;
    let (r2, g2, b2) = parse_hex_rgb(bg)?;
    let l1 = rel_lum(r1, g1, b1);
    let l2 = rel_lum(r2, g2, b2);
    let ratio = (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05);
    Ok(json!({
        "ratio": (ratio * 100.0).round() / 100.0,
        "wcag_aa": ratio >= 4.5,
        "wcag_aaa": ratio >= 7.0,
        "wcag_aa_large": ratio >= 3.0,
    }))
}

fn clamp_generator(params: &Value) -> KitResult<Value> {
    let min_px = get_f64(params, &["min_px"], 16.0);
    let max_px = get_f64(params, &["max_px"], 32.0);
    let min_vw = get_f64(params, &["min_vw"], 375.0);
    let max_vw = get_f64(params, &["max_vw"], 1440.0);
    let slope = (max_px - min_px) / (max_vw - min_vw).max(1.0);
    let y_intercept = min_px - slope * min_vw;
    let css = format!(
        "clamp({:.3}rem, {:.3}rem + {:.3}vw, {:.3}rem)",
        min_px / 16.0,
        y_intercept / 16.0,
        slope * 100.0,
        max_px / 16.0
    );
    Ok(json!({ "output": css }))
}

fn px_to_rem(params: &Value) -> KitResult<Value> {
    let px = get_f64(params, &["px", "value", "input"], 16.0);
    let base = get_f64(params, &["base"], 16.0).max(1.0);
    Ok(json!({ "px": px, "base": base, "rem": format!("{:.4}rem", px / base) }))
}

fn viewport_calculator(params: &Value) -> KitResult<Value> {
    let px = get_f64(params, &["px", "value"], 100.0);
    let vw = get_f64(params, &["viewport_width"], 1440.0).max(1.0);
    Ok(json!({ "vw": format!("{:.4}vw", (px / vw) * 100.0) }))
}

fn grid_calculator(params: &Value) -> KitResult<Value> {
    let cols = get_usize(params, &["columns"], 12).max(1);
    let gap = get_f64(params, &["gap"], 16.0);
    Ok(json!({
        "css": format!("display: grid; grid-template-columns: repeat({cols}, minmax(0, 1fr)); gap: {gap}px;")
    }))
}

fn golden_ratio(params: &Value) -> KitResult<Value> {
    let base = get_f64(params, &["base", "value"], 16.0);
    let phi = std::f64::consts::GOLDEN_RATIO;
    Ok(json!({
        "smaller": (base / phi * 100.0).round() / 100.0,
        "base": base,
        "larger": (base * phi * 100.0).round() / 100.0,
    }))
}

fn scale_calculator(mode: &str, params: &Value) -> KitResult<Value> {
    let base = get_f64(params, &["base"], 16.0);
    let ratio = get_f64(params, &["ratio"], 1.25);
    let steps: Vec<f64> = (-2..=5)
        .map(|i| (base * ratio.powi(i) * 100.0).round() / 100.0)
        .collect();
    Ok(json!({ "mode": mode, "base": base, "ratio": ratio, "steps": steps }))
}

fn hex_to_rgb_tuple(hex: &str) -> (u8, u8, u8) {
    let clean = hex.trim().trim_start_matches('#');
    let expanded = if clean.len() == 3 {
        let chars: Vec<char> = clean.chars().collect();
        format!(
            "{}{}{}{}{}{}",
            chars[0], chars[0], chars[1], chars[1], chars[2], chars[2]
        )
    } else {
        clean.to_string()
    };
    if expanded.len() >= 6 {
        let r = u8::from_str_radix(&expanded[0..2], 16).unwrap_or(232);
        let g = u8::from_str_radix(&expanded[2..4], 16).unwrap_or(93);
        let b = u8::from_str_radix(&expanded[4..6], 16).unwrap_or(42);
        (r, g, b)
    } else {
        (232, 93, 42)
    }
}

fn shift_hex(hex: &str, factor: f64) -> String {
    let (r, g, b) = hex_to_rgb_tuple(hex);
    let clamp = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        clamp(r as f64 * factor),
        clamp(g as f64 * factor),
        clamp(b as f64 * factor)
    )
}

fn css_design_generator(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "gradient-generator" => {
            let kind = get_opt_str(params, &["type", "kind"]).unwrap_or("linear");
            let angle = get_f64(params, &["angle"], 135.0).clamp(0.0, 360.0);
            let c1 = get_opt_str(params, &["color1"]).unwrap_or("#e85d2a");
            let c2 = get_opt_str(params, &["color2"]).unwrap_or("#f59e0b");
            let c3 = get_opt_str(params, &["color3"]).filter(|s| !s.trim().is_empty());
            let stops = match c3 {
                Some(third) => format!("{c1} 0%, {c2} 50%, {third} 100%"),
                None => format!("{c1} 0%, {c2} 100%"),
            };
            let expr = match kind {
                "radial" => format!("radial-gradient(circle at center, {stops})"),
                "conic" => format!("conic-gradient(from {angle:.0}deg at 50% 50%, {stops})"),
                _ => format!("linear-gradient({angle:.0}deg, {stops})"),
            };
            Ok(json!({
                "mode": mode,
                "gradient": expr,
                "output": format!("background: {expr};")
            }))
        }
        "css-shadow" => {
            let x = get_f64(params, &["x"], 0.0);
            let y = get_f64(params, &["y"], 12.0);
            let blur = get_f64(params, &["blur"], 32.0).max(0.0);
            let spread = get_f64(params, &["spread"], -8.0);
            let opacity = get_f64(params, &["opacity"], 0.35).clamp(0.0, 1.0);
            let color = get_opt_str(params, &["color"]).unwrap_or("#000000");
            let inset = get_bool(params, &["inset"], false);
            let (r, g, b) = hex_to_rgb_tuple(color);
            let prefix = if inset { "inset " } else { "" };
            let value = format!("{prefix}{x:.0}px {y:.0}px {blur:.0}px {spread:.0}px rgba({r}, {g}, {b}, {opacity:.2})");
            Ok(json!({
                "mode": mode,
                "box_shadow": value,
                "output": format!("box-shadow: {value};")
            }))
        }
        "border-radius" => {
            let unit = get_opt_str(params, &["unit"]).unwrap_or("px");
            let all = params.get("all").and_then(|v| v.as_f64());
            let tl = get_f64(params, &["tl"], all.unwrap_or(16.0)).max(0.0);
            let tr = get_f64(params, &["tr"], all.unwrap_or(16.0)).max(0.0);
            let br = get_f64(params, &["br"], all.unwrap_or(16.0)).max(0.0);
            let bl = get_f64(params, &["bl"], all.unwrap_or(16.0)).max(0.0);
            let value = if (tl - tr).abs() < f64::EPSILON
                && (tr - br).abs() < f64::EPSILON
                && (br - bl).abs() < f64::EPSILON
            {
                format!("{tl:.0}{unit}")
            } else {
                format!("{tl:.0}{unit} {tr:.0}{unit} {br:.0}{unit} {bl:.0}{unit}")
            };
            Ok(json!({
                "mode": mode,
                "border_radius": value,
                "output": format!("border-radius: {value};")
            }))
        }
        "text-shadow-generator" => {
            let x = get_f64(params, &["x"], 0.0);
            let y = get_f64(params, &["y"], 4.0);
            let blur = get_f64(params, &["blur"], 14.0).max(0.0);
            let opacity = get_f64(params, &["opacity"], 0.45).clamp(0.0, 1.0);
            let color = get_opt_str(params, &["color"]).unwrap_or("#000000");
            let (r, g, b) = hex_to_rgb_tuple(color);
            let value = format!("{x:.0}px {y:.0}px {blur:.0}px rgba({r}, {g}, {b}, {opacity:.2})");
            Ok(json!({
                "mode": mode,
                "text_shadow": value,
                "output": format!("text-shadow: {value};")
            }))
        }
        "glassmorphism-generator" => {
            let blur = get_f64(params, &["blur"], 16.0).clamp(0.0, 48.0);
            let opacity = get_f64(params, &["opacity"], 0.14).clamp(0.0, 1.0);
            let border_opacity = get_f64(params, &["border_opacity"], 0.22).clamp(0.0, 1.0);
            let saturation = get_f64(params, &["saturation"], 160.0).clamp(100.0, 300.0);
            let color = get_opt_str(params, &["color"]).unwrap_or("#ffffff");
            let (r, g, b) = hex_to_rgb_tuple(color);
            let css = format!(
                "background: rgba({r}, {g}, {b}, {opacity:.2});\nbackdrop-filter: blur({blur:.0}px) saturate({saturation:.0}%);\n-webkit-backdrop-filter: blur({blur:.0}px) saturate({saturation:.0}%);\nborder: 1px solid rgba({r}, {g}, {b}, {border_opacity:.2});\nborder-radius: 16px;\nbox-shadow: 0 8px 32px rgba(0, 0, 0, 0.24);"
            );
            Ok(json!({ "mode": mode, "output": css }))
        }
        "neumorphism-generator" => {
            let color = get_opt_str(params, &["color"]).unwrap_or("#e0e5ec");
            let distance = get_f64(params, &["distance"], 10.0).clamp(2.0, 40.0);
            let blur = get_f64(params, &["blur"], distance * 2.0).max(0.0);
            let intensity = get_f64(params, &["intensity"], 0.15).clamp(0.05, 0.4);
            let shape = get_opt_str(params, &["shape"]).unwrap_or("flat");
            let dark = shift_hex(color, 1.0 - intensity);
            let light = shift_hex(color, 1.0 + intensity);
            let (bg_expr, shadow_expr) = match shape {
                "pressed" => (
                    color.to_string(),
                    format!("inset {distance:.0}px {distance:.0}px {blur:.0}px {dark}, inset -{distance:.0}px -{distance:.0}px {blur:.0}px {light}"),
                ),
                "concave" => (
                    format!("linear-gradient(145deg, {}, {})", shift_hex(color, 0.9), shift_hex(color, 1.07)),
                    format!("{distance:.0}px {distance:.0}px {blur:.0}px {dark}, -{distance:.0}px -{distance:.0}px {blur:.0}px {light}"),
                ),
                "convex" => (
                    format!("linear-gradient(145deg, {}, {})", shift_hex(color, 1.07), shift_hex(color, 0.9)),
                    format!("{distance:.0}px {distance:.0}px {blur:.0}px {dark}, -{distance:.0}px -{distance:.0}px {blur:.0}px {light}"),
                ),
                _ => (
                    color.to_string(),
                    format!("{distance:.0}px {distance:.0}px {blur:.0}px {dark}, -{distance:.0}px -{distance:.0}px {blur:.0}px {light}"),
                ),
            };
            let css = format!("border-radius: 20px;\nbackground: {bg_expr};\nbox-shadow: {shadow_expr};");
            Ok(json!({ "mode": mode, "output": css }))
        }
        "neo-brutalism-generator" => {
            let bg = get_opt_str(params, &["bg_color", "color"]).unwrap_or("#fde047");
            let border = get_opt_str(params, &["border_color"]).unwrap_or("#111111");
            let shadow = get_opt_str(params, &["shadow_color"]).unwrap_or("#111111");
            let border_w = get_f64(params, &["border_width"], 3.0).clamp(1.0, 12.0);
            let offset = get_f64(params, &["offset"], 6.0).clamp(0.0, 24.0);
            let radius = get_f64(params, &["radius"], 8.0).clamp(0.0, 32.0);
            let css = format!(
                "background: {bg};\nborder: {border_w:.0}px solid {border};\nborder-radius: {radius:.0}px;\nbox-shadow: {offset:.0}px {offset:.0}px 0px {shadow};"
            );
            Ok(json!({ "mode": mode, "output": css }))
        }
        "css-button-generator" => {
            let bg = get_opt_str(params, &["bg_color", "color"]).unwrap_or("#e85d2a");
            let text = get_opt_str(params, &["text_color"]).unwrap_or("#ffffff");
            let px = get_f64(params, &["padding_x"], 20.0).clamp(4.0, 64.0);
            let py = get_f64(params, &["padding_y"], 10.0).clamp(2.0, 32.0);
            let radius = get_f64(params, &["radius"], 8.0).clamp(0.0, 999.0);
            let font_size = get_f64(params, &["font_size"], 14.0).clamp(10.0, 28.0);
            let hover_bg = shift_hex(bg, 0.9);
            let css = format!(
                ".btn {{\n  background: {bg};\n  color: {text};\n  padding: {py:.0}px {px:.0}px;\n  border: none;\n  border-radius: {radius:.0}px;\n  font-size: {font_size:.0}px;\n  font-weight: 600;\n  cursor: pointer;\n  transition: background-color 150ms ease, transform 120ms ease;\n}}\n.btn:hover {{\n  background: {hover_bg};\n}}"
            );
            Ok(json!({ "mode": mode, "output": css }))
        }
        "css-blob-generator" => {
            let tl = get_f64(params, &["tl"], 62.0).clamp(10.0, 90.0);
            let tr = get_f64(params, &["tr"], 38.0).clamp(10.0, 90.0);
            let br = get_f64(params, &["br"], 46.0).clamp(10.0, 90.0);
            let bl = get_f64(params, &["bl"], 54.0).clamp(10.0, 90.0);
            let v1 = 100.0 - tl;
            let v2 = 100.0 - tr;
            let v3 = 100.0 - br;
            let v4 = 100.0 - bl;
            let color = get_opt_str(params, &["color"]).unwrap_or("#e85d2a");
            let radius = format!("{tl:.0}% {tr:.0}% {br:.0}% {bl:.0}% / {v4:.0}% {v1:.0}% {v2:.0}% {v3:.0}%");
            let css = format!("border-radius: {radius};\nbackground: {color};");
            Ok(json!({ "mode": mode, "border_radius": radius, "output": css }))
        }
        "css-noise-generator" => {
            let opacity = get_f64(params, &["opacity"], 0.14).clamp(0.01, 0.8);
            let freq = get_f64(params, &["frequency"], 0.8).clamp(0.1, 2.0);
            let size = get_f64(params, &["size"], 200.0).clamp(64.0, 512.0);
            let svg_uri = format!(
                "data:image/svg+xml,%3Csvg viewBox='0 0 {size:.0} {size:.0}' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='{freq:.2}' numOctaves='3' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)' opacity='{opacity:.2}'/%3E%3C/svg%3E"
            );
            let css = format!("background-image: url(\"{svg_uri}\");\nbackground-repeat: repeat;\nbackground-size: {size:.0}px {size:.0}px;");
            Ok(json!({ "mode": mode, "output": css }))
        }
        "font-pairing" => {
            let style = get_opt_str(params, &["style"]).unwrap_or("modern");
            let pairings = vec![
                json!({ "style": "modern", "heading": "Inter", "body": "Inter", "mono": "JetBrains Mono", "note": "Clean UI hierarchy via weight and size." }),
                json!({ "style": "editorial", "heading": "Newsreader", "body": "Source Serif 4", "mono": "IBM Plex Mono", "note": "High-contrast serif warmth for essays." }),
                json!({ "style": "tech", "heading": "Space Grotesk", "body": "IBM Plex Sans", "mono": "JetBrains Mono", "note": "Sharp geometric display with legible body." }),
                json!({ "style": "humanist", "heading": "Plus Jakarta Sans", "body": "DM Sans", "mono": "Fira Code", "note": "Friendly rounded proportions for products." }),
                json!({ "style": "brutalist", "heading": "Syne", "body": "Work Sans", "mono": "Space Mono", "note": "Bold expressive display paired with neutral body." }),
            ];
            let selected = pairings
                .iter()
                .find(|p| p["style"].as_str() == Some(style))
                .cloned()
                .unwrap_or_else(|| pairings[0].clone());
            Ok(json!({
                "mode": mode,
                "heading": selected["heading"],
                "body": selected["body"],
                "mono": selected["mono"],
                "note": selected["note"],
                "pairings": pairings,
                "output": format!(
                    "/* {} */\n--font-heading: '{}', system-ui, sans-serif;\n--font-body: '{}', system-ui, sans-serif;\n--font-mono: '{}', ui-monospace, monospace;",
                    style,
                    selected["heading"].as_str().unwrap_or("Inter"),
                    selected["body"].as_str().unwrap_or("Inter"),
                    selected["mono"].as_str().unwrap_or("ui-monospace")
                )
            }))
        }
        "font-inspector" => {
            let family = get_opt_str(params, &["family"]).unwrap_or("system-ui");
            let stack = match family.to_lowercase().as_str() {
                "serif" => "Georgia, Cambria, 'Times New Roman', Times, serif",
                "mono" | "monospace" => "ui-monospace, 'SF Mono', 'JetBrains Mono', Menlo, Consolas, monospace",
                _ => "-apple-system, BlinkMacSystemFont, 'SF Pro Text', 'Segoe UI', Inter, system-ui, sans-serif",
            };
            Ok(json!({
                "mode": mode,
                "family": family,
                "recommended_stack": stack,
                "output": format!("font-family: {stack};")
            }))
        }
        _ => Ok(json!({ "mode": mode, "output": "/* Unsupported CSS generator mode */" })),
    }
}

fn svg_utility(mode: &str, params: &Value) -> KitResult<Value> {
    let svg = get_opt_str(params, &["input", "svg"]).unwrap_or("");
    let input_bytes = svg.len();

    if mode == "svg-inspector" {
        let count_tag = |tag: &str| -> usize {
            let needle = format!("<{tag}");
            svg.match_indices(&needle)
                .filter(|(idx, _)| {
                    svg.as_bytes()
                        .get(idx + needle.len())
                        .map(|b| matches!(b, b' ' | b'>' | b'/' | b'\n' | b'\t' | b'\r'))
                        .unwrap_or(false)
                })
                .count()
        };
        let extract_attr = |name: &str| -> Option<String> {
            let needle = format!("{name}=\"");
            let start = svg.find(&needle)? + needle.len();
            let rest = &svg[start..];
            let end = rest.find('"')?;
            Some(rest[..end].to_string())
        };
        let hex_re = regex::Regex::new(r"#[0-9a-fA-F]{3,8}\b").ok();
        let mut colors: Vec<String> = Vec::new();
        if let Some(re) = hex_re {
            for m in re.find_iter(svg) {
                let c = m.as_str().to_lowercase();
                if !colors.contains(&c) {
                    colors.push(c);
                }
            }
        }
        let comments = svg.matches("<!--").count();
        let has_metadata = svg.contains("<metadata");
        return Ok(json!({
            "mode": mode,
            "input_bytes": input_bytes,
            "view_box": extract_attr("viewBox").unwrap_or_else(|| "none".to_string()),
            "width": extract_attr("width").unwrap_or_else(|| "auto".to_string()),
            "height": extract_attr("height").unwrap_or_else(|| "auto".to_string()),
            "paths": count_tag("path"),
            "shapes": count_tag("rect") + count_tag("circle") + count_tag("ellipse") + count_tag("polygon") + count_tag("polyline") + count_tag("line"),
            "groups": count_tag("g"),
            "gradients": count_tag("linearGradient") + count_tag("radialGradient"),
            "comments": comments,
            "has_metadata": has_metadata,
            "unique_colors": colors.len(),
            "colors": colors.join(", "),
            "svg": svg
        }));
    }

    let strip_comments = get_bool(params, &["strip_comments"], true);
    let strip_metadata = get_bool(params, &["strip_metadata"], true);
    let mut cleaned = svg.to_string();

    if let Ok(xml_decl) = regex::Regex::new(r"(?s)<\?xml.*?\?>") {
        cleaned = xml_decl.replace_all(&cleaned, "").to_string();
    }
    if let Ok(doctype) = regex::Regex::new(r"(?s)<!DOCTYPE.*?>") {
        cleaned = doctype.replace_all(&cleaned, "").to_string();
    }
    if strip_comments {
        if let Ok(re) = regex::Regex::new(r"(?s)<!--.*?-->") {
            cleaned = re.replace_all(&cleaned, "").to_string();
        }
    }
    if strip_metadata {
        for tag in ["metadata", "title", "desc"] {
            let pat = format!(r"(?s)<{tag}\b[^>]*>.*?</{tag}>");
            if let Ok(re) = regex::Regex::new(&pat) {
                cleaned = re.replace_all(&cleaned, "").to_string();
            }
        }
    }
    if let Ok(empty_g) = regex::Regex::new(r"(?s)<g\s*>\s*</g>") {
        cleaned = empty_g.replace_all(&cleaned, "").to_string();
    }
    let optimized = cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("> <", "><")
        .replace(" />", "/>");
    let output_bytes = optimized.len();
    let saved_bytes = input_bytes.saturating_sub(output_bytes);
    let saved_percent = if input_bytes > 0 {
        ((saved_bytes as f64 / input_bytes as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };
    Ok(json!({
        "mode": mode,
        "original_bytes": input_bytes,
        "compressed_bytes": output_bytes,
        "input_bytes": input_bytes,
        "output_bytes": output_bytes,
        "saved_bytes": saved_bytes,
        "saved_percent": saved_percent,
        "svg": optimized,
        "output": optimized,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustykit_core::{EngineId, ToolRegistry};

    #[test]
    fn encodings_and_regex_and_jwt_work() {
        let enc = execute("base64", json!({ "input": "rustyKit" })).unwrap();
        assert_eq!(enc["output"], "cnVzdHlLaXQ=");
        let dec = execute("base64-decode", json!({ "input": "cnVzdHlLaXQ=" })).unwrap();
        assert_eq!(dec["output"], "rustyKit");

        let rx = execute("regex-tester", json!({ "pattern": "\\d+", "input": "v1 and v23" })).unwrap();
        assert_eq!(rx["matches"].as_array().unwrap().len(), 2);

        let sub = execute("subnet-calculator", json!({ "cidr": "192.168.1.0/24" })).unwrap();
        assert!(sub.is_object());
    }

    #[test]
    fn ids_cron_semver_chmod_and_contrast_work() {
        let ids = execute("uuid-generator", json!({ "count": 3, "version": "v7" })).unwrap();
        assert_eq!(ids["ids"].as_array().unwrap().len(), 3);

        let cron_res = execute("cron-helper", json!({ "expression": "*/15 * * * *", "count": 3 })).unwrap();
        assert_eq!(cron_res["next_runs"].as_array().unwrap().len(), 3);

        let chmod = execute("chmod-calculator", json!({ "mode": "755" })).unwrap();
        assert_eq!(chmod["symbolic"], "rwxr-xr-x");

        let sv = execute("semver-parser", json!({ "version": "1.2.3" })).unwrap();
        assert_eq!(sv["next_minor"], "1.3.0");

        let cc = execute("contrast-checker", json!({ "fg": "#FFFFFF", "bg": "#000000" })).unwrap();
        assert_eq!(cc["wcag_aaa"], true);

        // http-client must reject non-http(s) URL schemes
        let bad_scheme = execute("http-client", json!({ "url": "file:///etc/passwd" })).unwrap_err();
        assert!(bad_scheme.to_string().contains("only http and https are allowed"));
    }

    #[test]
    fn css_generators_and_svg_tools_are_parameter_driven() {
        let grad = execute(
            "gradient-generator",
            json!({ "type": "linear", "angle": 90, "color1": "#112233", "color2": "#445566" }),
        )
        .unwrap();
        assert!(grad["output"].as_str().unwrap().contains("linear-gradient(90deg, #112233 0%, #445566 100%)"));

        let glass = execute("glassmorphism-generator", json!({ "blur": 20, "opacity": 0.2 })).unwrap();
        assert!(glass["output"].as_str().unwrap().contains("blur(20px)"));

        let neo = execute("neo-brutalism-generator", json!({ "offset": 8, "bg_color": "#00ffcc" })).unwrap();
        assert!(neo["output"].as_str().unwrap().contains("#00ffcc"));

        let btn = execute("css-button-generator", json!({ "radius": 24 })).unwrap();
        assert!(btn["output"].as_str().unwrap().contains("border-radius: 24px"));

        let noise = execute("css-noise-generator", json!({ "opacity": 0.2 })).unwrap();
        assert!(noise["output"].as_str().unwrap().contains("data:image/svg+xml"));

        let svg = r##"<?xml version="1.0"?><!-- comment --><svg viewBox="0 0 24 24" width="24" height="24"><metadata>x</metadata><path d="M0 0h24v24H0z" fill="#e85d2a"/></svg>"##;
        let opt = execute("svg-optimizer", json!({ "input": svg })).unwrap();
        assert!(!opt["output"].as_str().unwrap().contains("comment"));
        assert!(!opt["output"].as_str().unwrap().contains("metadata"));
        assert!(opt["output_bytes"].as_u64().unwrap() < opt["input_bytes"].as_u64().unwrap());

        let insp = execute("svg-inspector", json!({ "input": svg })).unwrap();
        assert_eq!(insp["view_box"], "0 0 24 24");
        assert_eq!(insp["paths"], 1);
        assert_eq!(insp["comments"], 1);
        assert_eq!(insp["unique_colors"], 1);
    }

    #[test]
    fn dispatches_all_catalog_dev_modes() {
        let reg = ToolRegistry::global();
        let dev_tools = reg.by_engine(EngineId::Dev);
        assert!(!dev_tools.is_empty());
        for tool in dev_tools {
            if let Err(e) = execute(&tool.mode, json!({})) {
                assert!(
                    !e.to_string().contains("Unsupported dev mode"),
                    "Unrouted Dev mode: {}",
                    tool.mode
                );
            }
        }
    }
}
