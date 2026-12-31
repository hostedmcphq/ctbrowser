// The home page's director. Where the middle of the window is decides the chapter, how far into it,
// and the step between two chapters (lib/scene/where.ts); the page's own bits follow: the blocked
// count and its rows, the switch that turns the scene's blocking off, the proof slider, the tracking
// parameter, the security demos, the size count-up. three.js loads when the browser is idle,
// unless the tier is poster.
import { where } from "./where";
import { onView, whenIdle, frameWatch, fallBackToPoster, type MountOpts } from "./common";

const SIDE = ["left", "left", "left", "right", "left", "left", "right", "none"]; // where the shade goes, per chapter
const STEP: Record<number, number> = { 0: 0.9, 3: 1.1, 4: 0.8, 5: 0.8 }; // screens a flight takes; longer flights take longer
const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const smooth = (a: number, b: number, v: number) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };

export function mount(canvas: HTMLCanvasElement, { lang, tier }: MountOpts): () => void {
  const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
  const stops: (() => void)[] = [];
  const listen = <K extends keyof WindowEventMap>(type: K, fn: (e: WindowEventMap[K]) => void, opts?: AddEventListenerOptions) => {
    addEventListener(type, fn, opts);
    stops.push(() => removeEventListener(type, fn));
  };

  const sections = [...document.querySelectorAll<HTMLElement>("[data-chapter]")];
  let tops: number[] = [], hs: number[] = [];
  const measure = () => { tops = sections.map((s) => s.getBoundingClientRect().top + scrollY); hs = sections.map((s) => s.offsetHeight); };
  const at = () => where(tops, hs, scrollY, innerHeight, STEP);
  measure();
  listen("resize", measure);
  listen("load", measure);
  const ro = new ResizeObserver(measure);
  ro.observe(document.body);
  stops.push(() => ro.disconnect());

  // The site sheet: the count, the rows, and a switch that turns the scene's blocking off.
  const count = $("count"), blocking = $<HTMLInputElement>("blocking");
  const rows = [...document.querySelectorAll<HTMLElement>("#log-rows li")];
  const total = Number(count.dataset.n ?? 10);
  let shown = -1;
  const setCount = (n: number) => {
    if (n === shown) return;
    count.textContent = String(n);
    count.classList.toggle("zero", n === 0);
    if (n > shown && shown >= 0) { count.classList.remove("pop"); void count.offsetWidth; count.classList.add("pop"); }
    rows.forEach((r, k) => r.classList.toggle("on", k < n));
    shown = n;
  };

  // Proof: the slider follows the scene, and holds the screen when moved, until the page scrolls on.
  const wipe = $<HTMLInputElement>("wipe"), cap = $("wipe-cap"), phone = document.querySelector<HTMLElement>(".phone");
  let held: number | null = null;
  const caption = (w: number) => { cap.textContent = (w > 0.5 ? cap.dataset.on : cap.dataset.off) ?? ""; };

  const strip = $("strip"), shade = $("shade"), veil = $("veil"), kb = $("kb");
  let counted = false, lastSide = "";
  const countUp = () => {
    counted = true;
    const n = Number(kb.dataset.n), fmt = new Intl.NumberFormat(lang === "id" ? "id-ID" : "en-US", { minimumFractionDigits: 1, maximumFractionDigits: 1 }), t0 = performance.now();
    const step = (t: number) => {
      const u = clamp((t - t0) / 1400), e = 1 - Math.pow(1 - u, 3);
      kb.textContent = fmt.format(n * e);
      if (u < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  };
  const dom = (w: ReturnType<typeof at>, blocked: number, wipeNow: number | null) => {
    const side = innerWidth > 896 ? SIDE[w.active] : "none";
    if (side !== lastSide) { shade.dataset.side = side; lastSide = side; }
    setCount(blocking.checked ? blocked : 0);
    if (held !== null && Math.abs(scrollY - held) > innerHeight * 0.2) held = null;
    if (wipeNow !== null && held === null) { wipe.value = String(Math.round(wipeNow * 100)); caption(wipeNow); }
    strip.classList.toggle("on", w.p[3] > 0.55);
    if (!counted && w.p[5] > 0.1) countUp();
  };
  stops.push(onView(".js-demo", (el) => el.classList.add("on")));

  // No scene: every count at its end, the slider moves the DOM phone.
  const posterMode = () => {
    const onWipe = () => { const v = Number(wipe.value) / 100; phone?.style.setProperty("--w", String(v)); caption(v); };
    wipe.addEventListener("input", onWipe);
    stops.push(() => wipe.removeEventListener("input", onWipe));
    const onSwitch = () => setCount(blocking.checked ? total : 0);
    blocking.addEventListener("change", onSwitch);
    stops.push(() => blocking.removeEventListener("change", onSwitch));
    setCount(blocking.checked ? total : 0);
    onWipe();
    strip.classList.add("on");
    document.querySelectorAll(".js-demo").forEach((el) => el.classList.add("on"));
  };
  if (tier === "poster") {
    posterMode();
    return () => stops.forEach((s) => s());
  }

  dom(at(), 0, null);
  let raf = 0, dead = false;
  let scene: { dispose(): void } | null = null;
  stops.push(whenIdle(async () => {
    try {
      const { createHome } = await import("./home-scene");
      if (dead) return;
      const home = createHome(canvas, { tier, shots: `/shots/${lang}` });
      scene = home;
      const onSwitch = () => { home.state.blocking = blocking.checked; };
      const onWipe = () => { held = scrollY; home.state.wipe = Number(wipe.value) / 100; caption(home.state.wipe); };
      blocking.addEventListener("change", onSwitch);
      wipe.addEventListener("input", onWipe);
      stops.push(() => { blocking.removeEventListener("change", onSwitch); wipe.removeEventListener("input", onWipe); });
      const watch = frameWatch(() => home.lowerQuality());
      const loop = (now: number) => {
        watch(now);
        const w = at();
        if (held === null) home.state.wipe = null;
        const r = home.frame(now / 1000, w.at, w.p);
        veil.style.opacity = r.flash.toFixed(3);
        const c = w.at.i + w.at.f;
        const p2 = w.p[2];
        const wv = c > 1.5 && c < 2.5 ? (home.state.wipe ?? 1 - smooth(0.05, 0.3, p2) + smooth(0.5, 0.85, p2)) : null;
        dom(w, r.blocked, wv);
        raf = requestAnimationFrame(loop);
      };
      raf = requestAnimationFrame(loop);
    } catch (e) {
      console.warn("CTBrowser scene off:", e);
      fallBackToPoster();
      posterMode();
    }
  }));

  return () => {
    dead = true;
    cancelAnimationFrame(raf);
    stops.forEach((s) => s());
    scene?.dispose();
  };
}
