#!/usr/bin/env python3
"""Shared BLE client helpers for espdisplay provisioning."""

from __future__ import annotations

import asyncio
import os
import sys
from typing import Optional

from bleak import BleakClient, BleakScanner

DEVICE_NAME = os.environ.get("ESPDISPLAY_BLE_NAME", "espdisplay")

SERVICE_UUID = "12345678-1234-5678-1234-56789abcdef0"
WIFI_SCAN_UUID = "12345678-1234-5678-1234-56789abcdef1"
WIFI_CONFIG_UUID = "12345678-1234-5678-1234-56789abcdef2"
NET_STATUS_UUID = "12345678-1234-5678-1234-56789abcdef3"

SCAN_TRIGGER = bytes([0x01])


def _device_name(device, adv) -> str | None:
    if device.name:
        return device.name
    if adv and adv.local_name:
        return adv.local_name
    return None


async def find_device(name: str = DEVICE_NAME, timeout: float = 15.0) -> str:
    print(f"Scanning for BLE device '{name}' (up to {timeout:.0f}s)...", file=sys.stderr)

    loop = asyncio.get_running_loop()
    found: asyncio.Future[str] = loop.create_future()

    def on_detect(device, adv) -> None:
        if found.done():
            return
        local = _device_name(device, adv)
        if local == name:
            found.set_result(device.address)

    scanner = BleakScanner(detection_callback=on_detect)
    await scanner.start()
    try:
        address = await asyncio.wait_for(found, timeout=timeout)
    except asyncio.TimeoutError as exc:
        raise SystemExit(f"device '{name}' not found") from exc
    finally:
        await scanner.stop()

    print(f"Found {name} at {address}", file=sys.stderr)
    return address


async def with_client(address: Optional[str], fn):
    addr = address or await find_device()
    async with BleakClient(addr, timeout=30.0) as client:
        if not client.is_connected:
            raise SystemExit("BLE connection failed")
        return await fn(client)


def decode_bytes(data: bytes | bytearray | None) -> str:
    if not data:
        return ""
    return bytes(data).split(b"\x00", 1)[0].decode("utf-8", errors="replace")
