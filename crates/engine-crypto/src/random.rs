use base64::{
    engine::general_purpose::{STANDARD as BASE64, URL_SAFE, URL_SAFE_NO_PAD},
    Engine as _,
};
use rand::{rngs::OsRng, seq::SliceRandom, Rng, RngCore};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::util::{opt_bool, opt_str, opt_usize};
use crate::wordlist::WORDLIST;

const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{}|;:,.<>?";
const AMBIGUOUS: &[u8] = b"Il1O0";

fn filter_ambiguous(bytes: &[u8], exclude: bool) -> Vec<u8> {
    if !exclude {
        return bytes.to_vec();
    }
    bytes
        .iter()
        .copied()
        .filter(|b| !AMBIGUOUS.contains(b))
        .collect()
}

fn strength_label(entropy_bits: f64) -> &'static str {
    if entropy_bits < 40.0 {
        "weak"
    } else if entropy_bits < 64.0 {
        "moderate"
    } else if entropy_bits < 96.0 {
        "strong"
    } else {
        "very_strong"
    }
}

pub fn password_generator(params: &Value) -> KitResult<Value> {
    let length = opt_usize(params, &["length"], 16);
    if !(4..=512).contains(&length) {
        return Err(KitError::InvalidInput(
            "Password length must be between 4 and 512".into(),
        ));
    }
    let count = opt_usize(params, &["count"], 1);
    if !(1..=100).contains(&count) {
        return Err(KitError::InvalidInput(
            "count must be between 1 and 100".into(),
        ));
    }

    let use_upper = opt_bool(params, &["uppercase"], true);
    let use_lower = opt_bool(params, &["lowercase"], true);
    let use_digits = opt_bool(params, &["digits", "numbers"], true);
    let use_symbols = opt_bool(params, &["symbols"], true);
    let exclude_ambiguous = opt_bool(params, &["exclude_ambiguous"], false);

    let mut groups: Vec<Vec<u8>> = Vec::new();
    if use_upper {
        groups.push(filter_ambiguous(UPPER, exclude_ambiguous));
    }
    if use_lower {
        groups.push(filter_ambiguous(LOWER, exclude_ambiguous));
    }
    if use_digits {
        groups.push(filter_ambiguous(DIGITS, exclude_ambiguous));
    }
    if use_symbols {
        groups.push(SYMBOLS.to_vec());
    }

    if groups.is_empty() {
        return Err(KitError::InvalidInput(
            "At least one character set (uppercase, lowercase, digits, symbols) must be enabled".into(),
        ));
    }

    let pool: Vec<u8> = groups.iter().flatten().copied().collect();
    let entropy_bits = ((length as f64) * (pool.len() as f64).log2() * 100.0).round() / 100.0;

    let mut passwords = Vec::with_capacity(count);
    for _ in 0..count {
        let mut chars: Vec<u8> = Vec::with_capacity(length);
        // Guarantee at least one character from each enabled class when length permits
        for g in &groups {
            if chars.len() < length {
                chars.push(g[OsRng.gen_range(0..g.len())]);
            }
        }
        while chars.len() < length {
            chars.push(pool[OsRng.gen_range(0..pool.len())]);
        }
        chars.shuffle(&mut OsRng);
        let s = String::from_utf8(chars).expect("ASCII password bytes");
        passwords.push(s);
    }

    Ok(json!({
        "password": passwords[0],
        "passwords": passwords,
        "length": length,
        "charset_size": pool.len(),
        "entropy_bits": entropy_bits,
        "strength": strength_label(entropy_bits),
    }))
}

pub fn passphrase_generator(params: &Value) -> KitResult<Value> {
    let words = opt_usize(params, &["words", "word_count"], 5);
    if !(1..=24).contains(&words) {
        return Err(KitError::InvalidInput(
            "words must be between 1 and 24".into(),
        ));
    }
    let count = opt_usize(params, &["count"], 1);
    if !(1..=50).contains(&count) {
        return Err(KitError::InvalidInput(
            "count must be between 1 and 50".into(),
        ));
    }

    let separator = opt_str(params, &["separator"]).unwrap_or("-");
    let capitalize = opt_bool(params, &["capitalize"], false);
    let include_number = opt_bool(params, &["include_number"], false);

    let list_len = WORDLIST.len();
    let base_entropy = (words as f64) * (list_len as f64).log2();
    let extra_entropy = if include_number { (1000.0_f64).log2() } else { 0.0 };
    let entropy_bits = ((base_entropy + extra_entropy) * 100.0).round() / 100.0;

    let mut passphrases = Vec::with_capacity(count);
    for _ in 0..count {
        let mut selected: Vec<String> = (0..words)
            .map(|_| {
                let w = WORDLIST[OsRng.gen_range(0..list_len)];
                if capitalize {
                    let mut chars = w.chars();
                    match chars.next() {
                        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                        None => String::new(),
                    }
                } else {
                    w.to_string()
                }
            })
            .collect();

        if include_number {
            let num: u16 = OsRng.gen_range(0..1000);
            let idx = OsRng.gen_range(0..selected.len());
            selected[idx].push_str(&format!("{num}"));
        }

        passphrases.push(selected.join(separator));
    }

    Ok(json!({
        "passphrase": passphrases[0],
        "passphrases": passphrases,
        "word_count": words,
        "wordlist_size": list_len,
        "entropy_bits": entropy_bits,
        "strength": strength_label(entropy_bits),
    }))
}

