use regex::RegexBuilder;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};
use similar::{ChangeTag, TextDiff};

use crate::{get_bool, get_opt_str, get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "regex-tester" => regex_tester(params),
        "regex-library" => regex_library(params),
        "regex-match-extractor" => regex_match_extractor(params),
        "regex-escape" => regex_escape(params),
        "regex-splitter" => regex_splitter(params),
        "diff-checker" | "text-diff" | "markdown-diff" => diff_checker(mode, params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported regex/diff mode: {mode}"
        ))),
    }
}

fn build_regex(pattern: &str, flags: &str) -> KitResult<regex::Regex> {
    let mut b = RegexBuilder::new(pattern);
    b.case_insensitive(flags.contains('i'))
        .multi_line(flags.contains('m'))
        .dot_matches_new_line(flags.contains('s'))
        .ignore_whitespace(flags.contains('x'));
    b.build()
        .map_err(|e| KitError::ParseError(format!("Invalid regular expression: {e}")))
}

fn regex_tester(params: &Value) -> KitResult<Value> {
    let pattern = get_str(params, &["pattern", "regex"])?;
    let input = get_str(params, &["input", "text"])?;
    let flags = get_opt_str(params, &["flags"]).unwrap_or("");
    let global = get_bool(params, &["global"], true) || flags.contains('g');

    let re = build_regex(pattern, flags)?;
    let mut matches = Vec::new();
    for caps in re.captures_iter(input) {
        let Some(full) = caps.get(0) else {
            continue;
        };
        let mut groups = Vec::new();
        for idx in 1..caps.len() {
            groups.push(caps.get(idx).map(|m| {
                json!({
                    "index": idx,
                    "value": m.as_str(),
                    "start": m.start(),
                    "end": m.end(),
                })
            }));
        }
        matches.push(json!({
            "match": full.as_str(),
            "start": full.start(),
            "end": full.end(),
            "groups": groups,
        }));
        if !global {
            break;
        }
    }

    let replaced = get_opt_str(params, &["replace", "replacement"]).map(|rep| {
        if global {
            re.replace_all(input, rep).to_string()
        } else {
            re.replace(input, rep).to_string()
        }
    });

    Ok(json!({
        "valid": true,
        "pattern": pattern,
        "flags": flags,
        "is_match": !matches.is_empty(),
        "match_count": matches.len(),
        "matches": matches,
        "replaced": replaced,
    }))
}

fn regex_library(params: &Value) -> KitResult<Value> {
    let query = get_opt_str(params, &["query", "search", "category"])
        .unwrap_or("")
        .to_lowercase();
    let patterns = [
        ("email", "Email Address", r"^[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}$", "Validates standard email addresses"),
        ("url", "HTTP/HTTPS URL", r"https?://[^\s/$.?#].[^\s]*", "Matches HTTP or HTTPS URLs"),
        ("ipv4", "IPv4 Address", r"\b(?:(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\.){3}(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\b", "Matches valid IPv4 addresses"),
        ("uuid", "UUID v4", r"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-4[0-9a-fA-F]{3}-[89abAB][0-9a-fA-F]{3}-[0-9a-fA-F]{12}\b", "Matches RFC 4122 UUID v4"),
        ("semver", "Semantic Version", r"^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$", "Matches SemVer 2.0.0 strings"),
        ("iso_date", "ISO 8601 Date", r"^\d{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12]\d|3[01])$", "Matches YYYY-MM-DD dates"),
        ("hex_color", "Hex Color", r"^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$", "Matches CSS hex colors"),
        ("slug", "URL Slug", r"^[a-z0-9]+(?:-[a-z0-9]+)*$", "Matches lowercase hyphenated slugs"),
        ("jwt", "JWT Token", r"^[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+$", "Matches 3-part JWT format"),
        ("phone_e164", "E.164 Phone", r"^\+[1-9]\d{1,14}$", "Matches international E.164 phone numbers"),
    ];

    let filtered: Vec<Value> = patterns
        .iter()
        .filter(|(id, name, _, desc)| {
            query.is_empty()
                || id.contains(&query)
                || name.to_lowercase().contains(&query)
                || desc.to_lowercase().contains(&query)
        })
        .map(|(id, name, pat, desc)| {
            json!({
                "id": id,
                "name": name,
                "pattern": pat,
                "description": desc,
            })
        })
        .collect();

    Ok(json!({
        "count": filtered.len(),
        "patterns": filtered,
    }))
}

