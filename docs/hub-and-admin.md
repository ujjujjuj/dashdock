# LAN hub server & admin portal

The **hub** is a Bun + TypeScript service on your dev machine. ESP32 boards maintain a persistent **SSE** connection to it; the **admin webapp** sends commands and sees live device connect/disconnect.

Default hub host baked into firmware: **`192.168.1.2:3847`** (`server/src/config.ts` → `espHubHost`). Same WiFi LAN required.

## Quick start

```bash
./scripts/hub.sh      # hub API on :3847 (in-memory MongoDB if MONGODB_URI unset)
./scripts/admin.sh    # admin UI on :5173 (proxies /admin → hub)
```

### MongoDB (device config storage)

Per-device screen routing, theme, and timezone are stored in MongoDB collection `device_configs`.

| Mode | How |
|------|-----|
| **Default (dev)** | `./scripts/hub.sh` — hub auto-starts **in-memory** MongoDB; configs reset when hub restarts |
| **Persistent local** | Terminal 1: `./scripts/mongo.sh` · Terminal 2: `MONGODB_URI=mongodb://127.0.0.1:27017/espdisplay ./scripts/hub.sh` |

```bash
# Inspect stored device configs
mongosh mongodb://127.0.0.1:27017/espdisplay --eval 'db.device_configs.find().pretty()'

# Update a device config (also pushes set_config if device is online)
curl -X PUT http://127.0.0.1:3847/admin/devices/<device-id>/config \
  -H 'Content-Type: application/json' \
  -d '{"name":"kitchen","theme":"hearth","timezone":"Asia/Kolkata","screens":[{"display":0,"app":"clock","rotation":"portrait","config":{"label":"Clock"}}]}'
```

On every ESP SSE connect the hub sends `set_config` as the **first** event (full config from MongoDB), then `client_connect`.

After flash + WiFi, a board appears in the admin UI as **`test-board`** (default display name) until renamed.

---

## Architecture

```
┌──────────────────┐     SSE /hub/events      ┌─────────────────────────┐
│  ESP32-S3        │◄────────────────────────►│  Hub server (Bun+Hono) │
│  hub.rs          │     POST /hub/rpc        │  server/                 │
│  hub_events.rs   │                          └───────────┬─────────────┘
└──────────────────┘                                      │
                                                          │ SSE /admin/events
                                                          ▼
                                              ┌─────────────────────────┐
                                              │  Admin portal (Vite+React) │
                                              │  admin/                    │
                                              └─────────────────────────┘
```

**Two channels:**

| Channel | Direction | Purpose |
|---------|-----------|---------|
| ESP SSE | Server → device (push), device holds connection | Admin commands, future OTA/events |
| Hub RPC | Device → server (HTTP POST, blocking) | App data fetch (`get_weather`, etc.) |
| Admin SSE | Server → browser | Live device list, theme updates |

No application-level pings — disconnect is detected via TCP/socket close on both sides.

---

## Hub HTTP API

Base: `http://<host>:3847`

### Health & discovery

| Method | Path | Description |
|--------|------|-------------|
| `GET` | `/health` | `{ ok, hub, clients }` |
| `GET` | `/hub/methods` | Registered RPC methods + versions |
| `GET` | `/hub/clients` | Raw connected client list |

### ESP SSE (persistent)

`GET /hub/events?client_id=<mac>&pin=<major?>`

- `client_id`: device MAC as `aa:bb:cc:dd:ee:ff` (from firmware `device_id()`)
- `pin` (optional): major-version pin for RPC resolution (e.g. `1` → only `1.x.x` handlers)

First message on connect:

```json
{
  "v": 1,
  "event": "client_connect",
  "ts": 1730000000000,
  "client_id": "aa:bb:cc:dd:ee:ff",
  "session": 1,
  "replaced": false,
  "name": "test-board",
  "theme": "neon",
  "pin": null,
  "connected_at": 1730000000000
}
```

