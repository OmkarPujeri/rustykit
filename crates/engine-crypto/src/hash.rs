use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use hmac::{Hmac, Mac};
use md5::Md5;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Map, Value};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};

use crate::util::{opt_bool, opt_str, req_nonempty_str, req_str};

const FILE_CHUNK_SIZE: usize = 64 * 1024;

fn format_hex(bytes: &[u8], uppercase: bool) -> String {
    let h = hex::encode(bytes);
    if uppercase {
        h.to_uppercase()
    } else {
        h
    }
}

fn compute_hmac<M: Mac + hmac::digest::KeyInit>(key: &[u8], data: &[u8], uppercase: bool) -> KitResult<String> {
    let mut mac = <M as Mac>::new_from_slice(key)
        .map_err(|e| KitError::CryptoError(format!("HMAC key init failed: {e}")))?;
    mac.update(data);
    Ok(format_hex(&mac.finalize().into_bytes(), uppercase))
}

pub fn hash_generator(params: &Value) -> KitResult<Value> {
    let text = req_str(params, &["text", "input"])?;
    let algo = opt_str(params, &["algorithm", "alg"])
        .unwrap_or("all")
        .to_ascii_lowercase();
    let uppercase = opt_bool(params, &["uppercase"], false);
    let hmac_key = opt_str(params, &["hmac_key", "key"]).filter(|s| !s.is_empty());
    let data = text.as_bytes();

    let (md5_h, sha1_h, sha256_h, sha384_h, sha512_h) = if let Some(key) = hmac_key {
        let kb = key.as_bytes();
        (
            compute_hmac::<Hmac<Md5>>(kb, data, uppercase)?,
            compute_hmac::<Hmac<Sha1>>(kb, data, uppercase)?,
            compute_hmac::<Hmac<Sha256>>(kb, data, uppercase)?,
            compute_hmac::<Hmac<Sha384>>(kb, data, uppercase)?,
            compute_hmac::<Hmac<Sha512>>(kb, data, uppercase)?,
        )
    } else {
        (
            format_hex(&Md5::digest(data), uppercase),
            format_hex(&Sha1::digest(data), uppercase),
            format_hex(&Sha256::digest(data), uppercase),
            format_hex(&Sha384::digest(data), uppercase),
            format_hex(&Sha512::digest(data), uppercase),
        )
    };

    let mut out = Map::new();
    out.insert("input_bytes".into(), json!(data.len()));
    out.insert("hmac".into(), json!(hmac_key.is_some()));

    match algo.as_str() {
        "all" => {
            out.insert("md5".into(), json!(md5_h));
            out.insert("sha1".into(), json!(sha1_h));
            out.insert("sha256".into(), json!(sha256_h));
            out.insert("sha384".into(), json!(sha384_h));
            out.insert("sha512".into(), json!(sha512_h));
            out.insert(
                "hashes".into(),
                json!({
                    "md5": md5_h,
                    "sha1": sha1_h,
                    "sha256": sha256_h,
                    "sha384": sha384_h,
                    "sha512": sha512_h,
                }),
            );
        }
        "md5" => {
            out.insert("algorithm".into(), json!("md5"));
            out.insert("digest".into(), json!(md5_h));
            out.insert("md5".into(), json!(md5_h));
        }
        "sha1" | "sha-1" => {
            out.insert("algorithm".into(), json!("sha1"));
            out.insert("digest".into(), json!(sha1_h));
            out.insert("sha1".into(), json!(sha1_h));
        }
        "sha256" | "sha-256" => {
            out.insert("algorithm".into(), json!("sha256"));
            out.insert("digest".into(), json!(sha256_h));
            out.insert("sha256".into(), json!(sha256_h));
        }
        "sha384" | "sha-384" => {
            out.insert("algorithm".into(), json!("sha384"));
            out.insert("digest".into(), json!(sha384_h));
            out.insert("sha384".into(), json!(sha384_h));
        }
        "sha512" | "sha-512" => {
            out.insert("algorithm".into(), json!("sha512"));
            out.insert("digest".into(), json!(sha512_h));
            out.insert("sha512".into(), json!(sha512_h));
        }
        other => {
            return Err(KitError::UnsupportedFormat(format!(
                "Unsupported hash algorithm: {other}"
            )));
        }
    }

    Ok(Value::Object(out))
}

