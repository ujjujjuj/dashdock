import { getClientTheme } from "../../clients";
import type { RpcFunction } from "../versions";

export const getTheme: RpcFunction = {
  name: "get_theme",
  version: "0.0.1",
  async handler(ctx) {
    return { theme: getClientTheme(ctx.clientId), client_id: ctx.clientId };
  },
};
