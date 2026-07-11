# espdisplay — Agent Guide

ESP32-S3 driving **4 independent ILI9225 TFT panels** (176×220 each). The **display driver layer is done**; the project is building a **scriptable app platform** on top.

## Project goal

Each screen runs an independent **app** (stocks, weather, clock, …). Apps are **not written in Rust** — they are bundles of `manifest.json` + `ui.json` + `app.rhai`, uploaded OTA via **admin HTTP endpoints**. Rust is the stable platform: drivers, renderer, Rhai VM, WiFi, admin API.

---

## What is done vs not done

| Done | In progress / planned |
|------|------------------------|
| 4× display init over shared SPI + DMA | LittleFS app storage partition |
| Per-display CS routing | Admin HTTP server (WiFi) |
| Fast full-frame blit (~30 Hz × 4) | App upload + config CRUD endpoints |
| `FrameBuffer` CPU-side RGB565 buffer | Firmware OTA (`POST /admin/firmware`) |
| Platform module skeleton | `image` widget + partial blit |
| `ui.json` renderer (text, rect) | |
| Rhai runtime + sandboxed `ctx` API | |
| Embedded clock demo on 4 screens | |
| **BLE WiFi provisioning** (scan, creds, status) | |
| **`ctx.http_get`** (smoltcp, manifest-gated) | |

---

## Hardware

| Signal | GPIO | Notes |
|--------|------|-------|
| SPI CLK | 42 | SPI2, 60 MHz |
| SPI MOSI | 41 | |
| DC / RS | 40 | Shared |
| RST | 39 | Shared — one pulse resets all panels |
| CS display 0 | 4 | |
| CS display 1 | 5 | |
| CS display 2 | 6 | |
| CS display 3 | 7 | |

- **MCU:** ESP32-S3
- **Resolution:** 176 × 220 (portrait), RGB565 big-endian on wire

---

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│  Platform firmware (Rust, esp-hal, no_std + alloc)          │
│  ┌──────────┐ ┌────────────┐ ┌─────────┐ ┌──────────────┐  │
│  │ Admin    │ │ ScreenMgr  │ │ UI      │ │ Rhai bridge  │  │
│  │ HTTP API │ │ ×4 screens │ │ renderer│ │ (app.rhai)   │  │
│  └────┬─────┘ └─────┬──────┘ └────┬────┘ └──────┬───────┘  │
│       │             │             │              │         │
│  ┌────┴─────┐       │             │              │         │
│  │ BLE prov │       │             │              │         │
│  │ (WiFi)   │       │             │              │         │
│  └────┬─────┘       │             │              │         │
│       ▼             ▼             ▼              ▼         │
│  flash creds   device.json    FrameBuffer    bindings     │
│  /apps/*                                        │         │
└──────────────────────────────────────────────────┼─────────┘
                                                   ▼
                                          4× Ili9225 blit
```

**OTA model:** day-to-day updates go through admin HTTP — upload app bundles and edit screen routing. Firmware reflash is rare.

**Network bootstrap:** before WiFi credentials exist, the device advertises as **`espdisplay`** over BLE. Use `scripts/ble/*.sh` to scan APs, send SSID/password, and read link status. Credentials persist in the `storage` flash partition. After WiFi is up, the LAN admin HTTP API (Phase 3) takes over for app/config management.

**Render loop (dashboard cadence, not 30 Hz demo):**

1. For each screen: if tick due → run `on_tick` in Rhai → update bindings.
2. If dirty → render `ui.json` + bindings into a shared 16-row tile → `blit_rows`, repeated from top to bottom.
3. Poll WiFi driver + smoltcp stack (`poll_stack`) for DHCP/DNS used by `ctx.http_get`.

---

## Source layout

```
src/
├── main.rs                     # HW init, heap, platform loop
├── drivers/                    # Display only — do not add GUI here
│   ├── frame.rs
│   ├── spi_dma.rs
│   └── ili9225/
├── platform/
│   ├── mod.rs
│   ├── config.rs               # device.json parse + validation
│   ├── screen_manager.rs       # 4 screen instances, tick + blit
│   ├── app_runtime.rs          # load bundle, compile Rhai, lifecycle
│   ├── rhai_bridge.rs          # sandboxed ctx API
│   ├── embedded.rs             # include_str! apps until LittleFS ready
│   ├── ble/                    # BLE GATT WiFi provisioning
│   │   ├── gatt.rs
│   │   └── protocol.rs
│   ├── net/                    # WiFi + smoltcp HTTP
│   │   ├── wifi.rs
│   │   ├── connect.rs
│   │   ├── stack.rs            # DHCP, DNS, blocking http_get
│   │   └── slot.rs
│   ├── storage/                # flash-backed WiFi credentials
│   │   ├── wifi_creds.rs
│   │   └── slot.rs
│   └── admin/                  # HTTP admin API (stubs → full impl)
│       ├── mod.rs
│       ├── auth.rs
│       ├── apps.rs
│       └── config.rs
└── ui/
    ├── mod.rs
    ├── descriptor.rs           # ui.json schema
    ├── renderer.rs             # widgets → FrameBuffer
    ├── color.rs
    └── font.rs

apps/                           # Reference bundles (also embedded in firmware for dev)
├── clock/
│   ├── manifest.json
│   ├── ui.json
│   └── app.rhai
├── http-demo/                  # ctx.http_get example (worldtimeapi.org)
│   ├── manifest.json
│   ├── ui.json
│   └── app.rhai
└── device.json                 # Example screen routing

tools/gen_sprites.py            # PNG → RGB565 .bin assets
tools/rhai-lint/                # Host-side Rhai compile checker
scripts/build.sh
scripts/flash.sh
scripts/lint-rhai.sh            # Check all apps/*/app.rhai (also runs in build.sh)
scripts/ble/                  # BLE provisioning CLI
  setup.sh                    # pip install bleak
  provision.sh                # interactive: status → scan → credentials
  provision.py
  ble_common.py
  requirements.txt
