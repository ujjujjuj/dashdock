#!/usr/bin/env bash
# Start a local MongoDB for dashdock hub device config storage.
#
# Default hub behaviour (./scripts/hub.sh):
#   - If MONGODB_URI is unset → hub starts its own in-memory MongoDB automatically.
#   - If MONGODB_URI is set   → hub uses that server (persistent).
#
# Use this script when you want a real local MongoDB on the default port.

set -euo pipefail

PORT="${MONGODB_PORT:-27017}"
DB="${MONGODB_DB:-dashdock}"
URI="mongodb://127.0.0.1:${PORT}/${DB}"

if ! command -v mongod >/dev/null; then
  echo "mongod not found."
  echo ""
  echo "Install MongoDB Community Server, then re-run:"
  echo "  brew tap mongodb/brew && brew install mongodb-community"
  echo ""
  echo "Or skip this script — ./scripts/hub.sh works without a local mongod"
  echo "(it auto-starts an in-memory MongoDB when MONGODB_URI is unset)."
  exit 1
fi

DATA_DIR="${MONGODB_DATA_DIR:-/tmp/dashdock-mongo}"
mkdir -p "$DATA_DIR"

echo "MongoDB data dir: $DATA_DIR"
echo "Listening on:     127.0.0.1:${PORT}"
echo "Database:         ${DB}"
echo ""
echo "Start the hub with:"
echo "  MONGODB_URI=${URI} ./scripts/hub.sh"
echo ""
echo "Inspect configs:"
echo "  mongosh ${URI} --eval 'db.device_configs.find().pretty()'"

exec mongod --dbpath "$DATA_DIR" --port "$PORT" --bind_ip 127.0.0.1
