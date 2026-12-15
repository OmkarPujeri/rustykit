use std::collections::{BTreeMap, HashMap};

use regex::Regex;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::{get_bool, get_opt_str, get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "word-counter" => word_counter(params),
        "character-counter" => character_counter(params),
        "sentence-counter" => sentence_counter(params),
        "paragraph-counter" => paragraph_counter(params),
        "line-counter" => line_counter(params),
        "reading-time" => reading_time(params),
        "text-analyzer" => text_analyzer(params),
        "duplicate-word-finder" => duplicate_word_finder(params),
        "repeated-phrase-finder" => repeated_phrase_finder(params),
        "social-character-counter" => social_character_counter(params),
        "case-converter" => case_converter(params),
        "camel-case" => convert_case_mode("camel", params),
        "pascal-case" => convert_case_mode("pascal", params),
        "snake-case" => convert_case_mode("snake", params),
        "kebab-case" => convert_case_mode("kebab", params),
        "constant-case" => convert_case_mode("constant", params),
        "dot-case" => convert_case_mode("dot", params),
        "path-case" => convert_case_mode("path", params),
        "lowercase" => convert_case_mode("lower", params),
        "uppercase" => convert_case_mode("upper", params),
        "title-case" => convert_case_mode("title", params),
        "sentence-case" => convert_case_mode("sentence", params),
        "slug-generator" => slug_generator(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported stats/case mode: {mode}"
        ))),
    }
}

pub(crate) fn tokenize_words_plain(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-')
        .map(|w| w.trim_matches(|c: char| c == '\'' || c == '-'))
        .filter(|w| !w.is_empty())
        .map(|w| w.to_string())
        .collect()
}

fn count_sentences(text: &str) -> usize {
    let re = Regex::new(r"[.!?]+(?:\s|$)").expect("valid regex");
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let matches = re.find_iter(trimmed).count();
    if matches == 0 {
        1
    } else {
        matches
    }
}

fn count_paragraphs(text: &str) -> usize {
    text.split("\n\n")
        .filter(|p| !p.trim().is_empty())
        .count()
        .max(usize::from(!text.trim().is_empty()))
}

fn count_lines(text: &str) -> (usize, usize, usize) {
    if text.is_empty() {
        return (0, 0, 0);
    }
    let total = text.lines().count();
    let non_empty = text.lines().filter(|l| !l.trim().is_empty()).count();
    let empty = total - non_empty;
    (total, non_empty, empty)
}

fn word_counter(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let words = tokenize_words_plain(text);
    let chars = text.chars().count();
    let chars_no_spaces = text.chars().filter(|c| !c.is_whitespace()).count();
    let (lines, non_empty_lines, _) = count_lines(text);
    let sentences = count_sentences(text);
    let paragraphs = count_paragraphs(text);
    let unique_words = words
        .iter()
        .map(|w| w.to_lowercase())
        .collect::<std::collections::HashSet<_>>()
        .len();

    Ok(json!({
        "words": words.len(),
        "unique_words": unique_words,
        "characters": chars,
        "characters_no_spaces": chars_no_spaces,
        "sentences": sentences,
        "paragraphs": paragraphs,
        "lines": lines,
        "non_empty_lines": non_empty_lines,
    }))
}

fn character_counter(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let total = text.chars().count();
    let no_spaces = text.chars().filter(|c| !c.is_whitespace()).count();
    let spaces = total - no_spaces;
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let digits = text.chars().filter(|c| c.is_numeric()).count();
    let punctuation = text
        .chars()
        .filter(|c| c.is_ascii_punctuation())
        .count();
    let bytes = text.len();

    Ok(json!({
        "characters": total,
        "characters_no_spaces": no_spaces,
        "whitespace": spaces,
        "letters": letters,
        "digits": digits,
        "punctuation": punctuation,
        "utf8_bytes": bytes,
    }))
}

fn sentence_counter(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let count = count_sentences(text);
    let words = tokenize_words_plain(text).len();
    let avg_words = if count > 0 {
        words as f64 / count as f64
    } else {
        0.0
    };
    Ok(json!({
        "sentences": count,
        "words": words,
        "avg_words_per_sentence": avg_words,
    }))
}

fn paragraph_counter(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let paragraphs: Vec<&str> = text
        .split("\n\n")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    let count = paragraphs.len();
    Ok(json!({
        "paragraphs": count,
        "words": tokenize_words_plain(text).len(),
    }))
}

fn line_counter(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let (total, non_empty, empty) = count_lines(text);
    Ok(json!({
        "lines": total,
        "non_empty_lines": non_empty,
        "empty_lines": empty,
    }))
}

