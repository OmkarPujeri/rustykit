<div align="center">
  <img src="docs/assets/rustykit-logo.png" alt="rustyKit Logo" width="120" height="120" />
  <h1>rustyKit</h1>
  <p><strong>547 native, offline-first developer &amp; file utilities in one fast Rust desktop app.</strong></p>

  <p>
    <a href="https://github.com/OmkarPujeri/rustykit/releases/latest"><img src="https://img.shields.io/badge/Release-v0.1.0-EA5E2B?style=flat-square" alt="Release v0.1.0" /></a>
    <img src="https://img.shields.io/badge/Rust-1.92%2B-EA5E2B?style=flat-square&logo=rust&logoColor=white" alt="Rust 1.92+" />
    <img src="https://img.shields.io/badge/Tauri-v2-131820?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/React-19-131820?style=flat-square&logo=react&logoColor=61DAFB" alt="React 19" />
    <img src="https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows-131820?style=flat-square" alt="Platforms" />
    <img src="https://img.shields.io/badge/Offline-First-10B981?style=flat-square" alt="Offline First" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue?style=flat-square" alt="MIT License" /></a>
  </p>

  <p>
    <a href="#install">Install</a> ·
    <a href="#features">Features</a> ·
    <a href="#tools-overview">Tools</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#build-from-source">Build</a> ·
    <a href="#security--privacy">Security</a> ·
    <a href="#contributing">Contributing</a>
  </p>
</div>

---

**rustyKit** replaces scattered browser tabs and upload-based converters with one private desktop app built in **Rust** and **Tauri v2**. Drop any file or paste any snippet into the **Universal Drop Zone** — rustyKit identifies it locally, recommends relevant actions, and chains multi-step pipelines straight on your CPU.

- **Local by default** — Zero cloud uploads, zero telemetry, zero external fonts or CDNs. **546 of 547** tools run strictly offline (`http-client` only makes requests when you click Send).
- **Native speed** — 12 modular Rust engine crates with `rayon` parallelism.
- **Compact footprint** — `30.5 MiB` macOS Apple Silicon `.dmg` (`32.1 MiB` Intel), `20.9 MiB` Windows setup `.exe`, and `~115 MB` fresh / `~114 MB` settled idle RAM on macOS (`MEM`, `~80–150 MB` on Windows).

---

## Install

