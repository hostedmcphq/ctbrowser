// <ct-screen>: the screen of the active tab when its address is ctbrowser://<screen>[/<sub>]
// (docs/superpowers/plans/2026-12-09-desktop-screens.md, Task 2). The chrome fills the window while it
// shows (src-tauri/src/layout.rs, chrome_fills); each screen registers how it draws itself.
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { TabInfo } from "../types.js";
import { go, left, page, setActiveTab, setRedraw, setShell } from "./kit.js";
import { buildShell, placeOf, type ShellKind, type ShellParts } from "./shell.js";

/** The screens, by the first part of their address (src-tauri/src/screens.rs ROOTS). */
const ROOTS = ["settings", "adblock", "history", "bookmarks", "downloads", "about", "recent", "source", "site-settings", "privacy", "welcome"] as const;
/** A screen's title (literal keys, so tool/make_desktop_strings.py finds them). */
function title(root: string): string {
  switch (root) {
    case "settings":
      return t("settings");
    case "adblock":
      return t("ad_blocking");
    case "history":
      return t("history");
    case "bookmarks":
      return t("bookmarks");
    case "downloads":
      return t("downloads");
    case "source":
      return t("view_page_source");
    case "site-settings":
      return t("site_settings");
    case "privacy":
      return t("privacy_report");
    case "welcome":
      // The brand, in every language (DESIGN.md §7 wordmark).
      return "CTBrowser";
    default:
      return t("about_ctbrowser");
  }
}

export type Render = (sub: string, host: HTMLElement) => void | Promise<void>;
const screens = new Map<string, Render>();

export function registerScreen(root: string, render: Render): void {
  screens.set(root, render);
}

const views = new Map<ShellKind, (host: HTMLElement, address: string) => Promise<boolean>>();

/** A view over every page of a shell (Settings: the search box, and its results instead of the
 * page while there is a search). It answers true when it drew the column itself. */
export function registerShellView(shell: ShellKind, view: (host: HTMLElement, address: string) => Promise<boolean>): void {
  views.set(shell, view);
}

const feet = new Map<ShellKind, () => Promise<Node | null>>();

/** What a shell's sidebar shows under its items on every page of that shell (Settings: Make
 * CTBrowser your default). */
export function registerSidebarFoot(shell: ShellKind, build: () => Promise<Node | null>): void {
  feet.set(shell, build);
}

/** The screen at `url`, or null for any other address. */
export function parseScreen(url: string): { root: string; sub: string } | null {
  if (!url.startsWith("ctbrowser://")) return null;
  const rest = url.slice("ctbrowser://".length);
  const cut = rest.indexOf("/");
  const root = cut < 0 ? rest : rest.slice(0, cut);
  if (!(ROOTS as readonly string[]).includes(root)) return null;
  return { root, sub: cut < 0 ? "" : rest.slice(cut + 1) };
}

/** What the chrome draws for `tab`: its screen, the new tab page for a blank normal tab, else null. */
export function screenOf(tab: { url: string; incognito: boolean; problem: unknown }): { root: string; sub: string } | null {
  if (tab.problem !== null) return null;
  if (!tab.incognito && (tab.url === "about:blank" || tab.url === "")) return { root: "newtab", sub: "" };
  return parseScreen(tab.url);
}

export class Screen extends HTMLElement {
  /** The tab and address drawn, so a re-render of the same screen keeps its state and focus. */
  private shown = "";
  /** The screen drawn now. */
  private at: { root: string; sub: string } | null = null;
  private drawing = 0;

  connectedCallback(): void {
    setRedraw(() => this.refresh());
  }

  render(tab: TabInfo | null): void {
    const at = tab ? screenOf(tab) : null;
    this.hidden = !at;
    this.at = at;
    if (!tab || !at) {
      if (this.shown !== "") left();
      this.shown = "";
      this.replaceChildren();
      return;
    }
    const key = `${tab.id} ${tab.url}`;
    if (key === this.shown) return;
    if (this.shown !== "") left();
    const moved = this.shown !== "";
    this.shown = key;
    setActiveTab(tab.id);
    // The new tab page leaves the typing to the omnibox.
    void this.draw(at.root, at.sub, moved && at.root !== "newtab");
  }

