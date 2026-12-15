use std::collections::BTreeMap;
use std::net::{Ipv4Addr, Ipv6Addr};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use chrono::{DateTime, Utc};
use ipnet::{IpNet, Ipv4Net, Ipv6Net};
use jsonwebtoken::{decode_header, encode, Algorithm, EncodingKey, Header};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Map, Value};
use url::Url;

use crate::{get_opt_str, get_str, get_usize};

pub fn handle(mode: &str, params: &Value) -> KitResult<Value> {
    match mode {
        "jwt-decoder" | "jwt-inspect" => jwt_inspect(mode, params),
        "jwt-generator" => jwt_generator(params),
        "subnet-calculator" => subnet_calculator(params),
        "cidr-splitter" => cidr_splitter(params),
        "ip-range-to-cidr" => ip_range_to_cidr(params),
        "ipv6-calculator" => ipv6_calculator(params),
        "ip-converter" => ip_converter(params),
        "url-parser" => url_parser(params),
        "url-cleaner" => url_cleaner(params, false),
        "utm-cleaner" => url_cleaner(params, true),
        "utm-builder" => utm_builder(params),
        "query-string-builder" => query_string_builder(params),
        "query-string-parser" => query_string_parser(params),
        "github-url-parser" => github_url_parser(params),
        _ => Err(KitError::UnsupportedFormat(format!(
            "Unsupported JWT/Net/URL mode: {mode}"
        ))),
    }
}

fn jwt_inspect(mode: &str, params: &Value) -> KitResult<Value> {
    let raw = get_str(params, &["token", "jwt", "input"])?
        .trim()
        .strip_prefix("Bearer ")
        .unwrap_or_else(|| get_str(params, &["token", "jwt", "input"]).unwrap_or("").trim())
        .trim();

    let parts: Vec<&str> = raw.split('.').collect();
    if parts.len() != 3 {
        return Err(KitError::ParseError(
            "JWT must have 3 dot-separated parts (header.payload.signature)".to_string(),
        ));
    }

    let header_meta = decode_header(raw)
        .map_err(|e| KitError::ParseError(format!("Invalid JWT header: {e}")))?;

    let header_bytes = URL_SAFE_NO_PAD
        .decode(parts[0])
        .map_err(|e| KitError::ParseError(format!("Invalid Base64URL in JWT header: {e}")))?;
    let header_json: Value = serde_json::from_slice(&header_bytes)
        .map_err(|e| KitError::ParseError(format!("Invalid JSON in JWT header: {e}")))?;

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|e| KitError::ParseError(format!("Invalid Base64URL in JWT payload: {e}")))?;
    let payload_json: Value = serde_json::from_slice(&payload_bytes)
        .map_err(|e| KitError::ParseError(format!("Invalid JSON in JWT payload: {e}")))?;

    let now_ts = Utc::now().timestamp();
    let exp = payload_json.get("exp").and_then(|v| v.as_i64());
    let iat = payload_json.get("iat").and_then(|v| v.as_i64());
    let nbf = payload_json.get("nbf").and_then(|v| v.as_i64());

    let is_expired = exp.map(|e| e < now_ts);
    let expires_in_seconds = exp.map(|e| e - now_ts);
    let exp_iso = exp.and_then(|t| DateTime::from_timestamp(t, 0).map(|d| d.to_rfc3339()));
    let iat_iso = iat.and_then(|t| DateTime::from_timestamp(t, 0).map(|d| d.to_rfc3339()));

    let signature_verified = if let Some(secret) = get_opt_str(params, &["secret", "key"]) {
        if header_meta.alg == Algorithm::HS256 {
            let mut val = jsonwebtoken::Validation::new(Algorithm::HS256);
            val.validate_exp = false;
            val.required_spec_claims.clear();
            Some(
                jsonwebtoken::decode::<Value>(
                    raw,
                    &jsonwebtoken::DecodingKey::from_secret(secret.as_bytes()),
                    &val,
                )
                .is_ok(),
            )
        } else {
            None
        }
    } else {
        None
    };

    Ok(json!({
        "mode": mode,
        "algorithm": format!("{:?}", header_meta.alg),
        "header": header_json,
        "payload": payload_json,
        "signature_b64": parts[2],
        "signature_verified": signature_verified,
        "timestamps": {
            "iat": iat,
            "iat_iso": iat_iso,
            "nbf": nbf,
            "exp": exp,
            "exp_iso": exp_iso,
        },
        "is_expired": is_expired,
        "expires_in_seconds": expires_in_seconds,
    }))
}

