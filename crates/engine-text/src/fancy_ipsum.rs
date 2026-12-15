use rand::seq::SliceRandom;
use rand::SeedableRng;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};
use unicode_normalization::UnicodeNormalization;

use crate::{get_bool, get_opt_str, get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "fancy-text-generator" => fancy_text_generator(params),
        "bold-text-generator" => style_response("bold", params),
        "italic-text-generator" => style_response("italic", params),
        "cursive-text-generator" => style_response("cursive", params),
        "strikethrough-text" => style_response("strikethrough", params),
        "upside-down-text" => style_response("upside-down", params),
        "small-caps-text" => style_response("small-caps", params),
        "bubble-text" => style_response("bubble", params),
        "fancy-to-plain-text" => fancy_to_plain_text(params),
        "lorem-ipsum" => lorem_ipsum(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported fancy/ipsum mode: {mode}"
        ))),
    }
}

fn map_math_bold(c: char) -> char {
    match c {
        'A'..='Z' => char::from_u32(0x1D400 + (c as u32 - 'A' as u32)).unwrap_or(c),
        'a'..='z' => char::from_u32(0x1D41A + (c as u32 - 'a' as u32)).unwrap_or(c),
        '0'..='9' => char::from_u32(0x1D7CE + (c as u32 - '0' as u32)).unwrap_or(c),
        _ => c,
    }
}

fn map_math_italic(c: char) -> char {
    match c {
        'A'..='Z' => char::from_u32(0x1D434 + (c as u32 - 'A' as u32)).unwrap_or(c),
        'h' => '\u{210E}',
        'a'..='z' => char::from_u32(0x1D44E + (c as u32 - 'a' as u32)).unwrap_or(c),
        _ => c,
    }
}

fn map_math_cursive(c: char) -> char {
    match c {
        'B' => '\u{212C}',
        'E' => '\u{2130}',
        'F' => '\u{2131}',
        'H' => '\u{210B}',
        'I' => '\u{2110}',
        'L' => '\u{2112}',
        'M' => '\u{2133}',
        'R' => '\u{211B}',
        'A'..='Z' => char::from_u32(0x1D4D0 + (c as u32 - 'A' as u32)).unwrap_or(c),
        'e' => '\u{212F}',
        'g' => '\u{210A}',
        'o' => '\u{2134}',
        'a'..='z' => char::from_u32(0x1D4EA + (c as u32 - 'a' as u32)).unwrap_or(c),
        _ => c,
    }
}

fn map_bubble(c: char) -> char {
    match c {
        'A'..='Z' => char::from_u32(0x24B6 + (c as u32 - 'A' as u32)).unwrap_or(c),
        'a'..='z' => char::from_u32(0x24D0 + (c as u32 - 'a' as u32)).unwrap_or(c),
        '0' => '\u{24EA}',
        '1'..='9' => char::from_u32(0x2460 + (c as u32 - '1' as u32)).unwrap_or(c),
        _ => c,
    }
}

fn map_small_caps(c: char) -> char {
    const SMALL_CAPS: [char; 26] = [
        'ᴀ', 'ʙ', 'ᴄ', 'ᴅ', 'ᴇ', 'ꜰ', 'ɢ', 'ʜ', 'ɪ', 'ᴊ', 'ᴋ', 'ʟ', 'ᴍ',
        'ɴ', 'ᴏ', 'ᴘ', 'ǫ', 'ʀ', 's', 'ᴛ', 'ᴜ', 'ᴠ', 'ᴡ', 'x', 'ʏ', 'ᴢ',
    ];
    match c {
        'a'..='z' => SMALL_CAPS[(c as u8 - b'a') as usize],
        _ => c,
    }
}

