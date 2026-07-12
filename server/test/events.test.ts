import { describe, expect, test } from "bun:test";

import {
  adminCommandEvent,
  clientConnectEvent,
  clientDisconnectEvent,
  clientsSnapshotEvent,
  encodeEvent,
  EVENT_V,
} from "../src/events";

describe("hub events v1", () => {
  test("client_connect has stable fields", () => {
    const raw = encodeEvent(
      clientConnectEvent(
        {
          client_id: "aa:bb:cc:dd:ee:ff",
          session: 2,
          name: "dashdock",
          theme: "neon",
          pin: null,
          connected_at: 1000,
        },
        true,
      ),
    );
    const parsed = JSON.parse(raw);
    expect(parsed.v).toBe(EVENT_V);
    expect(parsed.event).toBe("client_connect");
    expect(parsed.client_id).toBe("aa:bb:cc:dd:ee:ff");
    expect(parsed.session).toBe(2);
    expect(parsed.replaced).toBe(true);
    expect(parsed.theme).toBe("neon");
    expect(parsed.name).toBe("dashdock");
    expect(typeof parsed.ts).toBe("number");
  });

  test("admin_command nests params", () => {
    const raw = encodeEvent(
      adminCommandEvent("aa:bb", "change_theme", { theme: "hearth" }),
    );
    const parsed = JSON.parse(raw);
    expect(parsed.event).toBe("admin_command");
    expect(parsed.command).toBe("change_theme");
    expect(parsed.params.theme).toBe("hearth");
  });

  test("client_disconnect includes session", () => {
    const raw = encodeEvent(clientDisconnectEvent("aa:bb", 3));
    const parsed = JSON.parse(raw);
    expect(parsed.event).toBe("client_disconnect");
    expect(parsed.session).toBe(3);
  });

  test("clients_snapshot uses clients array", () => {
    const raw = encodeEvent(
      clientsSnapshotEvent([
        {
          client_id: "a",
          session: 1,
          name: "dashdock",
          theme: "neon",
          pin: null,
          connected_at: 1,
          online: true,
        },
      ]),
    );
    const parsed = JSON.parse(raw);
    expect(parsed.event).toBe("clients_snapshot");
    expect(parsed.clients).toHaveLength(1);
    expect(parsed.clients[0].client_id).toBe("a");
  });
});
