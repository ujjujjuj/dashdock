import { MongoMemoryServer } from "mongodb-memory-server";
import { type Collection, type Db, MongoClient } from "mongodb";

import {
  DEFAULT_DEVICE_CONFIG,
  type DeviceConfigDoc,
} from "./device_config";

const COLLECTION = "device_configs";
const LOGS_COLLECTION = "device_logs";
const MAX_LOGS_PER_DEVICE = 200;

export type DeviceLogDoc = {
  client_id: string;
  kind: "connect" | "disconnect";
  session: number;
  ts: number;
  replaced?: boolean;
};

let client: MongoClient | null = null;
let memServer: MongoMemoryServer | null = null;
let db: Db | null = null;

export async function connectDb(): Promise<Db> {
  if (db) return db;

  const uri = process.env.MONGODB_URI;
  if (uri) {
    client = new MongoClient(uri);
    await client.connect();
    db = client.db(process.env.MONGODB_DB ?? "dashdock");
    console.log(`[db] connected to ${uri}`);
  } else {
    memServer = await MongoMemoryServer.create();
    const memUri = memServer.getUri();
    client = new MongoClient(memUri);
    await client.connect();
    db = client.db("dashdock");
    console.log(`[db] in-memory MongoDB at ${memUri}`);
  }

  await configs().createIndex({ client_id: 1 }, { unique: true });
  await logs().createIndex({ client_id: 1, ts: -1 });
  return db;
}

export async function closeDb(): Promise<void> {
  await client?.close();
  await memServer?.stop();
  client = null;
  memServer = null;
  db = null;
}

function configs(): Collection<DeviceConfigDoc> {
  if (!db) throw new Error("database not connected");
  return db.collection<DeviceConfigDoc>(COLLECTION);
}

function logs(): Collection<DeviceLogDoc> {
  if (!db) throw new Error("database not connected");
  return db.collection<DeviceLogDoc>(LOGS_COLLECTION);
}

export async function listAllDeviceConfigs(): Promise<DeviceConfigDoc[]> {
  return configs().find().sort({ updated_at: -1 }).toArray();
}

export async function getDeviceConfig(
  clientId: string,
): Promise<DeviceConfigDoc> {
  const existing = await configs().findOne({ client_id: clientId });
  if (existing) return stripConfigDoc(existing);

  const created: DeviceConfigDoc = {
    client_id: clientId,
    ...DEFAULT_DEVICE_CONFIG,
    updated_at: Date.now(),
  };
  await configs().insertOne(created);
  console.log(`[db] created default config for ${clientId}`);
  return created;
}

function stripConfigDoc(
  raw: DeviceConfigDoc & { _id?: unknown },
): DeviceConfigDoc {
  return {
    client_id: raw.client_id,
    name: raw.name,
    theme: raw.theme,
    timezone: raw.timezone,
    screens: raw.screens,
    updated_at: raw.updated_at,
  };
}

export async function saveDeviceConfig(
  clientId: string,
  patch: Omit<DeviceConfigDoc, "client_id" | "updated_at">,
): Promise<DeviceConfigDoc> {
  const doc: DeviceConfigDoc = {
    client_id: clientId,
    ...patch,
    updated_at: Date.now(),
  };
  await configs().updateOne(
    { client_id: clientId },
    { $set: doc },
    { upsert: true },
  );
  return doc;
}

export async function patchDeviceTheme(
  clientId: string,
  theme: string,
): Promise<DeviceConfigDoc> {
  const existing = await getDeviceConfig(clientId);
  return saveDeviceConfig(clientId, {
    name: existing.name,
    theme,
    timezone: existing.timezone,
    screens: existing.screens,
  });
}

export async function appendDeviceLog(entry: DeviceLogDoc): Promise<DeviceLogDoc> {
  await logs().insertOne(entry);
  const count = await logs().countDocuments({ client_id: entry.client_id });
  if (count > MAX_LOGS_PER_DEVICE) {
    const oldest = await logs()
      .find({ client_id: entry.client_id })
      .sort({ ts: 1 })
      .limit(count - MAX_LOGS_PER_DEVICE)
      .toArray();
    const ids = oldest.map((d) => d._id).filter(Boolean);
    if (ids.length > 0) {
      await logs().deleteMany({ _id: { $in: ids } });
    }
  }
  return entry;
}

export async function getDeviceLogs(
  clientId: string,
  limit = 100,
): Promise<DeviceLogDoc[]> {
  return logs()
    .find({ client_id: clientId })
    .sort({ ts: -1 })
    .limit(limit)
    .toArray();
}

export async function deleteDevice(clientId: string): Promise<boolean> {
  const configResult = await configs().deleteOne({ client_id: clientId });
  await logs().deleteMany({ client_id: clientId });
  return configResult.deletedCount > 0;
}

/** Test helper — drop collection between tests. */
export async function _resetDbForTest(): Promise<void> {
  if (!db) return;
  await configs().deleteMany({});
  await logs().deleteMany({});
}
