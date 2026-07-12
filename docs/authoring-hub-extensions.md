# Authoring hub RPC methods & admin commands

Checklist for extending the LAN hub pipeline: **server handler → (optional) Rhai `ctx.rpc` → (optional) SSE admin command → ESP event processor**.

---

## 1. Add a versioned RPC method (server only)

RPC is for **device-initiated** requests (ESP calls the server). Good for: weather, stocks, shared backend logic.

### Steps

1. **Create handler** — `server/src/rpc/functions/<name>.ts`:

```typescript
import type { RpcFunction } from "../versions";

export const getStock: RpcFunction = {
  name: "get_stock",
  version: "0.0.1",
  async handler(ctx, params) {
    const symbol = String(params.symbol ?? "AAPL");
    return { symbol, price: 123.45, source: "hub" };
  },
};
```

2. **Export** from `server/src/rpc/functions/index.ts`.

3. **Registry** auto-loads on import — no manual register call.

4. **Test:**

```bash
curl -X POST http://127.0.0.1:3847/hub/rpc \
  -H 'Content-Type: application/json' \
  -d '{"method":"get_stock","client_id":"test","params":{"symbol":"TSLA"}}'
```

### Versioning rules (`server/src/rpc/versions.ts`)

| Rule | Behavior |
|------|----------|
| `version` omitted in RPC body | Treated as **`0.0.1`** |
| No SSE `pin` on connect | Use **latest** registered version for that method |
| SSE `?pin=1` | Only handlers with **major = 1**; pick highest compatible ≥ requested |
| New backward-compatible behavior | Bump patch/minor (`0.0.2`, `0.1.0`) |
| Breaking change | New major (`1.0.0`) |

Register multiple versions by exporting separate `RpcFunction` entries with the same `name` and different `version` strings.

### Call from Rhai (optional)

1. Add `"hub.rpc"` to app `manifest.json` `apis`.
2. In `app.rhai`:

```rust
let resp = ctx.rpc("get_stock", "", "{\"symbol\":\"TSLA\"}");
```

3. Update `tools/rhai-lint` mock if you add new manifest checks (already mocks `rpc`).

No firmware Rust changes needed for RPC-only methods.

---

## 2. Add an admin command (server push → ESP side effect)

Admin commands are **operator-initiated** (admin UI or `POST /admin/command`). Delivered over the existing ESP SSE link.

### Steps — server

1. **Implement command** in `server/src/admin/commands.ts`:

```typescript
export type AdminCommand = "change_theme" | "reboot";  // extend union

// inside dispatchAdminCommand:
case "reboot": {
  const delivered = await pushToClient(
    clientId,
    adminCommandEvent(clientId, "reboot", {}),
  );
  if (!delivered) throw new Error("device offline");
  return { client_id: clientId };
}
```

2. Add to `ADMIN_COMMANDS` array (exposes in `GET /admin/commands`).

3. **Broadcast UI update** — `dispatchAdminCommand` callers in `admin/routes.ts` already call `notifyDeviceUpdated` after success; add more notify helpers in `admin/broadcast.ts` if needed.

4. **Admin UI** (optional) — add control in `admin/src/App.tsx` or a new component; call `POST /admin/command`.

### Steps — ESP firmware

1. **Add processor** in `src/platform/net/hub_events.rs`:

```rust
fn handle_admin_command(data: &str) {
    let command = json_string(data, "command").unwrap_or_default();
    match command.as_str() {
        "change_theme" => { ... }
        "reboot" => {
            log::warn!("hub: admin reboot requested");
            // esp_hal::system::software_reset() or schedule in main loop
        }
        other => log::warn!("hub: unknown admin command {}", other),
    }
}
```

2. Keep side effects **idempotent** where possible; log unknown commands.

3. For flash/storage effects, add helpers in `platform/storage/` and call from the processor (theme uses `Theme::remember_preference` today — RAM only).

4. Rebuild firmware: `./scripts/build.sh && ./scripts/flash.sh`

### Admin command envelope (contract)

```json
{
  "v": 1,
  "event": "admin_command",
  "ts": 1730000000000,
  "client_id": "aa:bb:cc:dd:ee:ff",
  "command": "<snake_case_name>",
  "params": { }
}
```

All hub SSE messages use the v1 envelope (`v`, `event`, `ts`, …). See `server/src/events.ts`.

---

## 3. Expose RPC as admin action (optional)

If operators should trigger the same logic as an RPC method from the web UI **without** the ESP initiating HTTP:

- Either call `dispatchAdminCommand` with a new admin command that mirrors the RPC behavior on-device, **or**
- Have the admin route call the RPC handler directly and push results via a new SSE event type (not implemented yet — prefer admin commands for device-side effects).

`set_theme` RPC already wraps `dispatchAdminCommand("change_theme", ...)`.

---

## 4. File map

```
server/
├── src/
│   ├── index.ts              # /hub/events, /hub/rpc
│   ├── clients.ts            # connected ESP sessions
│   ├── config.ts             # port, espHubHost
│   ├── admin/
│   │   ├── routes.ts         # /admin/* REST + /admin/events SSE
│   │   ├── commands.ts       # dispatchAdminCommand
│   │   └── broadcast.ts      # push to admin browsers
│   └── rpc/
│       ├── registry.ts
│       ├── versions.ts
│       └── functions/        # one file per RPC method

admin/                        # Vite admin portal
src/platform/net/
├── hub.rs                    # SSE client, reconnect, hub_rpc
└── hub_events.rs             # admin event processors
```

---

## 5. Testing matrix

| Change | Test |
|--------|------|
| RPC only | `curl POST /hub/rpc` + optional Rhai `ctx.rpc` |
| Admin command | Admin UI or `curl POST /admin/command` + serial log on ESP |
| Disconnect | Kill hub → device disappears from admin within socket-close window; ESP backoff reconnect logs |
| Theme | `change_theme` → all 4 screens redraw with global override |

---

## 6. Default theme

Platform default theme is **`neon`** (`Theme::DEFAULT`, `ui.json` default, hub `DEFAULT_THEME`). Hub `change_theme` overrides all screens until reboot (preference remembered in RAM).
