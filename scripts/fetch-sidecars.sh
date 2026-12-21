#!/usr/bin/env bash
set -euo pipefail

# Stage optional local sidecar binaries into src-tauri/bin/ so a release build can
# bundle them via:
#   npx @tauri-apps/cli build --config src-tauri/tauri.sidecars.conf.json
#
# By default, copies binaries installed locally on this machine (Homebrew / PATH /
# ~/.local/bin). You can also drop portable binaries (qpdf, pdftoppm, ffmpeg,
# ffprobe, libpdfium.dylib / pdfium.dll) directly into src-tauri/bin/ before bundling.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
DEST_DIR="$ROOT_DIR/src-tauri/bin"

mkdir -p "$DEST_DIR"

copy_if_found() {
  local name="$1"
  local found=""
  if command -v "$name" >/dev/null 2>&1; then
    found="$(command -v "$name")"
  elif [[ -f "/opt/homebrew/bin/$name" ]]; then
    found="/opt/homebrew/bin/$name"
  elif [[ -f "/usr/local/bin/$name" ]]; then
    found="/usr/local/bin/$name"
  elif [[ -f "$HOME/.local/bin/$name" ]]; then
    found="$HOME/.local/bin/$name"
  fi

  if [[ -n "$found" ]]; then
    cp -L "$found" "$DEST_DIR/$name"
    chmod +x "$DEST_DIR/$name"
    echo "[staged] $name <- $found"
  else
    echo "[missing] $name (not found locally; install or place manually in src-tauri/bin/)"
  fi
}

echo "Staging sidecars into $DEST_DIR ..."
copy_if_found qpdf
copy_if_found pdftoppm
copy_if_found ffmpeg
copy_if_found ffprobe

echo ""
echo "Note: Dynamically linked Homebrew binaries may require dylib bundling (e.g. dylibbundler)"
echo "      when redistributing to other Macs. Use static builds for portable release installers."
echo ""
echo "To build rustyKit with staged sidecars:"
echo "  npx @tauri-apps/cli build --config src-tauri/tauri.sidecars.conf.json"
