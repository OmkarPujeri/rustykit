use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use regex::Regex;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::{get_opt_str, get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "markdown-editor" | "markdown-preview" | "markdown-to-html" => markdown_to_html(mode, params),
        "html-to-markdown" => html_to_markdown(params),
        "markdown-toc" => markdown_toc(params),
        "markdown-link-extractor" => markdown_link_extractor(params),
        "markdown-formatter" => markdown_formatter(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported markdown mode: {mode}"
        ))),
    }
}

fn render_md_html(md: &str) -> String {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    let parser = Parser::new_ext(md, opts);
    let mut html_out = String::new();
    pulldown_cmark::html::push_html(&mut html_out, parser);
    html_out
}

fn slugify_heading(text: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in text.trim().to_lowercase().chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

fn heading_level_num(level: HeadingLevel) -> usize {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn extract_headings(md: &str) -> Vec<(usize, String, String)> {
    let parser = Parser::new(md);
    let mut headings = Vec::new();
    let mut current_level: Option<usize> = None;
    let mut current_text = String::new();

    for ev in parser {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                current_level = Some(heading_level_num(level));
                current_text.clear();
            }
            Event::Text(t) | Event::Code(t) => {
                if current_level.is_some() {
                    current_text.push_str(&t);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(lvl) = current_level.take() {
                    let title = current_text.trim().to_string();
                    let slug = slugify_heading(&title);
                    headings.push((lvl, title, slug));
                }
            }
            _ => {}
        }
    }
    headings
}

fn markdown_to_html(mode: &str, params: &Value) -> KitResult<Value> {
    let md = get_str(params, &["input", "markdown", "text"])?;
    let html = render_md_html(md);
    let headings = extract_headings(md);
    let word_count = md.split_whitespace().count();
    Ok(json!({
        "mode": mode,
        "html": html,
        "output": html,
        "headings": headings.iter().map(|(l, t, s)| json!({"level": l, "text": t, "slug": s})).collect::<Vec<_>>(),
        "word_count": word_count,
    }))
}

fn decode_basic_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
}

