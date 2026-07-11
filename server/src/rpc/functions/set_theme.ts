import { pushToClient, setClientTheme } from "../../clients";
import type { RpcFunction } from "../versions";

const THEMES = new Set([
  "hearth",
  "slate",
  "paper",
  "forest",
  "midnight",
  "neon",
]);

export const setTheme: RpcFunction = {
  name: "set_theme",
  version: "0.0.1",
  async handler(ctx, params) {
    const theme = String(params.theme ?? "").toLowerCase();
    if (!THEMES.has(theme)) throw new Error(`unknown theme: ${theme}`);
    setClientTheme(ctx.clientId, theme);
    await pushToClient(ctx.clientId, { type: "theme", theme });
    return { theme, client_id: ctx.clientId };
  },
};
