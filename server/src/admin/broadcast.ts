import type { SSEStreamingApi } from "hono/streaming";

import { getClientMeta, listClients } from "../clients";
import type { DeviceLogDoc } from "../db";
import {
  clientConnectEvent,
  clientDisconnectEvent,
  clientUpdateEvent,
  clientsSnapshotEvent,
  deviceLogEvent,
  encodeEvent,
  registrySnapshotEvent,
  registryUpdateEvent,
  type ClientMeta,
  type HubEvent,
} from "../events";
import { registryDeviceForClient, snapshotRegistry } from "../registry";

export type AdminDevice = ClientMeta & { online: true };

export type AdminEvent = HubEvent;

const listeners = new Set<SSEStreamingApi>();

export function toAdminDevice(meta: ClientMeta): AdminDevice {
  return { ...meta, online: true };
}

export function snapshotDevices(): AdminDevice[] {
  return listClients().map((d) => toAdminDevice(d));
}

export function addAdminListener(stream: SSEStreamingApi) {
  listeners.add(stream);
}

export function removeAdminListener(stream: SSEStreamingApi) {
  listeners.delete(stream);
}

async function broadcast(event: HubEvent) {
  if (listeners.size === 0) return;
  const data = encodeEvent(event);
  for (const stream of [...listeners]) {
    try {
      await stream.writeSSE({ data });
    } catch {
      listeners.delete(stream);
    }
  }
}

export async function notifySnapshot() {
  await broadcast(clientsSnapshotEvent(snapshotDevices()));
}

export async function notifyRegistrySnapshot() {
  const devices = await snapshotRegistry();
  await broadcast(registrySnapshotEvent(devices));
}

export async function notifyRegistryUpdate(clientId: string, online: boolean) {
  const device = await registryDeviceForClient(clientId, online);
  await broadcast(registryUpdateEvent(device));
}

export async function notifyDeviceLog(entry: DeviceLogDoc) {
  await broadcast(
    deviceLogEvent({
      client_id: entry.client_id,
      kind: entry.kind,
      session: entry.session,
      replaced: entry.replaced,
    }),
  );
}

export async function notifyDeviceConnected(
  clientId: string,
  replaced: boolean,
) {
  const meta = getClientMeta(clientId);
  if (!meta) return;
  await broadcast(clientConnectEvent(meta, replaced));
  await notifyRegistryUpdate(clientId, true);
}

export async function notifyDeviceDisconnected(
  clientId: string,
  session: number,
) {
  await broadcast(clientDisconnectEvent(clientId, session));
  await notifyRegistryUpdate(clientId, false);
}

export async function notifyDeviceUpdated(clientId: string) {
  const meta = getClientMeta(clientId);
  if (!meta) return;
  await broadcast(clientUpdateEvent(meta));
  await notifyRegistryUpdate(clientId, true);
}

export async function notifyAdminBootstrap() {
  await notifySnapshot();
  await notifyRegistrySnapshot();
}
