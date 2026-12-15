use std::collections::HashSet;

use rand::seq::SliceRandom;
use rand::SeedableRng;
use regex::{Regex, RegexBuilder};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::{get_bool, get_opt_str, get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "text-cleaner" => text_cleaner(params),
        "find-replace" => find_replace(params),
        "remove-duplicate-lines" => remove_duplicate_lines(params),
        "sort-lines" => sort_lines(params),
        "reverse-lines" => reverse_lines(params),
        "remove-empty-lines" => remove_empty_lines(params),
        "shuffle-lines" => shuffle_lines(params),
        "trim-whitespace" => trim_whitespace(params),
        "remove-extra-spaces" => remove_extra_spaces(params),
        "line-numbers" => line_numbers(params),
        "whitespace-visualizer" => whitespace_visualizer(params),
        "strip-html-tags" => strip_html_tags(params),
        "smart-quotes" => smart_quotes(params),
        "text-redactor" => text_redactor(params),
        "extract-urls" => extract_pattern(
            params,
            r#"https?://[^\s<>"'\)\]]+"#,
            "urls",
        ),
        "extract-emails" => extract_pattern(
            params,
            r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}",
            "emails",
        ),
        "extract-hashtags" => extract_pattern(
            params,
            r"(?:^|\s)(#[A-Za-z0-9_]+)",
            "hashtags",
        ),
        "extract-mentions" => extract_pattern(
            params,
            r"(?:^|\s)(@[A-Za-z0-9_.]+)",
            "mentions",
        ),
        "extract-numbers" => extract_pattern(
            params,
            r"-?\d+(?:\.\d+)?",
            "numbers",
        ),
        "extract-phone-numbers" => extract_pattern(
            params,
            r"(?:\+?\d{1,3}[\s.-]?)?(?:\(\d{2,4}\)|\d{2,4})[\s.-]?\d{3,4}[\s.-]?\d{3,4}",
            "phone_numbers",
        ),
        "thread-splitter" => thread_splitter(params),
        "caption-formatter" => caption_formatter(params),
        "line-break-formatter" => line_break_formatter(params),
        "hashtag-formatter" => hashtag_formatter(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported cleaner/extractor mode: {mode}"
        ))),
    }
}

fn text_cleaner(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let trim_lines = get_bool(params, &["trim_lines"], true);
    let remove_empty = get_bool(params, &["remove_empty_lines"], true);
    let collapse_spaces = get_bool(params, &["collapse_spaces"], true);
    let strip_html = get_bool(params, &["strip_html"], false);

    let mut text = input.replace("\r\n", "\n").replace('\r', "\n");
    if strip_html {
        let re = Regex::new(r"(?s)<[^>]+>").map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        text = re.replace_all(&text, "").to_string();
    }

    let re_spaces = Regex::new(r"[ \t]+").map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    let mut lines = Vec::new();
    for line in text.lines() {
        let mut l = line.to_string();
        if collapse_spaces {
            l = re_spaces.replace_all(&l, " ").to_string();
        }
        if trim_lines {
            l = l.trim().to_string();
        }
        if remove_empty && l.is_empty() {
            continue;
        }
        lines.push(l);
    }

    let output = lines.join("\n");
    Ok(json!({
        "output": output,
        "original_length": input.chars().count(),
        "cleaned_length": output.chars().count(),
        "line_count": lines.len(),
    }))
}

fn find_replace(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let find = get_str(params, &["find", "search", "pattern"])?;
    let replace = get_opt_str(params, &["replace", "replacement"]).unwrap_or("");
    let use_regex = get_bool(params, &["regex", "is_regex"], false);
    let case_sensitive = get_bool(params, &["case_sensitive"], true);

    if use_regex {
        let re = RegexBuilder::new(find)
            .case_insensitive(!case_sensitive)
            .build()
            .map_err(|e| KitError::ParseError(format!("Invalid regex: {e}")))?;
        let matches = re.find_iter(input).count();
        let output = re.replace_all(input, replace).to_string();
        return Ok(json!({
            "output": output,
            "replacements": matches,
        }));
    }

    if case_sensitive {
        let matches = input.matches(find).count();
        let output = input.replace(find, replace);
        Ok(json!({
            "output": output,
            "replacements": matches,
        }))
    } else {
        let escaped = regex::escape(find);
        let re = RegexBuilder::new(&escaped)
            .case_insensitive(true)
            .build()
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        let matches = re.find_iter(input).count();
        let output = re.replace_all(input, regex::NoExpand(replace)).to_string();
        Ok(json!({
            "output": output,
            "replacements": matches,
        }))
    }
}

