import { Hono } from "hono";
import { cors } from "hono/cors";
import { streamSSE } from "hono/streaming";

import { connectDb, appendDeviceLog } from "./db";
import {
  getClient,
  getClientMeta,
  listClients,
  registerClient,
  setClientTheme,
  setDeviceName,
  unregisterClient,
} from "./clients";
import { clientConnectEvent, encodeEvent } from "./events";
import { adminRoutes } from "./admin/routes";
import { pushSetConfig } from "./admin/commands";
import { getDeviceConfig } from "./db";
import {
  notifyDeviceConnected,
  notifyDeviceDisconnected,
  notifyDeviceLog,
  notifySnapshot,
} from "./admin/broadcast";
import { CONFIG } from "./config";
import { listMethods, resolve } from "./rpc/registry";

const app = new Hono();

app.use("*", cors());

app.get("/health", (c) =>
  c.json({ ok: true, hub: "dashdock", clients: listClients().length }),
);

app.get("/hub/methods", (c) => c.json({ methods: listMethods() }));

app.get("/hub/clients", (c) => c.json({ clients: listClients() }));

app.route("/admin", adminRoutes);

/** Persistent SSE channel — one stream per ESP client. */
app.get("/hub/events", (c) => {
  const clientId = c.req.query("client_id");
  const pin = c.req.query("pin") ?? null;
  if (!clientId) return c.text("client_id required", 400);

  return streamSSE(c, async (stream) => {
    // Load persisted theme/name before registering the SSE session.
    const stored = await getDeviceConfig(clientId);
    setClientTheme(clientId, stored.theme);
    setDeviceName(clientId, stored.name);

    const { session, replaced } = registerClient(clientId, stream, pin);
    if (replaced) {
      console.log(`[sse] reconnect ${clientId} session=${session}`);
    } else {
      console.log(`[sse] connect ${clientId} session=${session} pin=${pin ?? "latest"}`);
    }

    const { delivered } = await pushSetConfig(clientId);
    if (!delivered) {
      console.warn(`[sse] set_config not delivered to ${clientId}`);
    }

    const meta = getClientMeta(clientId);
    if (meta) {
      await stream.writeSSE({
        data: encodeEvent(clientConnectEvent(meta, replaced)),
      });
    }

    await notifyDeviceConnected(clientId, replaced);
    await appendDeviceLog({
      client_id: clientId,
      kind: "connect",
      session,
      ts: Date.now(),
      replaced,
    });
    await notifyDeviceLog({
      client_id: clientId,
      kind: "connect",
      session,
      ts: Date.now(),
      replaced,
    });
    await notifySnapshot();

    const abort = c.req.raw.signal;
    let gone = false;
    const cleanup = async () => {
      if (gone) return;
      gone = true;
      if (unregisterClient(clientId, session)) {
        await notifyDeviceDisconnected(clientId, session);
        const ts = Date.now();
        await appendDeviceLog({
          client_id: clientId,
          kind: "disconnect",
          session,
          ts,
        });
        await notifyDeviceLog({
          client_id: clientId,
          kind: "disconnect",
          session,
          ts,
        });
        console.log(`[sse] disconnect ${clientId} session=${session}`);
      }
    };

    const onAbort = () => {
      void cleanup();
    };
    abort.addEventListener("abort", onAbort);

    try {
      await new Promise<void>((resolve) => {
        if (abort.aborted) {
          resolve();
          return;
        }
        abort.addEventListener("abort", () => resolve(), { once: true });
      });
    } finally {
      abort.removeEventListener("abort", onAbort);
      await cleanup();
    }
  });
});

/** Versioned JSON-RPC-style calls. `version` omitted → 0.0.1. No SSE pin → latest handler. */
app.post("/hub/rpc", async (c) => {
  let body: {
    method?: string;
    version?: string;
    params?: Record<string, unknown>;
    client_id?: string;
  };
  try {
    body = await c.req.json();
  } catch {
    return c.json({ ok: false, error: "invalid json" }, 400);
  }

  const { method, version, params, client_id: clientId } = body;
  if (!method || !clientId) {
    return c.json({ ok: false, error: "method and client_id required" }, 400);
  }

  const pin = getClient(clientId)?.pin ?? null;
  const resolved = resolve(method, version, pin);
  if ("error" in resolved) {
    return c.json({ ok: false, error: resolved.error }, 404);
  }

  try {
    const result = await resolved.handler({ clientId }, params ?? {});
    return c.json({ ok: true, version: resolved.version, result });
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    return c.json({ ok: false, error: message }, 500);
  }
});

console.log(
  `dashdock hub → http://${CONFIG.bindHost}:${CONFIG.port} (ESP default host ${CONFIG.espHubHost})`,
);

await connectDb();

export default {
  hostname: CONFIG.bindHost,
  port: CONFIG.port,
  fetch: app.fetch,
  /** SSE streams must stay open; Bun default is 10s. */
  idleTimeout: 0,
};
