use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use pbkdf2::pbkdf2_hmac;
use rand::{rngs::OsRng, RngCore};
use rustykit_core::{KitError, KitResult};
use serde_json::{json, Value};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::util::{opt_u64, opt_str, req_nonempty_str, req_str};

const MAGIC_BYTES: &[u8; 6] = b"RKENC1";
const TEXT_PREFIX: &str = "RKENC1:";
const FORMAT_VERSION: u8 = 1;
const DEFAULT_ITERATIONS: u32 = 600_000;
const MIN_ITERATIONS: u32 = 10_000;
const MAX_ITERATIONS: u32 = 10_000_000;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;
const DEFAULT_CHUNK_SIZE: usize = 1024 * 1024; // 1 MiB streaming chunks
const FILE_HEADER_LEN: usize = 6 + 1 + 4 + SALT_LEN + NONCE_LEN + 4; // 43 bytes

fn derive_key(passphrase: &str, salt: &[u8], iterations: u32) -> Zeroizing<[u8; 32]> {
    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2_hmac::<Sha256>(passphrase.as_bytes(), salt, iterations, &mut *key);
    key
}

fn parse_iterations(params: &Value) -> KitResult<u32> {
    let iters = opt_u64(params, &["iterations"]).unwrap_or(DEFAULT_ITERATIONS as u64);
    if iters < MIN_ITERATIONS as u64 || iters > MAX_ITERATIONS as u64 {
        return Err(KitError::InvalidInput(format!(
            "iterations must be between {MIN_ITERATIONS} and {MAX_ITERATIONS}"
        )));
    }
    Ok(iters as u32)
}

fn chunk_nonce(base_nonce: &[u8; NONCE_LEN], chunk_index: u64) -> [u8; NONCE_LEN] {
    let mut nonce = *base_nonce;
    let idx_bytes = chunk_index.to_be_bytes();
    for i in 0..8 {
        nonce[4 + i] ^= idx_bytes[i];
    }
    nonce
}

fn chunk_aad(chunk_index: u64, is_last: bool) -> [u8; 15] {
    let mut aad = [0u8; 15];
    aad[0..6].copy_from_slice(MAGIC_BYTES);
    aad[6..14].copy_from_slice(&chunk_index.to_be_bytes());
    aad[14] = u8::from(is_last);
    aad
}

pub fn encrypt_text(params: &Value) -> KitResult<Value> {
    let plaintext = req_str(params, &["text", "plaintext", "input"])?;
    let passphrase = Zeroizing::new(req_nonempty_str(params, &["passphrase", "password", "key"])?);
    let iterations = parse_iterations(params)?;

    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce_bytes);

    let key = derive_key(&passphrase, &salt, iterations);
    let cipher = Aes256Gcm::new_from_slice(&*key)
        .map_err(|e| KitError::CryptoError(format!("Cipher init failed: {e}")))?;

    let ciphertext = cipher
        .encrypt(
            &Nonce::from(nonce_bytes),
            Payload {
                msg: plaintext.as_bytes(),
                aad: MAGIC_BYTES,
            },
        )
        .map_err(|e| KitError::CryptoError(format!("Encryption failed: {e}")))?;

    let mut packed = Vec::with_capacity(SALT_LEN + NONCE_LEN + ciphertext.len());
    packed.extend_from_slice(&salt);
    packed.extend_from_slice(&nonce_bytes);
    packed.extend_from_slice(&ciphertext);

    let encoded = format!("{TEXT_PREFIX}{}", BASE64.encode(&packed));

    Ok(json!({
        "ciphertext": encoded,
        "algorithm": "AES-256-GCM",
        "kdf": "PBKDF2-HMAC-SHA256",
        "iterations": iterations,
        "salt_hex": hex::encode(salt),
        "nonce_hex": hex::encode(nonce_bytes),
    }))
}