fn remove_duplicate_lines(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let case_sensitive = get_bool(params, &["case_sensitive"], true);
    let trim = get_bool(params, &["trim"], false);

    let mut seen = HashSet::new();
    let mut kept = Vec::new();
    let mut total = 0usize;

    for line in input.lines() {
        total += 1;
        let normalized = if trim { line.trim() } else { line };
        let key = if case_sensitive {
            normalized.to_string()
        } else {
            normalized.to_lowercase()
        };
        if seen.insert(key) {
            kept.push(if trim { normalized.to_string() } else { line.to_string() });
        }
    }

    let kept_len = kept.len();
    Ok(json!({
        "output": kept.join("\n"),
        "original_lines": total,
        "unique_lines": kept_len,
        "removed_lines": total.saturating_sub(kept_len),
    }))
}

fn sort_lines(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let order = get_opt_str(params, &["order", "direction"]).unwrap_or("asc");
    let numeric = get_bool(params, &["numeric"], false);
    let case_sensitive = get_bool(params, &["case_sensitive"], true);
    let desc = order.eq_ignore_ascii_case("desc") || order.eq_ignore_ascii_case("descending");

    let mut lines: Vec<&str> = input.lines().collect();
    lines.sort_by(|a, b| {
        let ord = if numeric {
            match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
                (Ok(na), Ok(nb)) => na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal),
                _ => a.cmp(b),
            }
        } else if case_sensitive {
            a.cmp(b)
        } else {
            a.to_lowercase().cmp(&b.to_lowercase())
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });

    Ok(json!({
        "output": lines.join("\n"),
        "line_count": lines.len(),
    }))
}

fn reverse_lines(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let mut lines: Vec<&str> = input.lines().collect();
    lines.reverse();
    Ok(json!({
        "output": lines.join("\n"),
        "line_count": lines.len(),
    }))
}

fn remove_empty_lines(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let whitespace_is_empty = get_bool(params, &["whitespace_only"], true);
    let lines: Vec<&str> = input.lines().collect();
    let total = lines.len();
    let kept: Vec<&str> = lines
        .into_iter()
        .filter(|l| {
            if whitespace_is_empty {
                !l.trim().is_empty()
            } else {
                !l.is_empty()
            }
        })
        .collect();

    Ok(json!({
        "output": kept.join("\n"),
        "original_lines": total,
        "remaining_lines": kept.len(),
        "removed_lines": total.saturating_sub(kept.len()),
    }))
}

fn shuffle_lines(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let mut lines: Vec<&str> = input.lines().collect();
    let seed = params.get("seed").and_then(|v| v.as_u64());
    let mut rng: rand::rngs::StdRng = match seed {
        Some(s) => SeedableRng::seed_from_u64(s),
        None => SeedableRng::from_entropy(),
    };
    lines.shuffle(&mut rng);
    Ok(json!({
        "output": lines.join("\n"),
        "line_count": lines.len(),
    }))
}

fn trim_whitespace(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let per_line = get_bool(params, &["per_line"], true);
    let mode = get_opt_str(params, &["trim_mode"]).unwrap_or("both");

    let trim_fn = |s: &str| -> String {
        match mode {
            "start" | "left" => s.trim_start().to_string(),
            "end" | "right" => s.trim_end().to_string(),
            _ => s.trim().to_string(),
        }
    };

    let output = if per_line {
        input.lines().map(trim_fn).collect::<Vec<_>>().join("\n")
    } else {
        trim_fn(input)
    };

    Ok(json!({
        "output": output,
    }))
}

fn remove_extra_spaces(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let collapse_newlines = get_bool(params, &["collapse_newlines"], false);
    let re_h = Regex::new(r"[ \t]{2,}").map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    let mut output = input
        .lines()
        .map(|l| re_h.replace_all(l.trim(), " ").to_string())
        .collect::<Vec<_>>()
        .join("\n");

    if collapse_newlines {
        let re_n = Regex::new(r"\n{3,}").map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        output = re_n.replace_all(&output, "\n\n").to_string();
    }

    Ok(json!({
        "output": output,
    }))
}

fn line_numbers(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let start = get_usize(params, &["start"], 1);
    let sep = get_opt_str(params, &["separator"]).unwrap_or(": ");
    let pad = get_bool(params, &["pad"], true);

    let lines: Vec<&str> = input.lines().collect();
    let max_num = start + lines.len();
    let width = max_num.to_string().len();

    let numbered: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let n = start + i;
            if pad {
                format!("{n:>width$}{sep}{line}")
            } else {
                format!("{n}{sep}{line}")
            }
        })
        .collect();

    Ok(json!({
        "output": numbered.join("\n"),
        "line_count": lines.len(),
    }))
}

