mod cleaners_extractors;
mod fancy_ipsum;
mod markdown;
mod stats_case;

use rustykit_core::{KitError, KitResult};
use serde_json::Value;

pub(crate) fn get_opt_str<'a>(params: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = params.get(*k).and_then(|v| v.as_str()) {
            return Some(s);
        }
    }
    None
}

pub(crate) fn get_str<'a>(params: &'a Value, keys: &[&str]) -> KitResult<&'a str> {
    get_opt_str(params, keys).ok_or_else(|| {
        KitError::InvalidInput(format!(
            "Missing required string parameter ({})",
            keys.join(" | ")
        ))
    })
}

pub(crate) fn get_bool(params: &Value, keys: &[&str], default: bool) -> bool {
    for k in keys {
        if let Some(b) = params.get(*k).and_then(|v| v.as_bool()) {
            return b;
        }
    }
    default
}

pub(crate) fn get_usize(params: &Value, keys: &[&str], default: usize) -> usize {
    for k in keys {
        if let Some(u) = params.get(*k).and_then(|v| v.as_u64()) {
            return u as usize;
        }
    }
    default
}

/// Execute any Markdown, text analysis, case conversion, line cleaning, extractor, or Unicode text mode.
pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        "markdown-editor"
        | "markdown-preview"
        | "markdown-to-html"
        | "html-to-markdown"
        | "markdown-toc"
        | "markdown-link-extractor"
        | "markdown-formatter" => markdown::handle(mode, &params),

        "word-counter"
        | "character-counter"
        | "sentence-counter"
        | "paragraph-counter"
        | "line-counter"
        | "reading-time"
        | "text-analyzer"
        | "duplicate-word-finder"
        | "repeated-phrase-finder"
        | "social-character-counter"
        | "case-converter"
        | "camel-case"
        | "pascal-case"
        | "snake-case"
        | "kebab-case"
        | "constant-case"
        | "dot-case"
        | "path-case"
        | "lowercase"
        | "uppercase"
        | "title-case"
        | "sentence-case"
        | "slug-generator" => stats_case::handle(mode, &params),

        "text-cleaner"
        | "find-replace"
        | "remove-duplicate-lines"
        | "sort-lines"
        | "reverse-lines"
        | "remove-empty-lines"
        | "shuffle-lines"
        | "trim-whitespace"
        | "remove-extra-spaces"
        | "line-numbers"
        | "whitespace-visualizer"
        | "strip-html-tags"
        | "smart-quotes"
        | "text-redactor"
        | "extract-urls"
        | "extract-emails"
        | "extract-hashtags"
        | "extract-mentions"
        | "extract-numbers"
        | "extract-phone-numbers"
        | "thread-splitter"
        | "caption-formatter"
        | "line-break-formatter"
        | "hashtag-formatter" => cleaners_extractors::handle(mode, &params),

        "fancy-text-generator"
        | "bold-text-generator"
        | "italic-text-generator"
        | "cursive-text-generator"
        | "strikethrough-text"
        | "upside-down-text"
        | "small-caps-text"
        | "bubble-text"
        | "fancy-to-plain-text"
        | "lorem-ipsum" => fancy_ipsum::handle(mode, &params),

        _ => Err(KitError::UnsupportedFormat(format!(
            "Unknown engine-text mode: {mode}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_markdown_modes() {
        let md = "# Title\n\n## Sub Section\n\nVisit [Rust](https://rust-lang.org) and ![Logo](logo.png).\n\n* item 1\n+ item 2";
        let html = execute("markdown-to-html", json!({ "input": md })).unwrap();
        assert!(html["html"].as_str().unwrap().contains("<h1>Title</h1>"));
        assert!(execute("markdown-editor", json!({ "input": md })).is_ok());
        assert!(execute("markdown-preview", json!({ "input": md })).is_ok());

        let back = execute("html-to-markdown", json!({ "input": "<h1>Hello</h1><p>World <strong>bold</strong></p>" })).unwrap();
        assert!(back["output"].as_str().unwrap().contains("# Hello"));
        assert!(back["output"].as_str().unwrap().contains("**bold**"));

        let toc = execute("markdown-toc", json!({ "input": md })).unwrap();
        assert_eq!(toc["count"], 2);
        assert!(toc["output"].as_str().unwrap().contains("#sub-section"));

        let links = execute("markdown-link-extractor", json!({ "input": md })).unwrap();
        assert_eq!(links["count"], 2);

        let fmt = execute("markdown-formatter", json!({ "input": "##Heading\n* one\n+ two" })).unwrap();
        assert!(fmt["output"].as_str().unwrap().contains("## Heading"));
        assert!(fmt["output"].as_str().unwrap().contains("- one"));
    }

    #[test]
    fn test_stats_and_case_modes() {
        let sample = "Hello world! Hello again. Rust is fast.\n\nSecond paragraph here.";
        assert_eq!(execute("word-counter", json!({ "input": sample })).unwrap()["words"], 10);
        assert_eq!(execute("sentence-counter", json!({ "input": sample })).unwrap()["sentences"], 4);
        assert_eq!(execute("paragraph-counter", json!({ "input": sample })).unwrap()["paragraphs"], 2);
        assert_eq!(execute("line-counter", json!({ "input": "a\nb\n\nc" })).unwrap()["empty_lines"], 1);
        assert!(execute("character-counter", json!({ "input": "abc 123!" })).unwrap()["digits"] == 3);
        assert!(execute("reading-time", json!({ "input": sample })).unwrap()["reading_seconds"].as_u64().unwrap() >= 1);
        assert!(execute("text-analyzer", json!({ "input": sample })).unwrap()["unique_words"].as_u64().unwrap() > 0);
        assert_eq!(execute("duplicate-word-finder", json!({ "input": "one two one three" })).unwrap()["duplicates"][0]["word"], "one");
        assert_eq!(execute("repeated-phrase-finder", json!({ "input": "fast rust fast rust code" })).unwrap()["phrases"][0]["phrase"], "fast rust");
        assert!(execute("social-character-counter", json!({ "input": "hi" })).unwrap()["platforms"][0]["fits"] == true);

        assert_eq!(execute("camel-case", json!({ "input": "hello_world_test" })).unwrap()["output"], "helloWorldTest");
        assert_eq!(execute("pascal-case", json!({ "input": "hello world" })).unwrap()["output"], "HelloWorld");
        assert_eq!(execute("snake-case", json!({ "input": "helloWorld" })).unwrap()["output"], "hello_world");
        assert_eq!(execute("kebab-case", json!({ "input": "Hello World" })).unwrap()["output"], "hello-world");
        assert_eq!(execute("constant-case", json!({ "input": "helloWorld" })).unwrap()["output"], "HELLO_WORLD");
        assert_eq!(execute("dot-case", json!({ "input": "helloWorld" })).unwrap()["output"], "hello.world");
        assert_eq!(execute("path-case", json!({ "input": "helloWorld" })).unwrap()["output"], "hello/world");
        assert_eq!(execute("lowercase", json!({ "input": "ABC" })).unwrap()["output"], "abc");
        assert_eq!(execute("uppercase", json!({ "input": "abc" })).unwrap()["output"], "ABC");
        assert_eq!(execute("title-case", json!({ "input": "the lord of the rings" })).unwrap()["output"], "The Lord of the Rings");
        assert_eq!(execute("sentence-case", json!({ "input": "HELLO. world!" })).unwrap()["output"], "Hello. World!");
        assert_eq!(execute("slug-generator", json!({ "input": "RustyKit 2.0 Launch!" })).unwrap()["output"], "rustykit-2-0-launch");
        assert_eq!(execute("case-converter", json!({ "input": "myVar" })).unwrap()["snake"], "my_var");
    }

    #[test]
    fn test_cleaners_extractors_and_social() {
        assert_eq!(execute("text-cleaner", json!({ "input": "  a   b \n\n  c  " })).unwrap()["output"], "a b\nc");
        assert_eq!(execute("find-replace", json!({ "input": "foo bar foo", "find": "foo", "replace": "baz" })).unwrap()["output"], "baz bar baz");
        assert_eq!(execute("remove-duplicate-lines", json!({ "input": "a\nb\na" })).unwrap()["unique_lines"], 2);
        assert_eq!(execute("sort-lines", json!({ "input": "c\na\nb" })).unwrap()["output"], "a\nb\nc");
        assert_eq!(execute("reverse-lines", json!({ "input": "1\n2\n3" })).unwrap()["output"], "3\n2\n1");
        assert_eq!(execute("remove-empty-lines", json!({ "input": "1\n\n2" })).unwrap()["output"], "1\n2");
        assert_eq!(execute("shuffle-lines", json!({ "input": "1\n2\n3", "seed": 7 })).unwrap()["line_count"], 3);
        assert_eq!(execute("trim-whitespace", json!({ "input": "  hi  \n  ok  " })).unwrap()["output"], "hi\nok");
        assert_eq!(execute("remove-extra-spaces", json!({ "input": "a    b" })).unwrap()["output"], "a b");
        assert_eq!(execute("line-numbers", json!({ "input": "x\ny" })).unwrap()["output"], "1: x\n2: y");
        assert_eq!(execute("whitespace-visualizer", json!({ "input": "a b\tc\n" })).unwrap()["spaces"], 1);
        assert_eq!(execute("strip-html-tags", json!({ "input": "<p>Hello <b>World</b></p>" })).unwrap()["output"], "Hello World");
        assert!(execute("smart-quotes", json!({ "input": "\"Hello,\" she said." })).unwrap()["output"].as_str().unwrap().contains('\u{201C}'));
        assert!(execute("text-redactor", json!({ "input": "Contact a@b.com or 192.168.1.1" })).unwrap()["redactions"].as_u64().unwrap() >= 2);

        assert_eq!(execute("extract-urls", json!({ "input": "see https://rust-lang.org today" })).unwrap()["count"], 1);
        assert_eq!(execute("extract-emails", json!({ "input": "mail me at ada@example.com" })).unwrap()["count"], 1);
        assert_eq!(execute("extract-hashtags", json!({ "input": "love #rust and #wasm" })).unwrap()["count"], 2);
        assert_eq!(execute("extract-mentions", json!({ "input": "hi @ada and @bob" })).unwrap()["count"], 2);
        assert_eq!(execute("extract-numbers", json!({ "input": "x=42, y=-3.5" })).unwrap()["count"], 2);
        assert_eq!(execute("extract-phone-numbers", json!({ "input": "call +1 555-123-4567" })).unwrap()["count"], 1);

        let thread = execute("thread-splitter", json!({ "input": "word ".repeat(80), "max_length": 100 })).unwrap();
        assert!(thread["count"].as_u64().unwrap() >= 3);
        assert!(execute("caption-formatter", json!({ "input": "Hook\n\n- Point 1", "hashtags": "#rust" })).unwrap()["output"].as_str().unwrap().contains("• Point 1"));
        assert!(execute("line-break-formatter", json!({ "input": "a\nb", "platform": "html" })).unwrap()["output"].as_str().unwrap().contains("<br>"));
        assert_eq!(execute("hashtag-formatter", json!({ "input": "rust, web_dev, rust" })).unwrap()["output"], "#Rust #Web_dev");
    }

    #[test]
    fn test_fancy_text_and_ipsum() {
        let bold = execute("bold-text-generator", json!({ "input": "Rust 123" })).unwrap();
        assert_ne!(bold["output"], "Rust 123");
        let plain = execute("fancy-to-plain-text", json!({ "input": bold["output"] })).unwrap();
        assert_eq!(plain["output"], "Rust 123");

        let strike = execute("strikethrough-text", json!({ "input": "old" })).unwrap();
        assert_eq!(execute("fancy-to-plain-text", json!({ "input": strike["output"] })).unwrap()["output"], "old");

        assert!(execute("italic-text-generator", json!({ "input": "abc" })).is_ok());
        assert!(execute("cursive-text-generator", json!({ "input": "abc" })).is_ok());
        assert!(execute("upside-down-text", json!({ "input": "hello!" })).is_ok());
        assert!(execute("small-caps-text", json!({ "input": "small" })).is_ok());
        assert!(execute("bubble-text", json!({ "input": "Pop 1" })).is_ok());
        assert!(execute("fancy-text-generator", json!({ "input": "Hi" })).unwrap()["variants"].is_object());

        let lorem = execute("lorem-ipsum", json!({ "unit": "words", "count": 12, "seed": 1 })).unwrap();
        assert_eq!(lorem["word_count"], 12);
    }
}
