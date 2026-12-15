# rustyKit Technical & Security Audit Report

**Audit Date:** 2026-12-15  
**Scope:** Full Rust workspace (14 crates, 551 cataloged tools), Tauri v2 backend (`src-tauri/`), React/Vite/TypeScript frontend (`ui/`), security posture, offline-first guarantees, and runtime resource profile.

---

## 1. Build, Test & Lint Verification

| Check | Initial Audit | After Remediation | Notes |
| --- | --- | --- | --- |
| `cargo test --workspace` | **PASS (60/60)** | **PASS (61/61)** | Includes `src-tauri/tests/all_551_tools.rs`: **533/533** locally runnable tools executed end-to-end with real fixtures (**0 failures**; 13 external CLI missing on test host, 4 live hardware UI capture, 1 offline-guarded `http-client`). |
| `cargo clippy --workspace --all-targets` | **FAIL (2 errors)** | **PASS (0 errors)** | Fixed `clippy::approx_constant` (`std::f64::consts::GOLDEN_RATIO`) in `crates/engine-calc/src/units.rs` and `crates/engine-dev/src/lib.rs`. |
| `npm --prefix ui run build` | **PASS** | **PASS** | `tsc -b && vite build` succeeds cleanly (`ui/dist` = 364 KB). |
| `npm --prefix ui audit --omit=dev` | **PASS** | **PASS** | `0` known vulnerabilities. |

---

## 2. Tool Coverage Audit (551 Tools)

All **551 tools** in `crates/rustykit-core/src/catalog.json` map to a valid engine and mode (**0 unrouted tools**):

| Engine | Tool Count | Execution Model |
| --- | ---: | --- |
| `Image` | 110 | Native Rust (`image`, `resvg`, `rayon`, `kamadak-exif`) |
| `Dev` | 109 | Native Rust (+ `reqwest` for `http-client` only) |
| `Calc` | 82 | Native Rust (`chrono`, `chrono-tz`, `num-bigint`) |
| `Pdf` | 72 | Native Rust (`lopdf`) + optional local CLI (`qpdf`, `pdftoppm`/`mutool`/`gs`/`sips`, `soffice`) |
| `Text` | 51 | Native Rust (`pulldown-cmark`, `regex`, `unicode-normalization`) |
| `Data` | 48 | Native Rust (`serde_json`, `serde_yaml`, `quick-xml`, `csv`, `sqlformat`) |
| `Media` | 39 | Native Rust WAV DSP/Synth (`hound`) + local `ffmpeg`/`ffprobe` |
| `Crypto` | 17 | Native Rust (`aes-gcm`, `pbkdf2`, `ed25519-dalek`, `p256`, `rsa`, `ssh-key`, `totp-rs`) |
| `Archive` | 8 | Native Rust (`zip`, `walkdir`, `sha2`, `rayon`) |
| `Barcodes` | 7 | Native Rust (`qrcode`, `barcoders`, `rqrr`) |
| `WebPlayground` | 3 | Sandboxed `<iframe>` (`html-playground`, `css-playground`, `javascript-playground`) |
| `Detect` | 3 | Native Rust 3-stage detector (`infer`, `zip`, UTF-8 probes) |
| `Cad` | 2 | Native Rust (`dxf`, `resvg`, vector PDF writer) |

### Known Functional Caveats & Remaining Gaps

1. **External Local CLI Dependencies (optional for native tools, required for specific modes):**
   - `pdf-protect`, `pdf-unlock`, `pdf-change-password`, `pdf-restrict` require `qpdf`.
   - Multi-page `pdf-to-images`, `pdf-to-png`, `pdf-to-jpg`, `pdf-to-webp`, `pdf-flatten`, `pdf-redact` (rasterized) require `pdftoppm` (Poppler), `mutool` (MuPDF), or `gs` (Ghostscript). macOS `sips` supports single-page PDFs only.
   - `docx-to-pdf` and `pptx-to-pdf` require LibreOffice (`soffice`).
   - Video tools and non-WAV audio conversion require `ffmpeg` (and optionally `ffprobe`).
   - *Windows compatibility fix applied:* `find_binary` in `engine-media` and `engine-pdf` now checks `.exe` extensions on Windows.
2. **Stub / Partial Implementations:**
   - `engine-dev` `css_design_generator` returns static CSS snippets for 12 design tools (8 return a generic placeholder comment).
   - `webcam-photo`, `screen-recorder`, `voice-recorder`, `webcam-recorder` require a pre-recorded file until live device capture UI is added.
   - `browser-info` and `keyboard-tester` return an interactive stub note without dedicated UI widgets.
   - `pdf-add-date` defaults to a static fallback date if no `date` parameter is passed.