Server pushes admin events to the device (see [Admin events](#admin-events-esp)).

### Hub RPC (device-initiated)

`POST /hub/rpc`

```json
{
  "method": "get_weather",
  "client_id": "aa:bb:cc:dd:ee:ff",
  "version": "0.0.1",
  "params": { "city": "bangalore" }
}
```

| Field | Default | Notes |
|-------|---------|-------|
| `version` | `0.0.1` if omitted | Requested handler version |
| SSE `pin` | none (latest) | Filters handlers to one major line |

Response:

```json
{ "ok": true, "version": "0.0.1", "result": { ... } }
```

**Built-in RPC methods (v0.0.1):** `ping`, `get_weather`, `get_theme`, `set_theme`, `list_themes`

`set_theme` RPC delegates to the same `change_theme` admin pipeline as the web UI.

### Admin REST + SSE

| Method | Path | Description |
|--------|------|-------------|
| `GET` | `/admin/devices` | Snapshot of online devices |
| `GET` | `/admin/events` | **SSE** — live updates (see below) |
| `GET` | `/admin/commands` | `{ commands, themes }` |
| `POST` | `/admin/command` | Send admin command to one device |
| `PATCH` | `/admin/devices/:clientId` | Rename device (`{ "name": "..." }`) |

**Hub SSE protocol v1** — all server→client events share `{ v: 1, event, ts, ... }`. Discriminate on `event`.

**Admin SSE events** (JSON in `data:`):

| `event` | Key fields | When |
|---------|------------|------|
| `clients_snapshot` | `clients: [...]` | On browser connect; also after ESP reconnect |
| `client_connect` | `client_id`, `session`, `replaced`, `name`, `theme`, `pin`, `connected_at` | ESP SSE opens |
| `client_disconnect` | `client_id`, `session` | ESP SSE closes |
| `client_update` | same as connect (minus `replaced`) | Theme change, rename, command result |

**ESP SSE events** (same protocol):

| `event` | Key fields | When |
|---------|------------|------|
| `client_connect` | `client_id`, `session`, `replaced`, `name`, `theme`, `pin`, `connected_at` | First message on SSE open |
| `admin_command` | `client_id`, `command`, `params` | Admin UI or RPC pushes a command |

---

## Admin events (ESP)

Pushed over ESP SSE as:

```json
{
  "v": 1,
  "event": "admin_command",
  "ts": 1730000000000,
  "client_id": "aa:bb:cc:dd:ee:ff",
  "command": "change_theme",
  "params": { "theme": "neon" }
}
```

On connect the ESP receives:

```json
{
  "v": 1,
  "event": "client_connect",
  "ts": 1730000000000,
  "client_id": "aa:bb:cc:dd:ee:ff",
  "session": 2,
  "replaced": true,
  "name": "test-board",
  "theme": "neon",
  "pin": null,
  "connected_at": 1730000000000
}
```

Firmware entry: `src/platform/net/hub_events.rs` → `dispatch()` → per-event processors with side effects.

| Event / command | Side effects today |
|-----------------|-------------------|
| `client_connect` | Sync theme from hub metadata; log session |
| `admin_command` / `change_theme` | `Theme::set_global_theme`, `Theme::remember_preference` (RAM; flash KV later), all screens redraw |

---

## ESP firmware hub client

| File | Role |
|------|------|
| `src/platform/net/hub.rs` | SSE connect, exponential backoff reconnect (1s → 60s max), `hub_rpc()` |
| `src/platform/net/hub_events.rs` | Admin event processors |
| `src/platform/net/stack.rs` | `http_post`, persistent hub TCP socket, `hub_socket_open()` |
| `src/ui/theme.rs` | Global theme override from hub |

Main loop (`main.rs`): `poll_wifi()` → `poll_stack()` → **`poll_hub()`** → `tick_once()`.

### Rhai API (manifest-gated)

Add `"hub.rpc"` to `manifest.json` `apis`:

| Method | Description |
|--------|-------------|
| `ctx.hub_connected()` | `true` if SSE socket is open |
| `ctx.rpc(method, version, params_json)` | Blocking RPC. `version` `""` → server default `0.0.1`. Returns `{ ok, body, error? }` — `body` is JSON result string |

```rust
let resp = ctx.rpc("get_weather", "", "{\"city\":\"bangalore\"}");
if resp["ok"] {
    ctx.set("wx", resp["body"]);
}
```

`ctx.http_get` remains separate (`"http.get"` in manifest) for direct internet fetches.

---

## Admin webapp

`admin/` — Vite 7, React 19, React Router 8, Tailwind 4, shadcn-style components (Radix).

Routes:

| Path | Page |
|------|------|
| `/` | Tabs: **Active connections** (live SSE theme control) · **All devices** (MongoDB registry) |
| `/devices/:clientId` | Device detail — stored config, connection log, delete |

- Subscribes to `GET /admin/events` via `EventSource` (shared context across routes)
- **Active** tab: online devices only; disconnect removes card
- **All devices** tab: every registered device; connect/disconnect updates online badge in place
- Device detail: `GET /admin/devices/:id`, live log via `device_log` SSE events, `DELETE` removes from MongoDB

### Admin REST (registry)

| Method | Path | Description |
|--------|------|-------------|
| `GET` | `/admin/registry` | All devices from MongoDB + online status |
| `GET` | `/admin/devices/:clientId` | Config + connection logs |
| `DELETE` | `/admin/devices/:clientId` | Remove device config and logs |

Additional SSE events (admin UI): `registry_snapshot`, `registry_update`, `device_log`


---

## On-device firmware admin API (separate, planned)

`src/platform/admin/` — future **on-device** HTTP for app upload / `device.json` CRUD (Phase 3 in `AGENTS.md`). Not the same as the LAN hub admin portal.

---

## See also

- [Authoring RPC methods & admin commands](./authoring-hub-extensions.md)
- `AGENTS.md` — project-wide agent guide
