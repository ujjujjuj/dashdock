import { parseVersion, resolveHandler, type RpcFunction } from "./versions";
import * as functions from "./functions";

const registry = new Map<string, RpcFunction[]>();

for (const fn of Object.values(functions)) {
  register(fn.name, fn.version, fn.handler);
}

export function register(
  name: string,
  version: string,
  handler: RpcFunction["handler"],
): void {
  const parsed = parseVersion(version);
  if (!parsed) throw new Error(`invalid version for ${name}: ${version}`);

  const list = registry.get(name) ?? [];
  const idx = list.findIndex((e) => e.version === parsed.raw);
  const entry: RpcFunction = { name, version: parsed.raw, handler };
  if (idx >= 0) list[idx] = entry;
  else list.push(entry);
  registry.set(name, list);
}

export function resolve(
  method: string,
  versionRaw: string | undefined,
  majorPin: string | null | undefined,
) {
  const entries = registry.get(method);
  if (!entries?.length) return { error: `unknown method: ${method}` as const };

  const requested = parseVersion(versionRaw ?? "0.0.1");
  if (!requested) return { error: "invalid version" as const };

  const mapped = entries.map((e) => ({
    version: parseVersion(e.version)!,
    handler: e.handler,
  }));
  const match = resolveHandler(mapped, requested, majorPin);
  if (!match) {
    return { error: `no compatible handler for ${method}@${requested.raw}` as const };
  }
  return { handler: match.handler, version: match.version.raw };
}

export function listMethods(): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  for (const [name, entries] of registry.entries()) {
    out[name] = entries.map((e) => e.version).sort();
  }
  return out;
}
