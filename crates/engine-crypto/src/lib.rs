pub mod cipher;
pub mod hash;
pub mod keys;
pub mod random;
pub mod totp;
mod util;
pub mod wordlist;

use rustykit_core::{KitError, KitResult};
use serde_json::Value;

/// Execute a cryptographic or random generation mode.
pub fn execute(mode: &str, params: Value) -> KitResult<Value> {
    match mode {
        "encrypt-text" => cipher::encrypt_text(&params),
        "decrypt-text" => cipher::decrypt_text(&params),
        "encrypt-file" => cipher::encrypt_file(&params),
        "decrypt-file" => cipher::decrypt_file(&params),
        "hash-generator" => hash::hash_generator(&params),
        "file-hash" => hash::file_hash(&params),
        "totp-generator" => totp::totp_generator(&params),
        "key-pair-generator" => keys::key_pair_generator(&params),
        "ssh-key-generator" => keys::ssh_key_generator(&params),
        "rsa-key-generator" => keys::rsa_key_generator(&params),
        "password-generator" => random::password_generator(&params),
        "passphrase-generator" => random::passphrase_generator(&params),
        "secret-generator" => random::secret_generator(&params),
        "random-string" => random::random_string(&params),
        "random-hex" => random::random_hex(&params),
        "random-base64" => random::random_base64(&params),
        "pin-generator" => random::pin_generator(&params),
        other => Err(KitError::UnsupportedFormat(format!(
            "Unknown crypto mode: {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashSet;
    use std::fs;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn wordlist_has_at_least_256_unique_lowercase_words() {
        assert!(wordlist::WORDLIST.len() >= 256);
        let unique: HashSet<&str> = wordlist::WORDLIST.iter().copied().collect();
        assert_eq!(unique.len(), wordlist::WORDLIST.len(), "wordlist contains duplicates");
        for w in wordlist::WORDLIST {
            assert!(w.len() >= 3 && w.chars().all(|c| c.is_ascii_lowercase()));
        }
    }

    #[test]
    fn encrypt_and_decrypt_text_roundtrip() {
        let secret = "Hello RustyKit! 🔐 12345";
        let enc = execute(
            "encrypt-text",
            json!({
                "text": secret,
                "passphrase": "correct-horse-battery-staple",
                "iterations": 10000
            }),
        )
        .unwrap();

        let ct = enc["ciphertext"].as_str().unwrap();
        assert!(ct.starts_with("RKENC1:"));
        assert_eq!(enc["algorithm"], "AES-256-GCM");

        let dec = execute(
            "decrypt-text",
            json!({
                "ciphertext": ct,
                "passphrase": "correct-horse-battery-staple",
                "iterations": 10000
            }),
        )
        .unwrap();
        assert_eq!(dec["plaintext"], secret);

        // Wrong passphrase must fail
        let wrong = execute(
            "decrypt-text",
            json!({
                "ciphertext": ct,
                "passphrase": "wrong-passphrase",
                "iterations": 10000
            }),
        );
        assert!(wrong.is_err());

        // Tampered ciphertext must fail
        let mut tampered = ct.to_string();
        let last = tampered.pop().unwrap();
        tampered.push(if last == 'A' { 'B' } else { 'A' });
        assert!(execute(
            "decrypt-text",
            json!({
                "ciphertext": tampered,
                "passphrase": "correct-horse-battery-staple",
                "iterations": 10000
            })
        )
        .is_err());
    }

    #[test]
    fn encrypt_and_decrypt_file_multichunk_and_no_plaintext_leak_on_failure() {
        let dir = tempdir().unwrap();
        let in_path = dir.path().join("sample.bin");
        let enc_path = dir.path().join("sample.bin.enc");
        let dec_path = dir.path().join("sample.dec.bin");
        let bad_dec_path = dir.path().join("should_not_exist.bin");

        // Create > 12KB file with small 4096-byte chunks so multiple AEAD chunks are exercised
        let mut payload = Vec::with_capacity(15_000);
        for i in 0..15_000 {
            payload.push((i % 251) as u8);
        }
        fs::write(&in_path, &payload).unwrap();

        let enc_res = execute(
            "encrypt-file",
            json!({
                "input_path": in_path.to_str().unwrap(),
                "output_path": enc_path.to_str().unwrap(),
                "passphrase": "file-passphrase-123",
                "iterations": 10000,
                "chunk_size": 4096
            }),
        )
        .unwrap();
        assert_eq!(enc_res["chunks"], 4);
        assert_eq!(enc_res["bytes_in"], 15_000);

        let raw_enc = fs::read(&enc_path).unwrap();
        assert!(raw_enc.starts_with(b"RKENC1"));

        let dec_res = execute(
            "decrypt-file",
            json!({
                "input_path": enc_path.to_str().unwrap(),
                "output_path": dec_path.to_str().unwrap(),
                "passphrase": "file-passphrase-123"
            }),
        )
        .unwrap();
        assert_eq!(dec_res["bytes_out"], 15_000);
        assert_eq!(fs::read(&dec_path).unwrap(), payload);

        // Wrong passphrase must fail AND not create output file
        let bad_res = execute(
            "decrypt-file",
            json!({
                "input_path": enc_path.to_str().unwrap(),
                "output_path": bad_dec_path.to_str().unwrap(),
                "passphrase": "wrong-password"
            }),
        );
        assert!(bad_res.is_err());
        assert!(!bad_dec_path.exists());

        // Truncated file must fail AND not leak partial chunks to output_path
        let trunc_path = dir.path().join("trunc.enc");
        fs::write(&trunc_path, &raw_enc[..raw_enc.len() - 20]).unwrap();
        let trunc_out = dir.path().join("trunc_out.bin");
        assert!(execute(
            "decrypt-file",
            json!({
                "input_path": trunc_path.to_str().unwrap(),
                "output_path": trunc_out.to_str().unwrap(),
                "passphrase": "file-passphrase-123"
            })
        )
        .is_err());
        // Crafted header with excessive PBKDF2 iterations must be rejected immediately (DoS guard)
        let mut dos_enc = raw_enc.clone();
        dos_enc[7..11].copy_from_slice(&u32::MAX.to_be_bytes());
        let dos_path = dir.path().join("dos.enc");
        let dos_out = dir.path().join("dos_out.bin");
        fs::write(&dos_path, &dos_enc).unwrap();
        let dos_err = execute(
            "decrypt-file",
            json!({
                "input_path": dos_path.to_str().unwrap(),
                "output_path": dos_out.to_str().unwrap(),
                "passphrase": "file-passphrase-123"
            }),
        )
        .unwrap_err();
        assert!(dos_err.to_string().contains("Invalid iteration count"));
        assert!(!dos_out.exists());
    }

    #[test]
    fn hash_generator_and_file_hash_match_known_vectors() {
        let res = execute("hash-generator", json!({ "text": "abc" })).unwrap();
        assert_eq!(res["md5"], "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(res["sha1"], "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            res["sha256"],
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            res["sha384"],
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"
        );
        assert_eq!(
            res["sha512"],
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );

        let dir = tempdir().unwrap();
        let file_path = dir.path().join("big.dat");
        {
            let mut f = fs::File::create(&file_path).unwrap();
            // Write > 130KB to span multiple 64KB BufReader chunks
            let chunk = vec![b'A'; 100_000];
            f.write_all(&chunk).unwrap();
            f.write_all(&[b'B'; 40_000]).unwrap();
        }
        let fh = execute(
            "file-hash",
            json!({
                "path": file_path.to_str().unwrap(),
                "algorithm": "sha256"
            }),
        )
        .unwrap();
        assert_eq!(fh["file_size"], 140_000);
        let expected_sha256 = fh["sha256"].as_str().unwrap().to_string();

        let fh_verify = execute(
            "file-hash",
            json!({
                "path": file_path.to_str().unwrap(),
                "expected": expected_sha256.to_uppercase()
            }),
        )
        .unwrap();
        assert_eq!(fh_verify["verified"], true);
    }

    #[test]
    fn totp_generator_rfc6238_vector() {
        // Base32("12345678901234567890") = GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ
        let res = execute(
            "totp-generator",
            json!({
                "secret": "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",
                "digits": 8,
                "step": 30,
                "timestamp": 59,
                "issuer": "Test",
                "account": "alice@example.com"
            }),
        )
        .unwrap();
        assert_eq!(res["code"], "94287082");
        assert_eq!(res["remaining_seconds"], 1);
        assert!(res["otpauth_uri"].as_str().unwrap().starts_with("otpauth://totp/"));
    }

    #[test]
    fn key_generators_produce_valid_pem_and_openssh_keys() {
        let ed = execute("key-pair-generator", json!({ "algorithm": "ed25519" })).unwrap();
        assert!(ed["private_key_pem"]
            .as_str()
            .unwrap()
            .contains("BEGIN PRIVATE KEY"));
        assert!(ed["public_key_pem"]
            .as_str()
            .unwrap()
            .contains("BEGIN PUBLIC KEY"));

        let ec = execute("key-pair-generator", json!({ "algorithm": "ecdsa" })).unwrap();
        assert!(ec["private_key_pem"]
            .as_str()
            .unwrap()
            .contains("BEGIN PRIVATE KEY"));
        assert!(ec["public_key_pem"]
            .as_str()
            .unwrap()
            .contains("BEGIN PUBLIC KEY"));

        let ssh = execute(
            "ssh-key-generator",
            json!({ "algorithm": "ed25519", "comment": "omkar@rustykit" }),
        )
        .unwrap();
        assert!(ssh["public_key"]
            .as_str()
            .unwrap()
            .starts_with("ssh-ed25519 "));
        assert!(ssh["public_key"]
            .as_str()
            .unwrap()
            .ends_with("omkar@rustykit"));
        assert!(ssh["private_key"]
            .as_str()
            .unwrap()
            .contains("BEGIN OPENSSH PRIVATE KEY"));
        assert!(ssh["fingerprint"].as_str().unwrap().starts_with("SHA256:"));

        let rsa_res = execute("rsa-key-generator", json!({ "bits": 2048 })).unwrap();
        assert_eq!(rsa_res["bits"], 2048);
        assert!(rsa_res["private_key_pem"]
            .as_str()
            .unwrap()
            .contains("BEGIN PRIVATE KEY"));
        assert!(rsa_res["public_key_pem"]
            .as_str()
            .unwrap()
            .contains("BEGIN PUBLIC KEY"));
    }

    #[test]
    fn random_generators_honor_constraints() {
        let pw = execute(
            "password-generator",
            json!({ "length": 20, "uppercase": true, "lowercase": true, "digits": true, "symbols": true }),
        )
        .unwrap();
        let s = pw["password"].as_str().unwrap();
        assert_eq!(s.len(), 20);
        assert!(s.chars().any(|c| c.is_ascii_uppercase()));
        assert!(s.chars().any(|c| c.is_ascii_lowercase()));
        assert!(s.chars().any(|c| c.is_ascii_digit()));
        assert!(pw["entropy_bits"].as_f64().unwrap() > 100.0);

        let pp = execute(
            "passphrase-generator",
            json!({ "words": 6, "separator": "_", "capitalize": true }),
        )
        .unwrap();
        let phrase = pp["passphrase"].as_str().unwrap();
        let parts: Vec<&str> = phrase.split('_').collect();
        assert_eq!(parts.len(), 6);
        assert!(parts.iter().all(|w| w.chars().next().unwrap().is_ascii_uppercase()));
        assert_eq!(pp["entropy_bits"], 54.0);

        let sec = execute(
            "secret-generator",
            json!({ "format": "prefixed", "prefix": "sk_test_", "bytes": 24 }),
        )
        .unwrap();
        assert!(sec["secret"].as_str().unwrap().starts_with("sk_test_"));

        let rs = execute(
            "random-string",
            json!({ "length": 16, "charset": "ABC123" }),
        )
        .unwrap();
        let rstr = rs["value"].as_str().unwrap();
        assert_eq!(rstr.len(), 16);
        assert!(rstr.chars().all(|c| "ABC123".contains(c)));

        let rh = execute("random-hex", json!({ "bytes": 16, "uppercase": true })).unwrap();
        let hex_s = rh["hex"].as_str().unwrap();
        assert_eq!(hex_s.len(), 32);
        assert!(hex_s.chars().all(|c| matches!(c, '0'..='9' | 'A'..='F')));

        let rb = execute("random-base64", json!({ "bytes": 24, "url_safe": true })).unwrap();
        assert!(!rb["base64"].as_str().unwrap().contains('+'));
        assert!(!rb["base64"].as_str().unwrap().contains('/'));

        let pin = execute(
            "pin-generator",
            json!({ "length": 6, "no_duplicates": true, "avoid_sequential": true }),
        )
        .unwrap();
        let pin_s = pin["pin"].as_str().unwrap();
        assert_eq!(pin_s.len(), 6);
        let uniq: HashSet<char> = pin_s.chars().collect();
        assert_eq!(uniq.len(), 6);
        assert!(pin_s.chars().all(|c| c.is_ascii_digit()));
    }
}
