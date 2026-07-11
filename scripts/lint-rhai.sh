#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

HOST="$(rustup run stable rustc -vV | sed -n 's/^host: //p')"
# Override repo `.cargo/config.toml` (xtensa default + build-std).
CARGO_BUILD_TARGET="$HOST" \
  rustup run stable cargo run --quiet --manifest-path tools/rhai-lint/Cargo.toml --release -- "$@"