pub fn visualize_whitespace(input: &str) -> (String, usize, usize, usize) {
    let mut spaces = 0usize;
    let mut tabs = 0usize;
    let mut newlines = 0usize;
    let mut out = String::with_capacity(input.len() * 2);

    for ch in input.chars() {
        match ch {
            ' ' => {
                spaces += 1;
                out.push('·');
            }
            '\t' => {
                tabs += 1;
                out.push_str("→   ");
            }
            '\n' => {
                newlines += 1;
                out.push_str("↵\n");
            }
            '\r' => {
                out.push('␍');
            }
            other => out.push(other),
        }
    }
    (out, spaces, tabs, newlines)
}

fn whitespace_visualizer(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let (output, spaces, tabs, newlines) = visualize_whitespace(input);
    Ok(json!({
        "output": output,
        "spaces": spaces,
        "tabs": tabs,
        "newlines": newlines,
    }))
}

fn strip_html_tags(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "html", "text"])?;
    let re_script_style = Regex::new(r"(?is)<(script|style)[^>]*>.*?</(script|style)>")
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    let without_scripts = re_script_style.replace_all(input, "");
    let re_tags = Regex::new(r"(?s)<[^>]+>").map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    let stripped = re_tags
        .replace_all(&without_scripts, "")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");

    Ok(json!({
        "output": stripped.trim(),
    }))
}

fn smart_quotes(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let direction = get_opt_str(params, &["direction", "to"]).unwrap_or("smart");

    if direction == "straight" || direction == "dumb" {
        let output = input
            .replace(['\u{201C}', '\u{201D}'], "\"")
            .replace(['\u{2018}', '\u{2019}'], "'")
            .replace('\u{2014}', "--")
            .replace('\u{2013}', "-")
            .replace('\u{2026}', "...");
        return Ok(json!({ "output": output, "direction": "straight" }));
    }

    let mut out = String::with_capacity(input.len() + 16);
    let chars: Vec<char> = input.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).and_then(|j| chars.get(j)).copied();
        let next = chars.get(i + 1).copied();
        match c {
            '"' => {
                let is_open = prev.is_none_or(|p| p.is_whitespace() || matches!(p, '(' | '[' | '{' | '—'));
                out.push(if is_open { '\u{201C}' } else { '\u{201D}' });
            }
            '\'' => {
                let is_apostrophe = prev.is_some_and(|p| p.is_alphanumeric())
                    && next.is_some_and(|n| n.is_alphanumeric());
                if is_apostrophe {
                    out.push('\u{2019}');
                } else {
                    let is_open = prev.is_none_or(|p| p.is_whitespace() || matches!(p, '(' | '[' | '{' | '\u{201C}'));
                    out.push(if is_open { '\u{2018}' } else { '\u{2019}' });
                }
            }
            _ => out.push(c),
        }
    }
    let output = out.replace("...", "\u{2026}").replace("--", "\u{2014}");
    Ok(json!({ "output": output, "direction": "smart" }))
}

fn text_redactor(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let mask = get_opt_str(params, &["mask", "replacement"]).unwrap_or("[REDACTED]");
    let redact_emails = get_bool(params, &["emails"], true);
    let redact_phones = get_bool(params, &["phones"], true);
    let redact_ips = get_bool(params, &["ips"], true);
    let redact_cards = get_bool(params, &["cards"], true);

    let mut out = input.to_string();
    let mut redactions = 0usize;

    if redact_emails {
        let re = Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}")
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        redactions += re.find_iter(&out).count();
        out = re.replace_all(&out, mask).to_string();
    }
    if redact_cards {
        let re = Regex::new(r"\b(?:\d[ -]*?){13,16}\b")
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        redactions += re.find_iter(&out).count();
        out = re.replace_all(&out, mask).to_string();
    }
    if redact_ips {
        let re = Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}\b")
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        redactions += re.find_iter(&out).count();
        out = re.replace_all(&out, mask).to_string();
    }
    if redact_phones {
        let re = Regex::new(r"(?:\+?\d{1,3}[\s.-]?)?(?:\(\d{2,4}\)|\d{2,4})[\s.-]?\d{3,4}[\s.-]?\d{3,4}")
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        redactions += re.find_iter(&out).count();
        out = re.replace_all(&out, mask).to_string();
    }
    if let Some(custom) = get_opt_str(params, &["pattern"]) {
        if !custom.is_empty() {
            let re = Regex::new(custom)
                .map_err(|e| KitError::ParseError(format!("Invalid redaction regex: {e}")))?;
            redactions += re.find_iter(&out).count();
            out = re.replace_all(&out, mask).to_string();
        }
    }

    Ok(json!({
        "output": out,
        "redactions": redactions,
    }))
}

