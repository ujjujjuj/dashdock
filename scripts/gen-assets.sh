#!/usr/bin/env bash
# Regenerate committed assets (logo binary, web fonts). Safe to run anytime.
set -euo pipefail
cd "$(dirname "$0")/.."

CURL_OPTS=(--connect-timeout 10 --max-time 60 -fsSL)

mkdir -p admin/public/fonts assets

if [[ ! -f admin/public/fonts/Sora-Variable.ttf ]]; then
  echo "Downloading Sora (web UI)…"
  curl "${CURL_OPTS[@]}" -o admin/public/fonts/Sora-Variable.ttf \
    "https://raw.githubusercontent.com/google/fonts/main/ofl/sora/Sora%5Bwght%5D.ttf"
fi

LOGO_SVG="logos/Logo with text square.svg"
LOGO_BIN="assets/logo_portrait.bin"

if [[ ! -f "$LOGO_BIN" ]] || [[ "$LOGO_SVG" -nt "$LOGO_BIN" ]]; then
  echo "Generating logo_portrait.bin…"
  python3 tools/gen_logo.py
else
  echo "logo_portrait.bin up to date"
fi
