import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test";

import { configParams } from "../src/device_config";
import {
  _resetDbForTest,
  closeDb,
  connectDb,
  getDeviceConfig,
  patchDeviceTheme,
  saveDeviceConfig,
} from "../src/db";

beforeAll(async () => {
  await connectDb();
});

afterAll(async () => {
  await closeDb();
});

beforeEach(async () => {
  await _resetDbForTest();
});

describe("device config store", () => {
  test("creates default config for new device", async () => {
    const doc = await getDeviceConfig("device-abc");
    expect(doc.client_id).toBe("device-abc");
    expect(doc.theme).toBe("neon");
    expect(doc.screens.length).toBeGreaterThan(0);
  });

  test("save and reload round-trip", async () => {
    await saveDeviceConfig("device-xyz", {
      name: "kitchen",
      theme: "hearth",
      timezone: "Europe/London",
      screens: [
        { display: 0, app: "clock", rotation: "portrait", config: { label: "Clock" } },
      ],
    });
    const doc = await getDeviceConfig("device-xyz");
    expect(doc.name).toBe("kitchen");
    expect(doc.theme).toBe("hearth");
    expect(configParams(doc).timezone).toBe("Europe/London");
  });

  test("patchDeviceTheme persists across reload", async () => {
    await getDeviceConfig("device-theme");
    await patchDeviceTheme("device-theme", "paper");
    const doc = await getDeviceConfig("device-theme");
    expect(doc.theme).toBe("paper");
    expect(configParams(doc).theme).toBe("paper");
  });
});
