# dashdock

ESP32-S3 firmware for a **4-screen dashboard dock** — four independent ILI9225 TFT panels (176×220 each) driven over shared SPI + DMA, with a **scriptable app platform** on top.

Each screen runs its own app. Apps are **not written in Rust** — they are bundles of `manifest.json`, `ui.json`, and `app.rhai`. Rust provides the stable platform: display drivers, UI renderer, Rhai VM, WiFi, BLE provisioning, and LAN hub integration.

## Features

- **4× ILI9225 displays** — per-panel chip select, tiled 16-row blit (~30 Hz capable across all four)
- **Declarative UI** — `ui.json` layouts with theme tokens, text/rect/panel widgets
- **Rhai scripting** — sandboxed `ctx` API for bindings, HTTP, and hub RPC
- **BLE WiFi provisioning** — device advertises as `dashdock`; host scripts scan APs and send credentials
- **LAN hub** — Bun + Hono server with SSE push, versioned RPC, and MongoDB-backed device config
- **Admin portal** — Vite + React web UI for live device management and theme control

## Hardware

| Signal | GPIO | Notes |
|--------|------|-------|
| SPI CLK | 42 | SPI2, 60 MHz |
| SPI MOSI | 41 | |
| DC / RS | 40 | Shared |
| RST | 39 | Shared — one pulse resets all panels |
| CS display 0–3 | 4–7 | One CS per panel |

- **MCU:** ESP32-S3 with 8 MiB octal PSRAM
- **Resolution:** 176 × 220 portrait, RGB565

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│  ESP32-S3 firmware (Rust)                                   │
│  4 screens × Rhai apps  ·  BLE provisioning  ·  hub client  │
└──────────────────────────────┬──────────────────────────────┘
                               │  WiFi LAN
                               ▼
┌─────────────────────────────────────────────────────────────┐
│  Hub server (Bun + Hono) — server/  @ :3847                 │
│  SSE events  ·  RPC  ·  admin API  ·  device config (Mongo) │
└──────────────────────────────┬──────────────────────────────┘
                               ▼
                    Admin portal (Vite) — admin/  @ :5173
```

**Network bootstrap:** before WiFi credentials exist, provision over BLE. After WiFi connects, the device joins the LAN hub and apps can use `ctx.http_get` and `ctx.rpc`.

## Prerequisites

| Tool | Purpose |
|------|---------|
| [esp-rs toolchain](https://esp-rs.github.io/book/) (`channel = "esp"`) | Firmware build & flash |
| [Bun](https://bun.sh) | Hub server and admin portal |
| Python 3 + `bleak` | BLE WiFi provisioning (`./scripts/ble/setup.sh`) |
| MongoDB (optional) | Persistent device config storage |

## Quick start

### 1. Build and flash firmware

```bash
./scripts/build.sh
./scripts/flash.sh
```

`build.sh` lints Rhai apps, regenerates logo assets when stale, and runs `cargo build`. `flash.sh` builds release and flashes via `espflash`.

### 2. Provision WiFi over BLE

```bash
./scripts/ble/setup.sh        # once: pip install bleak
./scripts/ble/provision.sh    # interactive scan + credential write
```

The device reboots into STA mode after credentials are saved. BLE stops once WiFi is active.

### 3. Start the LAN hub and admin UI

```bash
./scripts/hub.sh      # hub API on :3847
./scripts/admin.sh    # admin UI on :5173
```

By default the hub uses an in-memory MongoDB (configs reset on restart). For persistent storage:

```bash
./scripts/mongo.sh    # terminal 1
MONGODB_URI=mongodb://127.0.0.1:27017/espdisplay ./scripts/hub.sh   # terminal 2
```

Firmware expects the hub at **`192.168.1.2:3847`** on the same WiFi LAN. Update `server/src/config.ts` (`espHubHost`) and reflash if your dev machine uses a different IP.

## Apps

Bundled reference apps live in `apps/`:

| App | Description |
|-----|-------------|
| `clock` | Digital clock with theme-aware layout |
| `analog-clock` | Analog clock face |
| `weather-bangalore` | Weather via hub RPC |
| `http-demo` | Direct HTTP GET example |

Screen routing is configured in `apps/device.json` (embedded in firmware until LittleFS lands):

```json
{
  "timezone": "Asia/Kolkata",
  "screens": [
    { "display": 0, "app": "weather-bangalore", "rotation": "portrait", "config": { "label": "Bangalore Weather" } },
    { "display": 1, "app": "analog-clock", "rotation": "portrait", "config": { "label": "Analog Clock" } },
    { "display": 2, "app": "clock", "rotation": "portrait", "config": { "label": "Clock" } }
  ]
}
```

### Writing an app

Each app is a directory with three files:

```
apps/<id>/
├── manifest.json   # id, version, refresh_sec, allowed APIs
├── ui.json         # declarative layout + bindings
└── app.rhai        # on_load(ctx) and on_tick(ctx)
```

```bash
./scripts/lint-rhai.sh   # compile-check all app.rhai files
```

Rhai scripts set UI bindings via `ctx.set(key, value)`. Optional platform APIs (gated by `manifest.json`):

- `ctx.http_get(url)` — HTTP GET over WiFi
- `ctx.rpc(method, version, params_json)` — hub RPC
- `ctx.hub_connected()` — whether the SSE link is open

See [AGENTS.md](AGENTS.md) for the full `ctx` API reference and app authoring checklist.

## Scripts

| Script | Description |
|--------|-------------|
| `./scripts/build.sh` | Lint Rhai + build firmware |
| `./scripts/flash.sh` | Build release and flash to device |
| `./scripts/lint-rhai.sh` | Host-side Rhai compile + dry-run |
| `./scripts/hub.sh` | Start LAN hub server |
| `./scripts/admin.sh` | Start admin web portal |
| `./scripts/mongo.sh` | Start local MongoDB for persistent config |
| `./scripts/gen-assets.sh` | Regenerate embedded logo RGB565 asset |
| `./scripts/ble/provision.sh` | Interactive BLE WiFi setup |

## Project layout

```
src/           Rust firmware — drivers, platform, UI renderer, Rhai bridge
apps/          App bundles (manifest + ui.json + app.rhai)
server/        LAN hub (Bun + Hono + MongoDB)
admin/         Admin web portal (Vite + React)
scripts/       Build, flash, hub, BLE provisioning
docs/          Hub/admin reference, design system, extension authoring
tools/         Sprite generator, Rhai linter
```

## Documentation

| Doc | Contents |
|-----|----------|
| [docs/hub-and-admin.md](docs/hub-and-admin.md) | Hub SSE protocol, admin API, MongoDB config |
| [docs/authoring-hub-extensions.md](docs/authoring-hub-extensions.md) | Adding RPC methods and admin commands |
| [docs/design-system.md](docs/design-system.md) | Themes, typography, layout tokens for 176×220 |
| [AGENTS.md](AGENTS.md) | Full platform reference for contributors and agents |

## Status

| Done | Planned |
|------|---------|
| Display drivers, tiled rendering, Rhai runtime | LittleFS app storage on flash |
| BLE WiFi provisioning | On-device admin HTTP (app upload, config CRUD) |
| `ctx.http_get`, LAN hub SSE + RPC, admin portal | Firmware OTA, `image` widget |
