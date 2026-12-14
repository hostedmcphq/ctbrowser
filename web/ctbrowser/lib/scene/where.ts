/**
 * Scroll position into scene state, for pages whose sections are chapters of one journey. Pure, so
 * node --test covers it (lib/scene/scroll.test.ts). The middle of the window decides: which chapter
 * holds the scene, how far into each chapter it is, and, near a border, the step between two.
 */
export type At = { i: number; j: number; f: number };
export type Where = { p: number[]; at: At; active: number };

const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));

/**
 * tops and heights: each chapter's top and height in page pixels. step: for a chapter, how many
 * screens the flight to the next one takes (default 0.45); longer flights get more.
 */
export function where(tops: number[], heights: number[], scrollY: number, vh: number, step: Record<number, number>): Where {
  const c = scrollY + vh * 0.5;
  const p = tops.map((t, k) => clamp((c - t) / heights[k]));
  let i = 0;
  for (let k = 0; k < tops.length; k++) if (c >= tops[k]) i = k;
  let at: At = { i, j: i, f: 0 };
  const half = (k: number) => (step[k] ?? 0.45) / 2;
  const dTop = (c - tops[i]) / vh;
  const dBot = (tops[i] + heights[i] - c) / vh;
  if (i > 0 && dTop < half(i - 1)) at = { i: i - 1, j: i, f: 0.5 + dTop / (2 * half(i - 1)) };
  else if (i < tops.length - 1 && dBot < half(i)) at = { i, j: i + 1, f: 0.5 - dBot / (2 * half(i)) };
  const t = clamp(at.f);
  at.f = t * t * (3 - 2 * t);
  return { p, at, active: i };
}
