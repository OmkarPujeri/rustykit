<div align="center">
  <img src="docs/assets/rustykit-logo.png" alt="rustyKit Logo" width="128" height="128" style="border-radius: 24px;" />
  <h1>rustyKit</h1>
  <p><strong>547 native, offline-first developer &amp; file utilities in one fast Rust desktop app.</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Rust-1.80%2B-EA5E2B?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/Tauri-v2-131820?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/React-19-131820?style=flat-square&logo=react&logoColor=61DAFB" alt="React 19" />
    <img src="https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows-131820?style=flat-square" alt="Platforms" />
    <img src="https://img.shields.io/badge/Offline-First-10B981?style=flat-square" alt="Offline First" />
  </p>

  <p>
    <a href="#overview">Overview</a> ·
    <a href="#features">Features</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#getting-started">Build &amp; Run</a> ·
    <a href="#security--privacy">Security</a> ·
    <a href="#documentation">Docs</a>
  </p>
</div>

---

## Overview

**rustyKit** replaces scattered browser tabs and upload-based web converters with a single, privacy-first desktop studio built in **Rust** and **Tauri v2**.

Drop any file or paste any snippet into the **Universal Drop Zone**—rustyKit detects the format locally in milliseconds, surfaces clean action cards for what you can do next, and lets you chain multi-step batch pipelines directly on your CPU.

- **100% On-Device Processing** — Zero cloud uploads, zero telemetry, zero external CDNs. 546 of 547 tools run completely offline (`http-client` is opt-in API testing).
- **Native Multi-Core Performance** — Powered by 12 modular Rust engine crates with `rayon` parallelism.
- **Lightweight Desktop Footprint** — ~30.5 MiB macOS `.dmg` installer (`64 MB` stripped release binary, `65.8 MiB` `.app`) and ~60–110 MB idle RAM on macOS (WKWebView) / ~80–150 MB on Windows (WebView2).

---

## Features

| Capability | Highlights |
| --- | --- |
| **Universal Drop Zone** | Drag and drop any file or paste text. 3-stage Rust detection (magic bytes → ZIP container inspection for `.docx`/`.xlsx`/`.epub`/`.apk` → structural probing for JSON, CSV, YAML, XML, SQL, SVG, DXF, JWT) with clean, jargon-free action cards. |
| **Instant Command Palette** | Press `⌘K` / `Ctrl+K` anywhere to fuzzy-search all **547 tools** by name, format, tag, or engine, with grouped Quick Actions, Recent tools, and Categories. |
| **Tailored Tool UIs** | Every one of the 547 tools has a typed input contract — file wells, numeric fields, segmented controls, sliders, conditional options, examples, keyboard run, and formatted result previews — instead of one generic text box. |
| **Deep Links & Keyboard Flow** | `#/tool/pdf-merge`-style routes survive reloads and back/forward; `⌘/Ctrl+Enter` runs the current tool and `⌘K` opens search. |
| **Reliable PDF Suite** | 72 native PDF tools including 3-level image-aware compression (`Recommended`, `Extreme`, `Lossless`) with integrity verification, flexible splitting (`Every page`, `Fixed chunks`, `Custom ranges`), merging, rotating, watermarking, and inspection. |
| **Multi-Step Pipelines** | Chain tools sequentially (e.g., *Strip EXIF → Resize → Compress → Merge to PDF*) with automatic file/text handoff between steps. |
| **12 Native Engines** | Images (110), Developer (109), Calculators (82), PDF (72), Text & Markdown (51), Data/CSV/JSON/SQL (48), Audio & Video (35, with pure-Rust `symphonia` MP3/M4A/FLAC/OGG decoding), Crypto & Security (17), Archives & Files (8), Barcodes & QR (7), Detection (3), CAD/DXF (2), plus 3 sandboxed Web Playgrounds. |
| **Native OS Integration** | Drag-and-drop from Finder/Explorer, native **Save As…** / **Save All to Folder…** dialogs, **Show in folder**, and Obsidian Dark & Light themes. |

---

## Architecture

```text
┌──────────────────────────────────────────────────────────┐
│  React 19 + TypeScript + Tailwind v4 Studio UI (ui/)     │
│  Rendered in OS Native WebView (WKWebView / WebView2)    │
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
│  12 Native Rust Engine Crates (crates/)                  │
│  engine-detect   (3)   · engine-data     (48)            │
│  engine-dev    (109)   · engine-text     (51)            │
│  engine-crypto  (17)   · engine-image   (110)            │
│  engine-pdf     (72)   · engine-archive   (8)            │
│  engine-barcodes (7)   · engine-media    (35)            │
│  engine-calc    (82)   · engine-cad       (2)            │
└──────────────────────────────────────────────────────────┘
```

### Repository Layout

```text
rustykit/
├── crates/
│   ├── rustykit-core/     # Shared types, error model & 547-tool catalog.json
│   └── engine-*/          # 12 modular native Rust engines
├── src-tauri/             # Tauri v2 shell, IPC handlers, icons & hardened CSP
├── ui/                    # React + Vite + TypeScript + Tailwind v4 frontend
├── docs/                  # Architecture, tools catalog, UI audit & security audit
├── .github/workflows/     # CI & cross-platform macOS / Windows release builds
└── context.md             # Session handoff log & roadmap
```

