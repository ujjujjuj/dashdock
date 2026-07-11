#!/usr/bin/env python3
"""Interactive BLE WiFi provisioning for espdisplay."""

from __future__ import annotations

import argparse
import asyncio
import getpass
import json
import re
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

from bleak import BleakClient
from bleak.exc import BleakError

from ble_common import (
    DEVICE_NAME,
    NET_STATUS_UUID,
    SCAN_TRIGGER,
    WIFI_CONFIG_UUID,
    WIFI_SCAN_UUID,
    decode_bytes,
    find_device,
)


def print_status(status: dict[str, Any]) -> None:
    state = status.get("state", "unknown")
    ssid = status.get("ssid") or "(none)"
    ip = status.get("ip") or "(none)"
    rssi = status.get("rssi", 0)
    error = status.get("error") or ""

    print(f"WiFi state: {state}")
    print(f"SSID:       {ssid}")
    print(f"IP:         {ip}")
    print(f"RSSI:       {rssi} dBm")
    if error:
        print(f"Error:      {error}")


async def read_status(client: BleakClient) -> dict[str, Any]:
    raw = await client.read_gatt_char(NET_STATUS_UUID)
    text = decode_bytes(raw)
    if not text:
        return {"state": "disconnected", "ssid": "", "ip": "", "rssi": 0, "error": ""}
    return json.loads(text)


_AP_RE = re.compile(
    r'\{"ssid":"((?:\\.|[^"\\])*)","bssid":"([0-9a-f:]{17})","rssi":(-?\d+)\}'
)


def salvage_aps(text: str) -> list[dict[str, Any]]:
    """Extract complete AP objects from a truncated JSON payload."""
    aps: list[dict[str, Any]] = []
    for match in _AP_RE.finditer(text):
        ssid = json.loads(f'"{match.group(1)}"')
        aps.append(
            {
                "ssid": ssid,
                "bssid": match.group(2),
                "rssi": int(match.group(3)),
            }
        )
    return aps


def parse_scan_payload(text: str) -> list[dict[str, Any]] | None:
    """Return AP list if `text` is valid complete JSON, else salvage or None."""
    if not text:
        return None
    if text.startswith("{"):
        try:
            data = json.loads(text)
            if isinstance(data, dict):
                aps = data.get("aps", [])
                if isinstance(aps, list):
                    return aps
        except json.JSONDecodeError:
            salvaged = salvage_aps(text)
            if salvaged:
                return salvaged
        return None
    return None


async def scan_wifi(client: BleakClient) -> list[dict[str, Any]]:
    print("Scanning for WiFi networks on the device...", file=sys.stderr)
    await client.write_gatt_char(WIFI_SCAN_UUID, SCAN_TRIGGER, response=True)

    best: list[dict[str, Any]] = []
    for _ in range(40):
        await asyncio.sleep(0.5)
        raw = await client.read_gatt_char(WIFI_SCAN_UUID)
        text = decode_bytes(raw)
        aps = parse_scan_payload(text)
        if aps is None:
            continue
        if len(aps) > len(best):
            best = aps
        if aps:
            return aps

    return best


def pick_network(aps: list[dict[str, Any]]) -> tuple[str, str | None]:
    if aps:
        print("\nNearby networks:")
        for i, ap in enumerate(aps, start=1):
            ssid = ap.get("ssid", "")
            rssi = ap.get("rssi", 0)
            auth = ap.get("auth") or ""
            bssid = ap.get("bssid", "")
            print(f"  {i:2}. {ssid:32}  {rssi:4} dBm  {auth:10}  {bssid}")

    print()
    choice = input("Enter network number or SSID: ").strip()
    if not choice:
        raise SystemExit("SSID required")

    if choice.isdigit() and aps:
        idx = int(choice) - 1
        if 0 <= idx < len(aps):
            ap = aps[idx]
            return ap["ssid"], ap.get("bssid")
        raise SystemExit(f"Invalid selection: {choice}")

    for ap in aps:
        if ap.get("ssid") == choice:
            return ap["ssid"], ap.get("bssid")

    return choice, None


async def send_credentials(
    client: BleakClient, ssid: str, password: str, bssid: str | None
) -> None:
    payload: dict[str, str] = {"ssid": ssid, "password": password}
    if bssid:
        payload["bssid"] = bssid
    data = json.dumps(payload, separators=(",", ":")).encode("utf-8")
    try:
        await client.write_gatt_char(WIFI_CONFIG_UUID, data, response=True)
    except BleakError as e:
        # Device reboots after saving credentials — disconnect is expected.
        if "disconnect" not in str(e).lower():
            raise


async def run(
    address: str | None,
    ssid: str | None = None,
    password: str | None = None,
    bssid: str | None = None,
) -> int:
    addr = address or await find_device()
    print(f"Connecting to {addr}...", file=sys.stderr)

    async with BleakClient(addr, timeout=30.0) as client:
        if not client.is_connected:
            raise SystemExit("BLE connection failed")

        status = await read_status(client)
        if status.get("state") == "connected":
            print("Already connected.\n")
            print_status(status)
            return 0

        resolved_bssid = bssid
        if ssid is None:
            aps = await scan_wifi(client)
            if not aps:
                print("No networks found (you can still type an SSID).", file=sys.stderr)
            ssid, resolved_bssid = pick_network(aps)
            password = getpass.getpass(f"Password for '{ssid}': ")
        else:
            if password is None:
                password = getpass.getpass(f"Password for '{ssid}': ")

        print("Sending credentials...", file=sys.stderr)
        await send_credentials(client, ssid, password, resolved_bssid)

        print(f"\nSaved WiFi credentials for '{ssid}'.")
        print("The device is rebooting into WiFi mode (BLE provisioning stops after this).")
        return 0


def main() -> None:
    parser = argparse.ArgumentParser(
        description=f"Provision WiFi on {DEVICE_NAME} over BLE (interactive)"
    )
    parser.add_argument("--address", "-a", help="BLE address (auto-discover if omitted)")
    parser.add_argument("--ssid", "-s", help="WiFi network name (skip interactive picker)")
    parser.add_argument("--password", "-p", help="WiFi password")
    parser.add_argument("--bssid", "-b", help="Optional BSSID aa:bb:cc:dd:ee:ff")
    args = parser.parse_args()
    raise SystemExit(
        asyncio.run(run(args.address, args.ssid, args.password, args.bssid))
    )


if __name__ == "__main__":
    main()
