#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# Prefer esp-rs toolchain over Homebrew rust (avoids LLVM dylib conflicts on macOS).
export PATH="${HOME}/.rustup/toolchains/esp/bin:${PATH}"

# Only regen assets when missing or stale — avoids slow SVG/curl work every build.
LOGO_BIN="assets/logo_portrait.bin"
LOGO_SVG="logos/Logo with text square.svg"
if [[ ! -f "$LOGO_BIN" ]] || [[ -f "$LOGO_SVG" && "$LOGO_SVG" -nt "$LOGO_BIN" ]]; then
  ./scripts/gen-assets.sh
fi

./scripts/lint-rhai.sh
cargo build "$@"
