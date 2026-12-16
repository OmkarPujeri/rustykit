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
  - `npm --prefix ui run build`: 0 TypeScript / Vite errors; chunks split into `catalog`, `contracts`, `react`, `icons`.
  - `npm --prefix ui run audit:contracts`: **551/551 tool contracts resolved**, 0 engine-default gaps, 0 duplicate ownership; writes `docs/ui-audit.md`.
  - Playwright browser preview: all **551 tool routes** mounted, 0 console errors; Home/tool/category/palette/pipeline checked in dark and light themes.
  - Built macOS Apple Silicon `.dmg` verified (`~16.98 MiB`) before the UI overhaul; desktop real-file smoke pass still pending.
- **UI Overhaul:** Completed 2026-12-16 (see `What Is Completed → Branding & Studio UI`).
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
   - **UI overhaul (2026-12-16):** neutral obsidian design system with one copper accent, shared primitives (`ui/src/components/ui.tsx`), hash routing (`#/`, `#/tool/:slug`, `#/cat/:Category`, `#/pipeline`), a rebuilt tool workbench (`ToolWorkspace` + `ToolInput` + `ToolFields` + `ToolResult`), neutral Home/Category/Command Palette, and schema-driven Pipeline steps.
   - **All 551 tool modes now have explicit UI contracts** (`ui/src/lib/contracts/*`, `ui/src/lib/toolContract.ts`) with Rust-verified parameter keys. `npm --prefix ui run audit:contracts` resolves 551/551, writes `docs/ui-audit.md`, and fails on gaps/duplicates. Fixed business generators to use `document_number/from_name/to_name/items/...`.
   - Browser preview now imports the real `crates/rustykit-core/src/catalog.json` (shared source of truth) and a local text/extension detector; the stale fallback catalog and old `toolSchemas.ts` were removed.
   - Output rendering (`ui/src/lib/resultView.ts`) adds table rendering, metric pills, image/audio/video/SVG previews, save-all, copy, and cross-platform "Show in folder".
6. **Build Config (`src-tauri/tauri.conf.json`):**
   - `beforeDevCommand` / `beforeBuildCommand` use `{ "script": "npm run dev|build", "cwd": "../ui" }` so builds work from repo root or `src-tauri/`.
   - `ui/vite.config.ts` allows the repo root for the shared catalog and splits chunks (`catalog`, `contracts`, `react`, `icons`) for a clean production build.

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
2. **Per-tool contract polish:** Contracts exist for all 551 modes and are engine-verified at the key level; continue tightening labels, defaults, and result renderers for the most-used PDF/Image/Data/Media tools after real-file UX testing. Regenerate `docs/ui-audit.md` with `npm --prefix ui run audit:contracts` after changes.
3. **Optional Windows verification:** Run `cargo test --workspace` and `npx @tauri-apps/cli build` on Windows to verify `.exe`/`.msi` packaging and optional CLI sidecars (`qpdf`, `pdftoppm`, `ffmpeg`, `soffice`).
4. **Open-source launch prep (when ready):** Finalize `LICENSE`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, tag `v0.1.0` to trigger `.github/workflows/release.yml` for automated macOS/Windows installers.

---

## UI Verification Cheat Sheet
```bash
# Contract coverage + per-tool audit table
npm --prefix ui run audit:contracts

# TypeScript + production build
npm --prefix ui run build

# Browser preview (real 551-tool catalog)
npm --prefix ui run dev
```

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
