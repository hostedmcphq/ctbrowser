/**
 * Which quality this device gets. full: the whole scene; lite: fewer particles and pixels; poster:
 * no WebGL at all, for reduced motion, Save-Data and browsers without WebGL2. ?tier= forces one.
 */
export type Tier = "full" | "lite" | "poster";
export type TierEnv = { forced: string | null; reduce: boolean; saveData: boolean; webgl2: boolean; width: number; cores: number; memory: number };

const TIERS: readonly string[] = ["full", "lite", "poster"];

export function pickTier(env: TierEnv): Tier {
  if (env.forced && TIERS.includes(env.forced)) return env.forced as Tier;
  if (env.reduce || env.saveData || !env.webgl2) return "poster";
  if (env.width < 900 || env.cores <= 4 || env.memory <= 3) return "lite";
  return "full";
}

type Nav = Navigator & { connection?: { saveData?: boolean }; deviceMemory?: number };

/** Reads the browser once and marks the page (html[data-tier]) so CSS can follow. */
export function detectTier(): Tier {
  const nav = navigator as Nav;
  const tier = pickTier({
    forced: new URLSearchParams(location.search).get("tier"),
    reduce: matchMedia("(prefers-reduced-motion: reduce)").matches,
    saveData: nav.connection?.saveData === true,
    webgl2: !!document.createElement("canvas").getContext("webgl2"),
    width: innerWidth,
    cores: nav.hardwareConcurrency ?? 8,
    memory: nav.deviceMemory ?? 8,
  });
  document.documentElement.dataset.tier = tier;
  return tier;
}
