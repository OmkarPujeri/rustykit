# Architecture Plan & Rust Engineering Challenges

This document captures the technical architecture decisions, macOS/Windows platform considerations, and concrete engineering challenges for building **rustyKit** in Rust.

---

## 1. Is Rust a Good Fit for macOS & Windows Here?

**Yes—for the core engine, Rust is ideal:**
* **Tier-1 Cross-Platform Targets:** Native compilation for Apple Silicon (`aarch64-apple-darwin`), Intel Mac (`x86_64-apple-darwin`), and Windows (`x86_64-pc-windows-msvc` / `aarch64-pc-windows-msvc`).
* **Native Performance:** Multi-threaded processing via `rayon`, zero garbage collection pauses, direct disk path streaming without browser RAM caps.
* **Mature OS Crates:** `rfd` (native Finder/Explorer dialogs), `arboard` (clipboard read/write including images), `objc2` (macOS bindings), `infer` (magic-byte inspection).

---

## 2. UI Layer Decision: Tauri v2 vs. Pure Rust GUI

"Rust for processing" is straightforward. "Rust for 500+ diverse UIs" is the main velocity bottleneck.

| Option | Pros | Cons | Best When |
| --- | --- | --- | --- |
| **Tauri v2** *(Recommended)* | Uses OS native `WKWebView` (Mac) and `WebView2` (Windows) -> tiny ~5–15 MB installer; build rich code editors, JSON trees, Markdown/HTML/CSS live playgrounds, image crop canvases, and charts rapidly in React/Svelte/Tailwind while Rust does all CPU/file work | Minor WebKit vs. Chromium CSS quirks to test on both OSes; must keep heavy data out of JS-Rust IPC | You want to ship 500+ rich tools quickly without sacrificing native Rust speed |
| **Pure Rust (`egui`, `iced`, `slint`, `GPUI`)** | Zero WebView overhead, ~20–40 MB RAM, instant launch, single language | Missing/basic widgets for rich text editing, HTML/CSS live preview sandboxes, syntax-highlighted diffs, and complex charts | You consolidate tools into ~25–30 dense native studios and avoid web-playground tools |

---

## 3. Core Architecture Principles

### A. Declarative Tool Registry + Shared Studio Engines (Avoid 547 Duplicate Implementations)
Instead of writing 547 isolated screens and functions, collapse the catalog into **~25–35 parameterized Rust engines** driven by a single declarative registry:

* `engine-detect`: 3-stage smart file classifier & tool recommender.
* `engine-image`: Resize, crop, rotate, flip, border, filters, color adjustments, EXIF read/strip, format conversion (PNG/JPG/WebP/AVIF/BMP/ICO/GIF), sprite sheets, contact sheets, mockups (`image`, `zune-jpeg`, `oxipng`, `libwebp`, `ravif`, `kamadak-exif`, `resvg`).
* `engine-pdf`: Merge, split, reorder, rotate, crop, watermark, page numbers, headers/footers, Bates numbering, render pages to PNG/JPG/WebP, text/table extraction, metadata strip, real encryption/decryption (`pdfium-render`, `lopdf`, `qpdf`).
* `engine-data`: JSON/YAML/XML/CSV/TSV/SQL parsing, formatting, minifying, validation, diffing, flattening, JSONPath, TypeScript interface generation, stats, mock data (`serde_json`, `serde_yaml`, `quick-xml`, `csv`, `sqlformat`).
* `engine-dev`: Regex testing/extraction (`regex` / `fancy-regex`), line/word diffs (`similar`), Base64/Base32/Hex/URL/HTML/Unicode/Morse encoders, JWT decode/sign (`jsonwebtoken`), CIDR/IPv4/IPv6 math (`ipnet`), SemVer (`semver`), cron parser, HTTP client (`reqwest`).
* `engine-text`: Markdown ↔ HTML (`pulldown-cmark`), case converters, cleaners, PII redaction, counters, Unicode normalization.
* `engine-crypto`: AES-256-GCM text & file encryption, MD5/SHA-1/SHA-256/SHA-384/SHA-512 file & text hashing, TOTP (`totp-rs`), Ed25519/ECDSA/RSA/SSH key generation (`ring` / `ed25519-dalek` / `rsa`), UUID/NanoID/passwords.
* `engine-archive`: In-memory/streaming ZIP creation, browsing, extraction, duplicate file finder, batch renamer (`zip`, `walkdir`).
* `engine-cad`: 2D ASCII/binary DXF parsing and SVG/PNG/PDF export (`dxf` crate).
* `engine-media`: Pure-Rust audio decoding via `symphonia` (MP3/M4A/AAC/ALAC/FLAC/OGG/Vorbis/WAV), tone/noise/DTMF/binaural synthesis, WAV DSP (`hound`), and video/compressed-audio transcoding via `ffmpeg` (discovered via `rustykit_core::runtime`).
* `engine-barcodes`: QR codes (standard, Wi-Fi, vCard), EAN/UPC/Code128/Code39 barcodes, QR scanner (`qrcode`, `rxing` / `rqrr`).
* `engine-calc`: Schema-driven math, unit, date/time, timezone, and business/finance calculators (`chrono`, `chrono-tz`).

