#!/usr/bin/env bash
# Reset espdisplay device state (WiFi credentials + NVS), then reboot.
#
# Default: erase `storage` (saved WiFi creds) and `nvs`, then hard-reset.
# The device boots into BLE provisioning mode on next start.
#
# Usage:
#   ./scripts/reset.sh              # interactive confirm
#   ./scripts/reset.sh -y           # skip confirm
#   ./scripts/reset.sh -p /dev/cu.usbmodem101
#   ./scripts/reset.sh --full -y    # erase entire flash (must reflash firmware)
set -euo pipefail
cd "$(dirname "$0")/.."

export PATH="${HOME}/.rustup/toolchains/esp/bin:${PATH}"

PARTITION_TABLE="partitions.csv"
PORT="${ESPFLASH_PORT:-}"
YES=0
FULL=0

usage() {
  cat <<'EOF'
Usage: reset.sh [options]

Options:
  -p, --port PORT   Serial port (or set ESPFLASH_PORT)
  -y, --yes         Skip confirmation prompt
  --full            Erase entire flash (requires ./scripts/flash.sh afterward)
  -h, --help        Show this help

Default reset erases:
  - storage partition (WiFi credentials)
  - nvs partition (ESP WiFi / system NVS)

Then reboots into BLE provisioning mode.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    -p|--port)
      PORT="$2"
      shift 2
      ;;
    -y|--yes)
      YES=1
      shift
      ;;
    --full)
      FULL=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

run_espflash() {
  if [[ -n "$PORT" ]]; then
    espflash --port "$PORT" "$@"
  else
    espflash "$@"
  fi
}

if [[ "$FULL" -eq 1 ]]; then
  echo "Full flash erase will remove firmware, credentials, and all partitions."
  echo "You must run ./scripts/flash.sh afterward."
else
  echo "This will erase saved WiFi credentials and NVS, then reboot."
  echo "The device will show the BLE setup screen on all displays."
fi

if [[ "$YES" -ne 1 ]]; then
  read -r -p "Continue? [y/N] " reply
  case "$reply" in
    y|Y|yes|YES) ;;
    *) echo "Aborted."; exit 0 ;;
  esac
fi

if [[ "$FULL" -eq 1 ]]; then
  run_espflash erase-flash
  echo "Flash erased. Reflash with: ./scripts/flash.sh"
  exit 0
fi

run_espflash erase-parts --partition-table "$PARTITION_TABLE" storage nvs
run_espflash reset

echo "Reset complete. Device should boot into BLE provisioning mode."
