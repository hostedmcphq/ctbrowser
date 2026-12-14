// Shared by the page directors: play-once-in-view, idle start, and a frame-time watch.
import type { Lang } from "../copy";
import type { Tier } from "./tier";

export type MountOpts = { lang: Lang; kind: string; tier: Tier };

/** Calls fn once for each element matching selector as it comes into view. Returns a stop function. */
export function onView(selector: string, fn: (el: Element) => void, threshold = 0.55) {
  const io = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { fn(e.target); io.unobserve(e.target); } }), { threshold });
  document.querySelectorAll(selector).forEach((el) => io.observe(el));
  return () => io.disconnect();
}

/** Runs fn when the browser is idle, so the page's own text and controls come first. */
export function whenIdle(fn: () => void) {
  if ("requestIdleCallback" in window) { const id = requestIdleCallback(fn, { timeout: 600 }); return () => cancelIdleCallback(id); }
  const id = setTimeout(fn, 200);
  return () => clearTimeout(id);
}

/** Watches the first 3 s of frames; calls slow() once if too many took longer than 26 ms. */
export function frameWatch(slow: () => void) {
  let frames = 0, late = 0, last = 0, done = false;
  return (now: number) => {
    if (done) return;
    if (last) { frames++; if (frames > 40 && now - last > 26) late++; }
    last = now;
    if (frames >= 180) { done = true; if (late > 70) slow(); }
  };
}

/** The site is the poster tier from here on: no canvas, end states shown. */
export function fallBackToPoster() {
  document.documentElement.dataset.tier = "poster";
}