Each tool entry in the registry declares:
* `slug`, `title`, `category`, `tags`, `description`
* `engine_id` + `default_preset`
* `accepted_inputs` (detected file types / text patterns) so the Universal Drop Zone can query the registry automatically.

### B. 3-Stage Smart File Auto-Detection (`engine-detect`)
Improving on MIME/extension-only drop zones, `rustyKit` classifies dropped files, folders, or clipboard data in three fast stages (<5 ms):

1. **Magic Bytes (Header Inspection):** Read the first 4–8 KB using `infer` to accurately detect binary formats even if renamed (e.g., `mystery.bin` with PNG bytes `89 50 4E 47` -> Image).
2. **Container Disambiguation:** If magic bytes indicate a ZIP container (`PK\x03\x04`), peek at central directory entries to distinguish `.docx` (`word/`), `.xlsx` (`xl/`), `.pptx` (`ppt/`), `.epub`, or `.apk` from standard `.zip` archives.
3. **Text & Structural Probing:** For UTF-8 text (or extensionless text files), run fast bounded probes on the first 64 KB:
   * Valid JSON / JSONL (`serde_json`)
   * CSV / TSV (consistent delimiter column counts across lines)
   * XML / SVG (`<svg`, `<?xml`) / HTML (`<!DOCTYPE html`, `<html`)
   * YAML (key-value / `---` structure)
   * DXF (`0\nSECTION`)
   * JWT (`header.payload.signature` base64url segments)
   * Base64 / Hex / URL / Cron / Markdown / Plain Text
4. **Ranked Tool Suggestions + Pipelines:** Return matched tools grouped by primary action (e.g., *Inspect / Convert / Compress / Security*) and allow chaining outputs directly into the next tool without saving intermediate files.

---

## 4. Engineering Challenges & Mitigations

1. **IPC Bottleneck with Large Files (if using Tauri):**
   * *Risk:* Passing a 200 MB file as Base64/JSON across the WebView bridge stalls the UI.
   * *Mitigation:* Always pass **filesystem paths** from native drag-and-drop to Rust; process on `tokio`/`rayon` worker threads; emit lightweight progress events; serve previews via Tauri's asset protocol or temp files.
2. **PDF Rendering & Encryption in Pure Rust:**
   * *Risk:* Pure-Rust PDF renderers still struggle with complex fonts, transparency, and encrypted PDFs.
   * *Mitigation:* Wrap `pdfium-render` (for accurate rendering & text extraction) and/or `qpdf` (for encryption/unlocking), bundling the platform `.dylib`/`.dll`.
3. **FFmpeg Dependency, Size & Licensing:**
   * *Risk:* Linking FFmpeg C libraries complicates Windows MSVC / macOS builds, adds ~30–80 MB, and GPL codecs (`libx264`) affect closed-source distribution.
   * *Mitigation:* Decide early between bundling a static LGPL-configured `ffmpeg` sidecar binary vs. `ffmpeg-next`, and keep it isolated inside `engine-media`.
4. **Native Screen / Audio / Webcam Capture Differences:**
   * *Risk:* Desktop capture APIs differ completely on macOS (`ScreenCaptureKit`, `AVFoundation` + TCC permissions) vs. Windows (`Windows.Graphics.Capture`, `WASAPI`).
   * *Mitigation:* Hardware capture tools (`webcam-photo`, `screen-recorder`, `voice-recorder`, `webcam-recorder`) were removed for `v0.1.0` to avoid WebView permission issues; planned for `v0.2.0` behind a native cross-platform Rust capture trait.
5. **AI Background Removal:**
   * *Risk:* Threshold/chroma removal is trivial math, but general subject cutout requires ML segmentation (e.g., U2-Net/RMBG via ONNX Runtime `ort`) plus ~40–170 MB weights.
   * *Mitigation:* Ship fast chroma/white-background removal built-in; offer ONNX AI background removal as an optional downloadable model pack so the base app stays tiny.
6. **Sandboxed Web Playgrounds (`HTML` / `CSS` / `JS`):**
   * *Risk:* Very difficult to replicate in pure Rust GUIs.
   * *Mitigation:* Trivial in Tauri using sandboxed `<iframe sandbox="allow-scripts">` components.
7. **Cross-Platform Builds, Code Signing & Gatekeepers:**
   * *Risk:* Cannot easily cross-compile C/FFI-linked macOS bundles from Windows. Un-signed apps trigger macOS Gatekeeper blocks and Windows SmartScreen warnings.
   * *Mitigation:* Use GitHub Actions (`macos-latest` for universal/ARM64+x64 `.dmg`, `windows-latest` for `.msi`/`.exe`), plan for Apple Developer ID signing + notarization on macOS and Authenticode signing on Windows, and handle `⌘` vs `Ctrl` + macOS menu bar conventions cleanly.
