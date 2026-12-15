use std::time::{SystemTime, UNIX_EPOCH};

use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};
use totp_rs::{Algorithm, Secret, TOTP};

use crate::util::{opt_str, opt_u64, opt_usize, req_nonempty_str};

pub fn totp_generator(params: &Value) -> KitResult<Value> {
    let raw_secret = req_nonempty_str(params, &["secret", "key"])?;
    let cleaned_secret: String = raw_secret
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect();

    if cleaned_secret.is_empty() {
        return Err(KitError::InvalidInput("TOTP secret must not be empty".into()));
    }

    let secret_bytes = Secret::Encoded(cleaned_secret.clone())
        .to_bytes()
        .map_err(|e| KitError::InvalidInput(format!("Invalid Base32 TOTP secret: {e}")))?;

    if secret_bytes.is_empty() {
        return Err(KitError::InvalidInput("TOTP secret decoded to zero bytes".into()));
    }

    let digits = opt_usize(params, &["digits"], 6);
    if !(6..=8).contains(&digits) {
        return Err(KitError::InvalidInput(
            "TOTP digits must be 6, 7, or 8".into(),
        ));
    }

    let step = opt_u64(params, &["step", "period"]).unwrap_or(30);
    if step == 0 || step > 86_400 {
        return Err(KitError::InvalidInput(
            "TOTP step must be between 1 and 86400 seconds".into(),
        ));
    }

    let algo_str = opt_str(params, &["algorithm", "alg"])
        .unwrap_or("SHA1")
        .to_ascii_uppercase();
    let algo = match algo_str.as_str() {
        "SHA1" | "SHA-1" => Algorithm::SHA1,
        "SHA256" | "SHA-256" => Algorithm::SHA256,
        "SHA512" | "SHA-512" => Algorithm::SHA512,
        other => {
            return Err(KitError::UnsupportedFormat(format!(
                "Unsupported TOTP algorithm: {other}"
            )))
        }
    };

    let issuer = opt_str(params, &["issuer"])
        .filter(|s| !s.is_empty())
        .unwrap_or("RustyKit")
        .to_string();
    let account = opt_str(params, &["account", "label"])
        .filter(|s| !s.is_empty())
        .unwrap_or("user")
        .to_string();

    let totp = TOTP::new_unchecked(
        algo,
        digits,
        1,
        step,
        secret_bytes,
        Some(issuer.clone()),
        account.clone(),
    );

    let now = match opt_u64(params, &["timestamp", "time"]) {
        Some(ts) => ts,
        None => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| KitError::ExecutionFailed(format!("System clock error: {e}")))?
            .as_secs(),
    };

    let code = totp.generate(now);
    let remaining_seconds = step - (now % step);
    let otpauth_uri = totp.get_url();

    Ok(json!({
        "code": code,
        "remaining_seconds": remaining_seconds,
        "step": step,
        "digits": digits,
        "algorithm": algo_str,
        "issuer": issuer,
        "account": account,
        "timestamp": now,
        "otpauth_uri": otpauth_uri,
    }))
}