```

---

## Flash partitions

Custom layout in `partitions.csv` (flashed via `espflash.toml`):

```
┌────────────────────────────┐
│ bootloader + partition tbl │
├────────────────────────────┤
│ nvs + phy_init             │
├────────────────────────────┤
│ factory app (4 MiB)        │  firmware
├────────────────────────────┤
│ storage (16 KiB, 0x82)     │  WiFi credentials blob
└────────────────────────────┘
```

The release image currently uses about 2.39 MiB (57%) of the 4 MiB factory slot.
The unpartitioned space from `0x414000` can later provide up to ~11.9 MiB of LittleFS.

Target (later) — LittleFS for apps/config:
│   /device.json             │  screen routing
│   /apps/<id>/manifest.json │
│   /apps/<id>/ui.json       │
│   /apps/<id>/app.rhai      │
│   /apps/<id>/assets/*.bin  │
└────────────────────────────┘
```

Until LittleFS is wired, apps ship via `include_str!` in `platform/embedded.rs`.

---

## App bundle format

Each app lives at `/apps/<id>/` (or embedded equivalent):

### `manifest.json`

```json
{
  "id": "clock",
  "version": "1.0.0",
  "name": "Clock",
  "refresh_sec": 1,
  "apis": []
}
```

| Field | Purpose |
|-------|---------|
| `id` | Directory name, referenced in `device.json` |
| `version` | Semver for admin listing |
| `refresh_sec` | Minimum seconds between `on_tick` calls |
| `apis` | Allowed platform APIs: `http.get`, `storage.kv` (enforced later) |

### `ui.json` — declarative layout (no code)

```json
{
  "background": "#0a0a12",
  "widgets": [
    { "type": "text", "id": "title", "x": 8, "y": 8, "font": "bold12", "bind": "title" },
    { "type": "text", "id": "time", "x": 8, "y": 40, "font": "mono20", "bind": "time", "color_bind": "time_color" },
    { "type": "rect", "x": 0, "y": 210, "w": 176, "h": 6, "color_bind": "accent" }
  ]
}
```

**Widget types (v1):** `text`, `rect`. **Planned:** `image`, `line`, `bar`.

