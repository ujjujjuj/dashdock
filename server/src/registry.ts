import { getClientMeta, listClients } from "./clients";
import { configParams } from "./device_config";
import {
  getDeviceConfig,
  listAllDeviceConfigs,
  type DeviceConfigDoc,
} from "./db";
import type { RegistryDevice } from "./events";

export async function buildRegistryDevice(
  doc: DeviceConfigDoc,
  online: boolean,
  live?: { session: number; connected_at: number },
): Promise<RegistryDevice> {
  return {
    client_id: doc.client_id,
    name: doc.name,
    theme: doc.theme,
    timezone: doc.timezone,
    online,
    session: live?.session ?? null,
    connected_at: live?.connected_at ?? null,
    updated_at: doc.updated_at,
  };
}

export async function snapshotRegistry(): Promise<RegistryDevice[]> {
  const configs = await listAllDeviceConfigs();
  const online = new Map(
    listClients().map((c) => [
      c.client_id,
      { session: c.session, connected_at: c.connected_at },
    ]),
  );

  return Promise.all(
    configs.map((doc) =>
      buildRegistryDevice(doc, online.has(doc.client_id), online.get(doc.client_id)),
    ),
  );
}

export async function registryDeviceForClient(
  clientId: string,
  online: boolean,
): Promise<RegistryDevice> {
  const doc = await getDeviceConfig(clientId);
  const meta = online ? getClientMeta(clientId) : undefined;
  return buildRegistryDevice(
    doc,
    online,
    meta ? { session: meta.session, connected_at: meta.connected_at } : undefined,
  );
}

export function configSummary(doc: DeviceConfigDoc) {
  return configParams(doc);
}
