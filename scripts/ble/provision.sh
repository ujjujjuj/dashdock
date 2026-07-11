#!/usr/bin/env bash
# Interactive BLE WiFi provisioning for espdisplay.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
exec python3 "$ROOT/scripts/ble/provision.py" "$@"