fn jwt_generator(params: &Value) -> KitResult<Value> {
    let secret = get_str(params, &["secret", "key"])?;
    let alg_str = get_opt_str(params, &["algorithm", "alg"]).unwrap_or("HS256");
    let alg = match alg_str.to_uppercase().as_str() {
        "HS256" => Algorithm::HS256,
        "HS384" => Algorithm::HS384,
        "HS512" => Algorithm::HS512,
        other => {
            return Err(KitError::InvalidInput(format!(
                "Unsupported HMAC algorithm '{other}' (use HS256, HS384, HS512)"
            )))
        }
    };

    let mut payload = if let Some(p) = params.get("payload") {
        if let Some(s) = p.as_str() {
            serde_json::from_str::<Value>(s)
                .map_err(|e| KitError::ParseError(format!("Invalid payload JSON: {e}")))?
        } else {
            p.clone()
        }
    } else if let Some(s) = get_opt_str(params, &["input"]) {
        serde_json::from_str::<Value>(s)
            .map_err(|e| KitError::ParseError(format!("Invalid payload JSON: {e}")))?
    } else {
        json!({ "sub": "user_123", "name": "RustyKit" })
    };

    if let Some(ttl) = params.get("expires_in_seconds").and_then(|v| v.as_i64()) {
        let now = Utc::now().timestamp();
        if let Some(obj) = payload.as_object_mut() {
            obj.entry("iat".to_string()).or_insert_with(|| json!(now));
            obj.entry("exp".to_string()).or_insert_with(|| json!(now + ttl));
        }
    }

    let mut header = Header::new(alg);
    if let Some(kid) = get_opt_str(params, &["kid"]) {
        header.kid = Some(kid.to_string());
    }

    let token = encode(&header, &payload, &EncodingKey::from_secret(secret.as_bytes()))
        .map_err(|e| KitError::CryptoError(format!("Failed to sign JWT: {e}")))?;

    Ok(json!({
        "token": token,
        "output": token,
        "algorithm": alg_str.to_uppercase(),
        "payload": payload,
    }))
}

fn subnet_calculator(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["cidr", "input", "ip"])?.trim();
    let net: IpNet = if input.contains('/') {
        input
            .parse()
            .map_err(|e| KitError::ParseError(format!("Invalid CIDR '{input}': {e}")))?
    } else {
        let mask = get_opt_str(params, &["prefix", "mask"]).unwrap_or("24");
        format!("{input}/{mask}")
            .parse()
            .map_err(|e| KitError::ParseError(format!("Invalid IP/mask: {e}")))?
    };

    match net {
        IpNet::V4(v4) => {
            let prefix = v4.prefix_len();
            let total_addrs: u64 = 1u64 << (32 - prefix);
            let usable_hosts: u64 = if prefix >= 31 {
                total_addrs
            } else {
                total_addrs.saturating_sub(2)
            };
            let first_host = if prefix >= 31 {
                v4.network()
            } else {
                Ipv4Addr::from(u32::from(v4.network()) + 1)
            };
            let last_host = if prefix >= 31 {
                v4.broadcast()
            } else {
                Ipv4Addr::from(u32::from(v4.broadcast()) - 1)
            };
            let mask_u32 = u32::from(v4.netmask());
            let wildcard = Ipv4Addr::from(!mask_u32);

            Ok(json!({
                "version": 4,
                "cidr": v4.to_string(),
                "network": v4.network().to_string(),
                "broadcast": v4.broadcast().to_string(),
                "netmask": v4.netmask().to_string(),
                "wildcard_mask": wildcard.to_string(),
                "prefix_len": prefix,
                "first_host": first_host.to_string(),
                "last_host": last_host.to_string(),
                "total_addresses": total_addrs,
                "usable_hosts": usable_hosts,
            }))
        }
        IpNet::V6(v6) => {
            let prefix = v6.prefix_len();
            let host_bits = 128 - prefix;
            let total = 1u128.checked_shl(host_bits as u32);
            Ok(json!({
                "version": 6,
                "cidr": v6.to_string(),
                "network": v6.network().to_string(),
                "broadcast": v6.broadcast().to_string(),
                "netmask": v6.netmask().to_string(),
                "prefix_len": prefix,
                "total_addresses": total.map(|n| n.to_string()).unwrap_or_else(|| format!("2^{host_bits}")),
            }))
        }
    }
}

