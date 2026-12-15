use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use data_encoding::BASE32;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};

use crate::{get_bool, get_opt_str, get_str};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "base64" => base64_encode(params),
        "base64-decode" => base64_decode(params),
        "base32-encoder" => base32_encoder(params),
        "hex-encoder" => hex_encoder(params),
        "hex-decoder" => hex_decoder(params),
        "binary-converter" => binary_converter(params),
        "ascii-converter" => ascii_converter(params),
        "octal-converter" => octal_converter(params),
        "unicode-converter" => unicode_converter(params),
        "code-point-converter" => code_point_converter(params),
        "unicode-inspector" => unicode_inspector(params),
        "url-encoder" => url_encoder(params),
        "url-decoder" => url_decoder(params),
        "html-entities" => html_entities(params),
        "html-decode" => html_decode(params),
        "rot13" => rot13(params),
        "morse-code" => morse_code(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported encoding mode: {mode}"
        ))),
    }
}

fn base64_encode(params: &Value) -> KitResult<Value> {
    let action = get_opt_str(params, &["action", "direction"]).unwrap_or("encode");
    if action.eq_ignore_ascii_case("decode") {
        return base64_decode(params);
    }
    let input = get_str(params, &["input", "text"])?;
    let url_safe = get_bool(params, &["url_safe"], false);
    let no_pad = get_bool(params, &["no_pad"], false);
    let output = match (url_safe, no_pad) {
        (true, true) => URL_SAFE_NO_PAD.encode(input.as_bytes()),
        (true, false) => URL_SAFE.encode(input.as_bytes()),
        (false, _) => STANDARD.encode(input.as_bytes()),
    };
    Ok(json!({ "output": output }))
}

fn base64_decode(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?.trim();
    let bytes = STANDARD
        .decode(input)
        .or_else(|_| URL_SAFE.decode(input))
        .or_else(|_| URL_SAFE_NO_PAD.decode(input))
        .map_err(|e| KitError::ParseError(format!("Invalid Base64 input: {e}")))?;
    let utf8 = String::from_utf8(bytes.clone()).ok();
    let hex_str = hex::encode(&bytes);
    Ok(json!({
        "output": utf8.clone().unwrap_or_else(|| hex_str.clone()),
        "utf8": utf8,
        "hex": hex_str,
        "byte_length": bytes.len(),
    }))
}

fn base32_encoder(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let action = get_opt_str(params, &["action", "direction"]).unwrap_or("encode");
    if action.eq_ignore_ascii_case("decode") {
        let cleaned = input.trim().to_uppercase();
        let bytes = BASE32
            .decode(cleaned.as_bytes())
            .map_err(|e| KitError::ParseError(format!("Invalid Base32 input: {e}")))?;
        let text = String::from_utf8(bytes.clone())
            .map_err(|e| KitError::ParseError(format!("Decoded bytes are not UTF-8: {e}")))?;
        return Ok(json!({ "output": text, "action": "decode" }));
    }
    let encoded = BASE32.encode(input.as_bytes());
    Ok(json!({ "output": encoded, "action": "encode" }))
}

fn hex_encoder(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let uppercase = get_bool(params, &["uppercase"], false);
    let spaced = get_bool(params, &["spaced"], false);
    let mut encoded = hex::encode(input.as_bytes());
    if uppercase {
        encoded = encoded.to_uppercase();
    }
    if spaced {
        encoded = encoded
            .as_bytes()
            .chunks(2)
            .map(|c| std::str::from_utf8(c).unwrap_or(""))
            .collect::<Vec<_>>()
            .join(" ");
    }
    Ok(json!({ "output": encoded }))
}

fn hex_decoder(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let cleaned: String = input
        .trim()
        .replace("0x", "")
        .replace("0X", "")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ':' && *c != '-')
        .collect();
    let bytes = hex::decode(&cleaned)
        .map_err(|e| KitError::ParseError(format!("Invalid hex input: {e}")))?;
    let utf8 = String::from_utf8(bytes.clone()).ok();
    Ok(json!({
        "output": utf8.clone().unwrap_or_else(|| format!("{:?}", bytes)),
        "utf8": utf8,
        "bytes": bytes,
    }))
}

