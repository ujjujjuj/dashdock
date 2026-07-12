# Agent handoff — espdisplay boot / memory / WiFi

**Date:** 2026-07-12  
**Board:** ESP32-S3 (N8R8: 8 MB flash partitioned, 8 MB octal PSRAM), serial `/dev/cu.usbmodem101`  
**Last verified flash:** release firmware boots reliably with all three apps, WiFi, DHCP, live weather HTTP, and the rewired 8 MiB PSRAM external heap.

Pass this doc to the next agent before continuing work.

---

## Project goal

Build a **scriptable 4× ILI9225 dashboard platform** on ESP32-S3:

- Each of 4 displays (176×220 RGB565) runs an independent **app** (not Rust): `manifest.json` + `ui.json` + `app.rhai`
- Rust is the stable platform: display drivers, Rhai VM, WiFi, BLE provisioning, **LAN hub client**, on-device admin HTTP (planned)
- **Target UX:** all 4 screens show live apps after boot (`apps/device.json`: weather + clock on displays 0–1)

See `AGENTS.md` for full architecture, app format, and phase plan.

**Immediate goals:** boot/memory/WiFi arc **completed**. LAN hub + admin portal **done** (2026-07-12).

## LAN hub & admin portal (2026-07-12)

Host services (dev machine on same WiFi, default `192.168.1.2:3847`):

| Service | Start | Role |
|---------|-------|------|
| Hub server | `./scripts/hub.sh` | ESP SSE (`/hub/events`), RPC (`/hub/rpc`), admin API |
| Admin UI | `./scripts/admin.sh` | Device list, `change_theme`, live SSE at `/admin/events` |

**ESP:** `hub.rs` (SSE + exp backoff reconnect to 60s), `hub_events.rs` (admin command processors). Main loop calls `poll_hub()`. Default theme **`neon`**; hub `change_theme` sets global override + RAM preference.

**Docs:** `docs/hub-and-admin.md`, `docs/authoring-hub-extensions.md`

**Rhai:** `ctx.rpc(method, version, params_json)` + `ctx.hub_connected()` with `"hub.rpc"` in manifest.

## Deterministic RAM routing implemented (2026-07-12)

- Display CS was rewired from GPIO35–38 to GPIO4–7, leaving octal-PSRAM GPIO33–37 exclusively reserved.
- PSRAM is initialized into a separate 8 MiB `EspHeap`. A 64 KiB full-pattern read/write smoke test passes before display setup.
- The global allocator is now strictly internal-only; it cannot spill arbitrary or atomic-backed objects into PSRAM. Large plain byte buffers use the RAII `PsramBuffer` type explicitly.
- The 77,440-byte full-screen buffer was replaced by a reusable 176×16 tile (5,632 bytes). Every UI is rendered and transmitted in 14 horizontal bands.
- The UI tile, DMA descriptors/buffers, viewport state, and 4,092-byte SPI staging storage no longer expose mutable statics. SPI writes remain deterministic and internal.
- HTTP receive scratch lives in PSRAM and is released after each request.
- All three apps precompile before WiFi using one shared engine. The weather deferral and `runtime_engine.expect` panic are gone; AST source metadata is cleared after compilation.
- WiFi partial-init failures stop in a controlled error state rather than incorrectly starting BLE.
- LLFF remains selected. `esp-alloc 0.9.0` TLSF hung during earlier external-allocation testing; the stable design uses LLFF for two isolated heaps.

Measured stable heap budget:

- global heap after static UI tile initialization: **232 KiB internal free**
- after all three app compiles: **116 KiB free**
- after WiFi init: **81 KiB free**
- after network activation: **68 KiB free**
- external PSRAM after network activation: **8 MiB free**
- normal boot and credential-free BLE provisioning boot both pass without panic

---

## Hardware & config

