# rustyKit Build Context & Handoff Log

> Persistent handoff document for resuming work seamlessly across sessions.
> Local repo: `/Users/omkarpujeri/Desktop/Projects/rustykit`
> Remote: `https://github.com/OmkarPujeri/rustykit.git` (`main` — kept private for now)

---

## Current Status
- **Phase:** v0.1.0 Studio UX & Engine Gap Pass completed (2026-12-20).
- **Verification Snapshot:**
  - `cargo test --package rustykit --test all_547_tools`: **546/547 tools passed** (**72/72 PDF**, **0 external binary missing**, 0 failures; 1 offline-guarded `http-client`, also live-tested in `deep_audit`).
  - `cargo test --package rustykit --test deep_audit`: **5/5 suites passed** (adds scanned noisy PDFs, AES-256 owner-restricted PDF auto-unlock via `qpdf`, `.docx` detection precision & native offline PDF fallback, EXIF detect→strip verification, WebP/AVIF conversions & filters).
  - **Self-Contained Runtime Pass (2026-12-20):** added pure-Rust `symphonia` audio decoding (`crates/engine-media/src/decode.rs`) so all 14 audio DSP tools + `audio-converter` → WAV decode MP3/M4A/AAC/ALAC/FLAC/OGG/Vorbis/WAV natively; upgraded native offline DOCX/PPTX → PDF renderer (`crates/engine-pdf/src/office.rs`) with headings, bold/italic, bullets, tables, page breaks, and embedded images; unified sidecar binary discovery in `crates/rustykit-core/src/runtime.rs` (`RUSTYKIT_BIN_DIR`, bundled app dirs, managed user bin dir, system paths); added `RuntimeDepsModal` (**Optional Packs** in sidebar footer) + inline `ToolWorkspace` missing-dependency banners + `get_runtime_status` / `import_runtime_binary` / `open_managed_bin_dir` Tauri commands + `scripts/fetch-sidecars.sh` & `src-tauri/tauri.sidecars.conf.json`.
  - **Desktop UX & Bug Pass (2026-12-20):** removed blanket `Advanced` accordion from `ToolWorkspace`, cleanly removed the 4 hardware capture tools (`webcam-photo`, `screen-recorder`, `voice-recorder`, `webcam-recorder`) for `v0.1.0` (bringing the catalog to 547 tools), cleaned stale `"browser"` descriptions in `catalog.json`, fixed `.docx` suggesting `pptx-to-pdf`, added AES-256 empty-password `qpdf` auto-unlock in `load_doc`, and formatted `http-client` JSON bodies cleanly in `ToolResult`.
  - `cargo test -p engine-pdf -p engine-dev`: **PASS** (`4/4` `engine-dev`, `7/7` `engine-pdf`).
  - `cargo clippy --workspace --all-targets`: 0 errors.
  - `npm --prefix ui run build`: 0 TypeScript / Vite errors; chunks split into `catalog`, `contracts`, `react`, `icons`.
  - `npm --prefix ui run audit:contracts`: **547/547 tool contracts resolved**, 0 engine-default gaps, 0 duplicate ownership; writes `docs/ui-audit.md`; now enforced in `.github/workflows/ci.yml`.
  - Live browser visual smoke check performed across updated studio screens in dark and light themes.
  - **Single-Engine Office PDF & Release Optimization Pass (2026-12-23):** consolidated `docx-to-pdf` and `pptx-to-pdf` onto one built-in pure-Rust engine (`office2pdf 0.12.1`, `default-features = false`, powered by `typst 0.15`), removing `soffice` and the fallback `crates/engine-pdf/src/office.rs`; enabled `[profile.release]` (`strip = true`, `lto = "thin"`, `codegen-units = 1`); updated `bundle.macOS.dmg` layout (`660×440`, icons at `y: 150`); upgraded `rsa` → `0.10.0`, `ssh-key` → `0.7.1`, and `serde_yaml` → `serde_yaml_ng 0.10.0`; renamed `551` → `547` drift.
  - Fresh 547-tool macOS Apple Silicon build installed at `/Applications/rustyKit.app` (`64M` stripped release binary, `65.80 MiB` `.app`, `30.53 MiB` `.dmg`, SHA-256 `8b7b4abe47d6a02583dd9c9f513bec48554460cfb0ae6183565d6d784e3969fd`).