fn binary_converter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let action = get_opt_str(params, &["action", "direction"]);
    let is_decode = match action {
        Some("decode") | Some("to_text") => true,
        Some("encode") | Some("to_binary") => false,
        _ => {
            let trimmed = input.trim();
            !trimmed.is_empty()
                && trimmed
                    .split_whitespace()
                    .all(|tok| tok.len() >= 4 && tok.chars().all(|c| c == '0' || c == '1'))
        }
    };

    if is_decode {
        let mut bytes = Vec::new();
        let tokens: Vec<&str> = if input.contains(char::is_whitespace) {
            input.split_whitespace().collect()
        } else {
            input
                .as_bytes()
                .chunks(8)
                .map(|c| std::str::from_utf8(c).unwrap_or(""))
                .collect()
        };
        for tok in tokens {
            let b = u8::from_str_radix(tok, 2)
                .map_err(|e| KitError::ParseError(format!("Invalid binary byte '{tok}': {e}")))?;
            bytes.push(b);
        }
        let text = String::from_utf8(bytes)
            .map_err(|e| KitError::ParseError(format!("Binary does not decode to UTF-8: {e}")))?;
        Ok(json!({ "output": text, "direction": "binary-to-text" }))
    } else {
        let bins: Vec<String> = input.as_bytes().iter().map(|b| format!("{b:08b}")).collect();
        Ok(json!({ "output": bins.join(" "), "direction": "text-to-binary" }))
    }
}

fn ascii_converter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let action = get_opt_str(params, &["action", "direction"]);
    let is_decode = match action {
        Some("decode") | Some("to_text") => true,
        Some("encode") | Some("to_ascii") => false,
        _ => input
            .split_whitespace()
            .all(|t| t.parse::<u8>().is_ok())
            && !input.trim().is_empty(),
    };

    if is_decode {
        let mut bytes = Vec::new();
        for tok in input.split(|c: char| c.is_whitespace() || c == ',') {
            let t = tok.trim();
            if t.is_empty() {
                continue;
            }
            let b = t
                .parse::<u8>()
                .map_err(|e| KitError::ParseError(format!("Invalid ASCII code '{t}': {e}")))?;
            bytes.push(b);
        }
        let text = String::from_utf8_lossy(&bytes).to_string();
        Ok(json!({ "output": text, "direction": "codes-to-text" }))
    } else {
        let codes: Vec<String> = input.as_bytes().iter().map(|b| b.to_string()).collect();
        Ok(json!({
            "output": codes.join(" "),
            "codes": input.as_bytes(),
            "direction": "text-to-codes",
        }))
    }
}

fn octal_converter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let action = get_opt_str(params, &["action", "direction"]);
    let is_decode = match action {
        Some("decode") | Some("to_text") => true,
        Some("encode") | Some("to_octal") => false,
        _ => {
            !input.trim().is_empty()
                && input
                    .split_whitespace()
                    .all(|t| t.len() >= 2 && t.chars().all(|c| ('0'..='7').contains(&c)))
        }
    };

    if is_decode {
        let mut bytes = Vec::new();
        for tok in input.split_whitespace() {
            let b = u8::from_str_radix(tok, 8)
                .map_err(|e| KitError::ParseError(format!("Invalid octal byte '{tok}': {e}")))?;
            bytes.push(b);
        }
        let text = String::from_utf8(bytes)
            .map_err(|e| KitError::ParseError(format!("Octal does not decode to UTF-8: {e}")))?;
        Ok(json!({ "output": text, "direction": "octal-to-text" }))
    } else {
        let octs: Vec<String> = input.as_bytes().iter().map(|b| format!("{b:03o}")).collect();
        Ok(json!({ "output": octs.join(" "), "direction": "text-to-octal" }))
    }
}