fn html_to_markdown(params: &Value) -> KitResult<Value> {
    let html = get_str(params, &["input", "html", "text"])?;
    let mut md = html.to_string();

    // Headings h1..h6
    for lvl in 1..=6 {
        let hashes = "#".repeat(lvl);
        let re = Regex::new(&format!(r"(?is)<h{lvl}[^>]*>(.*?)</h{lvl}>"))
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        md = re
            .replace_all(&md, |caps: &regex::Captures| {
                format!("\n\n{hashes} {}\n\n", caps[1].trim())
            })
            .to_string();
    }

    // Links
    let re_link = Regex::new(r#"(?is)<a[^>]*href\s*=\s*["']([^"']*)["'][^>]*>(.*?)</a>"#)
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    md = re_link
        .replace_all(&md, |caps: &regex::Captures| {
            format!("[{}]({})", caps[2].trim(), caps[1].trim())
        })
        .to_string();

    // Images
    let re_img = Regex::new(r#"(?is)<img[^>]*src\s*=\s*["']([^"']*)["'][^>]*alt\s*=\s*["']([^"']*)["'][^>]*>"#)
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    md = re_img
        .replace_all(&md, |caps: &regex::Captures| {
            format!("![{}]({})", caps[2].trim(), caps[1].trim())
        })
        .to_string();

    let re_pre = Regex::new(r"(?is)<pre[^>]*><code[^>]*>(.*?)</code></pre>")
        .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    md = re_pre
        .replace_all(&md, |caps: &regex::Captures| {
            format!("\n```\n{}\n```\n", caps[1].trim())
        })
        .to_string();

    let replacements = [
        (r"(?is)<(strong|b)[^>]*>(.*?)</(strong|b)>", "**$2**"),
        (r"(?is)<(em|i)[^>]*>(.*?)</(em|i)>", "*$2*"),
        (r"(?is)<(del|s)[^>]*>(.*?)</(del|s)>", "~~$2~~"),
        (r"(?is)<code[^>]*>(.*?)</code>", "`$1`"),
        (r"(?is)<blockquote[^>]*>(.*?)</blockquote>", "\n> $1\n"),
        (r"(?is)<li[^>]*>(.*?)</li>", "\n- $1"),
        (r"(?is)<p[^>]*>(.*?)</p>", "\n\n$1\n\n"),
        (r"(?is)<br\s*/?>", "  \n"),
        (r"(?is)<hr\s*/?>", "\n---\n"),
    ];
    for (pat, rep) in replacements {
        let re = Regex::new(pat).map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        md = re.replace_all(&md, rep).to_string();
    }

    // Strip remaining HTML tags
    let re_tags = Regex::new(r"(?s)<[^>]+>").map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    md = re_tags.replace_all(&md, "").to_string();
    md = decode_basic_html_entities(&md);

    // Collapse >2 consecutive blank lines
    let re_blanks = Regex::new(r"\n{3,}").map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
    let output = re_blanks.replace_all(&md, "\n\n").trim().to_string();

    Ok(json!({
        "output": output,
    }))
}

fn markdown_toc(params: &Value) -> KitResult<Value> {
    let md = get_str(params, &["input", "markdown", "text"])?;
    let max_depth = get_usize(params, &["max_depth", "depth"], 6).clamp(1, 6);
    let headings = extract_headings(md);
    let filtered: Vec<_> = headings
        .into_iter()
        .filter(|(lvl, _, _)| *lvl <= max_depth)
        .collect();

    let min_lvl = filtered.iter().map(|(l, _, _)| *l).min().unwrap_or(1);
    let lines: Vec<String> = filtered
        .iter()
        .map(|(lvl, title, slug)| {
            let indent = "  ".repeat(lvl.saturating_sub(min_lvl));
            format!("{indent}- [{title}](#{slug})")
        })
        .collect();
    let output = lines.join("\n");

    Ok(json!({
        "output": output,
        "count": filtered.len(),
        "items": filtered.iter().map(|(l, t, s)| json!({"level": l, "title": t, "slug": s})).collect::<Vec<_>>(),
    }))
}

fn markdown_link_extractor(params: &Value) -> KitResult<Value> {
    let md = get_str(params, &["input", "markdown", "text"])?;
    let parser = Parser::new(md);
    let mut links = Vec::new();
    let mut active_url: Option<String> = None;
    let mut active_title: Option<String> = None;
    let mut active_is_image = false;
    let mut active_text = String::new();

    for ev in parser {
        match ev {
            Event::Start(Tag::Link {
                dest_url, title, ..
            }) => {
                active_url = Some(dest_url.to_string());
                active_title = if title.is_empty() {
                    None
                } else {
                    Some(title.to_string())
                };
                active_is_image = false;
                active_text.clear();
            }
            Event::Start(Tag::Image {
                dest_url, title, ..
            }) => {
                active_url = Some(dest_url.to_string());
                active_title = if title.is_empty() {
                    None
                } else {
                    Some(title.to_string())
                };
                active_is_image = true;
                active_text.clear();
            }
            Event::Text(t) | Event::Code(t) => {
                if active_url.is_some() {
                    active_text.push_str(&t);
                }
            }
            Event::End(TagEnd::Link) | Event::End(TagEnd::Image) => {
                if let Some(url) = active_url.take() {
                    links.push(json!({
                        "url": url,
                        "text": active_text.trim(),
                        "title": active_title.take(),
                        "is_image": active_is_image,
                    }));
                }
            }
            _ => {}
        }
    }

    Ok(json!({
        "count": links.len(),
        "links": links,
    }))
}

fn markdown_formatter(params: &Value) -> KitResult<Value> {
    let md = get_str(params, &["input", "markdown", "text"])?;
    let bullet = get_opt_str(params, &["bullet"]).unwrap_or("-");
    let mut out_lines = Vec::new();
    let mut in_code_fence = false;
    let mut prev_blank = false;

    for raw_line in md.lines() {
        let trimmed_end = raw_line.trim_end();
        let trimmed = trimmed_end.trim_start();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            out_lines.push(trimmed_end.to_string());
            prev_blank = false;
            continue;
        }
        if in_code_fence {
            out_lines.push(trimmed_end.to_string());
            prev_blank = false;
            continue;
        }

        if trimmed.is_empty() {
            if !prev_blank && !out_lines.is_empty() {
                out_lines.push(String::new());
                prev_blank = true;
            }
            continue;
        }
        prev_blank = false;

        // Normalize ATX headings: ensure space after `#`s and blank line before/after
        if trimmed.starts_with('#') {
            let hashes = trimmed.chars().take_while(|&c| c == '#').count();
            if hashes <= 6 {
                let rest = trimmed[hashes..].trim();
                if !rest.is_empty() {
                    if out_lines.last().is_some_and(|l| !l.is_empty()) {
                        out_lines.push(String::new());
                    }
                    out_lines.push(format!("{} {rest}", "#".repeat(hashes)));
                    continue;
                }
            }
        }

        // Normalize unordered list markers (`* `, `+ `, `- `)
        let leading_spaces = raw_line.len() - raw_line.trim_start().len();
        if (trimmed.starts_with("* ") || trimmed.starts_with("+ ") || trimmed.starts_with("- "))
            && !trimmed.starts_with("---")
        {
            let content = trimmed[2..].trim_start();
            out_lines.push(format!("{}{} {content}", " ".repeat(leading_spaces), bullet));
            continue;
        }

        out_lines.push(trimmed_end.to_string());
    }

    while out_lines.last().is_some_and(|l| l.is_empty()) {
        out_lines.pop();
    }

    Ok(json!({
        "output": out_lines.join("\n"),
    }))
}
