import { describe, expect, test } from "bun:test";

import {
  applyAdminEvent,
  applyDeviceLogs,
  applyRegistryEvent,
  type Device,
  type RegistryDevice,
} from "./api";

const device = (id: string, theme = "neon"): Device => ({
  client_id: id,
  name: "dashdock",
  theme,
  pin: null,
  connected_at: 1,
  online: true,
});

const connectEvent = (
  id: string,
  theme = "neon",
): Parameters<typeof applyAdminEvent>[1] => ({
  v: 1,
  event: "client_connect",
  ts: 1,
  client_id: id,
  session: 1,
  replaced: false,
  name: "dashdock",
  theme,
  pin: null,
  connected_at: 1,
});

describe("applyAdminEvent", () => {
  test("clients_snapshot replaces list and dedupes", () => {
    const prev = [device("a"), device("b")];
    const next = applyAdminEvent(prev, {
      v: 1,
      event: "clients_snapshot",
      ts: 1,
      clients: [
        { ...device("a", "hearth"), session: 1 },
        { ...device("a", "forest"), session: 2 },
        { ...device("c"), session: 1 },
      ],
    });
    expect(next).toHaveLength(2);
    expect(next.find((d) => d.client_id === "a")?.theme).toBe("forest");
    expect(next.find((d) => d.client_id === "c")).toBeTruthy();
  });

  test("reconnect upserts without duplicate cards", () => {
    let list = [device("a", "neon")];
    list = applyAdminEvent(list, connectEvent("a", "midnight"));
    expect(list).toHaveLength(1);
    expect(list[0]?.theme).toBe("midnight");
  });

  test("client_disconnect removes device", () => {
    const list = applyAdminEvent([device("a"), device("b")], {
      v: 1,
      event: "client_disconnect",
      ts: 1,
      client_id: "a",
      session: 1,
    });
    expect(list.map((d) => d.client_id)).toEqual(["b"]);
  });

  test("client_update upserts when missing from list", () => {
    const list = applyAdminEvent([], {
      v: 1,
      event: "client_update",
      ts: 1,
      client_id: "z",
      session: 1,
      name: "dashdock",
      theme: "paper",
      pin: null,
      connected_at: 1,
    });
    expect(list).toHaveLength(1);
    expect(list[0]?.theme).toBe("paper");
  });

  test("stale disconnect after reconnect snapshot heals state", () => {
    let list = [device("a")];
    list = applyAdminEvent(list, {
      v: 1,
      event: "client_disconnect",
      ts: 1,
      client_id: "a",
      session: 1,
    });
    expect(list).toHaveLength(0);
    list = applyAdminEvent(list, {
      v: 1,
      event: "clients_snapshot",
      ts: 2,
      clients: [{ ...device("a", "neon"), session: 2 }],
    });
    expect(list).toHaveLength(1);
  });

});

const registryDevice = (id: string, online = false): RegistryDevice => ({
  client_id: id,
  name: "dashdock",
  theme: "neon",
  timezone: "Asia/Kolkata",
  online,
  session: online ? 1 : null,
  connected_at: online ? 1 : null,
  updated_at: 1,
});

describe("applyRegistryEvent", () => {
  test("registry_snapshot replaces list", () => {
    const next = applyRegistryEvent([registryDevice("a")], {
      v: 1,
      event: "registry_snapshot",
      ts: 1,
      devices: [registryDevice("b", true)],
    });
    expect(next).toHaveLength(1);
    expect(next[0]?.client_id).toBe("b");
    expect(next[0]?.online).toBe(true);
  });

  test("client_disconnect marks offline without removing", () => {
    const next = applyRegistryEvent([registryDevice("a", true)], {
      v: 1,
      event: "client_disconnect",
      ts: 2,
      client_id: "a",
      session: 1,
    });
    expect(next).toHaveLength(1);
    expect(next[0]?.online).toBe(false);
  });
});

describe("applyDeviceLogs", () => {
  test("prepends device_log entry", () => {
    const next = applyDeviceLogs([], {
      v: 1,
      event: "device_log",
      ts: 100,
      client_id: "a",
      kind: "connect",
      session: 2,
    });
    expect(next).toHaveLength(1);
    expect(next[0]?.kind).toBe("connect");
  });
});