| Item | Value |
|------|--------|
| MCU | ESP32-S3 |
| PSRAM | 8 MB octal, isolated explicit-byte heap; GPIO33–37 reserved |
| Flash chip | 16 MB; 4 MiB factory slot is 56.98% used, storage at `0x410000` |
| WiFi (provisioned) | `Airtel_jai_shree_krishna` (stored in flash) |
| `device.json` | display 0 = `weather-bangalore`, 1 = `clock`, 2–3 = disabled |

**Display GPIOs:** SPI2 60 MHz, CS 4–7, DC 40, RST 39, MOSI 41, CLK 42.

---

## What works today (last good serial capture)

Boot sequence that **succeeds**:

1. Displays init + dark blank + early boot loader
2. Radio init
3. Pre-compile weather, analog clock, and digital clock
4. WiFi init + STA connection
5. Run `on_load` and tiled blit for displays 0–2
6. Activate DHCP/network stack
7. Sync time and fetch live Bangalore weather successfully

---

## Previous issues (historical; resolved)

### 1. Weather app lazy compile hangs (blocker for 3/3 screens)

- `weather-bangalore` is **skipped at pre-compile** (`screen_manager.rs`) so WiFi can init
- At `boot_paint_one`, `ensure_runtime()` calls `AppRuntime::from_id()` → `engine.compile()` on the **shared runtime engine** that already holds 2 ASTs + WiFi driver memory
- Serial stops at `loading app weather-bangalore`; internal free ~10 KiB, **PSRAM used = 0 B**
- **Root cause:** ~232 KiB internal DRAM is insufficient for 3× Rhai AST + 1× Rhai Engine (~71 KiB) + WiFi `malloc_internal` + 75 KiB DMA frame buffer. PSRAM is not absorbing Rhai allocations.

### 2. Cannot pre-compile all 3 apps then init WiFi

- Pre-compiling clock + analog + weather **before** WiFi works for Rhai (all 3 `compile ok` logged)
- **WiFi init then fails:** `esp_wifi_init_internal … error: 257` (`InternalError(NoMem)`)
- Region 0 internal pool ends with ~0–6 KiB free after 3 ASTs; WiFi driver needs contiguous internal DRAM

### 3. PSRAM not used for Rhai despite 8 MiB available

- Heap order in `main.rs` `init_heap()`: internal 160 KiB → reclaimed 72 KiB → PSRAM 8 MiB
- `alloc::vec![0u8; N]` for “pinning” internal went to **PSRAM**, not internal — ineffective
- `InternalPin` via `HEAP.alloc_caps(Internal, …)` works but 40–120 KiB pin either fails (not enough contiguous region-0) or blocks `Engine::new`
- Rhai has **`sync` feature removed** from `Cargo.toml` (PSRAM + atomics unsafe on ESP32-S3)

### 4. Memory budget is tight — order matters

| Must stay internal | Why |
|--------------------|-----|
| 75 KiB UI frame (`frame.rs` `alloc_caps(Internal)`) | SPI DMA cannot read PSRAM |
| WiFi driver (`malloc_internal`) | esp-radio requirement |
| Rhai `Engine::new` (~71 KiB) | Lands in reclaimed 72 KiB pool; hangs if pool fragmented/full |

| Can use PSRAM (in theory) | Rhai AST, compile temporaries, strings, HTTP bodies |

**Observed peak internal heap:** ~221 KiB used / 232 KiB total during boot with 2 apps + WiFi.

### 5. Minor / secondary

- **Resolved:** firmware now uses ~2.39 MiB / 4 MiB (56.98%).
- `InternalPin` helper exists in `alloc_policy.rs` but is not used in the working boot path
- `runtime_engine` kept from **last** pending app in pre-compile loop; with weather skipped, **clock** engine is retained (OK)

---

## Key learnings (do not re-discover the hard way)

### Build / link

- **Missing `build.rs`** caused linker failures (`__exception`, `_stack_start_cpu0`, interrupt vectors). Fix: `println!("cargo:rustc-link-arg-bins=-Tlinkall.x");` (same as sibling project `esp-tft-dma`)
- **`lto = "fat"` + `codegen-units = 1`** also broke linking; current `Cargo.toml` uses `lto = false`, `codegen-units = 16`
- Pin `esp-hal = "=1.0.0"` — 1.1.x breaks espflash per `AGENTS.md`