**Binding fields:** `bind` (text content), `color_bind` (hex color string). Rhai sets these via `ctx.set(key, value)`.

### `app.rhai` — behavior

```rust
fn on_load(ctx) {
    ctx.set("title", "Clock");
    ctx.set("accent", "#3366ff");
}

fn on_tick(ctx) {
    let secs = ctx.elapsed_secs();
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;

    ctx.set("time", "#{h}:{m:02}:{s:02}");
    ctx.set("time_color", "#eeeeee");
}
```

**Required functions:** `on_load(ctx)`, `on_tick(ctx)`.

**Sandboxed `ctx` API:**

| Method | Description |
|--------|-------------|
| `ctx.set(key, value)` | Set UI binding (string, int, or `"#RRGGBB"` color) |
| `ctx.get(key)` | Read binding |
| `ctx.config(key)` | Per-screen config from `device.json` |
| `ctx.elapsed_secs()` | **Local time** as seconds since midnight (0–86399), synced from worldtimeapi.org at boot when WiFi is up; falls back to boot uptime if sync fails |
| `ctx.log(msg)` | Serial log |
| `ctx.http_get(url)` | HTTP GET (`http://` only). Returns map `{ status, body, error? }`. On success, `error` key is absent (use `resp["error"] != ()`). Requires `"http.get"` in manifest `apis`. Blocking, 10s timeout, body capped at 2048 bytes. |

**`ctx.http_get` response map:**

| Key | Type | Description |
|-----|------|-------------|
| `status` | int | HTTP status code (0 on transport error) |
| `body` | string | Response body after headers (truncated to 2048 bytes) |
| `error` | string | Empty on success; otherwise a short error message |

Rhai example:

```rust
let resp = ctx.http_get("http://worldtimeapi.org/api/ip");
if resp["error"] != () {
    ctx.set("msg", `${resp["error"]}`);
} else {
    ctx.set("msg", `HTTP ${resp["status"]}`);
}
```

Network stack (`platform/net/stack.rs`): after WiFi STA connects, `activate()` hands the `WifiDevice` to smoltcp for DHCP. The main loop calls `poll_stack()` alongside `poll_wifi()`. `http_get` is blocking — it runs DHCP wait, DNS resolve, and a single TCP fetch on the executor thread; keep `refresh_sec` ≥ 30 for network apps.

Rhai engine limits: max operations, no `eval`, no modules, no floats (`only_i32` + string formatting in script).

---

## `device.json` — screen routing

```json
{
  "timezone": "Asia/Kolkata",
  "screens": [
    { "display": 0, "app": "clock", "config": { "label": "Screen 0" } },
    { "display": 1, "app": "clock", "config": { "label": "Screen 1" } },
    { "display": 2, "app": "clock", "config": { "label": "Screen 2" } },
    { "display": 3, "app": "clock", "config": { "label": "Screen 3" } }
  ]
}
```

- `timezone`: IANA name for wall-clock sync via `http://worldtimeapi.org/api/timezone/{timezone}` (default `Asia/Kolkata`).

- `display`: 0–3, maps to CS GPIO 4–7.
- `app`: bundle id under `/apps/`.
- `config`: passed to Rhai via `ctx.config(key)` — same app id can run on multiple screens with different config.

---

## BLE WiFi provisioning (Phase 2a — done)

Device advertises as **`espdisplay`**. GATT service `12345678-1234-5678-1234-56789abcdef0`:

| Characteristic UUID | Access | Action |
|---------------------|--------|--------|
| `...def1` wifi_scan | write `0x01`, then read | Triggers scan; read returns `{"aps":[{"ssid","bssid","rssi","auth"},...]}` |
| `...def2` wifi_config | write JSON | `{"ssid":"...","password":"...","bssid":"aa:bb:..."}` (bssid optional) |
| `...def3` net_status | read | `{"state":"disconnected\|connecting\|connected\|failed","ssid","ip","rssi","error"}` |

### Host scripts

```bash
./scripts/ble/setup.sh       # once: pip install bleak
./scripts/ble/provision.sh   # interactive WiFi setup
```