fn regex_match_extractor(params: &Value) -> KitResult<Value> {
    let pattern = get_str(params, &["pattern", "regex"])?;
    let input = get_str(params, &["input", "text"])?;
    let flags = get_opt_str(params, &["flags"]).unwrap_or("");
    let group_idx = get_usize(params, &["group"], 0);
    let unique = get_bool(params, &["unique"], false);

    let re = build_regex(pattern, flags)?;
    let mut extracted = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for caps in re.captures_iter(input) {
        if let Some(m) = caps.get(group_idx) {
            let val = m.as_str().to_string();
            if !unique || seen.insert(val.clone()) {
                extracted.push(val);
            }
        }
    }

    Ok(json!({
        "count": extracted.len(),
        "matches": extracted,
        "output": extracted.join("\n"),
    }))
}

fn regex_escape(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let escaped = regex::escape(input);
    Ok(json!({
        "input": input,
        "output": escaped,
    }))
}

fn regex_splitter(params: &Value) -> KitResult<Value> {
    let pattern = get_str(params, &["pattern", "regex"])?;
    let input = get_str(params, &["input", "text"])?;
    let flags = get_opt_str(params, &["flags"]).unwrap_or("");
    let remove_empty = get_bool(params, &["remove_empty"], false);
    let re = build_regex(pattern, flags)?;

    let parts: Vec<String> = re
        .split(input)
        .filter(|s| !remove_empty || !s.is_empty())
        .map(|s| s.to_string())
        .collect();

    Ok(json!({
        "count": parts.len(),
        "parts": parts,
        "output": parts.join("\n"),
    }))
}

fn diff_checker(mode: &str, params: &Value) -> KitResult<Value> {
    let left = get_str(params, &["left", "original", "input", "a"])?;
    let right = get_str(params, &["right", "modified", "compare_to", "b"])?;

    let line_diff = TextDiff::from_lines(left, right);
    let mut additions = 0usize;
    let mut deletions = 0usize;
    let mut unchanged = 0usize;
    let mut line_changes = Vec::new();

    for change in line_diff.iter_all_changes() {
        let tag = match change.tag() {
            ChangeTag::Delete => {
                deletions += 1;
                "delete"
            }
            ChangeTag::Insert => {
                additions += 1;
                "insert"
            }
            ChangeTag::Equal => {
                unchanged += 1;
                "equal"
            }
        };
        line_changes.push(json!({
            "tag": tag,
            "old_index": change.old_index(),
            "new_index": change.new_index(),
            "value": change.value(),
        }));
    }

    let word_diff = TextDiff::from_words(left, right);
    let word_changes: Vec<Value> = word_diff
        .iter_all_changes()
        .map(|c| {
            let tag = match c.tag() {
                ChangeTag::Delete => "delete",
                ChangeTag::Insert => "insert",
                ChangeTag::Equal => "equal",
            };
            json!({
                "tag": tag,
                "value": c.value(),
            })
        })
        .collect();

    let unified = line_diff
        .unified_diff()
        .context_radius(3)
        .header("original", "modified")
        .to_string();

    Ok(json!({
        "mode": mode,
        "identical": left == right,
        "additions": additions,
        "deletions": deletions,
        "unchanged": unchanged,
        "unified_diff": unified,
        "line_hunks": line_changes,
        "word_diff": word_changes,
    }))
}
