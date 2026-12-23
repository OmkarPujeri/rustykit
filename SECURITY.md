# Security Policy

## Supported Versions

Security fixes are applied to the latest release on the `main` branch.

| Version | Supported |
| --- | --- |
| `0.1.x` / `main` | Yes |

## Security Model

rustyKit is designed as a single-user, offline-first local desktop application:

- **Zero `unsafe` Rust** across all 14 workspace crates.
- **No shell invocation:** External optional binaries (`ffmpeg`, `qpdf`, `pdftoppm`, `soffice`) are called via `std::process::Command` directly with argument arrays. PDF passwords are passed to `qpdf` over `stdin` rather than command-line arguments.
- **Zip-Slip protection:** Archive extraction strictly enforces `enclosed_name()` containment.
- **Authenticated encryption (`RKENC1`):** AES-256-GCM with `OsRng`, PBKDF2-HMAC-SHA256 (600,000 default iterations, bounded header validation), `Zeroizing` buffers, per-chunk AAD, and atomic temp-file writes.
- **Hardened WebView:** Strict CSP (`script-src 'self'`), scoped Tauri `assetProtocol`, sandboxed `WebPlayground` iframe, and no `dangerouslySetInnerHTML` or `eval`.

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report vulnerabilities privately via:
- **GitHub Security Advisories:** [Report a vulnerability](https://github.com/OmkarPujeri/rustykit/security/advisories/new)
- **Email:** `omkarpujeri1604@gmail.com`

Please include:
1. A clear description of the issue and potential impact.
2. Steps to reproduce (including affected tool slug, OS, and version).
3. Any suggested fix or mitigation, if known.

You can expect an initial response within 72 hours.
