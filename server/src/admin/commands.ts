import { pushToClient, setClientTheme, setDeviceName } from "../clients";
import { configParams, themeOnlyParams, validateConfigBody } from "../device_config";
import { getDeviceConfig, patchDeviceTheme, saveDeviceConfig } from "../db";
import { adminCommandEvent } from "../events";
import { notifyRegistryUpdate } from "./broadcast";

const THEMES = new Set([
  "hearth",
  "slate",
  "paper",
  "forest",
  "midnight",
  "neon",
]);

export type AdminCommand = "change_theme" | "set_config";

export async function pushSetConfig(clientId: string): Promise<DeviceConfigPush> {
  const doc = await getDeviceConfig(clientId);
  setClientTheme(clientId, doc.theme);
  setDeviceName(clientId, doc.name);
  const params = configParams(doc);
  const payload = adminCommandEvent(clientId, "set_config", params);
  const delivered = await pushToClient(clientId, payload);
  return { doc, delivered, params };
}

export type DeviceConfigPush = {
  doc: Awaited<ReturnType<typeof getDeviceConfig>>;
  delivered: boolean;
  params: Record<string, unknown>;
};

export async function dispatchAdminCommand(
  clientId: string,
  command: AdminCommand,
  params: Record<string, unknown>,
) {
  switch (command) {
    case "change_theme": {
      const theme = String(params.theme ?? "").toLowerCase();
      if (!THEMES.has(theme)) {
        throw new Error(`unknown theme: ${theme}`);
      }
      const doc = await patchDeviceTheme(clientId, theme);
      setClientTheme(clientId, doc.theme);
      setDeviceName(clientId, doc.name);
      // Push theme only — screen routing stays on the device.
      const configPayload = adminCommandEvent(
        clientId,
        "set_config",
        themeOnlyParams(doc),
      );
      const delivered = await pushToClient(clientId, configPayload);
      if (!delivered) {
        throw new Error("device offline or SSE disconnected");
      }
      await notifyRegistryUpdate(clientId, true);
      console.log(`[admin] change_theme -> ${clientId} theme=${theme}`);
      return { theme, client_id: clientId };
    }
    case "set_config": {
      const patch = validateConfigBody(params);
      const doc = await saveDeviceConfig(clientId, patch);
      setClientTheme(clientId, doc.theme);
      setDeviceName(clientId, doc.name);
      const configParamsPayload = configParams(doc);
      const payload = adminCommandEvent(
        clientId,
        "set_config",
        configParamsPayload,
      );
      const delivered = await pushToClient(clientId, payload);
      if (!delivered) {
        throw new Error("device offline or SSE disconnected");
      }
      console.log(`[admin] set_config -> ${clientId}`);
      return { client_id: clientId, config: configParamsPayload };
    }
    default:
      throw new Error(`unknown command: ${command}`);
  }
}

export const ADMIN_COMMANDS = ["change_theme", "set_config"] as const;

export const THEME_OPTIONS = [...THEMES];