pub fn decrypt_text(params: &Value) -> KitResult<Value> {
    let input = req_nonempty_str(params, &["ciphertext", "encrypted", "text", "input"])?;
    let passphrase = Zeroizing::new(req_nonempty_str(params, &["passphrase", "password", "key"])?);
    let iterations = parse_iterations(params)?;

    let payload_b64 = input.trim().strip_prefix(TEXT_PREFIX).ok_or_else(|| {
        KitError::InvalidInput(format!("Ciphertext must start with '{TEXT_PREFIX}'"))
    })?;

    let packed = BASE64
        .decode(payload_b64.trim())
        .map_err(|e| KitError::ParseError(format!("Invalid base64 ciphertext: {e}")))?;

    if packed.len() < SALT_LEN + NONCE_LEN + TAG_LEN {
        return Err(KitError::InvalidInput(
            "Encrypted payload is truncated or malformed".to_string(),
        ));
    }

    let (salt, rest) = packed.split_at(SALT_LEN);
    let (nonce_slice, ct) = rest.split_at(NONCE_LEN);
    let nonce_arr: [u8; NONCE_LEN] = nonce_slice
        .try_into()
        .map_err(|_| KitError::InvalidInput("Invalid nonce length".into()))?;

    let key = derive_key(&passphrase, salt, iterations);
    let cipher = Aes256Gcm::new_from_slice(&*key)
        .map_err(|e| KitError::CryptoError(format!("Cipher init failed: {e}")))?;

    let plaintext_bytes = cipher
        .decrypt(
            &Nonce::from(nonce_arr),
            Payload {
                msg: ct,
                aad: MAGIC_BYTES,
            },
        )
        .map_err(|_| {
            KitError::CryptoError("Decryption failed: invalid passphrase or corrupted ciphertext".into())
        })?;

    let plaintext = String::from_utf8(plaintext_bytes)
        .map_err(|e| KitError::ParseError(format!("Decrypted bytes are not valid UTF-8: {e}")))?;

    Ok(json!({
        "plaintext": plaintext,
        "algorithm": "AES-256-GCM",
    }))
}

fn default_enc_output_path(input: &Path) -> PathBuf {
    let mut os = input.as_os_str().to_os_string();
    os.push(".enc");
    PathBuf::from(os)
}

fn default_dec_output_path(input: &Path) -> PathBuf {
    let s = input.to_string_lossy();
    if let Some(stripped) = s.strip_suffix(".enc") {
        if !stripped.is_empty() {
            return PathBuf::from(stripped);
        }
    }
    let mut os = input.as_os_str().to_os_string();
    os.push(".dec");
    PathBuf::from(os)
}

fn create_sibling_temp(target: &Path) -> KitResult<(File, PathBuf)> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut rand_suffix = [0u8; 8];
    OsRng.fill_bytes(&mut rand_suffix);
    let file_name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_string());
    let temp_path = parent.join(format!(".{file_name}.{}.tmp", hex::encode(rand_suffix)));
    let file = File::create(&temp_path)?;
    Ok((file, temp_path))
}

struct TempFileGuard {
    path: Option<PathBuf>,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn persist(&mut self, target: &Path) -> std::io::Result<()> {
        if let Some(p) = self.path.take() {
            fs::rename(p, target)?;
        }
        Ok(())
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(p) = self.path.take() {
            let _ = fs::remove_file(p);
        }
    }
}

