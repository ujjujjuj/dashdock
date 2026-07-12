import type { SSEStreamingApi } from "hono/streaming";

import { encodeEvent, type ClientMeta, type HubEvent } from "./events";

export type ClientRecord = {
  stream: SSEStreamingApi;
  pin: string | null;
  theme: string;
  connectedAt: number;
  /** Monotonic per client_id — stale SSE handlers must match to unregister. */
  session: number;
};

const clients = new Map<string, ClientRecord>();
const themes = new Map<string, string>();
const deviceNames = new Map<string, string>();

export const DEFAULT_THEME = "neon";
export const DEFAULT_DEVICE_NAME = "dashdock";

export type RegisterResult = {
  session: number;
  replaced: boolean;
};

export function registerClient(
  clientId: string,
  stream: SSEStreamingApi,
  pin: string | null,
): RegisterResult {
  const prev = clients.get(clientId);
  const session = (prev?.session ?? 0) + 1;
  clients.set(clientId, {
    stream,
    pin: pin && pin !== "" ? pin : null,
    theme: themes.get(clientId) ?? DEFAULT_THEME,
    connectedAt: Date.now(),
    session,
  });
  return { session, replaced: prev !== undefined };
}

export function getDeviceName(clientId: string): string {
  return deviceNames.get(clientId) ?? DEFAULT_DEVICE_NAME;
}

export function setDeviceName(clientId: string, name: string): void {
  deviceNames.set(clientId, name);
}

/** Only removes the client if `session` is still the active SSE generation. */
export function unregisterClient(clientId: string, session: number): boolean {
  const client = clients.get(clientId);
  if (!client || client.session !== session) {
    return false;
  }
  return clients.delete(clientId);
}

export function getClient(clientId: string): ClientRecord | undefined {
  return clients.get(clientId);
}

export function getClientTheme(clientId: string): string {
  return themes.get(clientId) ?? DEFAULT_THEME;
}

export function setClientTheme(clientId: string, theme: string): void {
  themes.set(clientId, theme);
  const client = clients.get(clientId);
  if (client) client.theme = theme;
}

export function getClientMeta(clientId: string): ClientMeta | undefined {
  const client = clients.get(clientId);
  if (!client) return undefined;
  return {
    client_id: clientId,
    session: client.session,
    name: getDeviceName(clientId),
    theme: themes.get(clientId) ?? client.theme,
    pin: client.pin,
    connected_at: client.connectedAt,
  };
}

export async function pushToClient(
  clientId: string,
  event: HubEvent,
): Promise<boolean> {
  const client = clients.get(clientId);
  if (!client) return false;
  try {
    await client.stream.writeSSE({ data: encodeEvent(event) });
    return true;
  } catch {
    return false;
  }
}

export function listClients() {
  return [...clients.entries()].map(([id, c]) => ({
    client_id: id,
    name: getDeviceName(id),
    theme: themes.get(id) ?? c.theme,
    pin: c.pin,
    connected_at: c.connectedAt,
    session: c.session,
  }));
}

/** Test helper — reset in-memory hub state. */
export function _resetClientsForTest() {
  clients.clear();
  themes.clear();
  deviceNames.clear();
}
