#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

export PATH="${HOME}/.rustup/toolchains/esp/bin:${PATH}"

cargo run --release "$@"