pub fn encrypt_file(params: &Value) -> KitResult<Value> {
    let input_str = req_nonempty_str(params, &["input_path", "path"])?;
    let input_path = Path::new(&input_str);
    if !input_path.is_file() {
        return Err(KitError::InvalidInput(format!(
            "Input file does not exist: {}",
            input_path.display()
        )));
    }

    let output_path = opt_str(params, &["output_path"])
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| default_enc_output_path(input_path));

    if output_path == input_path {
        return Err(KitError::InvalidInput(
            "output_path must differ from input_path".to_string(),
        ));
    }

    let passphrase = Zeroizing::new(req_nonempty_str(params, &["passphrase", "password", "key"])?);
    let iterations = parse_iterations(params)?;
    let chunk_size = opt_u64(params, &["chunk_size"])
        .map(|n| n as usize)
        .unwrap_or(DEFAULT_CHUNK_SIZE)
        .clamp(4096, 16 * 1024 * 1024);

    let mut salt = [0u8; SALT_LEN];
    let mut base_nonce = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut base_nonce);

    let key = derive_key(&passphrase, &salt, iterations);
    let cipher = Aes256Gcm::new_from_slice(&*key)
        .map_err(|e| KitError::CryptoError(format!("Cipher init failed: {e}")))?;

    let in_file = File::open(input_path)?;
    let bytes_in = in_file.metadata()?.len();
    let mut reader = BufReader::with_capacity(64 * 1024, in_file);

    let (temp_file, temp_path) = create_sibling_temp(&output_path)?;
    let mut guard = TempFileGuard::new(temp_path);
    let mut writer = BufWriter::with_capacity(64 * 1024, temp_file);

    let mut header = Vec::with_capacity(FILE_HEADER_LEN);
    header.extend_from_slice(MAGIC_BYTES);
    header.push(FORMAT_VERSION);
    header.extend_from_slice(&iterations.to_be_bytes());
    header.extend_from_slice(&salt);
    header.extend_from_slice(&base_nonce);
    header.extend_from_slice(&(chunk_size as u32).to_be_bytes());
    writer.write_all(&header)?;

    let mut bytes_out = header.len() as u64;
    let mut buf = Zeroizing::new(vec![0u8; chunk_size + 1]);
    let mut chunk_index: u64 = 0;

    // Read chunk_size bytes; peek 1 extra byte to know whether this chunk is final
    let mut leftover: Option<u8> = None;
    loop {
        let mut filled = 0usize;
        if let Some(b) = leftover.take() {
            buf[0] = b;
            filled = 1;
        }
        while filled < chunk_size + 1 {
            let n = reader.read(&mut buf[filled..chunk_size + 1])?;
            if n == 0 {
                break;
            }
            filled += n;
        }

        let is_last = if filled > chunk_size {
            leftover = Some(buf[chunk_size]);
            filled = chunk_size;
            false
        } else {
            true
        };

        let nonce = chunk_nonce(&base_nonce, chunk_index);
        let aad = chunk_aad(chunk_index, is_last);
        let ct = cipher
            .encrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: &buf[..filled],
                    aad: &aad,
                },
            )
            .map_err(|e| KitError::CryptoError(format!("Chunk encryption failed: {e}")))?;

        let frame_len = (ct.len() as u32).to_be_bytes();
        writer.write_all(&frame_len)?;
        writer.write_all(&[u8::from(is_last)])?;
        writer.write_all(&ct)?;
        bytes_out += 4 + 1 + ct.len() as u64;
        chunk_index += 1;

        if is_last {
            break;
        }
    }

    writer.flush()?;
    drop(writer);
    guard.persist(&output_path)?;

    Ok(json!({
        "input_path": input_path.to_string_lossy(),
        "output_path": output_path.to_string_lossy(),
        "bytes_in": bytes_in,
        "bytes_out": bytes_out,
        "chunks": chunk_index,
        "algorithm": "AES-256-GCM",
        "kdf": "PBKDF2-HMAC-SHA256",
        "iterations": iterations,
        "magic": "RKENC1",
    }))
}

