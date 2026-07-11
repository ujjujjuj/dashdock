import { Hono } from "hono";
import { cors } from "hono/cors";
import { streamSSE } from "hono/streaming";

import {
  getClient,
  listClients,
  registerClient,
  unregisterClient,
} from "./clients";
import { CONFIG } from "./config";
import { listMethods, resolve } from "./rpc/registry";

const app = new Hono();

app.use("*", cors());

app.get("/health", (c) =>
  c.json({ ok: true, hub: "espdisplay", clients: listClients().length }),
);

app.get("/hub/methods", (c) => c.json({ methods: listMethods() }));

app.get("/hub/clients", (c) => c.json({ clients: listClients() }));

/** Persistent SSE channel — one stream per ESP client. */
app.get("/hub/events", (c) => {
  const clientId = c.req.query("client_id");
  const pin = c.req.query("pin") ?? null;
  if (!clientId) return c.text("client_id required", 400);

  return streamSSE(c, async (stream) => {
    registerClient(clientId, stream, pin);
    console.log(`[sse] connect ${clientId} pin=${pin ?? "latest"}`);

    await stream.writeSSE({
      data: JSON.stringify({ type: "connected", client_id: clientId }),
    });

    try {
      while (true) {
        await stream.sleep(30_000);
        await stream.writeSSE({ comment: "keepalive" });
      }
    } finally {
      unregisterClient(clientId);
      console.log(`[sse] disconnect ${clientId}`);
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
  `espdisplay hub → http://${CONFIG.bindHost}:${CONFIG.port} (ESP default host ${CONFIG.espHubHost})`,
);

export default {
  hostname: CONFIG.bindHost,
  port: CONFIG.port,
  fetch: app.fetch,
};
