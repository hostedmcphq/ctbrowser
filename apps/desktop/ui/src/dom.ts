// A small element builder: attributes, `on…` listeners, children. Text goes in as text nodes, never
// as HTML, so page titles and URLs cannot inject markup into the chrome.
import { ENGINE_MARKS } from "./engines.js";
import { ICONS } from "./icons.js";

type Child = Node | string | null | undefined | false;

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Record<string, unknown> = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (value === undefined || value === null || value === false) continue;
    if (key.startsWith("on") && typeof value === "function") {
      el.addEventListener(key.slice(2).toLowerCase(), value as EventListener);
    } else if (key === "class") {
      el.className = String(value);
    } else {
      el.setAttribute(key, value === true ? "" : String(value));
    }
  }
  for (const child of children) {
    if (child !== null && child !== undefined && child !== false) el.append(child);
  }
  return el;
}

/**
 * A site's letter on a tint (DESIGN.md SiteIcon), marked with its host so `fillIcons` can put the
 * site's own icon in its place once the app has one.
 */
export function siteLetter(cls: string, site: string, host: string): HTMLElement {
  return h("span", { class: cls, "aria-hidden": "true", "data-host": host.toLowerCase() }, site.charAt(0).toUpperCase());
}

/** Swaps the letters under `root` for the site icons the app keeps (one call for all of them). */
export async function fillIcons(root: ParentNode, ask: (hosts: string[]) => Promise<Record<string, string>>): Promise<void> {
  const letters = [...root.querySelectorAll<HTMLElement>("[data-host]")].filter((el) => el.dataset.host);
  if (letters.length === 0) return;
  const icons = await ask([...new Set(letters.map((el) => el.dataset.host as string))]);
  for (const el of letters) {
    const src = icons[el.dataset.host as string];
    if (src?.startsWith("data:image/")) el.replaceWith(h("img", { class: `${el.className} favicon`, src, alt: "", "aria-hidden": "true" }));
  }
}

const SVG = "http://www.w3.org/2000/svg";

/** One of DESIGN.md's icons (icons.ts), 20 px, coloured by `currentColor`, hidden from screen readers. */
export function icon(name: string): SVGSVGElement {
  const spec = ICONS[name];
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", spec.viewBox);
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("icon");
  const path = document.createElementNS(SVG, "path");
  path.setAttribute("d", spec.d);
  svg.append(path);
  return svg;
}

/** A search engine's own mark in its own colours, hidden from screen readers: its name is beside it. */
export function engineMark(engine: string): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 512 512");
  svg.setAttribute("aria-hidden", "true");
  for (const [fill, d] of ENGINE_MARKS[engine] ?? []) {
    const path = document.createElementNS(SVG, "path");
    path.setAttribute("fill", fill);
    path.setAttribute("fill-rule", "evenodd");
    path.setAttribute("d", d);
    svg.append(path);
  }
  return svg;
}
