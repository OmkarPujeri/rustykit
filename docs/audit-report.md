# rustyKit Technical & Security Audit Report

**Audit Date:** 2026-12-20  
**Scope:** Full Rust workspace (14 crates, 547 cataloged tools), Tauri v2 backend (`src-tauri/`), React/Vite/TypeScript frontend (`ui/`), live tool studios, security posture, offline-first guarantees, and runtime resource profile.

---

## 1. Build, Test & Lint Verification

| Check | Status | Notes |
| --- | --- | --- |
| `cargo test --package rustykit --test all_547_tools` | **PASS (546/547)** | **546/547** tools executed end-to-end (**72/72 PDF**, **0 external binary missing** thanks to native offline `.docx`/`.pptx` fallback + `poppler`, `qpdf`, `ffmpeg`), plus real output & magic-byte validation. **0 failures**; 1 offline-guarded `http-client` (also live-tested via local `127.0.0.1` mock in `deep_audit`). |
| `cargo test --package rustykit --test deep_audit` | **PASS (5/5)** | Deep real-world validator suite: scanned noisy multi-page PDFs, AES-256 owner-restricted PDF auto-unlock via `qpdf`, `qpdf --check` (0 warnings) & `pdfinfo`, real `.docx` detection precision & offline PDF conversion, `pdftoppm` 4-page PNGs, 5 business PDFs, malformed PDF error; real EXIF-tagged JPEG detect→strip verification; PNG/WebP/AVIF/JPG/BMP/TIFF dims + filters + `svg-optimizer → svg-to-png`; `ffprobe` validation across MP3/M4A/FLAC/OGG/WAV/MP4/GIF; NIST hashes, AES-256-GCM Unicode + 256 KB round-trip, QR gen→scan, messy CSV, JSON flatten→unflatten, JWT verify, Unicode ZIP, and local `127.0.0.1` `http-client`. |
| `cargo clippy --workspace --all-targets` | **PASS (0 errors)** | Zero clippy errors across modified crates and workspace targets. |
| `npm --prefix ui run audit:contracts` | **PASS (547/547)** | 0 engine-default gaps, 0 duplicate mode ownership; regenerates `docs/ui-audit.md`. Added to `.github/workflows/ci.yml`. |
| `npm --prefix ui run build` | **PASS** | `tsc -b && vite build` succeeds cleanly in ~1.0s with chunk splitting (`catalog`, `contracts`, `react`, `icons`). |
| `npm --prefix ui audit --omit=dev` | **PASS** | `0` known vulnerabilities (baseline check). |

---

## 2. Tool Coverage Audit (547 Tools)

All **547 tools** in `crates/rustykit-core/src/catalog.json` map to a valid engine and mode (**0 unrouted tools**):

| Engine | Tool Count | Execution Model |
| --- | ---: | --- |
| `Image` | 110 | Native Rust (`image`, `resvg`, `rayon`, `kamadak-exif`) |
| `Dev` | 109 | Native Rust (+ `reqwest` for `http-client` only) |
| `Calc` | 82 | Native Rust (`chrono`, `chrono-tz`, `num-bigint`) |
| `Pdf` | 72 | Native Rust (`lopdf`, `office2pdf` / `typst`) + optional local CLI (`qpdf`, `pdftoppm`/`mutool`/`gs`/`sips`) |
| `Text` | 51 | Native Rust (`pulldown-cmark`, `regex`, `unicode-normalization`) |
| `Data` | 48 | Native Rust (`serde_json`, `serde_yaml_ng`, `quick-xml`, `csv`, `sqlformat`) |
| `Media` | 35 | Native Rust WAV DSP/Synth (`hound`) + pure-Rust `symphonia` decode (MP3/M4A/FLAC/OGG/WAV) + local `ffmpeg`/`ffprobe` (video & compressed output) |
| `Crypto` | 17 | Native Rust (`aes-gcm`, `pbkdf2`, `ed25519-dalek`, `p256`, `rsa`, `ssh-key`, `totp-rs`) |
| `Archive` | 8 | Native Rust (`zip`, `walkdir`, `sha2`, `rayon`) |
| `Barcodes` | 7 | Native Rust (`qrcode`, `barcoders`, `rqrr`) |
| `WebPlayground` | 3 | Sandboxed `<iframe>` (`html-playground`, `css-playground`, `javascript-playground`) |
| `Detect` | 3 | Native Rust 3-stage detector (`infer`, `zip`, UTF-8 probes) |
| `Cad` | 2 | Native Rust (`dxf`, `resvg`, vector PDF writer) |

### Known Functional Caveats & Remaining Gaps

1. **External Local CLI Dependencies (optional for native tools, required for 26 specific modes):**
   - `pdf-protect`, `pdf-unlock`, `pdf-change-password`, `pdf-restrict` require `qpdf`.
   - Multi-page `pdf-to-images`, `pdf-to-png`, `pdf-to-jpg`, `pdf-to-webp`, `pdf-screenshot`, `pdf-presentation`, `pdf-flatten`, `pdf-redact` (rasterized) require `pdftoppm` (Poppler), `mutool` (MuPDF), or `gs` (Ghostscript). macOS `sips` supports single-page PDFs only; `pdf-viewer` runs without it (skips thumbnails).
   - `docx-to-pdf` and `pptx-to-pdf` use the single built-in pure-Rust **`office2pdf` `0.12.1`** engine (`default-features = false`, powered by `typst 0.15`, Apache-2.0) — zero LibreOffice (`soffice`) or external binary dependency.
   - All **14 audio DSP tools** + `audio-converter` → WAV now decode **MP3/M4A/AAC/ALAC/FLAC/OGG/Vorbis/WAV** natively in pure Rust via **`symphonia`** (zero `ffmpeg` required). The **14 video tools** and compressed audio encoding (MP3/M4A/OGG/FLAC) require `ffmpeg` (and optionally `ffprobe`).
   - *Unified sidecar discovery (`rustykit_core::runtime`):* checks `RUSTYKIT_BIN_DIR`, bundled app sidecars (`Contents/Resources/bin`, adjacent to exe), managed user bin directory, and system `PATH`/package manager paths. Exposed in-app via **Optional Packs** (`RuntimeDepsModal` + `get_runtime_status` / `import_runtime_binary` / `open_managed_bin_dir`) and inline missing-dependency banners in `ToolWorkspace`. Release bundling supported via `scripts/fetch-sidecars.sh` + `src-tauri/tauri.sidecars.conf.json`.