### PSRAM mode

- **Wrong PSRAM mode (quad vs octal) → boot crash** on N8R8 modules. Must be `octal` in `esp_config.yml` and `.cargo/config.toml`

### Frame buffer

- Frame buffer in PSRAM → **white/black screens** (DMA). The active 16-row tile and DMA storage are static internal memory.
- Static 77 KiB frame in BSS → **linker overflow** (`cannot move location counter backwards`)

### Boot sequencing

- Never put PSRAM in the global allocator. It now has a separate heap exposed only through `PsramBuffer`.
- **WiFi `set_config` inside critical section** → hang (fixed in `connect.rs` / `wifi.rs` — split config from `net_state_mut`)
- **Boot loader `tick()` blitting all 4 panels** wiped app screens → use `tick_masked()` + `loader_mask()`
- **Radio init before Rhai** is OK; **early boot loader paint before radio** prevents black screens if radio blocks

### Rhai / memory

- `Engine::new` is ~71 KiB and prefers **reclaimed internal pool** (72 KiB)
- **Second `Engine::new` while first AST alive** → hang (not slow — silent 30s+)
- **Fix that works:** one shared internal `Engine`, all three apps precompiled before WiFi, with tiled rendering preserving the WiFi reserve.
- **Single engine compiling 3 apps** before WiFi: compiles OK, WiFi init fails
- **WiFi first, then compile 3 apps:** WiFi OK, 3rd compile hangs
- **2 apps pre-compile + WiFi + lazy weather:** WiFi + 2 clocks OK, weather lazy compile hangs
- `engine.compile()` for app N while holding N−1 ASTs in same engine: works for 2 apps when memory allows; fails for weather as 3rd

### Rhai engine features

- Rhai remains internal; PSRAM is restricted to plain byte buffers because external-memory atomics are unsafe on ESP32-S3.

### WiFi / BLE fallback

- `wifi_inited` must reflect **actual** `init_wifi()` success (`main.rs` now returns `bool`)
- If WiFi fails → BLE provision path → **`prepare_for_ble()` must run** or `btdm_controller_init -4` panic
- Kickoff failed when WiFi manager never created (NoMem path)

### Failed approaches (do not retry blindly)

| Attempt | Result |
|---------|--------|
| PSRAM-first heap order | Radio or Engine init failure; black screens |
| `pin_internal_for_wifi()` with `alloc::vec!` | Vec went to PSRAM; 0 effect |
| `build.rs` + bincode/serde AST embed on device | `serde` pulls `std` on Xtensa; build failed |
| Static BSS frame | Linker overflow |
| Fat LTO release build | Linker failure |
| Second runtime `Engine::new` after WiFi with 2 ASTs resident | Hang at `Engine::new` |

---

## Current boot order (`main.rs`)

```
init internal global heap + isolated PSRAM byte heap
run 64 KiB PSRAM read/write test
init displays, blank dark, early loader tick
esp_rtos + esp_radio::init()
if stored WiFi creds:
  PrecompiledScreens::from_device_json()   # pre-compile all 3 apps
  init_wifi()
  ScreenManager from PrecompiledScreens
try_connect_sta()
BootMode::Apps:
  boot_paint_one loop (on_load + blit per screen)
  activate network stack
  finish_boot → tick loop
```

**Files touched in this arc:**

| File | Role |
|------|------|
| `build.rs` | **NEW** — linkall.x |
| `Cargo.toml` | LTO off; rhai without `sync` |
| `src/main.rs` | Boot order, `init_wifi` bool, `PrecompiledScreens` |
| `src/platform/screen_manager.rs` | all-app precompile and tiled repaint |
| `src/platform/alloc_policy.rs` | isolated PSRAM heap and `PsramBuffer` |
| `src/drivers/frame.rs` | runtime-exclusive static internal render tile |
| `src/drivers/spi_dma.rs` | static-cell DMA buffers and owned staging buffer |
| `src/platform/net/stack.rs` | PSRAM-backed HTTP receive scratch |
| `partitions.csv` | 4 MiB factory slot; storage moved to `0x410000` |
| `esp_config.yml` | octal PSRAM mode |

