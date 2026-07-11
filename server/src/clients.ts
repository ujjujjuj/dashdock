import type { SSEStreamingApi } from "hono/streaming";

export type ClientRecord = {
  stream: SSEStreamingApi;
  pin: string | null;
  theme: string;
};

const clients = new Map<string, ClientRecord>();
const themes = new Map<string, string>();

export const DEFAULT_THEME = "hearth";

export function registerClient(
  clientId: string,
  stream: SSEStreamingApi,
  pin: string | null,
): void {
  clients.set(clientId, {
    stream,
    pin: pin && pin !== "" ? pin : null,
    theme: themes.get(clientId) ?? DEFAULT_THEME,
  });
}

export function unregisterClient(clientId: string): void {
  clients.delete(clientId);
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

export async function pushToClient(
  clientId: string,
  payload: Record<string, unknown>,
): Promise<boolean> {
  const client = clients.get(clientId);
  if (!client) return false;
  try {
    await client.stream.writeSSE({ data: JSON.stringify(payload) });
    return true;
  } catch {
    return false;
  }
}

export function listClients() {
  return [...clients.entries()].map(([id, c]) => ({
    client_id: id,
    theme: c.theme,
    pin: c.pin,
  }));
}
