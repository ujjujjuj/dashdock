export type Device = {
  client_id: string;
  name: string;
  theme: string;
  pin: string | null;
  connected_at: number;
  online: boolean;
};

export type RegistryDevice = {
  client_id: string;
  name: string;
  theme: string;
  timezone: string;
  online: boolean;
  session: number | null;
  connected_at: number | null;
  updated_at: number;
};

export type DeviceLog = {
  client_id: string;
  kind: "connect" | "disconnect";
  session: number;
  ts: number;
  replaced?: boolean;
};

export type DeviceDetail = {
  client_id: string;
  name: string;
  theme: string;
  timezone: string;
  online: boolean;
  updated_at: number;
  config: Record<string, unknown>;
};

/** Hub SSE protocol v1 — matches `server/src/events.ts`. */
export type AdminEvent =
  | {
      v: 1;
      event: "client_connect";
      ts: number;
      client_id: string;
      session: number;
      replaced: boolean;
      name: string;
      theme: string;
      pin: string | null;
      connected_at: number;
    }
  | {
      v: 1;
      event: "client_disconnect";
      ts: number;
      client_id: string;
      session: number;
    }
  | {
      v: 1;
      event: "client_update";
      ts: number;
      client_id: string;
      session: number;
      name: string;
      theme: string;
      pin: string | null;
      connected_at: number;
    }
  | {
      v: 1;
      event: "clients_snapshot";
      ts: number;
      clients: Array<Device & { session: number; online: true }>;
    }
  | {
      v: 1;
      event: "registry_snapshot";
      ts: number;
      devices: RegistryDevice[];
    }
  | {
      v: 1;
      event: "registry_update";
      ts: number;
      device: RegistryDevice;
    }
  | {
      v: 1;
      event: "device_log";
      ts: number;
      client_id: string;
      kind: "connect" | "disconnect";
      session: number;
      replaced?: boolean;
    };

const base = "";

export async function fetchDevices(): Promise<Device[]> {
  const res = await fetch(`${base}/admin/devices`);
  if (!res.ok) throw new Error("failed to load devices");
  const data = (await res.json()) as { devices: Device[] };
  return data.devices;
}

export async function fetchRegistry(): Promise<RegistryDevice[]> {
  const res = await fetch(`${base}/admin/registry`);
  if (!res.ok) throw new Error("failed to load registry");
  const data = (await res.json()) as { devices: RegistryDevice[] };
  return data.devices;
}

export async function fetchDeviceDetail(clientId: string): Promise<{
  device: DeviceDetail;
  logs: DeviceLog[];
}> {
  const res = await fetch(`${base}/admin/devices/${encodeURIComponent(clientId)}`);
  if (!res.ok) throw new Error("failed to load device");
  const data = (await res.json()) as {
    ok: boolean;
    device: DeviceDetail;
    logs: DeviceLog[];
  };
  return { device: data.device, logs: data.logs };
}

export async function deleteDevice(clientId: string) {
  const res = await fetch(
    `${base}/admin/devices/${encodeURIComponent(clientId)}`,
    { method: "DELETE" },
  );
  const data = (await res.json()) as { ok: boolean; error?: string };
  if (!data.ok) throw new Error(data.error ?? "delete failed");
  return data;
}

export async function fetchThemes(): Promise<string[]> {
  const res = await fetch(`${base}/admin/commands`);
  if (!res.ok) throw new Error("failed to load commands");
  const data = (await res.json()) as { themes: string[] };
  return data.themes;
}

export async function sendChangeTheme(clientId: string, theme: string) {
  const res = await fetch(`${base}/admin/command`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      client_id: clientId,
      command: "change_theme",
      params: { theme },
    }),
  });
  const data = (await res.json()) as { ok: boolean; error?: string };
  if (!data.ok) throw new Error(data.error ?? "command failed");
  return data;
}

function metaToDevice(meta: {
  client_id: string;
  name: string;
  theme: string;
  pin: string | null;
  connected_at: number;
}): Device {
  return { ...meta, online: true };
}

export function parseAdminEvent(raw: unknown): AdminEvent | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  if (r.v === 1 && typeof r.event === "string") {
    return raw as AdminEvent;
  }
  return null;
}