fn map_upside_down(c: char) -> char {
    match c {
        'a' => 'ɐ', 'b' => 'q', 'c' => 'ɔ', 'd' => 'p', 'e' => 'ǝ', 'f' => 'ɟ',
        'g' => 'ƃ', 'h' => 'ɥ', 'i' => 'ᴉ', 'j' => 'ɾ', 'k' => 'ʞ', 'l' => 'l',
        'm' => 'ɯ', 'n' => 'u', 'o' => 'o', 'p' => 'd', 'q' => 'b', 'r' => 'ɹ',
        's' => 's', 't' => 'ʇ', 'u' => 'n', 'v' => 'ʌ', 'w' => 'ʍ', 'x' => 'x',
        'y' => 'ʎ', 'z' => 'z',
        'A' => '∀', 'B' => '𐐒', 'C' => 'Ɔ', 'D' => 'ᗡ', 'E' => 'Ǝ', 'F' => 'Ⅎ',
        'G' => 'פ', 'H' => 'H', 'I' => 'I', 'J' => 'ſ', 'K' => 'ʞ', 'L' => '˥',
        'M' => 'W', 'N' => 'N', 'O' => 'O', 'P' => 'Ԁ', 'Q' => 'Ό', 'R' => 'ᴚ',
        'S' => 'S', 'T' => '⊥', 'U' => '∩', 'V' => 'Λ', 'W' => 'M', 'X' => 'X',
        'Y' => '⅄', 'Z' => 'Z',
        '1' => 'Ɩ', '2' => 'ᄅ', '3' => 'Ɛ', '4' => 'ㄣ', '5' => 'ϛ', '6' => '9',
        '7' => 'ㄥ', '8' => '8', '9' => '6', '0' => '0',
        '.' => '˙', ',' => '\'', '?' => '¿', '!' => '¡', '(' => ')', ')' => '(',
        '[' => ']', ']' => '[', '{' => '}', '}' => '{', '<' => '>', '>' => '<',
        _ => c,
    }
}

fn apply_style(input: &str, style: &str) -> String {
    match style {
        "bold" => input.chars().map(map_math_bold).collect(),
        "italic" => input.chars().map(map_math_italic).collect(),
        "cursive" => input.chars().map(map_math_cursive).collect(),
        "bubble" => input.chars().map(map_bubble).collect(),
        "small-caps" => input.chars().map(map_small_caps).collect(),
        "strikethrough" => {
            let mut out = String::with_capacity(input.len() * 2);
            for c in input.chars() {
                out.push(c);
                if c != '\n' && c != '\r' {
                    out.push('\u{0336}');
                }
            }
            out
        }
        "upside-down" => input.chars().rev().map(map_upside_down).collect(),
        _ => input.to_string(),
    }
}

fn style_response(style: &str, params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let output = apply_style(input, style);
    Ok(json!({
        "output": output,
        "style": style,
    }))
}

fn fancy_text_generator(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    if let Some(style) = get_opt_str(params, &["style"]) {
        let output = apply_style(input, style);
        return Ok(json!({ "output": output, "style": style }));
    }
    let variants = json!({
        "bold": apply_style(input, "bold"),
        "italic": apply_style(input, "italic"),
        "cursive": apply_style(input, "cursive"),
        "bubble": apply_style(input, "bubble"),
        "small_caps": apply_style(input, "small-caps"),
        "strikethrough": apply_style(input, "strikethrough"),
        "upside_down": apply_style(input, "upside-down"),
    });
    Ok(json!({
        "output": variants["bold"],
        "variants": variants,
    }))
}

fn fancy_to_plain_text(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    // First NFKC/NFKD normalize compatibility characters (handles math bold/italic/cursive/bubble)
    // and strip combining strikethrough/diacritic marks.
    let mut normalized = String::with_capacity(input.len());
    for c in input.nfkd() {
        // Strip combining marks like U+0336 (combining long stroke overlay)
        if ('\u{0300}'..='\u{036F}').contains(&c) {
            continue;
        }
        let mapped = match c {
            'ᴀ' => 'a', 'ʙ' => 'b', 'ᴄ' => 'c', 'ᴅ' => 'd', 'ᴇ' => 'e',
            'ꜰ' => 'f', 'ɢ' => 'g', 'ʜ' => 'h', 'ɪ' => 'i', 'ᴊ' => 'j',
            'ᴋ' => 'k', 'ʟ' => 'l', 'ᴍ' => 'm', 'ɴ' => 'n', 'ᴏ' => 'o',
            'ᴘ' => 'p', 'ǫ' => 'q', 'ʀ' => 'r', 'ᴛ' => 't', 'ᴜ' => 'u',
            'ᴠ' => 'v', 'ᴡ' => 'w', 'ʏ' => 'y', 'ᴢ' => 'z',
            '\u{24EA}' => '0',
            '\u{2460}'..='\u{2468}' => char::from_u32('1' as u32 + (c as u32 - 0x2460)).unwrap_or(c),
            '\u{24B6}'..='\u{24CF}' => char::from_u32('A' as u32 + (c as u32 - 0x24B6)).unwrap_or(c),
            '\u{24D0}'..='\u{24E9}' => char::from_u32('a' as u32 + (c as u32 - 0x24D0)).unwrap_or(c),
            other => other,
        };
        normalized.push(mapped);
    }

    Ok(json!({
        "output": normalized,
    }))
}