fn extract_pattern(params: &Value, pattern: &str, field_name: &str) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let unique = get_bool(params, &["unique", "deduplicate"], true);
    let re = Regex::new(pattern).map_err(|e| KitError::ExecutionFailed(e.to_string()))?;

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for caps in re.captures_iter(input) {
        let raw = caps
            .get(1)
            .or_else(|| caps.get(0))
            .map(|m| m.as_str().trim())
            .unwrap_or("");
        if raw.is_empty() {
            continue;
        }
        if !unique || seen.insert(raw.to_string()) {
            items.push(raw.to_string());
        }
    }

    Ok(json!({
        field_name: items,
        "items": items,
        "count": items.len(),
        "output": items.join("\n"),
    }))
}

fn thread_splitter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let max_len = get_usize(params, &["max_length", "limit"], 280).clamp(40, 2000);
    let add_numbering = get_bool(params, &["numbering"], true);

    let reserve = if add_numbering { 8 } else { 0 };
    let chunk_limit = max_len.saturating_sub(reserve).max(20);

    let words: Vec<&str> = input.split_whitespace().collect();
    let mut chunks = Vec::new();
    let mut current = String::new();

    for word in words {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= chunk_limit {
            current.push(' ');
            current.push_str(word);
        } else {
            chunks.push(current);
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }

    let total = chunks.len();
    let posts: Vec<String> = chunks
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            if add_numbering && total > 1 {
                format!("{c} ({}/{total})", i + 1)
            } else {
                c
            }
        })
        .collect();

    Ok(json!({
        "posts": posts,
        "count": posts.len(),
        "max_length": max_len,
    }))
}

fn caption_formatter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let bullet = get_opt_str(params, &["bullet"]).unwrap_or("•");
    let spacer = get_opt_str(params, &["spacer"]).unwrap_or("⠀");
    let hashtags = get_opt_str(params, &["hashtags"]).unwrap_or("");

    let mut lines: Vec<String> = Vec::new();
    for raw in input.lines() {
        let t = raw.trim();
        if t.is_empty() {
            lines.push(spacer.to_string());
        } else if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            lines.push(format!("{bullet} {rest}"));
        } else {
            lines.push(t.to_string());
        }
    }
    if !hashtags.trim().is_empty() {
        lines.push(spacer.to_string());
        lines.push(hashtags.trim().to_string());
    }

    let output = lines.join("\n");
    Ok(json!({
        "output": output.clone(),
        "characters": output.chars().count(),
    }))
}

fn line_break_formatter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let platform = get_opt_str(params, &["platform", "style"]).unwrap_or("instagram");
    let output = match platform {
        "html" => input.lines().collect::<Vec<_>>().join("<br>\n"),
        "markdown" => input.lines().collect::<Vec<_>>().join("  \n"),
        "single" | "unwrap" => input
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        _ => input
            .lines()
            .map(|l| if l.trim().is_empty() { "⠀" } else { l.trim_end() })
            .collect::<Vec<_>>()
            .join("\n"),
    };

    Ok(json!({
        "output": output,
        "platform": platform,
    }))
}

fn hashtag_formatter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text", "tags"])?;
    let style = get_opt_str(params, &["style"]).unwrap_or("pascal");

    let raw_tags: Vec<&str> = input
        .split([',', '\n', ' ', ';'])
        .map(|s| s.trim().trim_start_matches('#'))
        .filter(|s| !s.is_empty())
        .collect();

    let mut seen = HashSet::new();
    let mut formatted = Vec::new();
    for tag in raw_tags {
        let clean: String = tag.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect();
        if clean.is_empty() {
            continue;
        }
        let body = match style {
            "lower" | "lowercase" => clean.to_lowercase(),
            "upper" | "uppercase" => clean.to_uppercase(),
            _ => {
                let mut chars = clean.chars();
                match chars.next() {
                    Some(f) => format!("{}{}", f.to_uppercase(), chars.as_str()),
                    None => continue,
                }
            }
        };
        let hashtag = format!("#{body}");
        if seen.insert(hashtag.to_lowercase()) {
            formatted.push(hashtag);
        }
    }

    Ok(json!({
        "hashtags": formatted,
        "count": formatted.len(),
        "output": formatted.join(" "),
    }))
}
