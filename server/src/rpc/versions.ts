export type SemVer = {
  major: number;
  minor: number;
  patch: number;
  raw: string;
};

export function parseVersion(raw?: string | null): SemVer | null {
  if (raw == null || raw === "") {
    return { major: 0, minor: 0, patch: 1, raw: "0.0.1" };
  }
  const parts = String(raw).trim().split(".");
  if (parts.length === 0 || parts.length > 3) return null;
  const nums = parts.map((p) => Number.parseInt(p, 10));
  if (nums.some((n) => Number.isNaN(n) || n < 0)) return null;
  const [major = 0, minor = 0, patch = 0] = nums;
  return { major, minor, patch, raw: `${major}.${minor}.${patch}` };
}

export function compareSemVer(a: SemVer, b: SemVer): number {
  if (a.major !== b.major) return a.major - b.major;
  if (a.minor !== b.minor) return a.minor - b.minor;
  return a.patch - b.patch;
}

type HandlerEntry = {
  version: SemVer;
  handler: RpcHandler;
};

/**
 * Major pin (e.g. "1") → only 1.x.x handlers.
 * No pin → latest overall.
 * With pin, pick highest compatible >= requested within that major.
 */
export function resolveHandler(
  entries: HandlerEntry[],
  requested: SemVer,
  majorPin?: string | null,
): HandlerEntry | null {
  if (!entries.length) return null;

  let candidates = [...entries];
  if (majorPin != null && majorPin !== "") {
    const pin = parseVersion(majorPin);
    if (!pin) return null;
    candidates = candidates.filter((e) => e.version.major === pin.major);
  }
  if (!candidates.length) return null;

  candidates.sort((a, b) => compareSemVer(b.version, a.version));

  if (majorPin == null || majorPin === "") {
    return candidates[0];
  }

  const compatible = candidates.filter(
    (e) =>
      e.version.major === requested.major &&
      compareSemVer(e.version, requested) >= 0,
  );
  return compatible[0] ?? candidates[0];
}

export type RpcContext = { clientId: string };
export type RpcHandler = (
  ctx: RpcContext,
  params: Record<string, unknown>,
) => Promise<unknown> | unknown;

export type RpcFunction = {
  name: string;
  version: string;
  handler: RpcHandler;
};