fn lorem_ipsum(params: &Value) -> KitResult<Value> {
    let unit = get_opt_str(params, &["unit", "type"]).unwrap_or("paragraphs");
    let count = get_usize(params, &["count", "amount"], 3).clamp(1, 100);
    let start_with_lorem = get_bool(params, &["start_with_lorem"], true);
    let seed = params.get("seed").and_then(|v| v.as_u64());

    let vocab = [
        "lorem", "ipsum", "dolor", "sit", "amet", "consectetur", "adipiscing", "elit",
        "sed", "do", "eiusmod", "tempor", "incididunt", "ut", "labore", "et", "dolore",
        "magna", "aliqua", "enim", "ad", "minim", "veniam", "quis", "nostrud",
        "exercitation", "ullamco", "laboris", "nisi", "aliquip", "ex", "ea", "commodo",
        "consequat", "duis", "aute", "irure", "in", "reprehenderit", "voluptate",
        "velit", "esse", "cillum", "fugiat", "nulla", "pariatur", "excepteur", "sint",
        "occaecat", "cupidatat", "non", "proident", "sunt", "culpa", "qui", "officia",
        "deserunt", "mollit", "anim", "id", "est", "laborum",
    ];
    let classic_open = "Lorem ipsum dolor sit amet, consectetur adipiscing elit.";

    let mut rng: rand::rngs::StdRng = match seed {
        Some(s) => SeedableRng::seed_from_u64(s),
        None => SeedableRng::from_entropy(),
    };

    let mut gen_sentence = |word_len: usize| -> String {
        let mut words = Vec::with_capacity(word_len);
        for i in 0..word_len {
            let w = *vocab.choose(&mut rng).unwrap_or(&"lorem");
            if i == 0 {
                let mut cs = w.chars();
                let cap = match cs.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), cs.as_str()),
                    None => String::new(),
                };
                words.push(cap);
            } else {
                words.push(w.to_string());
            }
        }
        format!("{}.", words.join(" "))
    };

    let output = match unit {
        "words" => {
            let mut words: Vec<String> = (0..count)
                .map(|i| {
                    if start_with_lorem && i < 8 {
                        vocab[i].to_string()
                    } else {
                        (*vocab.choose(&mut rng).unwrap_or(&"lorem")).to_string()
                    }
                })
                .collect();
            if let Some(first) = words.first_mut() {
                let mut cs = first.chars();
                if let Some(c) = cs.next() {
                    *first = format!("{}{}", c.to_uppercase(), cs.as_str());
                }
            }
            words.join(" ")
        }
        "sentences" => {
            let mut sents = Vec::with_capacity(count);
            for i in 0..count {
                if i == 0 && start_with_lorem {
                    sents.push(classic_open.to_string());
                } else {
                    sents.push(gen_sentence(10 + (i % 6)));
                }
            }
            sents.join(" ")
        }
        _ => {
            let mut paras = Vec::with_capacity(count);
            for p in 0..count {
                let mut sents = Vec::with_capacity(4);
                for s in 0..4 {
                    if p == 0 && s == 0 && start_with_lorem {
                        sents.push(classic_open.to_string());
                    } else {
                        sents.push(gen_sentence(9 + ((p + s) % 6)));
                    }
                }
                paras.push(sents.join(" "));
            }
            paras.join("\n\n")
        }
    };

    let word_count = output.split_whitespace().count();
    Ok(json!({
        "output": output,
        "unit": unit,
        "count": count,
        "word_count": word_count,
    }))
}