fn reading_time(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let wpm = get_usize(params, &["wpm", "words_per_minute"], 200).max(1);
    let speaking_wpm = get_usize(params, &["speaking_wpm"], 130).max(1);
    let words = tokenize_words_plain(text).len();
    let read_minutes = words as f64 / wpm as f64;
    let read_seconds = (read_minutes * 60.0).ceil() as usize;
    let speak_seconds = ((words as f64 / speaking_wpm as f64) * 60.0).ceil() as usize;

    Ok(json!({
        "words": words,
        "wpm": wpm,
        "reading_minutes": (read_minutes * 100.0).round() / 100.0,
        "reading_seconds": read_seconds,
        "reading_label": format!("{}m {}s", read_seconds / 60, read_seconds % 60),
        "speaking_seconds": speak_seconds,
        "speaking_label": format!("{}m {}s", speak_seconds / 60, speak_seconds % 60),
    }))
}

fn text_analyzer(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let words = tokenize_words_plain(text);
    let mut freq: HashMap<String, usize> = HashMap::new();
    let mut total_word_len = 0usize;
    for w in &words {
        total_word_len += w.chars().count();
        *freq.entry(w.to_lowercase()).or_insert(0) += 1;
    }

    let mut top_words: Vec<(String, usize)> = freq.iter().map(|(k, v)| (k.clone(), *v)).collect();
    top_words.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top_words.truncate(15);

    let sentences = count_sentences(text);
    let paragraphs = count_paragraphs(text);
    let (lines, non_empty_lines, _) = count_lines(text);
    let avg_word_len = if words.is_empty() {
        0.0
    } else {
        total_word_len as f64 / words.len() as f64
    };
    let lexical_diversity = if words.is_empty() {
        0.0
    } else {
        freq.len() as f64 / words.len() as f64
    };

    Ok(json!({
        "words": words.len(),
        "unique_words": freq.len(),
        "characters": text.chars().count(),
        "characters_no_spaces": text.chars().filter(|c| !c.is_whitespace()).count(),
        "sentences": sentences,
        "paragraphs": paragraphs,
        "lines": lines,
        "non_empty_lines": non_empty_lines,
        "avg_word_length": (avg_word_len * 100.0).round() / 100.0,
        "lexical_diversity": (lexical_diversity * 1000.0).round() / 1000.0,
        "top_words": top_words.into_iter().map(|(w, c)| json!({"word": w, "count": c})).collect::<Vec<_>>(),
    }))
}

fn duplicate_word_finder(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let min_count = get_usize(params, &["min_count"], 2).max(2);
    let case_sensitive = get_bool(params, &["case_sensitive"], false);
    let words = tokenize_words_plain(text);

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut consecutive = Vec::new();
    let mut prev: Option<String> = None;

    for (idx, w) in words.iter().enumerate() {
        let key = if case_sensitive {
            w.clone()
        } else {
            w.to_lowercase()
        };
        *counts.entry(key.clone()).or_insert(0) += 1;
        if let Some(p) = &prev {
            if *p == key {
                consecutive.push(json!({ "word": w, "word_index": idx }));
            }
        }
        prev = Some(key);
    }

    let mut duplicates: Vec<(String, usize)> = counts
        .into_iter()
        .filter(|(_, c)| *c >= min_count)
        .collect();
    duplicates.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    Ok(json!({
        "duplicates": duplicates.into_iter().map(|(w, c)| json!({"word": w, "count": c})).collect::<Vec<_>>(),
        "consecutive_duplicates": consecutive,
    }))
}

fn repeated_phrase_finder(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let min_words = get_usize(params, &["min_words", "ngram"], 2).max(2);
    let max_words = get_usize(params, &["max_words"], 4).max(min_words);
    let min_count = get_usize(params, &["min_count"], 2).max(2);

    let words: Vec<String> = tokenize_words_plain(text)
        .into_iter()
        .map(|w| w.to_lowercase())
        .collect();

    let mut phrases: HashMap<String, usize> = HashMap::new();
    for n in min_words..=max_words {
        if words.len() < n {
            continue;
        }
        for win in words.windows(n) {
            let phrase = win.join(" ");
            *phrases.entry(phrase).or_insert(0) += 1;
        }
    }

    let mut repeated: Vec<(String, usize)> = phrases
        .into_iter()
        .filter(|(_, c)| *c >= min_count)
        .collect();
    repeated.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.0.split_whitespace().count().cmp(&a.0.split_whitespace().count()))
            .then_with(|| a.0.cmp(&b.0))
    });

    Ok(json!({
        "count": repeated.len(),
        "phrases": repeated.into_iter().map(|(p, c)| json!({"phrase": p, "count": c})).collect::<Vec<_>>(),
    }))
}

fn social_character_counter(params: &Value) -> KitResult<Value> {
    let text = get_str(params, &["input", "text"])?;
    let chars = text.chars().count();
    let platforms = [
        ("x_twitter", 280usize),
        ("bluesky", 300),
        ("threads", 500),
        ("mastodon", 500),
        ("linkedin_post", 3000),
        ("instagram_caption", 2200),
        ("youtube_title", 100),
        ("sms_segment", 160),
    ];

    let results: Vec<Value> = platforms
        .iter()
        .map(|(name, limit)| {
            let remaining = (*limit as isize) - (chars as isize);
            json!({
                "platform": name,
                "limit": limit,
                "used": chars,
                "remaining": remaining,
                "fits": chars <= *limit,
            })
        })
        .collect();

    Ok(json!({
        "characters": chars,
        "words": tokenize_words_plain(text).len(),
        "platforms": results,
    }))
}

