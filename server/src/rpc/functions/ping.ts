import type { RpcFunction } from "../versions";

export const ping: RpcFunction = {
  name: "ping",
  version: "0.0.1",
  async handler(_ctx, params) {
    return {
      pong: true,
      echo: params.message ?? null,
      ts: Date.now(),
    };
  },
};
