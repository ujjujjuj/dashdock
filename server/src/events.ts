/** Hub SSE event protocol v1 — shared envelope for ESP + admin UI. */

export const EVENT_V = 1 as const;

export type HubEventName =
  | "client_connect"
  | "client_disconnect"
  | "client_update"
  | "clients_snapshot"
  | "registry_snapshot"
  | "registry_update"
  | "device_log"
  | "admin_command";

export type ClientMeta = {
  client_id: string;
  session: number;
  name: string;
  theme: string;
  pin: string | null;
  connected_at: number;
};

export type ClientConnectEvent = {
  v: typeof EVENT_V;
  event: "client_connect";
  ts: number;
  client_id: string;
  session: number;
  replaced: boolean;
  name: string;
  theme: string;
  pin: string | null;
  connected_at: number;
};

export type ClientDisconnectEvent = {
  v: typeof EVENT_V;
  event: "client_disconnect";
  ts: number;
  client_id: string;
  session: number;
};

export type ClientUpdateEvent = {
  v: typeof EVENT_V;
  event: "client_update";
  ts: number;
} & ClientMeta;

export type ClientsSnapshotEvent = {
  v: typeof EVENT_V;
  event: "clients_snapshot";
  ts: number;
  clients: Array<ClientMeta & { online: true }>;
};

export type AdminCommandEvent = {
  v: typeof EVENT_V;
  event: "admin_command";
  ts: number;
  client_id: string;
  command: string;
  params: Record<string, unknown>;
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

export type RegistrySnapshotEvent = {
  v: typeof EVENT_V;
  event: "registry_snapshot";
  ts: number;
  devices: RegistryDevice[];
};

export type RegistryUpdateEvent = {
  v: typeof EVENT_V;
  event: "registry_update";
  ts: number;
  device: RegistryDevice;
};

export type DeviceLogEvent = {
  v: typeof EVENT_V;
  event: "device_log";
  ts: number;
  client_id: string;
  kind: "connect" | "disconnect";
  session: number;
  replaced?: boolean;
};

export type HubEvent =
  | ClientConnectEvent
  | ClientDisconnectEvent
  | ClientUpdateEvent
  | ClientsSnapshotEvent
  | RegistrySnapshotEvent
  | RegistryUpdateEvent
  | DeviceLogEvent
  | AdminCommandEvent;

export function clientConnectEvent(
  meta: ClientMeta,
  replaced: boolean,
): ClientConnectEvent {
  return {
    v: EVENT_V,
    event: "client_connect",
    ts: Date.now(),
    client_id: meta.client_id,
    session: meta.session,
    replaced,
    name: meta.name,
    theme: meta.theme,
    pin: meta.pin,
    connected_at: meta.connected_at,
  };
}

export function clientDisconnectEvent(
  clientId: string,
  session: number,
): ClientDisconnectEvent {
  return {
    v: EVENT_V,
    event: "client_disconnect",
    ts: Date.now(),
    client_id: clientId,
    session,
  };
}

export function clientUpdateEvent(meta: ClientMeta): ClientUpdateEvent {
  return {
    v: EVENT_V,
    event: "client_update",
    ts: Date.now(),
    ...meta,
  };
}

export function clientsSnapshotEvent(
  clients: Array<ClientMeta & { online: true }>,
): ClientsSnapshotEvent {
  return {
    v: EVENT_V,
    event: "clients_snapshot",
    ts: Date.now(),
    clients,
  };
}

export function adminCommandEvent(
  clientId: string,
  command: string,
  params: Record<string, unknown>,
): AdminCommandEvent {
  return {
    v: EVENT_V,
    event: "admin_command",
    ts: Date.now(),
    client_id: clientId,
    command,
    params,
  };
}

export function registrySnapshotEvent(
  devices: RegistryDevice[],
): RegistrySnapshotEvent {
  return {
    v: EVENT_V,
    event: "registry_snapshot",
    ts: Date.now(),
    devices,
  };
}

export function registryUpdateEvent(device: RegistryDevice): RegistryUpdateEvent {
  return {
    v: EVENT_V,
    event: "registry_update",
    ts: Date.now(),
    device,
  };
}

export function deviceLogEvent(entry: {
  client_id: string;
  kind: "connect" | "disconnect";
  session: number;
  replaced?: boolean;
}): DeviceLogEvent {
  return {
    v: EVENT_V,
    event: "device_log",
    ts: Date.now(),
    client_id: entry.client_id,
    kind: entry.kind,
    session: entry.session,
    ...(entry.replaced !== undefined ? { replaced: entry.replaced } : {}),
  };
}

export function encodeEvent(event: HubEvent): string {
  return JSON.stringify(event);
}
