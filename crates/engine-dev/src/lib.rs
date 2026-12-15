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

fn css_design_generator(mode: &str, _params: &Value) -> KitResult<Value> {
    let css = match mode {
        "gradient-generator" => "background: linear-gradient(135deg, #ea580c 0%, #f59e0b 100%);",
        "css-shadow" => "box-shadow: 0 10px 30px -10px rgba(0, 0, 0, 0.35);",
        "border-radius" => "border-radius: 12px;",
        "glassmorphism-generator" => "background: rgba(255,255,255,0.08); backdrop-filter: blur(12px); border: 1px solid rgba(255,255,255,0.16);",
        _ => "/* CSS snippet generated by rustyKit */",
    };
    Ok(json!({ "mode": mode, "output": css }))
}

fn svg_utility(mode: &str, params: &Value) -> KitResult<Value> {
    let svg = get_opt_str(params, &["input", "svg"]).unwrap_or("");
    let optimized = svg.split_whitespace().collect::<Vec<_>>().join(" ").replace("> <", "><");
    Ok(json!({
        "mode": mode,
        "input_bytes": svg.len(),
        "output_bytes": optimized.len(),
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
