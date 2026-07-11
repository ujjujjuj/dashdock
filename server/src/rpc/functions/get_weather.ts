import type { RpcFunction } from "../versions";

const SAMPLES: Record<string, object> = {
  bangalore: {
    city: "Bangalore",
    temp_c: 25,
    condition: "Partly cloudy",
    humidity: 79,
  },
};

export const getWeather: RpcFunction = {
  name: "get_weather",
  version: "0.0.1",
  async handler(_ctx, params) {
    const city = String(params.city ?? "bangalore");
    const key = city.toLowerCase();
    const sample = SAMPLES[key] ?? {
      city,
      temp_c: 22,
      condition: "Clear",
      humidity: 60,
    };
    return { ...sample, source: "hub", updated_at: new Date().toISOString() };
  },
};