2. **Resolved Stubs & Upgraded Tool Studios (2026-12-20):**
   - `engine-dev` `css_design_generator` — **Fixed:** all 12 CSS design modes now accept typed parameters (colors, sliders, shapes, angles, opacity, saturation, pairings) instead of static snippets/placeholder comments, paired with live `CssDesignStudio` previews.
   - `engine-dev` `svg_utility` — **Fixed:** `svg-inspector` reports real `viewBox`, dimensions, path/shape/group/gradient counts, comments, metadata presence, and unique hex colors; `svg-optimizer`/`svg-tools` strip XML declarations, DOCTYPE, comments, metadata/title/desc, empty groups, and redundant whitespace with byte-savings metrics.
   - `pdf-add-date` — **Fixed:** replaced hardcoded `"2026-12-15"` fallback with `chrono::Local::now().format("%Y-%m-%d")`.
   - `browser-info` and `keyboard-tester` — **Fixed:** dedicated interactive `BrowserInfoStudio` and `KeyboardTesterStudio` widgets rendered directly in `ToolWorkspace`.
   - `webcam-photo`, `screen-recorder`, `voice-recorder`, `webcam-recorder` — **Removed for `v0.1.0`:** removed cleanly across `catalog.json`, `engine-media`, contracts, tests, and UI so every shipped tool works reliably offline without macOS `WKWebView` permission issues (planned for `v0.2.0` as native cross-platform Rust capture).
3. **UI Parameter Parity & Industry-Standard Studio Upgrades (2026-12-20):**
   - Previous `ToolWorkspace.tsx` mismatches (barcodes `module_size`/`quiet_zone`, `blake3` dropdown, calc fields) are **fully resolved** via explicit 547/547 typed contracts (`ui/src/lib/contracts/*`).
   - Added synced native `ColorField` picker across CSS, Image, Design, and Dev contracts (25+ fields upgraded).
   - Added live studios for **CSS Design** (12 modes), **Color / Contrast / Palette** (3 modes), **Regex** (3 modes), **Diff** (4 modes, unified & split), **JWT** (2 modes), **Markdown** (5 modes, safe React renderer), **Browser Info**, and **Keyboard Tester**.
   - Shared workbench upgrades across all 547 tools: `ToolInput` image thumbnails & multi-file reordering, `ImageCompare` before/after slider + checkerboard grid, inline `PdfPreview`, syntax-highlighted `CodeView` (JSON/CSS/HTML/SVG) with wrap toggle & expand modal, searchable/sortable `ResultTable` with accurate total row counts, safe UTF-8 file saving, `Use output as input` swap, and `WebPlayground` Live/Manual/Reset/Expand toolbar.
   - Fixed `ToolResult` state reset bug (`showRawJson`/`saved` persisted across tool switches) and `clamp-generator` unit label (`vw` → `px`).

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
| **Info** | Dependency advisories: `rsa 0.9` (`RUSTSEC-2023-0071`) and `serde_yaml 0.9` (`RUSTSEC-2024-0320`). | **Fixed** (direct) | Upgraded `rsa` to `0.10.0` (with `ssh-key 0.7.1` & `getrandom 0.4` `SysRng`) and migrated `engine-data` to `serde_yaml_ng 0.10.0` (`serde_yml` is deprecated). Note: `hayagriva` (transitive dep of `typst 0.15` via `office2pdf`) still pulls `serde_yaml 0.9.34+deprecated` transitively into `Cargo.lock`. |

---

## 4. Offline-First & Runtime Resource Profile

- **Offline-first:** **Yes (546/547 tools strictly offline).** Zero telemetry, zero analytics, zero external fonts/CDNs. The sole network-capable tool is `http-client`, which only sends requests on explicit user action.
- **On-disk footprint:** `64 MB` stripped release binary (`target/release/rustykit`, `[profile.release]` `strip = true`, `lto = "thin"`, `codegen-units = 1`), `65.80 MiB` macOS `.app`, `30.53 MiB` `.dmg` — includes embedded `ui/dist` and built-in `office2pdf`/`typst`.
- **Idle RAM usage:**
  - **macOS (WKWebView):** ~60–110 MB total (Rust backend ~15–25 MB + WebKit helpers ~45–85 MB).
  - **Windows (WebView2):** ~80–150 MB total.
- **Active workload RAM:**
  - Streaming engines (`engine-crypto`, `engine-archive`, `engine-detect`): ~10–30 MB constant overhead even on multi-GB files.
  - In-memory engines (`engine-image`, `engine-pdf`, `engine-media` WAV DSP): proportional to uncompressed image/PDF/audio size; video processing offloads to `ffmpeg`.