---

## Recommended next steps

### A. Use PSRAM for large plain-data workloads

- Allocate image assets, decompression workspaces, and upload staging with `PsramBuffer`.
- Keep Rhai ASTs/contexts, synchronization primitives, WiFi, DMA, and the render tile internal.
- Retain the boot smoke test so wiring or PSRAM timing regressions fail before app initialization.

### B. Add LittleFS without overlapping the expanded firmware

- The available unpartitioned range begins at `0x414000`; reserve OTA slots before finalizing the filesystem size.

---

## Build, flash, test loop

```bash
./scripts/build.sh --release
espflash flash --partition-table partitions.csv target/xtensa-esp32s3-none-elf/release/espdisplay
```

Serial capture (~15–20 s after reset):

```bash
# DTR reset + read 115200
python3 -c "
import serial, time
ser = serial.Serial('/dev/cu.usbmodem101', 115200, timeout=0.2)
ser.dtr = False; time.sleep(0.05); ser.dtr = True; time.sleep(0.05); ser.dtr = False
end = time.time() + 20
while time.time() < end:
    b = ser.read(4096)
    if b: print(b.decode('utf-8', errors='replace'), end='', flush=True)
"
```

**Success markers in log:**

- `wifi initialized` + `wifi connected to …`
- `rhai compile weather-bangalore ok` / `analog-clock ok` / `clock ok`
- `boot: display N blit app …`
- `all apps bootstrapped` / `network stack active`

**Failure markers:**

- Hang after `rhai: Engine::new` or `rhai compile …` with no `ok in X ms`
- `esp_wifi_init_internal … 257` / `wifi init failed`
- `btdm_controller_init returned -4` (BLE path without WiFi teardown)
- any global-heap total larger than 232 KiB (would indicate accidental PSRAM registration)

---

## Apps reference

| App | Display | Script size | Notes |
|-----|---------|-------------|-------|
| `weather-bangalore` | 0 | ~2.6 KB | Precompiled before WiFi; HTTP receive scratch uses PSRAM |
| `analog-clock` | 1 | ~898 B | Works |
| `clock` | 2 | ~1 KB | Works |
| `http-demo` | — | embedded only | Not in `device.json` |

Rhai lint: `./scripts/lint-rhai.sh` (runs before build).

---

## Heap layout reference

```
Global allocator (internal only):
  Region 0: internal 160 KiB  — Rhai, WiFi, normal Rust allocations
  Region 1: reclaimed 72 KiB — Rhai and WiFi reserve

Separate explicit allocator:
  PSRAM: 8192 KiB — plain `PsramBuffer` bytes only

Static internal storage:
  5.5 KiB UI tile + DMA descriptors/buffers + 4,092-byte staging buffer
```

**Do not** register PSRAM with the global allocator. **Do not** put DMA, Rhai, mutexes, or atomics in PSRAM.

---

## Related docs

- `AGENTS.md` — project architecture, phases, app format, hub + on-device admin plan
- `docs/hub-and-admin.md` — LAN hub server, admin portal, SSE, RPC
- `docs/authoring-hub-extensions.md` — add RPC methods & admin commands
- `docs/design-system.md` — UI theming (default `neon`)
- Prior chat transcript: agent transcript `acee4f26-2664-4524-b5e8-1928c7bb6788` (search: `rhai compile`, `wifi init`, `linkall`)

---

## One-line summary for next agent

**Boot stable:** WiFi + apps + HTTP work; PSRAM isolated; internal heap budget ~68 KiB after network. **Hub layer done:** ESP maintains SSE to Bun hub; admin web UI sends `change_theme` and sees live connect/disconnect. Extend via `docs/authoring-hub-extensions.md`. On-device app upload admin (Phase 3) still planned.
