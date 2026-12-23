use ed25519_dalek::SigningKey;
use p256::SecretKey as P256SecretKey;
use pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};
use rand::rngs::OsRng;
use getrandom::SysRng;
use rsa::pkcs1::{EncodeRsaPrivateKey, EncodeRsaPublicKey};
use rsa::PrivateKey as RsaPrivateKey;
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};
use ssh_key::{
    private::RsaKeypair, rand_core::UnwrapErr, Algorithm as SshAlgorithm, HashAlg,
    LineEnding as SshLineEnding, PrivateKey as SshPrivateKey,
};

use crate::util::{opt_str, opt_usize};

pub fn key_pair_generator(params: &Value) -> KitResult<Value> {
    let algo = opt_str(params, &["algorithm", "alg", "type"])
        .unwrap_or("ed25519")
        .to_ascii_lowercase();

    match algo.as_str() {
        "ed25519" => {
            let signing_key = SigningKey::generate(&mut OsRng);
            let verifying_key = signing_key.verifying_key();

            let private_pem = signing_key
                .to_pkcs8_pem(LineEnding::LF)
                .map_err(|e| KitError::CryptoError(format!("Failed to encode Ed25519 private key: {e}")))?;
            let public_pem = verifying_key
                .to_public_key_pem(LineEnding::LF)
                .map_err(|e| KitError::CryptoError(format!("Failed to encode Ed25519 public key: {e}")))?;

            Ok(json!({
                "algorithm": "Ed25519",
                "format": "PEM (PKCS#8 / SPKI)",
                "private_key_pem": private_pem.as_str(),
                "public_key_pem": public_pem,
            }))
        }
        "ecdsa" | "p256" | "p-256" | "secp256r1" => {
            let secret_key = P256SecretKey::random(&mut OsRng);
            let public_key = secret_key.public_key();

            let private_pem = secret_key
                .to_pkcs8_pem(LineEnding::LF)
                .map_err(|e| KitError::CryptoError(format!("Failed to encode ECDSA private key: {e}")))?;
            let public_pem = public_key
                .to_public_key_pem(LineEnding::LF)
                .map_err(|e| KitError::CryptoError(format!("Failed to encode ECDSA public key: {e}")))?;

            Ok(json!({
                "algorithm": "ECDSA-P256",
                "curve": "secp256r1",
                "format": "PEM (PKCS#8 / SPKI)",
                "private_key_pem": private_pem.as_str(),
                "public_key_pem": public_pem,
            }))
        }
        other => Err(KitError::UnsupportedFormat(format!(
            "Unsupported key-pair algorithm '{other}' (supported: ed25519, ecdsa/p256)"
        ))),
    }
}

pub fn ssh_key_generator(params: &Value) -> KitResult<Value> {
    let algo = opt_str(params, &["algorithm", "alg", "type"])
        .unwrap_or("ed25519")
        .to_ascii_lowercase();
    let comment = opt_str(params, &["comment"]).unwrap_or("").to_string();
    let passphrase = opt_str(params, &["passphrase", "password"]).filter(|s| !s.is_empty());

    let mut ssh_priv = match algo.as_str() {
        "ed25519" => SshPrivateKey::random(&mut UnwrapErr(SysRng), SshAlgorithm::Ed25519)
            .map_err(|e| KitError::CryptoError(format!("SSH Ed25519 keygen failed: {e}")))?,
        "rsa" => {
            let bits = opt_usize(params, &["bits", "key_size"], 2048);
            if !matches!(bits, 2048 | 3072 | 4096) {
                return Err(KitError::InvalidInput(
                    "SSH RSA key size must be 2048, 3072, or 4096 bits".into(),
                ));
            }
            let rsa_priv = RsaPrivateKey::new(&mut SysRng, bits)
                .map_err(|e| KitError::CryptoError(format!("RSA keygen failed: {e}")))?;
            let rsa_kp = RsaKeypair::try_from(rsa_priv)
                .map_err(|e| KitError::CryptoError(format!("SSH RSA conversion failed: {e}")))?;
            SshPrivateKey::from(rsa_kp)
        }
        other => {
            return Err(KitError::UnsupportedFormat(format!(
                "Unsupported SSH key algorithm '{other}' (supported: ed25519, rsa)"
            )))
        }
    };

    ssh_priv.set_comment(comment.clone());

    let ssh_priv = if let Some(pass) = passphrase {
        ssh_priv
            .encrypt(&mut SysRng, pass)
            .map_err(|e| KitError::CryptoError(format!("Failed to encrypt SSH key: {e}")))?
    } else {
        ssh_priv
    };

    let private_key = ssh_priv
        .to_openssh(SshLineEnding::LF)
        .map_err(|e| KitError::CryptoError(format!("Failed to format OpenSSH private key: {e}")))?;
    let public_key = ssh_priv
        .public_key()
        .to_openssh()
        .map_err(|e| KitError::CryptoError(format!("Failed to format OpenSSH public key: {e}")))?;
    let fingerprint = ssh_priv.fingerprint(HashAlg::Sha256).to_string();

    Ok(json!({
        "algorithm": if algo == "rsa" { "ssh-rsa" } else { "ssh-ed25519" },
        "public_key": public_key,
        "private_key": private_key.as_str(),
        "fingerprint": fingerprint,
        "comment": comment,
        "encrypted": passphrase.is_some(),
    }))
}

pub fn rsa_key_generator(params: &Value) -> KitResult<Value> {
    let bits = opt_usize(params, &["bits", "key_size", "size"], 2048);
    if !matches!(bits, 1024 | 2048 | 3072 | 4096) {
        return Err(KitError::InvalidInput(
            "RSA key size must be 1024, 2048, 3072, or 4096 bits".into(),
        ));
    }

    let format = opt_str(params, &["format"])
        .unwrap_or("pkcs8")
        .to_ascii_lowercase();

    let priv_key = RsaPrivateKey::new(&mut SysRng, bits)
        .map_err(|e| KitError::CryptoError(format!("RSA key generation failed: {e}")))?;
    let pub_key = priv_key.to_public_key();

    let (private_pem, public_pem, format_label) = match format.as_str() {
        "pkcs8" => {
            use rsa::pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};
            let priv_p = priv_key
                .to_pkcs8_pem(LineEnding::LF)
                .map_err(|e| KitError::CryptoError(format!("PKCS#8 PEM encoding failed: {e}")))?;
            let pub_p = pub_key
                .to_public_key_pem(LineEnding::LF)
                .map_err(|e| KitError::CryptoError(format!("SPKI PEM encoding failed: {e}")))?;
            (priv_p.to_string(), pub_p, "PEM (PKCS#8 / SPKI)")
        }
        "pkcs1" => {
            use rsa::pkcs8::LineEnding;
            let priv_p = priv_key
                .to_pkcs1_pem(LineEnding::LF)
                .map_err(|e| KitError::CryptoError(format!("PKCS#1 PEM encoding failed: {e}")))?;
            let pub_p = pub_key
                .to_pkcs1_pem(LineEnding::LF)
                .map_err(|e| KitError::CryptoError(format!("PKCS#1 public PEM encoding failed: {e}")))?;
            (priv_p.to_string(), pub_p, "PEM (PKCS#1)")
        }
        other => {
            return Err(KitError::UnsupportedFormat(format!(
                "Unsupported RSA PEM format '{other}' (supported: pkcs8, pkcs1)"
            )))
        }
    };

    Ok(json!({
        "algorithm": "RSA",
        "bits": bits,
        "format": format_label,
        "private_key_pem": private_pem,
        "public_key_pem": public_pem,
    }))
}