Download prebuilt installers from **[GitHub Releases](https://github.com/OmkarPujeri/rustykit/releases/latest)** (`v0.1.0`):

| Platform | Installer | Size |
| --- | --- | ---: |
| **macOS (Apple Silicon / M1–M4)** | [`rustyKit_0.1.0_aarch64.dmg`](https://github.com/OmkarPujeri/rustykit/releases/latest/download/rustyKit_0.1.0_aarch64.dmg) | 30.5 MiB |
| **macOS (Intel)** | [`rustyKit_0.1.0_x64.dmg`](https://github.com/OmkarPujeri/rustykit/releases/latest/download/rustyKit_0.1.0_x64.dmg) | 32.1 MiB |
| **Windows (64-bit, NSIS)** | [`rustyKit_0.1.0_x64-setup.exe`](https://github.com/OmkarPujeri/rustykit/releases/latest/download/rustyKit_0.1.0_x64-setup.exe) | 20.9 MiB |
| **Windows (64-bit, MSI)** | [`rustyKit_0.1.0_x64_en-US.msi`](https://github.com/OmkarPujeri/rustykit/releases/latest/download/rustyKit_0.1.0_x64_en-US.msi) | 30.4 MiB |

### Homebrew (macOS)

```bash
brew install --cask omkarpujeri/tap/rustykit
```

### One-Line Terminal Install

**macOS (Apple Silicon):**
```bash
curl -fL "https://github.com/OmkarPujeri/rustykit/releases/latest/download/rustyKit_0.1.0_aarch64.dmg" -o /tmp/rustyKit.dmg && hdiutil attach /tmp/rustyKit.dmg -nobrowse -quiet && rm -rf /Applications/rustyKit.app && cp -R /Volumes/rustyKit/rustyKit.app /Applications/ && hdiutil detach /Volumes/rustyKit -quiet && rm -f /tmp/rustyKit.dmg && xattr -cr /Applications/rustyKit.app
```

**macOS (Intel):**
```bash
curl -fL "https://github.com/OmkarPujeri/rustykit/releases/latest/download/rustyKit_0.1.0_x64.dmg" -o /tmp/rustyKit.dmg && hdiutil attach /tmp/rustyKit.dmg -nobrowse -quiet && rm -rf /Applications/rustyKit.app && cp -R /Volumes/rustyKit/rustyKit.app /Applications/ && hdiutil detach /Volumes/rustyKit -quiet && rm -f /tmp/rustyKit.dmg && xattr -cr /Applications/rustyKit.app
```

**Windows (PowerShell):**
```powershell
$p="$env:TEMP\rustyKit-setup.exe"; irm "https://github.com/OmkarPujeri/rustykit/releases/latest/download/rustyKit_0.1.0_x64-setup.exe" -OutFile $p; Start-Process $p -ArgumentList "/S" -Wait; Remove-Item $p
```

> **Unsigned build note:**
> - **macOS:** If Gatekeeper warns about an unidentified developer, run `xattr -cr /Applications/rustyKit.app` (already included in the curl one-liners above).
> - **Windows:** If SmartScreen prompts, click **More info → Run anyway**.

*(Coming soon: Windows `scoop` and `winget` manifests.)*

---

## Features

| Capability | Highlights |
| --- | --- |
| **Universal Drop Zone** | 3-stage local detection (magic bytes → ZIP container inspection for `.docx`/`.xlsx`/`.epub`/`.apk` → structural probing for JSON, CSV, YAML, XML, SQL, SVG, DXF, JWT) with suggested next actions. |
| **Command Palette** | Press `⌘K` / `Ctrl+K` to fuzzy-search all **547 tools** by name, format, tag, or engine. `⌘/Ctrl+Enter` runs the current tool. |
| **Typed Tool UIs** | Every tool mode has a dedicated contract — file wells, sliders, color pickers, conditional fields, examples, sortable tables, before/after image comparison, inline PDF preview, and syntax-highlighted output. |
| **Live Studios** | Built-in interactive studios for CSS design generators (12 modes), Color/Contrast/Palette, Regex, Diff (unified & split), JWT, Markdown, Browser Info, and Keyboard Tester. |
| **Multi-Step Pipelines** | Chain tools sequentially (e.g., *Strip EXIF → Resize → Compress → Merge to PDF*) with automatic file/text handoff. |
| **PDF & Office Suite** | 72 PDF tools including 3-level image-aware compression (`Recommended`, `Extreme`, `Lossless`) with integrity checks, flexible splitting (`Every page`, `Chunks`, `Ranges`), and built-in DOCX/PPTX → PDF via `office2pdf` (Typst). |
| **Native OS Polish** | Finder/Explorer drag-and-drop, native **Save As…** / **Save All…**, **Show in folder**, deep links (`#/tool/pdf-merge`), and Obsidian Dark & Light themes. |

---

## Tools Overview

All **547 tools** are registered in [`crates/rustykit-core/src/catalog.json`](crates/rustykit-core/src/catalog.json) across 12 Rust engines + 3 sandboxed web playgrounds. Browse the full list in **[docs/tools-catalog.md](docs/tools-catalog.md)**.

| Engine | Tools | Highlights |
| --- | ---: | --- |
| **Images** | 110 | Resize, crop, compress, convert (PNG/JPG/WebP/AVIF/BMP/GIF/ICO/TIFF/SVG), EXIF view/strip, filters, cutouts, mockups, social cards |
| **Developer** | 109 | JWT, regex, diff, encoders/decoders, cURL/fetch/axios/HTTPie, subnet/CIDR, cron, semver, SVG optimizer, CSS design studios, `http-client` |
| **Calculators** | 82 | Finance (EMI/SIP/ROI/margin), date/time/timezone, math, unit converters, scientific calculator, random generators |
| **PDF & Office** | 72 | Merge, split, compress, rotate, watermark, Bates numbering, redact, sign, protect/unlock (`qpdf`), rasterize (`pdftoppm`), DOCX/PPTX → PDF (`office2pdf`), business PDFs |
| **Text & Markdown** | 51 | Markdown preview/HTML/TOC, case conversion, cleanup, extractors, redactor, fancy Unicode, thread splitter, lorem ipsum |
| **Data** | 48 | JSON/CSV/TSV/YAML/XML/SQL format, validate, convert, clean, diff, flatten, JSON Path, TypeScript gen, mock data, stats |
| **Audio & Video** | 35 | Pure-Rust audio synth & DSP with `symphonia` (MP3/M4A/AAC/ALAC/FLAC/OGG/WAV decode); video compress/trim/crop/rotate/GIF via `ffmpeg` |
| **Crypto & Security** | 17 | AES-256-GCM text & streaming file encryption (`RKENC1`), SHA/MD5/HMAC hashing, Ed25519/ECDSA/RSA/SSH keygen, TOTP, passwords |
| **Archive & Files** | 8 | ZIP create/browse/extract, duplicate finder, batch rename, file compare, file size analyzer, hex viewer |
| **Barcodes & QR** | 7 | QR generator/scanner, Wi-Fi & vCard QR, Code128/Code39/ITF/EAN/UPC |
| **Detection** | 3 | File type detector, file inspector, recursive folder inspector |
| **CAD** | 2 | DXF viewer & DXF → PDF |
| **Web Playgrounds** | 3 | Sandboxed offline HTML, CSS, and JavaScript live editors |

---

## Optional Local CLI Sidecars

Most tools work out of the box with zero external dependencies. Open **Optional Packs** (click **Rust native** in the sidebar footer) to inspect status, copy install commands, or import portable binaries into rustyKit's managed bin directory.

| Binary | Enables | macOS | Windows |
| --- | --- | --- | --- |
| `ffmpeg` / `ffprobe` | Video editing/conversion (14 tools) & compressed audio encoding (MP3/M4A/OGG/FLAC; automatically falls back from `libvorbis` to built-in `vorbis`/`libopus` for OGG) | `brew install ffmpeg` | `winget install Gyan.FFmpeg` |
| `qpdf` | AES-256 PDF password protect, unlock & restrict (4 tools) | `brew install qpdf` | `winget install QPDF.QPDF` |
| `pdftoppm` (Poppler) | Multi-page PDF → PNG/JPG/WebP, flatten, raster redact & viewer thumbnails | `brew install poppler` | `choco install poppler` |

For release packaging with bundled sidecars, run `scripts/fetch-sidecars.sh` and build with `npx @tauri-apps/cli build --config src-tauri/tauri.sidecars.conf.json`.

---

## Architecture

```text
┌──────────────────────────────────────────────────────────┐
│  React 19 + TypeScript + Tailwind v4 Studio UI (ui/)     │
│  OS Native WebView (WKWebView / WebView2)                │
└───────────────────────────┬──────────────────────────────┘
                            │ Tauri v2 IPC (invoke)
                            ▼
┌──────────────────────────────────────────────────────────┐
│  src-tauri (Rust Backend · tokio::spawn_blocking pool)   │
│  list_tools · detect_path · detect_text · execute_tool   │
│  run_pipeline · save_base64_file · reveal_in_folder      │
└───────────────────────────┬──────────────────────────────┘
                            │ Dispatches via catalog.json
                            ▼
┌──────────────────────────────────────────────────────────┐
│  12 Native Rust Engine Crates (crates/engine-*)          │
│  Shared types, registry & runtime lookup (rustykit-core) │
└──────────────────────────────────────────────────────────┘
```

```text
rustykit/
├── crates/
│   ├── rustykit-core/     # Shared types, error model, runtime lookup & catalog.json
│   └── engine-*/          # 12 modular native Rust engines
├── src-tauri/             # Tauri v2 shell, IPC handlers, icons, CSP & integration tests
├── ui/                    # React + Vite + TypeScript + Tailwind v4 frontend
├── scripts/               # Optional sidecar staging script
├── docs/                  # Catalog, UI contract audit, security audit & architecture
└── .github/workflows/     # CI checks & macOS/Windows release installer builds
```

---

## Build from Source

### Prerequisites

- **Rust** `1.92+` stable (`rustc`, `cargo`, `clippy`)
- **Node.js** `20+` (`npm`)
- **OS WebView:** built into macOS (WKWebView) and Windows 10/11 (WebView2)

### Develop & Verify

```bash
git clone https://github.com/OmkarPujeri/rustykit.git
cd rustykit

npm --prefix ui install

# Run desktop app in development mode
npx @tauri-apps/cli dev

# Run workspace tests (including all_547_tools & deep_audit)
cargo test --workspace

# Lint Rust & verify UI contracts + production bundle
cargo clippy --workspace --all-targets
npm --prefix ui run audit:contracts
npm --prefix ui run build
```

### Build Installers

```bash
# macOS .app + .dmg
npx @tauri-apps/cli build --bundles app,dmg

# Current platform defaults (.dmg/.app on macOS, .msi/.exe on Windows)
npx @tauri-apps/cli build
```

---

## Security & Privacy

- **Zero `unsafe` Rust** across all 14 workspace crates.
- **Authenticated streaming encryption (`RKENC1`):** AES-256-GCM with `OsRng`, PBKDF2-HMAC-SHA256 (`600,000` default iterations, bounded header validation against CPU DoS), `Zeroizing` buffers, per-chunk AAD binding, and atomic temp-file writes.
- **No shell injection or secret argv leaks:** External CLIs run directly via `std::process::Command` (never through a shell); `qpdf` reads passwords from stdin (`@-` / `--password-file=-`).
- **Zip-Slip protection:** Archive extraction strictly enforces `enclosed_name()` path containment.
- **Hardened WebView:** Strict CSP (`script-src 'self'`), scoped Tauri `assetProtocol`, sandboxed `WebPlayground` iframe, and no `dangerouslySetInnerHTML`/`eval`.

See **[SECURITY.md](SECURITY.md)** to report vulnerabilities.

---

## Third-Party Libraries

Compiled directly into rustyKit's native binary — no separate installs required:

- **[`office2pdf`](https://github.com/developer0hye/office2pdf)** (Apache-2.0) — pure-Rust DOCX/PPTX → PDF powered by **[`typst`](https://github.com/typst/typst)** (Apache-2.0)
- **[`lopdf`](https://github.com/J-F-Liu/lopdf)** (MIT) — PDF merging, splitting, compression & inspection
- **[`symphonia`](https://github.com/pdeljanov/Symphonia)** (MPL-2.0) — pure-Rust MP3/M4A/AAC/ALAC/FLAC/OGG/WAV decoding
- **[`image`](https://github.com/image-rs/image)** / **[`resvg`](https://github.com/RazrFalcon/resvg)** — image processing & SVG rendering
- **[`tauri`](https://tauri.app)** (MIT / Apache-2.0) — cross-platform desktop runtime

---

## Contributing

Contributions, bug reports, and new tool proposals are welcome — see **[CONTRIBUTING.md](CONTRIBUTING.md)** and **[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)**.

Before opening a PR, please run:
```bash
cargo test --workspace && npm --prefix ui run audit:contracts && npm --prefix ui run build
```

---

## Documentation

- **[Complete Tools Catalog](docs/tools-catalog.md)** — All 547 tools across 12 categories.
- **[UI Contract Audit](docs/ui-audit.md)** — Auto-generated per-tool contract report (`547/547`).
- **[Technical & Security Audit](docs/audit-report.md)** — End-to-end verification, security hardening & resource profile.
- **[Architecture & Challenges](docs/architecture-and-challenges.md)** — Engine design, 3-stage detection & cross-platform notes.
- **[Project Context](context.md)** — Current status & handoff log.

---

## License

Licensed under the **[MIT License](LICENSE)** © 2026 OmkarPujeri.
