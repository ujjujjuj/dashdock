#!/usr/bin/env bash
# Install Python deps for BLE provisioning.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
python3 -m pip install --user -r "$ROOT/scripts/ble/requirements.txt"
echo "Ready. Run: $ROOT/scripts/ble/provision.sh"
