/** Device screen routing + theme — stored in MongoDB per `client_id`. */

export type ScreenSlot = {
  display: number;
  app: string;
  enabled?: boolean;
  rotation?: string;
  config?: Record<string, unknown>;
};

export type DeviceConfigDoc = {
  client_id: string;
  name: string;
  theme: string;
  timezone: string;
  screens: ScreenSlot[];
  updated_at: number;
};

export const DEFAULT_TIMEZONE = "Asia/Kolkata";

/** Built-in default when a device has no server record yet. */
export const DEFAULT_DEVICE_CONFIG: Omit<
  DeviceConfigDoc,
  "client_id" | "updated_at"
> = {
  name: "dashdock",
  theme: "neon",
  timezone: DEFAULT_TIMEZONE,
  screens: [
    {
      display: 0,
      app: "weather-bangalore",
      rotation: "portrait",
      config: { label: "Bangalore Weather" },
    },
    {
      display: 1,
      app: "analog-clock",
      rotation: "portrait",
      config: { label: "Analog Clock" },
    },
    {
      display: 2,
      app: "clock",
      rotation: "portrait",
      config: { label: "Clock" },
    },
  ],
};

export function configParams(doc: DeviceConfigDoc): Record<string, unknown> {
  return {
    timezone: doc.timezone,
    theme: doc.theme,
    screens: doc.screens.map((slot) => ({
      display: slot.display,
      app: slot.app,
      ...(slot.enabled !== undefined ? { enabled: slot.enabled } : {}),
      ...(slot.rotation ? { rotation: slot.rotation } : {}),
      ...(slot.config ? { config: slot.config } : {}),
    })),
  };
}

/** Theme-only hub push — must not replace screen routing on the device. */
export function themeOnlyParams(
  doc: Pick<DeviceConfigDoc, "timezone" | "theme">,
): Record<string, unknown> {
  return {
    timezone: doc.timezone,
    theme: doc.theme,
  };
}

export function validateConfigBody(body: unknown): Omit<
  DeviceConfigDoc,
  "client_id" | "updated_at"
> {
  if (!body || typeof body !== "object") {
    throw new Error("config body required");
  }
  const o = body as Record<string, unknown>;
  const theme = String(o.theme ?? "neon").toLowerCase();
  const timezone = String(o.timezone ?? DEFAULT_TIMEZONE);
  const name = String(o.name ?? DEFAULT_DEVICE_CONFIG.name);
  const screens = o.screens;
  if (!Array.isArray(screens) || screens.length === 0) {
    throw new Error("screens array required");
  }
  for (const slot of screens) {
    if (!slot || typeof slot !== "object") {
      throw new Error("invalid screen slot");
    }
    const s = slot as Record<string, unknown>;
    const display = Number(s.display);
    if (!Number.isInteger(display) || display < 0 || display > 3) {
      throw new Error("display must be 0–3");
    }
    if (String(s.app ?? "").trim() === "") {
      throw new Error("app id required");
    }
  }
  return { name, theme, timezone, screens: screens as ScreenSlot[] };
}