fn unicode_converter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let action = get_opt_str(params, &["action", "direction"]);
    let is_decode = match action {
        Some("decode") | Some("unescape") => true,
        Some("encode") | Some("escape") => false,
        _ => input.contains("\\u"),
    };

    if is_decode {
        let mut out = String::new();
        let chars: Vec<char> = input.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] == '\\' && i + 1 < chars.len() && chars[i + 1] == 'u' {
                if i + 2 < chars.len() && chars[i + 2] == '{' {
                    if let Some(end) = chars[i + 3..].iter().position(|&c| c == '}') {
                        let hex_s: String = chars[i + 3..i + 3 + end].iter().collect();
                        let cp = u32::from_str_radix(&hex_s, 16).map_err(|_| {
                            KitError::ParseError(format!("Invalid \\u{{{hex_s}}} escape"))
                        })?;
                        let ch = char::from_u32(cp).ok_or_else(|| {
                            KitError::ParseError(format!("Invalid Unicode scalar {cp:#x}"))
                        })?;
                        out.push(ch);
                        i += 4 + end;
                        continue;
                    }
                } else if i + 5 < chars.len() {
                    let hex_s: String = chars[i + 2..i + 6].iter().collect();
                    if let Ok(cp) = u32::from_str_radix(&hex_s, 16) {
                        if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                            i += 6;
                            continue;
                        }
                    }
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        Ok(json!({ "output": out, "direction": "unescape" }))
    } else {
        let escaped: String = input
            .chars()
            .map(|c| {
                if (c as u32) > 0xFFFF {
                    format!("\\u{{{:X}}}", c as u32)
                } else {
                    format!("\\u{:04X}", c as u32)
                }
            })
            .collect();
        Ok(json!({ "output": escaped, "direction": "escape" }))
    }
}

fn code_point_converter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let action = get_opt_str(params, &["action", "direction"]);
    let is_decode = match action {
        Some("decode") | Some("to_text") => true,
        Some("encode") | Some("to_codepoints") => false,
        _ => input.trim().starts_with("U+") || input.trim().starts_with("u+"),
    };

    if is_decode {
        let mut out = String::new();
        for tok in input.split(|c: char| c.is_whitespace() || c == ',') {
            let t = tok.trim();
            if t.is_empty() {
                continue;
            }
            let hex_part = t
                .strip_prefix("U+")
                .or_else(|| t.strip_prefix("u+"))
                .or_else(|| t.strip_prefix("0x"))
                .unwrap_or(t);
            let cp = u32::from_str_radix(hex_part, 16)
                .map_err(|_| KitError::ParseError(format!("Invalid code point '{t}'")))?;
            let ch = char::from_u32(cp)
                .ok_or_else(|| KitError::ParseError(format!("Invalid Unicode scalar '{t}'")))?;
            out.push(ch);
        }
        Ok(json!({ "output": out, "direction": "codepoints-to-text" }))
    } else {
        let cps: Vec<String> = input
            .chars()
            .map(|c| format!("U+{:04X}", c as u32))
            .collect();
        Ok(json!({
            "output": cps.join(" "),
            "code_points": cps,
            "direction": "text-to-codepoints",
        }))
    }
}

fn unicode_inspector(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let chars: Vec<Value> = input
        .chars()
        .enumerate()
        .map(|(idx, c)| {
            let mut utf8_buf = [0u8; 4];
            let utf8 = c.encode_utf8(&mut utf8_buf);
            let utf8_hex: Vec<String> = utf8.as_bytes().iter().map(|b| format!("{b:02X}")).collect();
            json!({
                "index": idx,
                "char": c.to_string(),
                "code_point": format!("U+{:04X}", c as u32),
                "decimal": c as u32,
                "utf8_hex": utf8_hex.join(" "),
                "utf16_len": c.len_utf16(),
                "is_ascii": c.is_ascii(),
                "is_whitespace": c.is_whitespace(),
                "is_control": c.is_control(),
            })
        })
        .collect();
    Ok(json!({
        "char_count": chars.len(),
        "byte_length": input.len(),
        "characters": chars,
    }))
}

fn url_encoder(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text", "url"])?;
    let encoded: String = url::form_urlencoded::byte_serialize(input.as_bytes()).collect();
    let path_encoded = encoded.replace('+', "%20");
    Ok(json!({
        "output": path_encoded,
        "form_encoded": encoded,
    }))
}

fn url_decoder(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text", "url"])?;
    let plus_as_space = get_bool(params, &["plus_as_space"], true);
    let prepared = if plus_as_space {
        input.to_string()
    } else {
        input.replace('+', "%2B")
    };
    let decoded: String = url::form_urlencoded::parse(prepared.as_bytes())
        .map(|(k, v)| if v.is_empty() { k.into_owned() } else { format!("{k}={v}") })
        .collect::<Vec<_>>()
        .join("&");

    // Manual percent decode for arbitrary strings containing `=` or `&`
    let manual = percent_decode_str(input, plus_as_space)?;
    Ok(json!({
        "output": manual,
        "form_parsed": decoded,
    }))
}

fn percent_decode_str(input: &str, plus_as_space: bool) -> KitResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(val) = u8::from_str_radix(h, 16) {
                out.push(val);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' && plus_as_space {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8(out).map_err(|e| KitError::ParseError(format!("Invalid UTF-8 in URL: {e}")))
}

