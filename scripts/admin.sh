#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../admin"
if ! command -v bun >/dev/null; then
  echo "install bun: https://bun.sh"
  exit 1
fi
if [[ ! -d node_modules ]] || [[ bun.lock -nt node_modules ]]; then
  bun install --silent
fi
exec bun run dev
