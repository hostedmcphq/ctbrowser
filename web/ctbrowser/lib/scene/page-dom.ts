// A topic page's director: the site sheet's switch, the shade beside the hero, and the scene, which
// loads when the browser is idle unless the tier is poster.
import { whenIdle, frameWatch, fallBackToPoster, type MountOpts } from "./common";

const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));

export function mount(canvas: HTMLCanvasElement, { lang, kind, tier }: MountOpts): () => void {
  const stops: (() => void)[] = [];

  // A site sheet on the page: its switch turns the count and the rows off and on.
  document.querySelectorAll<HTMLElement>(".ui-sheet").forEach((sheet) => {
    const sw = sheet.querySelector<HTMLInputElement>("input[role=switch]");
    const count = sheet.querySelector<HTMLElement>(".count");
    if (!sw || !count) return;
    const onChange = () => {
      const n = sw.checked ? Number(count.dataset.n) : 0;
      count.textContent = String(n);
      count.classList.toggle("zero", n === 0);
      sheet.querySelectorAll(".log-rows li").forEach((li) => li.classList.toggle("on", sw.checked));
    };
    sw.addEventListener("change", onChange);
    stops.push(() => sw.removeEventListener("change", onChange));
  });

  const shade = document.getElementById("shade")!, veil = document.getElementById("veil")!;
  const progress = () => {
    const hero = clamp(scrollY / innerHeight);
    const page = clamp(scrollY / Math.max(1, document.documentElement.scrollHeight - innerHeight));
    return { hero, page };
  };
  const side = () => { shade.dataset.side = innerWidth > 896 && scrollY < innerHeight * 0.7 ? "left" : "none"; };
  side();
  addEventListener("scroll", side, { passive: true });
  addEventListener("resize", side);
  stops.push(() => { removeEventListener("scroll", side); removeEventListener("resize", side); });

  if (tier === "poster") return () => stops.forEach((s) => s());

  let raf = 0, dead = false;
  let scene: { dispose(): void } | null = null;
  stops.push(whenIdle(async () => {
    try {
      const { createPage } = await import("./page-scene");
      if (dead) return;
      const page = createPage(canvas, { kind, tier, shots: `/shots/${lang}` });
      scene = page;
      const watch = frameWatch(() => page.lowerQuality());
      const loop = (now: number) => {
        watch(now);
        const p = progress();
        const r = page.frame(now / 1000, p.hero, p.page);
        veil.style.opacity = r.flash.toFixed(3);
        raf = requestAnimationFrame(loop);
      };
      raf = requestAnimationFrame(loop);
    } catch (e) {
      console.warn("CTBrowser scene off:", e);
      fallBackToPoster();
    }
  }));

  return () => {
    dead = true;
    cancelAnimationFrame(raf);
    stops.forEach((s) => s());
    scene?.dispose();
  };
}
