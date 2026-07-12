import { dispatchAdminCommand } from "../../admin/commands";
import type { RpcFunction } from "../versions";

export const setTheme: RpcFunction = {
  name: "set_theme",
  version: "0.0.1",
  async handler(ctx, params) {
    const theme = String(params.theme ?? "").toLowerCase();
    return dispatchAdminCommand(ctx.clientId, "change_theme", { theme });
  },
};