fn cidr_splitter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["cidr", "input"])?.trim();
    let new_prefix = get_usize(params, &["new_prefix", "prefix", "target_prefix"], 26) as u8;
    let max_subnets = get_usize(params, &["limit", "max"], 256);

    let net: IpNet = input
        .parse()
        .map_err(|e| KitError::ParseError(format!("Invalid CIDR '{input}': {e}")))?;

    let subnets: Vec<String> = match net {
        IpNet::V4(v4) => v4
            .subnets(new_prefix)
            .map_err(|e| KitError::InvalidInput(format!("Cannot split subnet: {e}")))?
            .take(max_subnets)
            .map(|s| s.to_string())
            .collect(),
        IpNet::V6(v6) => v6
            .subnets(new_prefix)
            .map_err(|e| KitError::InvalidInput(format!("Cannot split IPv6 subnet: {e}")))?
            .take(max_subnets)
            .map(|s| s.to_string())
            .collect(),
    };

    Ok(json!({
        "parent": net.to_string(),
        "new_prefix": new_prefix,
        "count": subnets.len(),
        "subnets": subnets,
    }))
}

fn ip_range_to_cidr(params: &Value) -> KitResult<Value> {
    let start_str = get_str(params, &["start", "from", "start_ip"])?.trim();
    let end_str = get_str(params, &["end", "to", "end_ip"])?.trim();
    let start_ip: Ipv4Addr = start_str
        .parse()
        .map_err(|e| KitError::ParseError(format!("Invalid start IPv4 '{start_str}': {e}")))?;
    let end_ip: Ipv4Addr = end_str
        .parse()
        .map_err(|e| KitError::ParseError(format!("Invalid end IPv4 '{end_str}': {e}")))?;

    let mut cur = u32::from(start_ip);
    let end = u32::from(end_ip);
    if cur > end {
        return Err(KitError::InvalidInput(
            "start_ip must be <= end_ip".to_string(),
        ));
    }

    let mut cidrs = Vec::new();
    while cur <= end {
        let trailing = if cur == 0 { 32 } else { cur.trailing_zeros() };
        let remaining = (end - cur) as u64 + 1;
        let max_by_range = 63 - remaining.leading_zeros();
        let host_bits = trailing.min(max_by_range).min(32);
        let prefix = (32 - host_bits) as u8;
        let net = Ipv4Net::new(Ipv4Addr::from(cur), prefix)
            .map_err(|e| KitError::ExecutionFailed(e.to_string()))?;
        cidrs.push(net.to_string());
        let block_size = 1u64 << host_bits;
        let next = cur as u64 + block_size;
        if next > u32::MAX as u64 {
            break;
        }
        cur = next as u32;
    }

    Ok(json!({
        "start_ip": start_ip.to_string(),
        "end_ip": end_ip.to_string(),
        "cidrs": cidrs,
        "count": cidrs.len(),
        "output": cidrs.join("\n"),
    }))
}

