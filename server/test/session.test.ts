import { beforeEach, describe, expect, test } from "bun:test";

import {
  _resetClientsForTest,
  getClient,
  listClients,
  registerClient,
  setClientTheme,
  unregisterClient,
} from "../src/clients";

const fakeStream = {} as import("hono/streaming").SSEStreamingApi;

beforeEach(() => _resetClientsForTest());

describe("client sessions", () => {
  test("stale SSE cleanup cannot unregister a newer session", () => {
    const { session: s1 } = registerClient("aa:bb:cc:dd:ee:ff", fakeStream, null);
    const { session: s2, replaced } = registerClient(
      "aa:bb:cc:dd:ee:ff",
      fakeStream,
      null,
    );

    expect(replaced).toBe(true);
    expect(s2).toBe(s1 + 1);
    expect(unregisterClient("aa:bb:cc:dd:ee:ff", s1)).toBe(false);
    expect(getClient("aa:bb:cc:dd:ee:ff")?.session).toBe(s2);
    expect(listClients()).toHaveLength(1);
  });

  test("active session unregisters cleanly", () => {
    const { session } = registerClient("aa:bb:cc:dd:ee:ff", fakeStream, null);
    expect(unregisterClient("aa:bb:cc:dd:ee:ff", session)).toBe(true);
    expect(listClients()).toHaveLength(0);
  });

  test("theme persists across reconnect", () => {
    const id = "aa:bb:cc:dd:ee:ff";
    const { session: s1 } = registerClient(id, fakeStream, null);
    setClientTheme(id, "midnight");
    unregisterClient(id, s1);

    registerClient(id, fakeStream, null);
    expect(listClients()[0]?.theme).toBe("midnight");
  });
});