pub fn secret_generator(params: &Value) -> KitResult<Value> {
    let format = opt_str(params, &["format"])
        .unwrap_or("hex")
        .to_ascii_lowercase();
    let bytes_len = opt_usize(params, &["bytes", "byte_length"], 32);
    if !(8..=256).contains(&bytes_len) {
        return Err(KitError::InvalidInput(
            "bytes must be between 8 and 256".into(),
        ));
    }
    let count = opt_usize(params, &["count"], 1);
    if !(1..=100).contains(&count) {
        return Err(KitError::InvalidInput(
            "count must be between 1 and 100".into(),
        ));
    }
    let prefix = opt_str(params, &["prefix"]).unwrap_or("rk_");

    let mut secrets = Vec::with_capacity(count);
    let entropy_bits = match format.as_str() {
        "hex" => {
            for _ in 0..count {
                let mut buf = vec![0u8; bytes_len];
                OsRng.fill_bytes(&mut buf);
                secrets.push(hex::encode(buf));
            }
            (bytes_len * 8) as f64
        }
        "base64" => {
            for _ in 0..count {
                let mut buf = vec![0u8; bytes_len];
                OsRng.fill_bytes(&mut buf);
                secrets.push(BASE64.encode(buf));
            }
            (bytes_len * 8) as f64
        }
        "base64url" | "base64_url" => {
            for _ in 0..count {
                let mut buf = vec![0u8; bytes_len];
                OsRng.fill_bytes(&mut buf);
                secrets.push(URL_SAFE_NO_PAD.encode(buf));
            }
            (bytes_len * 8) as f64
        }
        "prefixed" | "api_key" => {
            for _ in 0..count {
                let mut buf = vec![0u8; bytes_len];
                OsRng.fill_bytes(&mut buf);
                secrets.push(format!("{prefix}{}", URL_SAFE_NO_PAD.encode(buf)));
            }
            (bytes_len * 8) as f64
        }
        "uuid_v4" | "uuid4" => {
            for _ in 0..count {
                secrets.push(Uuid::new_v4().to_string());
            }
            122.0
        }
        "uuid_v7" | "uuid7" => {
            for _ in 0..count {
                secrets.push(Uuid::now_v7().to_string());
            }
            74.0
        }
        other => {
            return Err(KitError::UnsupportedFormat(format!(
                "Unsupported secret format '{other}'"
            )))
        }
    };

    Ok(json!({
        "secret": secrets[0],
        "secrets": secrets,
        "format": format,
        "bytes": bytes_len,
        "entropy_bits": entropy_bits,
    }))
}

pub fn random_string(params: &Value) -> KitResult<Value> {
    let length = opt_usize(params, &["length"], 24);
    if !(1..=4096).contains(&length) {
        return Err(KitError::InvalidInput(
            "length must be between 1 and 4096".into(),
        ));
    }
    let count = opt_usize(params, &["count"], 1);
    if !(1..=100).contains(&count) {
        return Err(KitError::InvalidInput(
            "count must be between 1 and 100".into(),
        ));
    }

    let pool: Vec<char> = if let Some(custom) = opt_str(params, &["charset"]).filter(|s| !s.is_empty()) {
        let mut chars: Vec<char> = custom.chars().collect();
        chars.sort_unstable();
        chars.dedup();
        chars
    } else {
        let mut p = Vec::new();
        if opt_bool(params, &["uppercase"], true) {
            p.extend(UPPER.iter().map(|&b| b as char));
        }
        if opt_bool(params, &["lowercase"], true) {
            p.extend(LOWER.iter().map(|&b| b as char));
        }
        if opt_bool(params, &["digits", "numbers"], true) {
            p.extend(DIGITS.iter().map(|&b| b as char));
        }
        if opt_bool(params, &["symbols"], false) {
            p.extend(SYMBOLS.iter().map(|&b| b as char));
        }
        p
    };

    if pool.is_empty() {
        return Err(KitError::InvalidInput(
            "Character pool must not be empty".into(),
        ));
    }

    let entropy_bits = ((length as f64) * (pool.len() as f64).log2() * 100.0).round() / 100.0;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let s: String = (0..length)
            .map(|_| pool[OsRng.gen_range(0..pool.len())])
            .collect();
        values.push(s);
    }

    Ok(json!({
        "value": values[0],
        "values": values,
        "length": length,
        "charset_size": pool.len(),
        "entropy_bits": entropy_bits,
    }))
}

