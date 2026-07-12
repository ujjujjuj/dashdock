#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../server"
if ! command -v bun >/dev/null; then
  echo "install bun: https://bun.sh"
  exit 1
fi
if [[ ! -d node_modules ]] || [[ bun.lock -nt node_modules ]]; then
  bun install --silent
fi
if [[ -z "${MONGODB_URI:-}" ]]; then
  echo "MongoDB: in-memory (auto-started by hub; data lost on restart)"
  echo "         For persistent storage: ./scripts/mongo.sh  then  MONGODB_URI=mongodb://127.0.0.1:27017/dashdock ./scripts/hub.sh"
else
  echo "MongoDB: ${MONGODB_URI}"
fi
exec bun run dev