**Flash vs runtime for WiFi:** credentials are **saved to flash** (`storage` partition). `net_status` over BLE reads **live RAM state** (not flash) — typically `disconnected` during provisioning; after credentials are sent the device reboots into STA mode and **BLE stops** (no status over BLE until re-provisioned).

### Gotchas (BLE / WiFi)

- Enable `esp-radio` feature **`coex`** for simultaneous BLE + WiFi scan.
- Call `esp_radio::wifi::new` **outside** `critical_section::with` — init inside a critical section returns `Unsupported`.
- WiFi scan uses **`scan_with_config_async`** so the BLE executor keeps running (blocking scan starves TrouBLE).
- Set **`ModeConfig::Client`** before `controller.start()` or scan returns `UnknownWifiMode`.
- BLE advertisement payload is split: service UUID in `adv_data`, device name in `scan_data` (31-byte limit).
- GATT `wifi_scan` read buffer is 1024 bytes; **macOS BLE reads ~750 bytes max** — firmware caps JSON at 680 bytes (top APs by RSSI, no `auth` field).

---

## Admin HTTP API

LAN-only admin server. All `/admin/*` routes require `Authorization: Bearer <token>`.

### Apps

| Method | Path | Action |
|--------|------|--------|
| `GET` | `/admin/apps` | List installed apps + versions |
| `GET` | `/admin/apps/{id}` | App manifest + file list |
| `POST` | `/admin/apps/{id}` | Upload zip bundle → validate → install |
| `DELETE` | `/admin/apps/{id}` | Remove (fails if referenced in config) |
| `POST` | `/admin/apps/{id}/validate` | Validate without installing |

Upload flow: extract to staging → compile Rhai → parse ui.json → atomic rename → reload affected screens.

### Config

| Method | Path | Action |
|--------|------|--------|
| `GET` | `/admin/config` | Current `device.json` |
| `PUT` | `/admin/config` | Replace full config, hot-reload |
| `PATCH` | `/admin/screens/{0-3}` | Change one screen's app + config |

### Ops

| Method | Path | Action |
|--------|------|--------|
| `GET` | `/admin/status` | WiFi, heap, per-screen state, last errors |
| `POST` | `/admin/reload` | Reload all screens from disk |
| `POST` | `/admin/reboot` | Reboot |
| `POST` | `/admin/firmware` | **Planned** — firmware OTA |

---

## Display driver API (unchanged — use as-is)

### Boot / init (once in `main`)

```rust
let (dma_tx_buf, dma_rx_buf) = make_dma_buffers!();
let shared = SharedSpiBus::new(spi_bus, dc, rst);
let mut displays = [ /* Ili9225 per CS pin */ ];
displays[0].reset(&mut delay);
for d in displays.iter_mut() { d.init_registers(&mut delay); }
```

### Drawing (every frame)

```rust
screen_manager.tick_and_render(&mut displays, &mut frame);
// internally: Rhai on_tick → render/blit 16-row bands per dirty screen
```

| Constant | Value |
|----------|-------|
| `FRAME_WIDTH` | 176 |
| `FRAME_HEIGHT` | 220 |
| `TILE_HEIGHT` | 16 |
| `TILE_BYTES` | 5,632 |

Pixel format: 2 bytes RGB565 big-endian. Tile-local offset: `(local_y * FRAME_WIDTH + x) * 2`.

---

## Implementation phases

| Phase | Deliverable | Status |
|-------|-------------|--------|
| **1** | Platform skeleton, ui renderer, Rhai runtime, embedded clock on 4 screens | **Done** |
| **2a** | BLE WiFi provisioning + flash credential storage + host scripts | **Done** |
| **2** | LittleFS partition + load apps/config from flash | Planned |
| **3** | WiFi STA + admin HTTP (config CRUD, app upload) | Planned |
| **4** | `ctx.http_get` + real network data in apps | **Done** (`apps/http-demo`) |
| **5** | Firmware OTA, `image` widget, partial blit | Planned |

---

## Writing a new app (agent checklist)