fn ipv6_calculator(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "ip", "cidr"])?.trim();
    let (addr, prefix) = if let Some((ip_s, p_s)) = input.split_once('/') {
        let ip: Ipv6Addr = ip_s
            .parse()
            .map_err(|e| KitError::ParseError(format!("Invalid IPv6 '{ip_s}': {e}")))?;
        let p: u8 = p_s
            .parse()
            .map_err(|e| KitError::ParseError(format!("Invalid prefix '{p_s}': {e}")))?;
        (ip, p)
    } else {
        let ip: Ipv6Addr = input
            .parse()
            .map_err(|e| KitError::ParseError(format!("Invalid IPv6 '{input}': {e}")))?;
        (ip, 64)
    };

    let net = Ipv6Net::new(addr, prefix)
        .map_err(|e| KitError::InvalidInput(format!("Invalid IPv6 CIDR: {e}")))?;
    let segs = addr.segments();
    let expanded = segs
        .iter()
        .map(|s| format!("{s:04x}"))
        .collect::<Vec<_>>()
        .join(":");

    Ok(json!({
        "compressed": addr.to_string(),
        "expanded": expanded,
        "cidr": net.to_string(),
        "network": net.network().to_string(),
        "last_address": net.broadcast().to_string(),
        "prefix_len": prefix,
        "is_loopback": addr.is_loopback(),
        "is_multicast": addr.is_multicast(),
    }))
}

fn ip_converter(params: &Value) -> KitResult<Value> {
    let input = get_str(params, &["input", "ip"])?.trim();
    let ipv4: Ipv4Addr = if let Ok(ip) = input.parse::<Ipv4Addr>() {
        ip
    } else if let Ok(num) = input.parse::<u32>() {
        Ipv4Addr::from(num)
    } else if let Some(hex_s) = input.strip_prefix("0x").or_else(|| input.strip_prefix("0X")) {
        let n = u32::from_str_radix(hex_s, 16)
            .map_err(|e| KitError::ParseError(format!("Invalid hex IP '{input}': {e}")))?;
        Ipv4Addr::from(n)
    } else {
        return Err(KitError::ParseError(format!(
            "Cannot parse IPv4 or 32-bit integer '{input}'"
        )));
    };

    let int_val = u32::from(ipv4);
    let octets = ipv4.octets();
    let binary = octets
        .iter()
        .map(|o| format!("{o:08b}"))
        .collect::<Vec<_>>()
        .join(".");
    let ipv6_mapped = ipv4.to_ipv6_mapped().to_string();

    Ok(json!({
        "dotted_decimal": ipv4.to_string(),
        "integer": int_val,
        "hex": format!("0x{int_val:08X}"),
        "binary": binary,
        "ipv6_mapped": ipv6_mapped,
        "is_private": ipv4.is_private(),
        "is_loopback": ipv4.is_loopback(),
    }))
}

fn url_parser(params: &Value) -> KitResult<Value> {
    let raw = get_str(params, &["url", "input"])?.trim();
    let parsed = Url::parse(raw)
        .map_err(|e| KitError::ParseError(format!("Invalid URL '{raw}': {e}")))?;

    let mut query_params = Map::new();
    for (k, v) in parsed.query_pairs() {
        query_params.insert(k.into_owned(), Value::String(v.into_owned()));
    }

    Ok(json!({
        "href": parsed.as_str(),
        "scheme": parsed.scheme(),
        "username": parsed.username(),
        "host": parsed.host_str(),
        "port": parsed.port_or_known_default(),
        "explicit_port": parsed.port(),
        "path": parsed.path(),
        "query": parsed.query(),
        "query_params": query_params,
        "fragment": parsed.fragment(),
        "origin": parsed.origin().ascii_serialization(),
    }))
}

fn url_cleaner(params: &Value, utm_only: bool) -> KitResult<Value> {
    let raw = get_str(params, &["url", "input"])?.trim();
    let mut parsed = Url::parse(raw)
        .map_err(|e| KitError::ParseError(format!("Invalid URL '{raw}': {e}")))?;

    let tracking_exact = [
        "fbclid", "gclid", "dclid", "msclkid", "mc_cid", "mc_eid", "yclid", "_ga", "_gl", "ref",
        "igsh", "si",
    ];
    let mut removed = Vec::new();
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            let kl = k.to_lowercase();
            let is_utm = kl.starts_with("utm_");
            let is_tracker = is_utm || (!utm_only && tracking_exact.contains(&kl.as_str()));
            if is_tracker {
                removed.push(k.to_string());
                false
            } else {
                true
            }
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut pairs = parsed.query_pairs_mut();
        pairs.clear();
        for (k, v) in &kept {
            pairs.append_pair(k, v);
        }
    }

    Ok(json!({
        "original": raw,
        "output": parsed.as_str(),
        "removed_params": removed,
        "kept_count": kept.len(),
    }))
}

