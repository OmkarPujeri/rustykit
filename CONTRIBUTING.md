# Contributing to rustyKit

Thank you for your interest in contributing to **rustyKit**! Whether you're fixing a bug, improving an engine, polishing the Studio UI, or adding a new offline tool, pull requests are welcome.

## Development Setup

### Prerequisites
- **Rust** (stable toolchain with `cargo` and `clippy`)
- **Node.js** 20+ (`npm`)
- Optional local CLI tools for testing extended video/PDF modes: `ffmpeg` (video & compressed audio output; MP3/M4A/FLAC/OGG decode natively via `symphonia`), `qpdf` (PDF encryption/unlock), `poppler` (`pdftoppm` for multi-page PDF rasterization), and LibreOffice (`soffice` for pixel-exact `docx-to-pdf`/`pptx-to-pdf` layout).

### Clone & Run
```bash
git clone https://github.com/OmkarPujeri/rustykit.git
cd rustykit
npm --prefix ui install
npx --prefix ui @tauri-apps/cli dev
```

## Project Layout

- `crates/rustykit-core/` — Shared types, error types, and the 547-tool `catalog.json`.
- `crates/engine-*/` — 12 native Rust engines (`detect`, `data`, `dev`, `text`, `crypto`, `image`, `pdf`, `archive`, `barcodes`, `media`, `calc`, `cad`).
- `src-tauri/` — Tauri v2 backend commands, pipeline execution, capabilities, and integration tests.
- `ui/` — React 19 + TypeScript + Tailwind CSS v4 frontend.

## Adding or Updating a Tool

1. Add or update the tool metadata in `crates/rustykit-core/src/catalog.json`.
2. Implement the mode handler in the appropriate `crates/engine-*/src/` crate.
3. Add unit test coverage in the engine crate and verify it passes in `src-tauri/tests/all_547_tools.rs`.
4. Keep tools strictly offline-first (no telemetry, no external network calls unless explicitly required like `http-client`) and avoid `unsafe` Rust.

## Verification Checklist Before Opening a PR

```bash
# Run all workspace unit tests + 547-tool integration test
cargo test --workspace

# Run Clippy across all targets (0 errors)
cargo clippy --workspace --all-targets

# Typecheck and build the UI
npm --prefix ui run build
```

## Pull Request Guidelines

- Keep PRs focused and well-scoped.
- Use clear commit messages (e.g., `feat(image): ...`, `fix(pdf): ...`, `docs: ...`).
- Include tests for bug fixes and new tool modes.