pub fn decrypt_file(params: &Value) -> KitResult<Value> {
    let input_str = req_nonempty_str(params, &["input_path", "path"])?;
    let input_path = Path::new(&input_str);
    if !input_path.is_file() {
        return Err(KitError::InvalidInput(format!(
            "Input file does not exist: {}",
            input_path.display()
        )));
    }

    let output_path = opt_str(params, &["output_path"])
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| default_dec_output_path(input_path));

    if output_path == input_path {
        return Err(KitError::InvalidInput(
            "output_path must differ from input_path".to_string(),
        ));
    }

    let passphrase = Zeroizing::new(req_nonempty_str(params, &["passphrase", "password", "key"])?);

    let in_file = File::open(input_path)?;
    let bytes_in = in_file.metadata()?.len();
    let mut reader = BufReader::with_capacity(64 * 1024, in_file);

    let mut header = [0u8; FILE_HEADER_LEN];
    reader.read_exact(&mut header).map_err(|_| {
        KitError::InvalidInput("File is too small to be a valid RKENC1 encrypted file".into())
    })?;

    if &header[0..6] != MAGIC_BYTES {
        return Err(KitError::InvalidInput(
            "Invalid file header: expected RKENC1 magic bytes".into(),
        ));
    }
    if header[6] != FORMAT_VERSION {
        return Err(KitError::UnsupportedFormat(format!(
            "Unsupported RKENC1 version: {}",
            header[6]
        )));
    }

    let iterations = u32::from_be_bytes([header[7], header[8], header[9], header[10]]);
    if !(MIN_ITERATIONS..=MAX_ITERATIONS).contains(&iterations) {
        return Err(KitError::InvalidInput(format!(
            "Invalid iteration count in header: {iterations} (allowed: {MIN_ITERATIONS}..={MAX_ITERATIONS})"
        )));
    }
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&header[11..27]);
    let mut base_nonce = [0u8; NONCE_LEN];
    base_nonce.copy_from_slice(&header[27..39]);
    let max_chunk_size = u32::from_be_bytes([header[39], header[40], header[41], header[42]]) as usize;
    if max_chunk_size == 0 || max_chunk_size > 32 * 1024 * 1024 {
        return Err(KitError::InvalidInput("Invalid chunk size in header".into()));
    }

    let key = derive_key(&passphrase, &salt, iterations);
    let cipher = Aes256Gcm::new_from_slice(&*key)
        .map_err(|e| KitError::CryptoError(format!("Cipher init failed: {e}")))?;

    // Write only to a temp file and atomically rename after EVERY chunk including final tag verifies.
    let (temp_file, temp_path) = create_sibling_temp(&output_path)?;
    let mut guard = TempFileGuard::new(temp_path);
    let mut writer = BufWriter::with_capacity(64 * 1024, temp_file);

    let mut bytes_out: u64 = 0;
    let mut chunk_index: u64 = 0;

    loop {
        let mut frame_hdr = [0u8; 5];
        reader.read_exact(&mut frame_hdr).map_err(|_| {
            KitError::CryptoError("Encrypted file is truncated before final chunk".into())
        })?;
        let ct_len = u32::from_be_bytes([frame_hdr[0], frame_hdr[1], frame_hdr[2], frame_hdr[3]]) as usize;
        let is_last = match frame_hdr[4] {
            0 => false,
            1 => true,
            other => {
                return Err(KitError::CryptoError(format!(
                    "Invalid chunk flag byte: {other}"
                )))
            }
        };

        if ct_len < TAG_LEN || ct_len > max_chunk_size + TAG_LEN {
            return Err(KitError::CryptoError(
                "Corrupted chunk length in encrypted file".into(),
            ));
        }

        let mut ct = vec![0u8; ct_len];
        reader.read_exact(&mut ct).map_err(|_| {
            KitError::CryptoError("Encrypted file truncated mid-chunk".into())
        })?;

        let nonce = chunk_nonce(&base_nonce, chunk_index);
        let aad = chunk_aad(chunk_index, is_last);
        let pt = Zeroizing::new(
            cipher
                .decrypt(
                    &Nonce::from(nonce),
                    Payload {
                        msg: &ct,
                        aad: &aad,
                    },
                )
                .map_err(|_| {
                    KitError::CryptoError(
                        "Decryption failed: wrong passphrase or tampered file".into(),
                    )
                })?,
        );

        writer.write_all(&pt)?;
        bytes_out += pt.len() as u64;
        chunk_index += 1;

        if is_last {
            // Ensure no trailing unauthenticated bytes follow the final chunk
            let mut trailing = [0u8; 1];
            if reader.read(&mut trailing)? != 0 {
                return Err(KitError::CryptoError(
                    "Corrupted encrypted file: unexpected trailing bytes after final chunk".into(),
                ));
            }
            break;
        }
    }

    writer.flush()?;
    drop(writer);
    guard.persist(&output_path)?;

    Ok(json!({
        "input_path": input_path.to_string_lossy(),
        "output_path": output_path.to_string_lossy(),
        "bytes_in": bytes_in,
        "bytes_out": bytes_out,
        "chunks": chunk_index,
        "algorithm": "AES-256-GCM",
    }))
}
