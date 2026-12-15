use rustykit_core::{KitError, KitResult};
use serde_json::Value;

pub(crate) fn req_str(params: &Value, keys: &[&str]) -> KitResult<String> {
    for key in keys {
        if let Some(s) = params.get(*key).and_then(|v| v.as_str()) {
            return Ok(s.to_string());
        }
    }
    Err(KitError::InvalidInput(format!(
        "Missing required string parameter: {}",
        keys[0]
    )))
}

pub(crate) fn req_nonempty_str(params: &Value, keys: &[&str]) -> KitResult<String> {
    let val = req_str(params, keys)?;
    if val.is_empty() {
        return Err(KitError::InvalidInput(format!(
            "Parameter '{}' must not be empty",
            keys[0]
        )));
    }
    Ok(val)
}

pub(crate) fn opt_str<'a>(params: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(s) = params.get(*key).and_then(|v| v.as_str()) {
            return Some(s);
        }
    }
    None
}

pub(crate) fn opt_bool(params: &Value, keys: &[&str], default: bool) -> bool {
    for key in keys {
        if let Some(b) = params.get(*key).and_then(|v| v.as_bool()) {
            return b;
        }
    }
    default
}

pub(crate) fn opt_u64(params: &Value, keys: &[&str]) -> Option<u64> {
    for key in keys {
        if let Some(n) = params.get(*key).and_then(|v| v.as_u64()) {
            return Some(n);
        }
    }
    None
}

pub(crate) fn opt_usize(params: &Value, keys: &[&str], default: usize) -> usize {
    opt_u64(params, keys).map(|n| n as usize).unwrap_or(default)
}