export function applyAdminEvent(
  devices: Device[],
  event: AdminEvent,
): Device[] {
  switch (event.event) {
    case "clients_snapshot":
      return dedupeDevices(event.clients);
    case "client_connect":
      return upsertDevice(
        devices,
        metaToDevice({
          client_id: event.client_id,
          name: event.name,
          theme: event.theme,
          pin: event.pin,
          connected_at: event.connected_at,
        }),
      );
    case "client_disconnect":
      return devices.filter((d) => d.client_id !== event.client_id);
    case "client_update":
      return upsertDevice(
        devices,
        metaToDevice({
          client_id: event.client_id,
          name: event.name,
          theme: event.theme,
          pin: event.pin,
          connected_at: event.connected_at,
        }),
      );
    default:
      return devices;
  }
}

export function applyRegistryEvent(
  devices: RegistryDevice[],
  event: AdminEvent,
): RegistryDevice[] {
  switch (event.event) {
    case "registry_snapshot":
      return dedupeRegistry(event.devices);
    case "registry_update":
      return upsertRegistry(devices, event.device);
    case "client_connect":
      return upsertRegistry(devices, {
        client_id: event.client_id,
        name: event.name,
        theme: event.theme,
        timezone:
          devices.find((d) => d.client_id === event.client_id)?.timezone ??
          "Asia/Kolkata",
        online: true,
        session: event.session,
        connected_at: event.connected_at,
        updated_at: Date.now(),
      });
    case "client_disconnect":
      return devices.map((d) =>
        d.client_id === event.client_id
          ? { ...d, online: false, session: null, connected_at: null }
          : d,
      );
    case "client_update":
      return upsertRegistry(devices, {
        client_id: event.client_id,
        name: event.name,
        theme: event.theme,
        timezone:
          devices.find((d) => d.client_id === event.client_id)?.timezone ??
          "Asia/Kolkata",
        online: true,
        session: event.session,
        connected_at: event.connected_at,
        updated_at: Date.now(),
      });
    default:
      return devices;
  }
}

export function applyDeviceLogs(
  logs: DeviceLog[],
  event: AdminEvent,
  clientId?: string,
): DeviceLog[] {
  if (event.event !== "device_log") return logs;
  if (clientId && event.client_id !== clientId) return logs;
  const entry: DeviceLog = {
    client_id: event.client_id,
    kind: event.kind,
    session: event.session,
    ts: event.ts,
    ...(event.replaced !== undefined ? { replaced: event.replaced } : {}),
  };
  return [entry, ...logs.filter((l) => !(l.ts === entry.ts && l.session === entry.session))];
}

function upsertDevice(devices: Device[], device: Device): Device[] {
  const rest = devices.filter((d) => d.client_id !== device.client_id);
  return [...rest, { ...device, online: true }];
}

function dedupeDevices(devices: Device[]): Device[] {
  const byId = new Map<string, Device>();
  for (const d of devices) {
    byId.set(d.client_id, { ...d, online: true });
  }
  return [...byId.values()];
}

function upsertRegistry(
  devices: RegistryDevice[],
  device: RegistryDevice,
): RegistryDevice[] {
  const rest = devices.filter((d) => d.client_id !== device.client_id);
  return [device, ...rest].sort((a, b) => b.updated_at - a.updated_at);
}

function dedupeRegistry(devices: RegistryDevice[]): RegistryDevice[] {
  const byId = new Map<string, RegistryDevice>();
  for (const d of devices) {
    byId.set(d.client_id, d);
  }
  return [...byId.values()].sort((a, b) => b.updated_at - a.updated_at);
}

export function subscribeAdminEvents(
  onEvent: (event: AdminEvent) => void,
  onError?: () => void,
): () => void {
  let es: EventSource | null = null;
  let retryMs = 1000;

  const connect = () => {
    es?.close();
    es = new EventSource(`${base}/admin/events`);

    es.onmessage = (msg) => {
      retryMs = 1000;
      try {
        const event = parseAdminEvent(JSON.parse(msg.data));
        if (event) onEvent(event);
      } catch {
        /* ignore malformed */
      }
    };

    es.onerror = () => {
      es?.close();
      es = null;
      onError?.();
      window.setTimeout(connect, retryMs);
      retryMs = Math.min(retryMs * 2, 30_000);
    };
  };

  connect();

  return () => {
    es?.close();
    es = null;
  };
}

export function formatTs(ts: number): string {
  return new Date(ts).toLocaleString();
}