- **Studio UX & Gap Pass (2026-12-20):**
  - **Rust fixes:** `pdf-add-date` uses dynamic `chrono::Local::now()` date instead of hardcoded `"2026-12-15"`; all 12 `css_design_generator` modes are parameter-driven; `svg-inspector` / `svg-optimizer` / `svg-tools` perform real SVG inspection & optimization.
  - **Shared workbench upgrades (all 547 tools):** native synced `ColorField` picker (25+ image/design/dev color fields), `ToolInput` image thumbnails & multi-file reordering, `ImageCompare` before/after slider + checkerboard grid, inline `PdfPreview`, syntax-highlighted `CodeView` (JSON/CSS/HTML/SVG) with wrap toggle & expand overlay, searchable/sortable `ResultTable` with accurate total row counts, `Use output as input` swap, safe UTF-8 save, `WebPlayground` Live/Manual/Reset/Expand toolbar, and `PipelineBuilder` input thumbnails.
  - **Live tool studios:** `CssDesignStudio` (12 modes), `ColorStudio` (contrast/inspector/palette), `RegexStudio` (inline highlights + groups + quick patterns), `DiffStudio` (unified & split line diff), `JwtStudio` (3-part token + claims + expiry), `MarkdownStudio` (safe pure-React preview), `BrowserInfoStudio`, and `KeyboardTesterStudio`. (The 4 hardware capture tools `webcam-photo`, `screen-recorder`, `voice-recorder`, and `webcam-recorder` were cleanly removed for `v0.1.0`.)
  - **Bug fixes:** `ToolResult` resets `showRawJson`/`saved` on tool switch; `clamp-generator` viewport min/max unit fixed (`vw` → `px`).
- **Disk Hygiene:** `target/` (`10.9 GiB`), `test-samples/`, `ui/dist/`, `ui/tsconfig.tsbuildinfo`, and `.DS_Store` files cleaned on 2026-12-20 (repo dropped from `10G` to `146M`, including `133M` in `ui/node_modules/`); rebuild anytime with `cargo test --workspace` or `npx @tauri-apps/cli build --bundles dmg`.

---

## What Is Completed
1. **Core Architecture & 547-Tool Registry (`crates/rustykit-core`):**
   - Complete `catalog.json` covering 547 tools across 12 native Rust engine crates + 3 sandboxed web playgrounds.
2. **12 Native Rust Engine Crates (`crates/engine-*`):**
   - `engine-detect` (3), `engine-data` (48), `engine-dev` (109), `engine-text` (51), `engine-crypto` (17), `engine-image` (110), `engine-pdf` (72), `engine-archive` (8), `engine-barcodes` (7), `engine-media` (35), `engine-calc` (82), `engine-cad` (2).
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
   - **All 547 tool modes now have explicit UI contracts** (`ui/src/lib/contracts/*`, `ui/src/lib/toolContract.ts`) with Rust-verified parameter keys. `npm --prefix ui run audit:contracts` resolves 547/547, writes `docs/ui-audit.md`, and fails on gaps/duplicates. Fixed business generators to use `document_number/from_name/to_name/items/...`.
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
1. **Rebuild & smoke-test the 547-tool `.dmg`:** Real-world PDFs, EXIF JPEGs, `.docx`/`.pptx`, images, audio/video, archives, and data formats are already verified via `deep_audit` and a 17/17 sample run; rebuild `/Applications/rustyKit.app` from `772b3a0`+ when ready for final desktop verification.
2. **Per-tool contract polish:** Contracts exist for all 547 modes and are engine-verified at the key level; continue tightening labels, defaults, and result renderers for the most-used PDF/Image/Data/Media tools after real-file UX testing. Regenerate `docs/ui-audit.md` with `npm --prefix ui run audit:contracts` after changes.
3. **Optional Windows verification:** Run `cargo test --workspace` and `npx @tauri-apps/cli build` on Windows to verify `.exe`/`.msi` packaging and optional CLI sidecars (`qpdf`, `pdftoppm`, `ffmpeg`).
4. **Open-source launch prep (when ready):** Finalize `LICENSE`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, tag `v0.1.0` to trigger `.github/workflows/release.yml` for automated macOS/Windows installers.

---

## UI Verification Cheat Sheet
```bash
# Contract coverage + per-tool audit table
npm --prefix ui run audit:contracts

# TypeScript + production build
npm --prefix ui run build

# Browser preview (real 547-tool catalog)
npm --prefix ui run dev
```

---

## Commands Cheat Sheet
```bash
# Install UI deps (if needed)
npm --prefix ui install

# Run desktop app in dev mode
cd /Users/omkarpujeri/Desktop/Projects/rustykit && npx @tauri-apps/cli dev

# Run full test suite (all workspace tests + 547-tool & deep_audit integration tests)
cargo test --workspace

# Build macOS .dmg installer
cd /Users/omkarpujeri/Desktop/Projects/rustykit && npx @tauri-apps/cli build --bundles dmg

# Free disk space after builds (removes target/)
cargo clean
```