fn utm_builder(params: &Value) -> KitResult<Value> {
    let base = get_str(params, &["url", "base_url", "input"])?.trim();
    let mut parsed = Url::parse(base)
        .map_err(|e| KitError::ParseError(format!("Invalid base URL '{base}': {e}")))?;

    let fields = [
        ("utm_source", &["utm_source", "source"][..]),
        ("utm_medium", &["utm_medium", "medium"][..]),
        ("utm_campaign", &["utm_campaign", "campaign"][..]),
        ("utm_term", &["utm_term", "term"][..]),
        ("utm_content", &["utm_content", "content"][..]),
    ];

    {
        let mut pairs = parsed.query_pairs_mut();
        for (param_name, aliases) in fields {
            if let Some(val) = get_opt_str(params, aliases) {
                if !val.trim().is_empty() {
                    pairs.append_pair(param_name, val.trim());
                }
            }
        }
    }

    Ok(json!({
        "output": parsed.as_str(),
    }))
}

fn query_string_builder(params: &Value) -> KitResult<Value> {
    let base_url = get_opt_str(params, &["base_url", "url"]);
    let pairs_obj = params
        .get("params")
        .or_else(|| params.get("query"))
        .and_then(|v| v.as_object())
        .ok_or_else(|| KitError::InvalidInput("Missing 'params' JSON object".to_string()))?;

    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    let mut sorted = BTreeMap::new();
    for (k, v) in pairs_obj {
        let s = match v {
            Value::String(st) => st.clone(),
            Value::Null => continue,
            other => other.to_string(),
        };
        sorted.insert(k, s);
    }
    for (k, v) in sorted {
        ser.append_pair(k, &v);
    }
    let query = ser.finish();
    let output = if let Some(b) = base_url {
        if b.contains('?') {
            format!("{b}&{query}")
        } else {
            format!("{b}?{query}")
        }
    } else {
        query.clone()
    };

    Ok(json!({
        "query_string": query,
        "output": output,
    }))
}

fn query_string_parser(params: &Value) -> KitResult<Value> {
    let raw = get_str(params, &["input", "query", "url"])?.trim();
    let query_part = if let Some((_, q)) = raw.split_once('?') {
        q.split('#').next().unwrap_or(q)
    } else {
        raw.trim_start_matches('?')
    };

    let mut map = Map::new();
    let mut pairs = Vec::new();
    for (k, v) in url::form_urlencoded::parse(query_part.as_bytes()) {
        pairs.push(json!({ "key": k.as_ref(), "value": v.as_ref() }));
        map.insert(k.into_owned(), Value::String(v.into_owned()));
    }

    Ok(json!({
        "count": pairs.len(),
        "params": map,
        "pairs": pairs,
    }))
}

fn github_url_parser(params: &Value) -> KitResult<Value> {
    let raw = get_str(params, &["url", "input"])?.trim();
    let parsed = Url::parse(raw)
        .map_err(|e| KitError::ParseError(format!("Invalid GitHub URL '{raw}': {e}")))?;

    let segs: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();

    if segs.len() < 2 {
        return Err(KitError::InvalidInput(
            "GitHub URL must include owner and repository".to_string(),
        ));
    }
    let owner = segs[0];
    let repo = segs[1].strip_suffix(".git").unwrap_or(segs[1]);
    let kind = segs.get(2).copied().unwrap_or("repo");
    let reference = segs.get(3).copied();
    let file_path = if segs.len() > 4 {
        Some(segs[4..].join("/"))
    } else {
        None
    };

    let raw_url = match (kind, reference, &file_path) {
        ("blob", Some(r), Some(p)) => {
            Some(format!("https://raw.githubusercontent.com/{owner}/{repo}/{r}/{p}"))
        }
        _ => None,
    };

    Ok(json!({
        "host": parsed.host_str(),
        "owner": owner,
        "repo": repo,
        "kind": kind,
        "ref_or_id": reference,
        "path": file_path,
        "clone_https": format!("https://github.com/{owner}/{repo}.git"),
        "clone_ssh": format!("git@github.com:{owner}/{repo}.git"),
        "raw_url": raw_url,
    }))
}