1. Create `apps/<id>/manifest.json`, `ui.json`, `app.rhai`.
2. Implement `on_load` and `on_tick`; use only documented `ctx` methods.
3. Run `./scripts/lint-rhai.sh` — catches Rhai syntax errors before flash.
4. If the app uses network data, add `"apis": ["http.get"]` to `manifest.json`.
5. Bind all dynamic UI through `ctx.set` → `ui.json` `bind` / `color_bind`.
6. Optional assets: `tools/gen_sprites.py` → `assets/*.bin` (when `image` widget exists).
7. Test via `POST /admin/apps/<id>/validate` (when admin API is live).
8. Assign to a screen: `PATCH /admin/screens/0` with `{ "app": "<id>", "config": {...} }`.
9. Do **not** modify Rust unless adding a new platform API or widget type.

---

## Build & flash

```bash
./scripts/lint-rhai.sh          # Rhai only (fast, runs on host)
./scripts/build.sh              # lint + firmware build
./scripts/flash.sh
```

Requires esp-rs toolchain (`rust-toolchain.toml` → `channel = "esp"`).

### Dependencies (platform)

- `esp-radio` / `esp-rtos` / `esp-alloc` — WiFi + BLE (requires `unstable` on esp-hal)
- `trouble-host` — BLE GATT server
- `esp-storage` — flash-backed WiFi credentials
- `rhai` — `no_std`, `only_i32`, `no_float`, `no_module`
- `serde` / `serde_json` — parse ui.json, device.json, manifest, BLE JSON
- `.cargo/config.toml` — `build-std = ["core", "alloc"]`
- `partitions.csv` + `espflash.toml` — custom `storage` partition

### Gotchas

- Pin `esp-hal = "=1.0.0"` — 1.1.x breaks espflash.
- Pin `esp-radio = "0.17.0"` / `esp-rtos = "0.2.0"` — matched to esp-hal 1.0.
- Do **not** enable `embassy-executor/arch-spin` when using `esp-rtos/embassy` (duplicate `__pender`).
- Internal heap is 160 KiB normal + 72 KiB reclaimed. Rhai, WiFi/radio, DMA, and rendering use this heap.
- There is no full-screen CPU framebuffer. Rendering uses one 176×16 RGB565 tile (5.5 KiB), then sends each band through a 4092-byte internal DMA staging buffer.
- The 8 MiB octal PSRAM uses a separate `EspHeap`. Display CS was rewired to GPIO4–7; GPIO33–37 are reserved exclusively for PSRAM and must never be configured.
- Rust's global allocator contains internal memory only, so allocation pressure can never silently spill atomic-backed objects into PSRAM. Use `PsramBuffer` for large plain byte buffers.
- Keep `ESP_ALLOC_CONFIG_HEAP_ALGORITHM=LLFF` in `.cargo/config.toml`; hardware tests found `esp-alloc 0.9.0` TLSF hangs on large external allocations. Tiled rendering leaves enough internal reserve without PSRAM.
- The UI tile and DMA buffers are static internal storage with runtime-exclusive access; HTTP receive scratch is an explicit `PsramBuffer`.
- Stable measured allocator budget: 116 KiB internal free after compiling all three apps, 81 KiB after WiFi init, 68 KiB after network activation, and 8 MiB external free. A 64 KiB PSRAM read/write test passes at every boot.
- Never call `wifi::new` inside `critical_section::with`.
- One shared 16-row `FrameBuffer` tile; render and blit screens sequentially to save RAM.
- Keep `drivers/` thin — no GUI primitives in ili9225/.
- **Rhai scripts:** no `let mut`, no floats, integers are `i32`. String `.parse()` is **not** available — use `parse_int("42")` (registered in the engine). Run `./scripts/lint-rhai.sh` before flash — compiles **and dry-runs** `on_load`/`on_tick` with mock `ctx`.

---

## Performance

- SPI 60 MHz, ~33 full 4-screen cycles/sec measured in rainbow demo.
- Dashboard target: 1 Hz per screen — well within budget.
- Throttle via `manifest.refresh_sec`; don't run `on_tick` every loop iteration.

---

## Lineage

Display stack ported from `../esp-tft-dma`. Platform layer: Rhai scripting + admin OTA architecture added 2026.
