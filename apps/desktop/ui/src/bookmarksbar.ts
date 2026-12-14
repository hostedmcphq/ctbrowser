// The bookmarks bar (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 10; as Chrome's): the
// top-level bookmarks and folders in their saved order, in a 28 px row under the toolbar. A folder,
// » for what does not fit, and a right click open native menus (pages sit under the chrome, so a
// drawn menu would be cut off). Items drag to a new place, or into a folder.
// It shows on the new tab page when there are bookmarks, and on every page while View › Show
// bookmarks bar is on; then the app moves the pages down 28 px (layout.rs CHROME_H_BAR).
import { call, core } from "./ipc.js";
import { fillIcons, h, icon, siteLetter } from "./dom.js";
import { t } from "./i18n.js";
import { notify } from "./screens/kit.js";
import { screenOf } from "./screens/screen.js";
import { hostOf, type TabInfo } from "./types.js";

interface Node {
  id: number;
  parent_id: number | null;
  is_folder: boolean;
  url: string | null;
  title: string;
  position: number;
}

/** The » button's width and the gap between items, in px (chrome.css). */
const MORE_W = 32;
const GAP = 4;

/** The bar's order: as saved, bookmarks and folders mixed (Chrome's), so a drag shows where it lands. */
export function barOrder(nodes: Node[]): Node[] {
  return [...nodes].sort((a, b) => a.position - b.position);
}

/** The place `dragged` takes among the others when dropped before or `after` `target`. */
export function dropIndex(ids: number[], dragged: number, target: number, after: boolean): number {
  const others = ids.filter((id) => id !== dragged);
  const at = others.indexOf(target);
  return at < 0 ? others.length : at + (after ? 1 : 0);
}

/** Where a drop at `x` lands on an item from `left`, `width` wide: before or after it, or into a
 * folder (its middle half). In right-to-left text the left side is after. */
export function dropZone(x: number, left: number, width: number, folder: boolean, rtl: boolean): "before" | "after" | "into" {
  const share = width > 0 ? (x - left) / width : 0;
  if (folder && share >= 0.25 && share <= 0.75) return "into";
  const leftSide = share < 0.5;
  return leftSide !== rtl ? "before" : "after";
}

/** How many items of `widths` show in `available` px: all of them, or as many as fit beside ». */
export function fitCount(widths: number[], available: number, more: number): number {
  if (widths.reduce((sum, w) => sum + w, 0) <= available) return widths.length;
  let used = more;
  let count = 0;
  for (const w of widths) {
    if (used + w > available) break;
    used += w;
    count += 1;
  }
  return count;
}

/** Whether the bar may show over `tab`: always on the new tab page, elsewhere while `on`. */
export function barShown(on: boolean, tab: Pick<TabInfo, "url" | "incognito" | "problem"> | null): boolean {
  return on || (!!tab && screenOf(tab)?.root === "newtab");
}

export class BookmarksBar extends HTMLElement {
  private on = false;
  private tab: TabInfo | null = null;
  private nodes: Node[] = [];
  private loaded = false;
  /** The ids that did not fit, in the bar's order (the » menu). */
  private overflow: number[] = [];
  /** The item being dragged. */
  private dragged: number | null = null;
  private readonly items = h("div", { class: "bm-items" });
  private readonly more = h(
    "button",
    { class: "bm-more", type: "button", hidden: true, title: t("bookmarks"), "aria-label": t("bookmarks"), onclick: () => this.menu(null, this.overflow) },
    "»",
  );

  connectedCallback(): void {
    if (this.childElementCount) return;
    this.setAttribute("role", "toolbar");
    this.setAttribute("aria-label", t("bookmarks"));
    this.append(this.items, this.more);
    new ResizeObserver(() => this.fit()).observe(this);
  }

  /** View › Show bookmarks bar (the `bookmarks-bar` event and the saved setting). */
  setOn(on: boolean): void {
    this.on = on;
    void this.update();
  }

  /** The active tab changed (main.ts render). */
  render(tab: TabInfo | null): void {
    this.tab = tab;
    void this.update();
  }

  /** The bookmarks changed: draw them again. */
  async reload(): Promise<void> {
    this.loaded = true;
    const nodes = await core<Node[]>("bookmarks.listChildren", { parent_id: null }).catch(() => [] as Node[]);
    this.nodes = barOrder(nodes);
    this.draw();
    await this.update();
  }

  private async update(): Promise<void> {
    if (!barShown(this.on, this.tab)) {
      this.hidden = true;
      return;
    }
    if (!this.loaded) return this.reload();
    // The new tab page without bookmarks has no bar; with the setting on it is an empty row.
    const show = this.on || this.nodes.length > 0;
    const was = this.hidden;
    this.hidden = !show;
    if (was && show) this.fit();
  }