3. **UI Parameter Mismatches (`ui/src/components/ToolWorkspace.tsx`):**
   - Barcodes quick fields send `size`/`margin` instead of `module_size`/`quiet_zone`; `ean-barcode`/`upc-barcode` expect `data`/`code` rather than `input`/`text` (work via *Advanced JSON Params*).
   - Crypto quick algorithm dropdown includes `blake3`, which `engine-crypto` does not implement (`md5`, `sha1`, `sha256`, `sha384`, `sha512` are supported).
   - Structured calculators in `engine-calc` require *Advanced JSON Params* for multi-field inputs.

---

## 3. Security Audit & Applied Hardening

### Verified Strengths
- **0 `unsafe` Rust blocks** across all 14 workspace crates.
- **No shell command injection:** All external binaries are invoked via `std::process::Command::new(&bin).arg(...)` (never via `sh -c` or `cmd /C`).
- **Zip-Slip protection:** `engine-archive` enforces `entry.enclosed_name()` on extraction (unit-tested).
- **Authenticated streaming encryption:** `engine-crypto` uses AES-256-GCM, `OsRng`, `Zeroizing` key/plaintext buffers, per-chunk AAD binding, trailing-byte rejection, and atomic temp-file rename.
- **Safe frontend rendering:** No `dangerouslySetInnerHTML`, `innerHTML`, or `eval`. SVGs render via `<img src="data:image/svg+xml..." />`; `WebPlayground` runs in `<iframe sandbox="allow-scripts" />` without `allow-same-origin`.

### Security Findings & Remediations

| Severity | Finding | Status | Fix Applied |
| --- | --- | --- | --- |
| **Medium** | `src-tauri/tauri.conf.json` allowed `'unsafe-inline'` in `script-src` CSP and unrestricted `assetProtocol.scope: ["**"]`. | **Fixed** | Removed `'unsafe-inline'` from `script-src` (`script-src 'self'`). Scoped `assetProtocol` to `["$TEMP/**", "$APPCACHE/**", "$APPDATA/**", "$DESKTOP/**", "$DOCUMENT/**", "$DOWNLOAD/**", "$PICTURE/**"]`. |
| **Low-Med** | `engine-pdf` passed PDF passwords via `qpdf` CLI arguments (`--encrypt` / `--password=...`), exposing secrets in the OS process table (`ps`). | **Fixed** | Switched `run_qpdf_protect` to stdin `@-` (rejecting `\r`/`\n` in passwords) and `run_qpdf_unlock` to `--password-file=-` via stdin. |
| **Low-Med** | `engine-crypto` `decrypt_file` checked `iterations >= 10_000` with no upper cap (CPU DoS via crafted header) and defaulted to 100,000 PBKDF2 iterations. | **Fixed** | Added `MAX_ITERATIONS = 10_000_000` validation in `decrypt_file` (with unit test) and raised `DEFAULT_ITERATIONS` to `600_000` (OWASP PBKDF2-HMAC-SHA256 recommendation). |
| **Low** | `engine-dev` `http-client` accepted arbitrary URL schemes and unbounded response bodies. | **Fixed** | Restricted `http-client` to `http://` and `https://` schemes only (with unit test) and capped response body reads to 10 MiB. |
| **Low** | `engine-media` used unsanitized `format` parameter directly as a temp-file suffix. | **Fixed** | Sanitized `target_ext` to ASCII alphanumeric characters only (max 10 chars). |
| **Info** | Dependency advisories: `rsa 0.9` (`RUSTSEC-2023-0071`, Marvin timing attack — low impact, used only for key generation) and `serde_yaml 0.9` (`RUSTSEC-2024-0320`, unmaintained). | **Tracked** | Upgrade `rsa` when `0.10` stabilizes; migrate `serde_yaml` to `serde_yml` or `yaml-rust2` in a future maintenance pass. |

---

## 4. Offline-First & Runtime Resource Profile

- **Offline-first:** **Yes (550/551 tools strictly offline).** Zero telemetry, zero analytics, zero external fonts/CDNs. The sole network-capable tool is `http-client`, which only sends requests on explicit user action.
- **On-disk footprint:** ~40 MB native release binary (`target/release/rustykit`), including 364 KB embedded `ui/dist`.
- **Idle RAM usage:**
  - **macOS (WKWebView):** ~60–110 MB total (Rust backend ~15–25 MB + WebKit helpers ~45–85 MB).
  - **Windows (WebView2):** ~80–150 MB total.
- **Active workload RAM:**
  - Streaming engines (`engine-crypto`, `engine-archive`, `engine-detect`): ~10–30 MB constant overhead even on multi-GB files.
  - In-memory engines (`engine-image`, `engine-pdf`, `engine-media` WAV DSP): proportional to uncompressed image/PDF/audio size; video processing offloads to `ffmpeg`.