fn html_entities(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text", "html"])?;
    let encode_all = get_bool(params, &["encode_all"], false);
    let mut out = String::with_capacity(input.len() + 16);
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ if encode_all && !c.is_ascii_alphanumeric() && c != ' ' => {
                out.push_str(&format!("&#{};", c as u32));
            }
            _ => out.push(c),
        }
    }
    Ok(json!({ "output": out }))
}

fn html_decode(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text", "html"])?;
    let mut s = input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", "\u{00A0}")
        .replace("&copy;", "©")
        .replace("&reg;", "®")
        .replace("&trade;", "™")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&hellip;", "…");

    // Numeric entities &#123; and &#x1F600;
    let re = regex::Regex::new(r"&#(x[0-9A-Fa-f]+|\d+);").expect("valid regex");
    s = re
        .replace_all(&s, |caps: &regex::Captures| {
            let body = &caps[1];
            let cp = if let Some(hex_s) = body.strip_prefix('x').or_else(|| body.strip_prefix('X')) {
                u32::from_str_radix(hex_s, 16).ok()
            } else {
                body.parse::<u32>().ok()
            };
            cp.and_then(char::from_u32)
                .map(|c| c.to_string())
                .unwrap_or_else(|| caps[0].to_string())
        })
        .to_string();

    Ok(json!({ "output": s }))
}

fn rot13(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let shift = params
        .get("shift")
        .and_then(|v| v.as_i64())
        .unwrap_or(13)
        .rem_euclid(26) as u8;
    let output: String = input
        .chars()
        .map(|c| match c {
            'a'..='z' => (((c as u8 - b'a') + shift) % 26 + b'a') as char,
            'A'..='Z' => (((c as u8 - b'A') + shift) % 26 + b'A') as char,
            other => other,
        })
        .collect();
    Ok(json!({ "output": output, "shift": shift }))
}

fn morse_code(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "text"])?;
    let action = get_opt_str(params, &["action", "direction"]);
    let is_decode = match action {
        Some("decode") | Some("to_text") => true,
        Some("encode") | Some("to_morse") => false,
        _ => input
            .trim()
            .chars()
            .all(|c| matches!(c, '.' | '-' | ' ' | '/' | '\t')),
    };

    const TABLE: [(char, &str); 39] = [
        ('A', ".-"), ('B', "-..."), ('C', "-.-."), ('D', "-.."), ('E', "."),
        ('F', "..-."), ('G', "--."), ('H', "...."), ('I', ".."), ('J', ".---"),
        ('K', "-.-"), ('L', ".-.."), ('M', "--"), ('N', "-."), ('O', "---"),
        ('P', ".--."), ('Q', "--.-"), ('R', ".-."), ('S', "..."), ('T', "-"),
        ('U', "..-"), ('V', "...-"), ('W', ".--"), ('X', "-..-"), ('Y', "-.--"),
        ('Z', "--.."), ('0', "-----"), ('1', ".----"), ('2', "..---"), ('3', "...--"),
        ('4', "....-"), ('5', "....."), ('6', "-...."), ('7', "--..."), ('8', "---.."),
        ('9', "----."), ('.', ".-.-.-"), (',', "--..--"), ('?', "..--.."),
    ];

    if is_decode {
        let mut words = Vec::new();
        for word_code in input.trim().split('/') {
            let mut decoded_word = String::new();
            for sym in word_code.split_whitespace() {
                if let Some((ch, _)) = TABLE.iter().find(|(_, m)| *m == sym) {
                    decoded_word.push(*ch);
                } else {
                    return Err(KitError::ParseError(format!("Unknown Morse symbol '{sym}'")));
                }
            }
            words.push(decoded_word);
        }
        Ok(json!({ "output": words.join(" "), "direction": "morse-to-text" }))
    } else {
        let mut out = Vec::new();
        for word in input.split_whitespace() {
            let mut letters = Vec::new();
            for ch in word.to_uppercase().chars() {
                if let Some((_, m)) = TABLE.iter().find(|(c, _)| *c == ch) {
                    letters.push(*m);
                }
            }
            if !letters.is_empty() {
                out.push(letters.join(" "));
            }
        }
        Ok(json!({ "output": out.join(" / "), "direction": "text-to-morse" }))
    }
}
