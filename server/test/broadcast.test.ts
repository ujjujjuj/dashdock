import { beforeAll, beforeEach, describe, expect, test } from "bun:test";

import {
  _resetClientsForTest,
  registerClient,
  unregisterClient,
} from "../src/clients";
import {
  addAdminListener,
  notifyDeviceConnected,
  notifySnapshot,
  removeAdminListener,
} from "../src/admin/broadcast";
import { _resetDbForTest, connectDb } from "../src/db";

const fakeStream = {
  writes: [] as string[],
  async writeSSE({ data }: { data: string }) {
    this.writes.push(data);
  },
} as import("hono/streaming").SSEStreamingApi & { writes: string[] };

beforeAll(async () => {
  await connectDb();
});

beforeEach(async () => {
  _resetClientsForTest();
  await _resetDbForTest();
  fakeStream.writes = [];
});

describe("admin broadcast on ESP connect", () => {
  test("notifies admin listeners with client_connect and snapshot", async () => {
    addAdminListener(fakeStream);

    const { session } = registerClient("aa:bb:cc:dd:ee:ff", fakeStream, null);
    await notifyDeviceConnected("aa:bb:cc:dd:ee:ff", false);
    await notifySnapshot();

    expect(fakeStream.writes.length).toBeGreaterThanOrEqual(2);

    const events = fakeStream.writes.map((line) => JSON.parse(line));
    expect(events.some((e) => e.event === "client_connect")).toBe(true);
    expect(events.some((e) => e.event === "registry_update")).toBe(true);
    expect(events.some((e) => e.event === "clients_snapshot")).toBe(true);

    const snapshot = events.find((e) => e.event === "clients_snapshot");
    expect(snapshot?.clients).toHaveLength(1);
    expect(snapshot?.clients[0].client_id).toBe("aa:bb:cc:dd:ee:ff");

    unregisterClient("aa:bb:cc:dd:ee:ff", session);
    removeAdminListener(fakeStream);
  });
});