  /** Whether the screen `root` is on show. */
  shows(root: string): boolean {
    return !this.hidden && this.at?.root === root;
  }

  /** Draws the current screen again (after a change made elsewhere). */
  refresh(): void {
    if (this.at) void this.draw(this.at.root, this.at.sub, false);
  }

  private async draw(root: string, sub: string, focus: boolean): Promise<void> {
    const ticket = ++this.drawing;
    // Every screen but the new tab page and View page source sits in its desktop shell
    // (shell.ts); the renderer fills the shell's column.
    const place = placeOf(root, sub);
    const parts: ShellParts | null = place.shell === "none" ? null : buildShell(place, go);
    setShell(parts, place);
    const host = parts ? parts.body : h("div", { class: "screen-body" });
    const render = screens.get(root);
    const view = parts ? views.get(place.shell) : undefined;
    try {
      if (view && (await view(host, sub ? `${root}/${sub}` : root))) {
        // The shell's view drew the column.
      } else if (render) await render(sub, host);
      else host.append(page(title(root)));
    } catch (error) {
      host.replaceChildren(page(title(root)), h("p", { class: "screen-note", role: "alert" }, String(error)));
    }
    const foot = parts ? feet.get(place.shell) : undefined;
    if (parts && foot) {
      try {
        const node = await foot();
        if (node) parts.foot?.replaceChildren(node);
      } catch {
        // The foot is an offer next to the page; the page stands without it.
      }
    }
    if (ticket !== this.drawing) return; // a newer screen came while this one was drawn
    // A redraw (a setting changed) keeps where the column is scrolled and the search box's focus.
    const before = this.querySelector<HTMLElement>(".shell-content");
    const scroll = focus ? 0 : (before ? before.scrollTop : this.scrollTop);
    const typing = this.querySelector<HTMLInputElement>(".shell-search input");
    const kept = typing && typing === document.activeElement ? [typing.selectionStart, typing.selectionEnd] : null;
    const was = document.activeElement;
    const again = !focus && !kept && was instanceof HTMLElement && this.contains(was) ? rowKey(was) : null;
    this.classList.toggle("framed", parts !== null);
    this.replaceChildren(parts ? parts.root : host);
    if (parts) {
      parts.content.scrollTop = scroll;
      // History's and the Bookmarks top's own heading repeats the header: kept for focus and
      // screen readers, not shown twice.
      const heading = parts.body.querySelector("h1");
      if (heading && heading.textContent === parts.name.textContent) {
        // With nothing else in its bar (no Back), the bar goes too, so the content starts at the top.
        const top = heading.parentElement;
        (top?.classList.contains("screen-top") && top.childElementCount === 1 ? top : heading).classList.add("visually-hidden");
      }
    } else {
      this.scrollTop = scroll;
    }
    const search = this.querySelector<HTMLInputElement>(".shell-search input");
    if (kept && search) {
      search.focus({ preventScroll: true });
      search.setSelectionRange(kept[0], kept[1]);
    } else if (focus) {
      (this.querySelector("h1") as HTMLElement | null)?.focus({ preventScroll: true });
    } else if (again) {
      refocus(this, again);
    }
  }
}

/** The row holding `el`, by its title, so a redraw can give the focus back to the same setting. */
function rowKey(el: HTMLElement): { title: string; select: boolean } | null {
  const title = el.closest(".row, .row-wrap")?.querySelector(".row-title")?.textContent;
  return title ? { title, select: el.tagName === "SELECT" } : null;
}

function refocus(root: ParentNode, key: { title: string; select: boolean }): void {
  for (const row of root.querySelectorAll<HTMLElement>(".row")) {
    if (row.querySelector(".row-title")?.textContent !== key.title) continue;
    const target = key.select ? row.querySelector<HTMLElement>("select") : row.matches("button") ? row : row.querySelector<HTMLElement>("button, select, input");
    target?.focus({ preventScroll: true });
    return;
  }
}

customElements.define("ct-screen", Screen);