pub fn random_hex(params: &Value) -> KitResult<Value> {
    let bytes_len = opt_usize(params, &["bytes", "byte_length"], 32);
    if !(1..=4096).contains(&bytes_len) {
        return Err(KitError::InvalidInput(
            "bytes must be between 1 and 4096".into(),
        ));
    }
    let count = opt_usize(params, &["count"], 1);
    if !(1..=100).contains(&count) {
        return Err(KitError::InvalidInput(
            "count must be between 1 and 100".into(),
        ));
    }
    let uppercase = opt_bool(params, &["uppercase"], false);

    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let mut buf = vec![0u8; bytes_len];
        OsRng.fill_bytes(&mut buf);
        let h = hex::encode(buf);
        values.push(if uppercase { h.to_uppercase() } else { h });
    }

    Ok(json!({
        "hex": values[0],
        "values": values,
        "bytes": bytes_len,
        "length": bytes_len * 2,
        "entropy_bits": (bytes_len * 8) as f64,
    }))
}

pub fn random_base64(params: &Value) -> KitResult<Value> {
    let bytes_len = opt_usize(params, &["bytes", "byte_length"], 32);
    if !(1..=4096).contains(&bytes_len) {
        return Err(KitError::InvalidInput(
            "bytes must be between 1 and 4096".into(),
        ));
    }
    let count = opt_usize(params, &["count"], 1);
    if !(1..=100).contains(&count) {
        return Err(KitError::InvalidInput(
            "count must be between 1 and 100".into(),
        ));
    }
    let url_safe = opt_bool(params, &["url_safe"], false);
    let no_padding = opt_bool(params, &["no_padding"], false);

    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let mut buf = vec![0u8; bytes_len];
        OsRng.fill_bytes(&mut buf);
        let encoded = match (url_safe, no_padding) {
            (true, true) => URL_SAFE_NO_PAD.encode(buf),
            (true, false) => URL_SAFE.encode(buf),
            (false, true) => base64::engine::general_purpose::STANDARD_NO_PAD.encode(buf),
            (false, false) => BASE64.encode(buf),
        };
        values.push(encoded);
    }

    Ok(json!({
        "base64": values[0],
        "values": values,
        "bytes": bytes_len,
        "url_safe": url_safe,
        "entropy_bits": (bytes_len * 8) as f64,
    }))
}

fn is_sequential(digits: &[u8]) -> bool {
    if digits.len() < 3 {
        return false;
    }
    let asc = digits.windows(2).all(|w| w[1] == w[0] + 1);
    let desc = digits.windows(2).all(|w| w[0] == w[1] + 1);
    asc || desc
}

pub fn pin_generator(params: &Value) -> KitResult<Value> {
    let length = opt_usize(params, &["length", "digits"], 6);
    if !(3..=32).contains(&length) {
        return Err(KitError::InvalidInput(
            "PIN length must be between 3 and 32".into(),
        ));
    }
    let count = opt_usize(params, &["count"], 1);
    if !(1..=100).contains(&count) {
        return Err(KitError::InvalidInput(
            "count must be between 1 and 100".into(),
        ));
    }
    let no_duplicates = opt_bool(params, &["no_duplicates", "unique_digits"], false);
    let avoid_sequential = opt_bool(params, &["avoid_sequential"], false);

    if no_duplicates && length > 10 {
        return Err(KitError::InvalidInput(
            "PIN length cannot exceed 10 when no_duplicates is enabled".into(),
        ));
    }

    let mut pins = Vec::with_capacity(count);
    for _ in 0..count {
        let mut attempts = 0;
        let pin = loop {
            attempts += 1;
            if attempts > 500 {
                return Err(KitError::ExecutionFailed(
                    "Unable to satisfy PIN constraints".into(),
                ));
            }
            let digits: Vec<u8> = if no_duplicates {
                let mut pool: Vec<u8> = (0..10).collect();
                pool.shuffle(&mut OsRng);
                pool.into_iter().take(length).collect()
            } else {
                (0..length).map(|_| OsRng.gen_range(0..10)).collect()
            };

            if avoid_sequential && is_sequential(&digits) {
                continue;
            }
            break digits.into_iter().map(|d| (b'0' + d) as char).collect::<String>();
        };
        pins.push(pin);
    }

    Ok(json!({
        "pin": pins[0],
        "pins": pins,
        "length": length,
        "no_duplicates": no_duplicates,
    }))
}