pub(crate) fn split_identifier_words(input: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = input.chars().collect();

    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !current.is_empty() {
                words.push(current.clone());
                current.clear();
            }
            continue;
        }
        let prev = i.checked_sub(1).and_then(|idx| chars.get(idx)).copied();
        let next = chars.get(i + 1).copied();
        let is_boundary = if let Some(p) = prev {
            if p.is_lowercase() && c.is_uppercase() {
                true
            } else if p.is_uppercase() && c.is_uppercase() && next.is_some_and(|n| n.is_lowercase()) {
                true
            } else {
                (p.is_alphabetic() && c.is_ascii_digit())
                    || (p.is_ascii_digit() && c.is_alphabetic())
            }
        } else {
            false
        };
        if is_boundary && !current.is_empty() {
            words.push(current.clone());
            current.clear();
        }
        current.push(c);
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

fn capitalize_word(w: &str) -> String {
    let mut chars = w.chars();
    match chars.next() {
        Some(first) => {
            let mut out = String::new();
            out.extend(first.to_uppercase());
            out.push_str(&chars.as_str().to_lowercase());
            out
        }
        None => String::new(),
    }
}

pub(crate) fn convert_case_str(input: &str, target: &str) -> KitResult<String> {
    let words = split_identifier_words(input);
    let out = match target {
        "camel" | "camelCase" | "camel-case" => words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                if i == 0 {
                    w.to_lowercase()
                } else {
                    capitalize_word(w)
                }
            })
            .collect::<String>(),
        "pascal" | "PascalCase" | "pascal-case" => {
            words.iter().map(|w| capitalize_word(w)).collect::<String>()
        }
        "snake" | "snake_case" | "snake-case" => words
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("_"),
        "kebab" | "kebab-case" => words
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("-"),
        "constant" | "CONSTANT_CASE" | "constant-case" | "screaming_snake" => words
            .iter()
            .map(|w| w.to_uppercase())
            .collect::<Vec<_>>()
            .join("_"),
        "dot" | "dot.case" | "dot-case" => words
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("."),
        "path" | "path/case" | "path-case" => words
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("/"),
        "lower" | "lowercase" => input.to_lowercase(),
        "upper" | "uppercase" => input.to_uppercase(),
        "title" | "title-case" | "Title Case" => {
            let minor = ["a", "an", "and", "as", "at", "but", "by", "for", "in", "nor", "of", "on", "or", "per", "the", "to", "vs"];
            let raw_words: Vec<&str> = input.split_whitespace().collect();
            let last_idx = raw_words.len().saturating_sub(1);
            raw_words
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    let low = w.to_lowercase();
                    if i > 0 && i < last_idx && minor.contains(&low.as_str()) {
                        low
                    } else {
                        capitalize_word(w)
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
        "sentence" | "sentence-case" => {
            let mut out = String::with_capacity(input.len());
            let mut cap_next = true;
            for c in input.chars() {
                if cap_next && c.is_alphabetic() {
                    out.extend(c.to_uppercase());
                    cap_next = false;
                } else {
                    out.extend(c.to_lowercase());
                    if c == '.' || c == '!' || c == '?' || c == '\n' {
                        cap_next = true;
                    }
                }
            }
            out
        }
        _ => {
            return Err(KitError::InvalidInput(format!(
                "Unsupported case format: '{target}'"
            )))
        }
    };
    Ok(out)
}

fn convert_case_mode(case_name: &str, params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let output = convert_case_str(input, case_name)?;
    Ok(json!({
        "output": output,
        "case": case_name,
    }))
}

fn case_converter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    if let Some(target) = get_opt_str(params, &["to", "case", "target"]) {
        let output = convert_case_str(input, target)?;
        return Ok(json!({
            "output": output,
            "case": target,
        }));
    }
    Ok(json!({
        "camel": convert_case_str(input, "camel")?,
        "pascal": convert_case_str(input, "pascal")?,
        "snake": convert_case_str(input, "snake")?,
        "kebab": convert_case_str(input, "kebab")?,
        "constant": convert_case_str(input, "constant")?,
        "dot": convert_case_str(input, "dot")?,
        "path": convert_case_str(input, "path")?,
        "lower": convert_case_str(input, "lower")?,
        "upper": convert_case_str(input, "upper")?,
        "title": convert_case_str(input, "title")?,
        "sentence": convert_case_str(input, "sentence")?,
    }))
}

fn slug_generator(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let sep = get_opt_str(params, &["separator"]).unwrap_or("-");
    let lowercase = get_bool(params, &["lowercase"], true);

    let words: Vec<String> = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|w| if lowercase { w.to_lowercase() } else { w.to_string() })
        .collect();
    let slug = words.join(sep);

    Ok(json!({
        "output": slug,
        "separator": sep,
    }))
}
