#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# Prefer esp-rs toolchain over Homebrew rust (avoids LLVM dylib conflicts on macOS).
export PATH="${HOME}/.rustup/toolchains/esp/bin:${PATH}"

./scripts/lint-rhai.sh
cargo build "$@"
