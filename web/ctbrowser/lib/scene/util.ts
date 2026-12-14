// Small helpers shared by every scene piece: brand tokens, the mark's paths, textures drawn in the
// page's own font, and a few curves.
import * as THREE from "three";
import { SVGLoader } from "three/addons/loaders/SVGLoader.js";

// Dark tokens, DESIGN.md §3. Saffron means CTBrowser acted; alert marks trackers only.
export const PAPER = 0x0e141d, NAVY = 0x0f1a2b, FIELD = 0x1a212c, LINE = 0x252d38, INK = 0xe7eaef, MUTED = 0x9aa3b0, SAFFRON = 0xf5b301, ALERT = 0xf2b8b5;

// The mark: the same paths as lib/brand.tsx and the launcher icon, in a 54 × 54 box centred on (54, 54).
export const C_D = "M76.384,38.902 A27,27 0 1 0 76.384,69.098 L66.436,62.388 A15,15 0 1 1 66.436,45.612 Z";
export const KEY_D = ["M54,43.8 a6.2,6.2 0 1 1 0,12.4 a6.2,6.2 0 1 1 0,-12.4 z", "M50.8,52 L57.2,52 L59,65 L49,65 Z"];
export const MARK_S = 1.25 / 27; // SVG units to scene units: the C's outer radius is 1.25

export type V3 = [number, number, number];

export const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const smooth = (a: number, b: number, v: number) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const easeOut = (t: number) => 1 - Math.pow(1 - clamp(t), 3);
/** The same numbers every time, so a scene looks the same on every visit. */
export function rng(seed: number) { return () => ((seed = (seed * 16807) % 2147483647) - 1) / 2147483646; }

export function shapes(d: string): THREE.Shape[] {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="27 27 54 54"><path d="${d}"/></svg>`;
  return new SVGLoader().parse(svg).paths.flatMap((p) => p.toShapes());
}

/** SVG space (y down, centred on 54) into the mark's space. Flipping y turns faces inside out, so the winding is swapped back. */
export function place<G extends THREE.BufferGeometry>(geo: G, depth: number): G {
  geo.translate(-54, -54, -depth / 2);
  geo.scale(MARK_S, -MARK_S, MARK_S);
  const idx = geo.index;
  if (idx) {
    for (let i = 0; i < idx.count; i += 3) { const a = idx.getX(i); idx.setX(i, idx.getX(i + 2)); idx.setX(i + 2, a); }
  } else {
    for (const name of Object.keys(geo.attributes)) {
      const at = geo.attributes[name] as THREE.BufferAttribute;
      const n = at.itemSize, arr = at.array;
      for (let i = 0; i < at.count; i += 3) for (let k = 0; k < n; k++) { const a = arr[i * n + k]; arr[i * n + k] = arr[(i + 2) * n + k]; arr[(i + 2) * n + k] = a; }
    }
  }
  geo.computeVertexNormals();
  return geo;
}

const texCache = new Map<string, THREE.Texture>();

export function canvasTexture(key: string, w: number, h: number, draw: (g: CanvasRenderingContext2D, w: number, h: number) => void): THREE.Texture {
  const hit = texCache.get(key);
  if (hit) return hit;
  const c = document.createElement("canvas");
  c.width = w; c.height = h;
  draw(c.getContext("2d")!, w, h);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4;
  texCache.set(key, t);
  return t;
}

/** Saffron light falling off from the middle: the keyhole's halo, an aura. */
export const glowTexture = () => canvasTexture("glow", 256, 256, (g) => {
  const r = g.createRadialGradient(128, 128, 0, 128, 128, 128);
  r.addColorStop(0, "rgba(245,179,1,0.9)"); r.addColorStop(0.2, "rgba(245,179,1,0.35)");
  r.addColorStop(0.5, "rgba(245,179,1,0.08)"); r.addColorStop(1, "rgba(245,179,1,0)");
  g.fillStyle = r; g.fillRect(0, 0, 256, 256);
});

/** The page's text font, as next/font named it (lib/fonts.ts sets --font-text on html). */
function textFont() {
  return getComputedStyle(document.documentElement).getPropertyValue("--font-text").trim() || "system-ui, sans-serif";
}

/** A label drawn in the page's own font, for sprites next to scene objects. Draw after document.fonts.ready. */
export function labelTexture(text: string, { color = "#e7eaef", size = 40, weight = 600 } = {}) {
  return canvasTexture(`label:${text}:${color}:${size}`, 512, 96, (g, _w, h) => {
    g.font = `${weight} ${size}px ${textFont()}`;
    g.fillStyle = color; g.textBaseline = "middle"; g.fillText(text, 8, h / 2);
  });
}

const loader = new THREE.TextureLoader();
export function imageTexture(url: string): THREE.Texture {
  const hit = texCache.get(url);
  if (hit) return hit;
  const t = loader.load(url);
  t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 8;
  texCache.set(url, t);
  return t;
}

/** One sprite that adds light: glows, sparks, flashes. */
export function lightSprite(tex: THREE.Texture, color: THREE.ColorRepresentation = 0xffffff, scale = 1) {
  const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: tex, color, blending: THREE.AdditiveBlending, depthWrite: false, transparent: true }));
  s.scale.setScalar(scale);
  return s;
}

/** A sprite with text, anchored at its left edge. */
export function labelSprite(text: string, opts: { color?: string; size?: number } = {}, scale: [number, number] = [1.6, 0.3]) {
  const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: labelTexture(text, opts), transparent: true, depthWrite: false }));
  s.scale.set(scale[0], scale[1], 1);
  s.center.set(0, 0.5);
  return s;
}
