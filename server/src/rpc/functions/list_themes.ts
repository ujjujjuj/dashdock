import type { RpcFunction } from "../versions";

export const listThemes: RpcFunction = {
  name: "list_themes",
  version: "0.0.1",
  async handler() {
    return {
      themes: ["hearth", "slate", "paper", "forest", "midnight", "neon"],
      default: "hearth",
    };
  },
};