pub fn file_hash(params: &Value) -> KitResult<Value> {
    let path_str = req_nonempty_str(params, &["path", "input_path"])?;
    let path = Path::new(&path_str);
    if !path.is_file() {
        return Err(KitError::InvalidInput(format!(
            "File does not exist: {}",
            path.display()
        )));
    }

    let algo = opt_str(params, &["algorithm", "alg"])
        .unwrap_or("all")
        .to_ascii_lowercase();
    let uppercase = opt_bool(params, &["uppercase"], false);
    let expected = opt_str(params, &["expected", "checksum"]).map(|s| s.trim().to_ascii_lowercase());

    let compute_all = algo == "all";
    let need_md5 = compute_all || algo == "md5";
    let need_sha1 = compute_all || algo == "sha1" || algo == "sha-1";
    let need_sha256 = compute_all || algo == "sha256" || algo == "sha-256";
    let need_sha384 = compute_all || algo == "sha384" || algo == "sha-384";
    let need_sha512 = compute_all || algo == "sha512" || algo == "sha-512";

    if !(need_md5 || need_sha1 || need_sha256 || need_sha384 || need_sha512) {
        return Err(KitError::UnsupportedFormat(format!(
            "Unsupported hash algorithm: {algo}"
        )));
    }

    let file = File::open(path)?;
    let file_size = file.metadata()?.len();
    let mut reader = BufReader::with_capacity(FILE_CHUNK_SIZE, file);
    let mut buf = vec![0u8; FILE_CHUNK_SIZE];

    let mut md5_h = need_md5.then(Md5::new);
    let mut sha1_h = need_sha1.then(Sha1::new);
    let mut sha256_h = need_sha256.then(Sha256::new);
    let mut sha384_h = need_sha384.then(Sha384::new);
    let mut sha512_h = need_sha512.then(Sha512::new);

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let chunk = &buf[..n];
        if let Some(h) = md5_h.as_mut() {
            h.update(chunk);
        }
        if let Some(h) = sha1_h.as_mut() {
            h.update(chunk);
        }
        if let Some(h) = sha256_h.as_mut() {
            h.update(chunk);
        }
        if let Some(h) = sha384_h.as_mut() {
            h.update(chunk);
        }
        if let Some(h) = sha512_h.as_mut() {
            h.update(chunk);
        }
    }

    let md5_str = md5_h.map(|h| format_hex(&h.finalize(), uppercase));
    let sha1_str = sha1_h.map(|h| format_hex(&h.finalize(), uppercase));
    let sha256_str = sha256_h.map(|h| format_hex(&h.finalize(), uppercase));
    let sha384_str = sha384_h.map(|h| format_hex(&h.finalize(), uppercase));
    let sha512_str = sha512_h.map(|h| format_hex(&h.finalize(), uppercase));

    let verified = expected.as_ref().map(|exp| {
        [
            md5_str.as_deref(),
            sha1_str.as_deref(),
            sha256_str.as_deref(),
            sha384_str.as_deref(),
            sha512_str.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(|d| d.eq_ignore_ascii_case(exp))
    });

    let mut out = Map::new();
    out.insert("path".into(), json!(path.to_string_lossy()));
    out.insert("file_size".into(), json!(file_size));
    if let Some(v) = &md5_str {
        out.insert("md5".into(), json!(v));
    }
    if let Some(v) = &sha1_str {
        out.insert("sha1".into(), json!(v));
    }
    if let Some(v) = &sha256_str {
        out.insert("sha256".into(), json!(v));
    }
    if let Some(v) = &sha384_str {
        out.insert("sha384".into(), json!(v));
    }
    if let Some(v) = &sha512_str {
        out.insert("sha512".into(), json!(v));
    }
    if !compute_all {
        let primary = md5_str
            .as_ref()
            .or(sha1_str.as_ref())
            .or(sha256_str.as_ref())
            .or(sha384_str.as_ref())
            .or(sha512_str.as_ref())
            .cloned()
            .unwrap_or_default();
        out.insert("algorithm".into(), json!(algo));
        out.insert("digest".into(), json!(primary));
    }
    if let Some(v) = verified {
        out.insert("verified".into(), json!(v));
    }

    Ok(Value::Object(out))
}