  private draw(): void {
    this.items.replaceChildren(
      ...this.nodes.map((n) => {
        const name = n.title.trim() || (n.is_folder ? "" : hostOf(n.url ?? "").replace(/^www\./, "")) || (n.url ?? "");
        const drag = {
          draggable: "true",
          ondragstart: (e: DragEvent) => {
            this.dragged = n.id;
            e.dataTransfer?.setData("text/plain", n.url ?? name);
            if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
          },
          ondragend: () => this.dropped(),
          ondragover: (e: DragEvent) => this.over(e, n),
          ondragleave: (e: DragEvent) => (e.currentTarget as HTMLElement).removeAttribute("data-drop"),
          ondrop: (e: DragEvent) => void this.drop(e, n),
          oncontextmenu: (e: MouseEvent) => {
            e.preventDefault();
            void call("bookmarks_bar_context", { id: n.id });
          },
        };
        if (n.is_folder) {
          return h(
            "button",
            { class: "bm-item folder", type: "button", title: name, "data-id": String(n.id), onclick: () => this.menu(n.id, []), ...drag },
            h("span", { class: "bm-folder" }, icon("folder")),
            h("span", { class: "bm-title" }, name),
          );
        }
        const url = n.url ?? "";
        return h(
          "button",
          {
            class: "bm-item",
            type: "button",
            title: `${name}\n${url}`,
            "data-id": String(n.id),
            onclick: (e: MouseEvent) => this.open(url, e.metaKey || e.ctrlKey),
            onauxclick: (e: MouseEvent) => {
              if (e.button === 1) this.open(url, true);
            },
            ...drag,
          },
          siteLetter("bm-icon", name, hostOf(url)),
          h("span", { class: "bm-title" }, name),
        );
      }),
    );
    void fillIcons(this.items, (hosts) => call("favicons", { hosts }));
    this.fit();
  }

  /** Shows the items that fit; the rest go to the » menu. */
  private fit(): void {
    if (this.hidden) return;
    const buttons = [...this.items.children] as HTMLElement[];
    for (const b of buttons) b.hidden = false;
    const style = getComputedStyle(this);
    const available = this.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    const count = fitCount(buttons.map((b) => b.offsetWidth + GAP), available, MORE_W + GAP);
    buttons.forEach((b, i) => {
      b.hidden = i >= count;
    });
    this.overflow = this.nodes.slice(count).map((n) => n.id);
    this.more.hidden = this.overflow.length === 0;
  }

  /** A bookmark: in this tab, or a new one with ⌘/Ctrl or the middle button. */
  private open(url: string, newTab: boolean): void {
    if (newTab || !this.tab) void call("tab_open", { url, incognito: this.tab?.incognito ?? false });
    else void call("tab_navigate", { id: this.tab.id, input: url });
  }

  private zone(e: DragEvent, n: Node): "before" | "after" | "into" {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    return dropZone(e.clientX, r.left, r.width, n.is_folder, document.documentElement.dir === "rtl");
  }

  /** A drag over item `n`: the drop place shows as a line at its side, or the folder lit. */
  private over(e: DragEvent, n: Node): void {
    if (this.dragged === null || this.dragged === n.id) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
    (e.currentTarget as HTMLElement).setAttribute("data-drop", this.zone(e, n));
  }

  private dropped(): void {
    this.dragged = null;
    for (const el of this.items.querySelectorAll("[data-drop]")) el.removeAttribute("data-drop");
  }

  /** The dragged item moves before or after `n`, or into folder `n` (its end). */
  private async drop(e: DragEvent, n: Node): Promise<void> {
    const id = this.dragged;
    if (id === null || id === n.id) return;
    e.preventDefault();
    const zone = this.zone(e, n);
    this.dropped();
    const args =
      zone === "into"
        ? { id, new_parent: n.id, new_index: 0x7fffffff }
        : { id, new_parent: null, new_index: dropIndex(this.nodes.map((x) => x.id), id, n.id, zone === "after") };
    // The core's answer brings `bookmarks-changed`, which draws the bar again.
    await core("bookmarks.moveBookmark", args).catch(() => undefined);
  }

  /** The right-click menu's choice for item `id` (the `bookmarks-bar-action` event). */
  async act(action: string, id: number): Promise<void> {
    const n = this.nodes.find((x) => x.id === id);
    if (!n) return;
    if ((action === "newtab" || action === "incognito") && n.url) {
      void call("tab_open", { url: n.url, incognito: action === "incognito" });
    } else if (action === "edit") {
      const el = this.items.querySelector<HTMLElement>(`[data-id="${id}"]`);
      const r = (el?.hidden ? this.more : (el ?? this.more)).getBoundingClientRect();
      const folders = n.is_folder ? [] : await core<{ id: number; title: string }[]>("bookmarks.listFolders").catch(() => []);
      void call("overlay_show", {
        kind: "bookmark",
        rect: { x: r.left, y: this.getBoundingClientRect().bottom + 4, w: 320, h: n.is_folder ? 168 : 236 },
        data: { id: n.id, title: n.title, parent_id: n.parent_id, folders, folder: n.is_folder },
      });
    } else if (action === "delete" && !n.is_folder && n.url) {
      const at = this.nodes.indexOf(n);
      const { url, title, parent_id } = n;
      await core("bookmarks.deleteBookmark", { id }).catch(() => undefined);
      notify(t("bookmark_removed"), {
        label: t("undo"),
        run: async () => {
          const back = await core<Node>("bookmarks.addBookmark", { parent_id, url, title }).catch(() => null);
          if (back) await core("bookmarks.moveBookmark", { id: back.id, new_parent: parent_id, new_index: at }).catch(() => undefined);
        },
      });
    } else if (action === "manager" && this.tab) {
      void call("tab_navigate", { id: this.tab.id, input: `ctbrowser://bookmarks/${id}` });
    }
  }

  /** A folder's native menu, or the » menu of `ids`. */
  private menu(folder: number | null, ids: number[]): void {
    void call("bookmarks_bar_menu", { folder, ids });
  }
}

customElements.define("ct-bookmarksbar", BookmarksBar);
