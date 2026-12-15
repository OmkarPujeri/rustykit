# rustyKit Build Context & Handoff Log

> Persistent handoff document for resuming work seamlessly across sessions.
> Local repo: `/Users/omkarpujeri/Desktop/Projects/rustykit`
> Remote: `https://github.com/OmkarPujeri/rustykit.git` (`main` — kept private for now)

---

## Current Status
- **Phase:** Private v0.1.0 baseline pushed to GitHub (`main`), verified end-to-end.
- **Verification Snapshot:**
  - `cargo test --workspace`: **62/62 tests passing** (including `execute_all_551_catalog_tools_end_to_end` — 533/533 locally runnable tools passed, 0 failures; 13 optional external CLI tools, 4 live hardware capture, 1 offline-guarded `http-client`; plus `compress_real_image_pdf_reduces_size_and_stays_valid`).
  - `cargo clippy --workspace --all-targets`: 0 errors.
  - `npm --prefix ui run build`: 0 TypeScript / Vite errors.
  - Built macOS Apple Silicon `.dmg` verified (`~16.98 MiB`).
- **Disk Hygiene:** `target/` (~20 GB) cleaned via `cargo clean` after push; rebuild anytime with `cargo test --workspace` or `npx @tauri-apps/cli build --bundles dmg`.

---

## What Is Completed
1. **Core Architecture & 551-Tool Registry (`crates/rustykit-core`):**
   - Complete `catalog.json` covering 551 tools across 12 native Rust engine crates + 3 sandboxed web playgrounds.
2. **12 Native Rust Engine Crates (`crates/engine-*`):**
   - `engine-detect` (3), `engine-data` (48), `engine-dev` (109), `engine-text` (51), `engine-crypto` (17), `engine-image` (110), `engine-pdf` (72), `engine-archive` (8), `engine-barcodes` (7), `engine-media` (39), `engine-calc` (82), `engine-cad` (2).
3. **PDF Engine Reliability & Compression Overhaul (`crates/engine-pdf/src/ops.rs`, `src/lib.rs`):**
   - Fixed `lopdf` save corruption: `save_doc` now forces `XrefType::CrossReferenceTable` and strips stale XRef-stream trailer keys (`Prev`, `XRefStm`, `DecodeParms`, `Filter`, `W`, `Index`, `Length`, `Type`, `Encrypt`) so outputs open cleanly in macOS Preview, Chrome, and Acrobat.
   - Auto-unlocks owner-restricted (empty user password) PDFs in `load_doc`.
   - Replaced destructive `prune_objects()`/`renumber_objects()` with real pure-Rust image XObject recompression (`flate2::read::ZlibDecoder` + `image` crate) supporting `/DeviceRGB`, `/DeviceGray`, and `/ICCBased`, while skipping masked/transparent/predictor images.
   - Added 3 iLovePDF-style compression levels (`recommended`, `extreme`, `lossless`) + `verify_pdf_integrity` reload gate (never returns bloated or broken output).
   - Fixed `pdf-split` to support `every`, `chunks`, and `ranges` (`1-3, 5, 7-9`).
4. **Security Hardening (`docs/audit-report.md`):**
   - Hardened Tauri CSP (`script-src 'self'`, no `'unsafe-inline'`) and scoped `assetProtocol` in `src-tauri/tauri.conf.json`.
   - `qpdf` passwords passed via stdin (`@-` / `--password-file=-`), never argv.
   - `engine-crypto`: `MAX_ITERATIONS = 10_000_000` header DoS guard, `DEFAULT_ITERATIONS = 600_000`, zero `Nonce::from_slice` deprecation warnings.
   - `engine-dev`: `http-client` restricted to `http`/`https` with 10 MiB response cap.
   - `engine-media` / `engine-archive`: sanitized temp suffixes, strict zip-slip containment, Windows `.exe` discovery.
5. **Branding & Studio UI (`ui/`, `src-tauri/icons/`):**
   - Cropped rustyKit logo into 32-bit RGBA Tauri icons (`icon.icns`, `icon.ico`, `32x32`, `128x128`, `128x128@2x`), `ui/public/rustykit-logo.png`, and `docs/assets/rustykit-logo.png`.
   - Palette aligned to logo: obsidian dark (`#090B0F` / `#0D1016` / `#131820`) + forged copper accent (`#EA5E2B` dark / `#D14D1E` light).
   - **Clean Drop Zone (`ui/src/components/DropZoneHome.tsx`):** Removed SHA-256 hash, hex magic bytes, `stage1-magic`, confidence bars, and `%` badges. Shows a simple file bar and plain action cards.
   - **Clean Tool Workspace (`ui/src/components/ToolWorkspace.tsx`, `ui/src/lib/toolSchemas.ts`):** Mode-aware dynamic controls, collapsed Advanced drawer, clean output cards with native `save_base64_file`, `save_base64_files_to_dir`, and `reveal_in_folder` commands.
   - Updated Pipeline Builder icon to `Waypoints`.
6. **Build Config (`src-tauri/tauri.conf.json`):**
   - `beforeDevCommand` / `beforeBuildCommand` use `{ "script": "npm run dev|build", "cwd": "../ui" }` so builds work from repo root or `src-tauri/`.

---

## Intentionally Unpushed Local Files (Kept for Later Open-Source Release)
The following open-source template files exist locally on disk but are **intentionally NOT committed or pushed** while the repo remains private:
- `LICENSE`
- `CONTRIBUTING.md`
- `CODE_OF_CONDUCT.md`
- `SECURITY.md`
- `.github/ISSUE_TEMPLATE/`
- `.github/PULL_REQUEST_TEMPLATE.md`

When ready to go open source, review/finalize those files, add a Contributing/License section back to `README.md`, and push them.

---

## Planned Next Steps (When Resuming)
1. **Manual end-to-end UX pass on top daily tools:** Test real-world PDFs (scanned, Canva/Figma exports, multi-page invoices), images (PNG/WebP/HEIC), audio/video, and archives in the built `.dmg`.
2. **Expand per-tool clean schemas (`ui/src/lib/toolSchemas.ts`):** Add tailored, iLovePDF-style controls for more frequently used PDF, Image, Data, and Media tools so every popular tool feels bespoke.
3. **Optional Windows verification:** Run `cargo test --workspace` and `npx @tauri-apps/cli build` on Windows to verify `.exe`/`.msi` packaging and optional CLI sidecars (`qpdf`, `pdftoppm`, `ffmpeg`, `soffice`).
4. **Open-source launch prep (when ready):** Finalize `LICENSE`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, tag `v0.1.0` to trigger `.github/workflows/release.yml` for automated macOS/Windows installers.

---

## Commands Cheat Sheet
```bash
# Install UI deps (if needed)
npm --prefix ui install

# Run desktop app in dev mode
cd /Users/omkarpujeri/Desktop/Projects/rustykit && npx @tauri-apps/cli dev

# Run full test suite (all 62 tests + 551-tool integration test)
cargo test --workspace

# Build macOS .dmg installer
cd /Users/omkarpujeri/Desktop/Projects/rustykit && npx @tauri-apps/cli build --bundles dmg

# Free disk space after builds (removes target/)
cargo clean
```
