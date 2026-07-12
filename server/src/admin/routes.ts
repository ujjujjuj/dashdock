import { Hono } from "hono";
import { streamSSE } from "hono/streaming";

import { getDeviceName, setDeviceName } from "../clients";
import { configParams, validateConfigBody } from "../device_config";
import {
  deleteDevice,
  getDeviceConfig,
  getDeviceLogs,
  saveDeviceConfig,
} from "../db";
import { clientsSnapshotEvent, encodeEvent, registrySnapshotEvent } from "../events";
import { configSummary, snapshotRegistry } from "../registry";
import {
  addAdminListener,
  notifyAdminBootstrap,
  notifyDeviceUpdated,
  removeAdminListener,
  snapshotDevices,
} from "./broadcast";
import { ADMIN_COMMANDS, dispatchAdminCommand, THEME_OPTIONS } from "./commands";

export const adminRoutes = new Hono();

adminRoutes.get("/devices", async (c) => {
  const devices = snapshotDevices();
  const enriched = await Promise.all(
    devices.map(async (d) => {
      const doc = await getDeviceConfig(d.client_id);
      return { ...d, config: configParams(doc) };
    }),
  );
  return c.json({ devices: enriched });
});

adminRoutes.get("/registry", async (c) => {
  const devices = await snapshotRegistry();
  return c.json({ devices });
});

adminRoutes.get("/devices/:clientId", async (c) => {
  const clientId = c.req.param("clientId");
  const doc = await getDeviceConfig(clientId);
  const logs = await getDeviceLogs(clientId);
  const online = snapshotDevices().some((d) => d.client_id === clientId);
  return c.json({
    ok: true,
    device: {
      client_id: doc.client_id,
      name: doc.name,
      theme: doc.theme,
      timezone: doc.timezone,
      online,
      updated_at: doc.updated_at,
      config: configSummary(doc),
    },
    logs,
  });
});

adminRoutes.get("/devices/:clientId/config", async (c) => {
  const clientId = c.req.param("clientId");
  const doc = await getDeviceConfig(clientId);
  return c.json({ ok: true, config: doc });
});

adminRoutes.put("/devices/:clientId/config", async (c) => {
  const clientId = c.req.param("clientId");
  let body: unknown;
  try {
    body = await c.req.json();
  } catch {
    return c.json({ ok: false, error: "invalid json" }, 400);
  }
  try {
    const patch = validateConfigBody(body);
    const doc = await saveDeviceConfig(clientId, patch);
    try {
      await dispatchAdminCommand(clientId, "set_config", configParams(doc));
    } catch {
      // Saved even if device offline — ESP syncs on next SSE connect.
    }
    await notifyDeviceUpdated(clientId);
    return c.json({ ok: true, config: doc });
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    return c.json({ ok: false, error: message }, 400);
  }
});

adminRoutes.delete("/devices/:clientId", async (c) => {
  const clientId = c.req.param("clientId");
  const deleted = await deleteDevice(clientId);
  if (!deleted) {
    return c.json({ ok: false, error: "device not found" }, 404);
  }
  await notifyAdminBootstrap();
  return c.json({ ok: true, client_id: clientId });
});

/** Live device list for the admin UI. */
adminRoutes.get("/events", (c) => {
  return streamSSE(c, async (stream) => {
    addAdminListener(stream);
    await stream.writeSSE({
      data: encodeEvent(clientsSnapshotEvent(snapshotDevices())),
    });
    const registry = await snapshotRegistry();
    await stream.writeSSE({
      data: encodeEvent(registrySnapshotEvent(registry)),
    });

    const abort = c.req.raw.signal;
    try {
      await new Promise<void>((resolve) => {
        if (abort.aborted) {
          resolve();
          return;
        }
        abort.addEventListener("abort", () => resolve(), { once: true });
      });
    } finally {
      removeAdminListener(stream);
    }
  });
});

adminRoutes.patch("/devices/:clientId", async (c) => {
  const clientId = c.req.param("clientId");
  let body: { name?: string };
  try {
    body = await c.req.json();
  } catch {
    return c.json({ ok: false, error: "invalid json" }, 400);
  }
  if (!body.name?.trim()) {
    return c.json({ ok: false, error: "name required" }, 400);
  }
  setDeviceName(clientId, body.name.trim());
  await notifyDeviceUpdated(clientId);
  return c.json({ ok: true, client_id: clientId, name: body.name.trim() });
});

adminRoutes.get("/commands", (c) =>
  c.json({ commands: ADMIN_COMMANDS, themes: THEME_OPTIONS }),
);

adminRoutes.post("/command", async (c) => {
  let body: {
    client_id?: string;
    command?: string;
    params?: Record<string, unknown>;
  };
  try {
    body = await c.req.json();
  } catch {
    return c.json({ ok: false, error: "invalid json" }, 400);
  }

  const { client_id: clientId, command, params } = body;
  if (!clientId || !command) {
    return c.json({ ok: false, error: "client_id and command required" }, 400);
  }

  if (!ADMIN_COMMANDS.includes(command as (typeof ADMIN_COMMANDS)[number])) {
    return c.json({ ok: false, error: `unknown command: ${command}` }, 400);
  }

  try {
    const result = await dispatchAdminCommand(
      clientId,
      command as (typeof ADMIN_COMMANDS)[number],
      params ?? {},
    );
    await notifyDeviceUpdated(clientId);
    return c.json({ ok: true, result });
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    return c.json({ ok: false, error: message }, 400);
  }
});