---

## Getting Started

### Prerequisites

- **Rust** stable toolchain (`rustc`, `cargo`, `clippy`)
- **Node.js** 20+ (`npm`)
- **OS WebView:** Built-in on macOS (WKWebView) and Windows 10/11 (WebView2)

### Install & Run

```bash
# Clone the repository
git clone https://github.com/OmkarPujeri/rustykit.git
cd rustykit

# Install UI dependencies
npm --prefix ui install

# Launch the desktop app in development mode
npx @tauri-apps/cli dev
```

### Build & Verify

```bash
# Run all workspace tests (including 547-tool end-to-end integration test)
cargo test --workspace

# Run Clippy linter across all targets
cargo clippy --workspace --all-targets

# Build the production frontend bundle
npm --prefix ui run build

# Verify every catalog mode has a UI contract and regenerate docs/ui-audit.md
npm --prefix ui run audit:contracts

# Build native macOS .dmg installer
npx @tauri-apps/cli build --bundles dmg

# Build all platform installers (.dmg/.app on macOS, .msi/.exe on Windows)
npx @tauri-apps/cli build
```

### Optional Local CLI Sidecars

Core engines run purely in Rust with zero external dependencies — including **MP3/M4A/AAC/ALAC/FLAC/OGG/Vorbis/WAV decoding** via `symphonia` and **built-in DOCX/PPTX → PDF conversion** via [`office2pdf`](https://github.com/developer0hye/office2pdf) (Typst layout engine). Open **Optional Packs** (click **Rust native** in the sidebar footer) to inspect status, copy install commands, or import portable binaries into rustyKit's managed bin directory.

For release packaging with bundled sidecars, run `scripts/fetch-sidecars.sh` and build with `npx @tauri-apps/cli build --config src-tauri/tauri.sidecars.conf.json`.

| Binary | Enables | macOS | Windows |
| --- | --- | --- | --- |
| `ffmpeg` / `ffprobe` | Video compression/trim/GIF (14 tools) & compressed audio output (MP3/M4A/OGG/FLAC) | `brew install ffmpeg` | `winget install Gyan.FFmpeg` |
| `qpdf` | AES-256 PDF password protect, unlock & restrict (4 tools) | `brew install qpdf` | `winget install QPDF.QPDF` |
| `pdftoppm` (Poppler) | Multi-page PDF → PNG/JPG/WebP, flatten & raster redact (8 tools + thumbnails) | `brew install poppler` | `choco install poppler` |

---

## Security & Privacy

- **Zero `unsafe` Rust** across all 14 workspace crates.
- **Authenticated Streaming Encryption (`RKENC1`):** AES-256-GCM with `OsRng`, PBKDF2-HMAC-SHA256 (600,000 default iterations, bounded header validation against CPU DoS), `Zeroizing` key/plaintext buffers, per-chunk AAD binding, and atomic temp-file writes.
- **No Shell Injection or Process-Table Secret Leaks:** External CLI binaries are invoked directly via `std::process::Command` (never via shell), and `qpdf` receives passwords via stdin (`@-` / `--password-file=-`).
- **Zip-Slip Protection:** Archive extraction strictly enforces `enclosed_name()` path containment.
- **Hardened WebView:** Strict CSP (`script-src 'self'`), scoped Tauri `assetProtocol`, sandboxed `WebPlayground` iframe, and zero `dangerouslySetInnerHTML`/`eval`.

---

## Third-Party Libraries

rustyKit compiles these key open-source Rust crates directly into its native binary (no separate installs required):

- **[`office2pdf`](https://github.com/developer0hye/office2pdf)** (Apache-2.0) — built-in pure-Rust DOCX/PPTX → PDF conversion powered by **[`typst`](https://github.com/typst/typst)** (Apache-2.0)
- **[`lopdf`](https://github.com/J-F-Liu/lopdf)** (MIT) — PDF manipulation, merging, splitting, compression & inspection
- **[`symphonia`](https://github.com/pdeljanov/Symphonia)** (MPL-2.0) — pure-Rust MP3/M4A/AAC/ALAC/FLAC/OGG/WAV decoding
- **[`image`](https://github.com/image-rs/image)** / **[`resvg`](https://github.com/RazrFalcon/resvg)** — image processing & SVG rendering
- **[`tauri`](https://tauri.app)** (MIT / Apache-2.0) — lightweight cross-platform desktop shell

---

## Documentation

- **[Project Context & Handoff](context.md)** — Current status, verification snapshot, and next steps.
- **[UI Contract Audit](docs/ui-audit.md)** — Per-tool input/field/result contracts for all 547 modes, generated by `npm --prefix ui run audit:contracts`.
- **[Technical & Security Audit Report](docs/audit-report.md)** — 547-tool end-to-end test results, security hardening, offline guarantees, and RAM profile.
- **[Architecture & Design](docs/architecture-and-challenges.md)** — Engine consolidation, 3-stage smart file detection, and cross-platform notes.
- **[Complete Tools Catalog](docs/tools-catalog.md)** — Full inventory of all 547 tools across 12 categories.
