/** Hub listen address. ESP firmware defaults to `espHubHost` on the LAN. */
export const CONFIG = {
  bindHost: "0.0.0.0",
  port: 3847,
  /** Default hub IP baked into ESP firmware (same WiFi LAN). */
  espHubHost: "192.168.1.2",
} as const;
