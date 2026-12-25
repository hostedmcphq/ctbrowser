// The tab strip (desktop layout, docs/superpowers/plans/2026-12-08-desktop-app.md): one tab per page,
// the active one on the toolbar's colour, a close button on each, and New tab at the end. A tab can
// be dragged to another place in the strip, and its own menu (right click) moves it to a new window
// (2026-12-08-desktop-daily.md). ⌘-click (Ctrl elsewhere) and Shift-click select several tabs, and the
// tab menu then acts on all of them (selection.ts). A tab group starts with its chip, which collapses
// and expands it (groups.ts).
import { call } from "./ipc.js";
import { h, icon } from "./dom.js";
import { t } from "./i18n.js";
import { Snapshot, TabGroup, TabInfo, tabName } from "./types.js";
import { groupColor, hiddenByGroup } from "./groups.js";
import { GROUP_PANEL_HEIGHT, GROUP_PANEL_WIDTH } from "./groupeditor.js";
import { TAB_SEARCH_HEIGHT, TAB_SEARCH_WIDTH } from "./tabsearch.js";
import { clicked, menuTargets } from "./selection.js";
import { os } from "./screens/kit.js";

/** A tab's width when `count` tabs share a strip `strip` px wide: 240 down to 40 px (past that the strip scrolls). */
export function tabWidth(strip: number, count: number): number {
  if (count <= 0) return 240;
  return Math.max(40, Math.min(240, Math.floor(strip / count)));
}

/** The width the tabs share: the strip's inside, less the New tab button and the gap before it. */
export function tabsRoom(inside: number, button: number, gap: number): number {
  return Math.max(0, inside - button - gap);
}

/** Windows and Linux: the strip's empty space kept before the window buttons, to move the window by. */
const DRAG_ROOM = 32;

/** Tabs narrower than this show only their icon. */
export function iconOnly(width: number): boolean {
  return width < 72;
}

/** A group colour's name (Android's, the six in order). */
function colorName(index: number): string {
  const names = [t("color_blue"), t("color_purple"), t("color_brown"), t("color_teal"), t("color_rose"), t("color_green")];
  return names[Math.max(0, Math.min(names.length - 1, index))];
}

/** Gives `el` the group's colour for light and dark chrome; chrome.css picks one. Set through the
 * style object: the CSP refuses style attributes. */
function paint<E extends HTMLElement>(el: E, group: TabGroup | undefined): E {
  if (group) {
    el.style.setProperty("--group-l", groupColor(group.color, false));
    el.style.setProperty("--group-d", groupColor(group.color, true));
  }
  return el;
}

export class TabStrip extends HTMLElement {
  /** Called after New tab opened a tab, so the toolbar can take the typing. */
  onNewTab: () => void = () => {};

  /** The tab being dragged, while a drag is on. */
  private dragged: number | null = null;

  private count = 0;
  private hoverTimer = 0;
  private hovering = false;

  /** The selected tabs, and the strip's order and active tab from the last snapshot. */
  private selected = new Set<number>();
  private order: number[] = [];
  private active: number | null = null;
  private groups: TabGroup[] = [];

  /** Windows and Linux: the window's own buttons at the strip's end (no title bar there). */
  private caption: HTMLElement | null = null;

  /** The tabs' width and icon-only mode for the strip as wide as it is now. */
  private relayout(): void {
    const tabs = this.querySelector<HTMLElement>(".tabs");
    if (!tabs) return;
    // The tabs take only the width they need, so New tab sits right after the last one; what
    // they may share is measured from the strip.
    const style = getComputedStyle(this);
    const inside = this.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    const add = this.querySelector<HTMLElement>(".new-tab");
    const search = this.querySelector<HTMLElement>(".tab-search");
    const gap = parseFloat(style.columnGap) || 0;
    let chips = 0;
    for (const chip of this.querySelectorAll<HTMLElement>(".group-chip")) chips += chip.offsetWidth + 6;
    // The window buttons, and room before them to move the window by however many tabs.
    const caption = this.caption ? this.caption.offsetWidth + gap + DRAG_ROOM : 0;
    const room = tabsRoom(inside, (add?.offsetWidth ?? 0) + (search ? search.offsetWidth + gap : 0) + chips + caption, gap);
    const width = tabWidth(room, this.count);
    tabs.style.setProperty("--tab-w", `${width}px`);
    tabs.classList.toggle("icon-only", iconOnly(width));
  }

  /** The hover card (overlay kind `hover`): the tab's title and address under it, after 500 ms. */
  private hover(tab: TabInfo, el: HTMLElement, on: boolean): void {
    window.clearTimeout(this.hoverTimer);
    if (!on) {
      if (this.hovering) void call("overlay_hide");
      this.hovering = false;
      return;
    }
    this.hoverTimer = window.setTimeout(() => {
      const r = el.getBoundingClientRect();
      this.hovering = true;
      void call("overlay_show", {
        kind: "hover",
        rect: { x: r.left, y: r.bottom + 4, w: 280, h: 60 },
        data: { title: tabName(tab), url: tab.url },
      });
    }, 500);
  }

  connectedCallback(): void {
    new ResizeObserver(() => this.relayout()).observe(this);
    // The strip's empty space moves the window (on macOS it is the title bar): Tauri drags from
    // an element carrying this attribute itself, never from its children (the tabs, the buttons),
    // and a double click there zooms the window as the OS's title bar does.
    this.setAttribute("data-tauri-drag-region", "");
    this.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && this.selected.size > 0) this.select(new Set());
    });
  }

  /** Sets the selection and marks its tabs, without redrawing the strip. */
  private select(next: Set<number>): void {
    this.selected = next;
    for (const el of this.querySelectorAll<HTMLElement>(".tab")) {
      el.classList.toggle("selected", next.has(Number(el.dataset.id)));
    }
  }

  render(snapshot: Snapshot): void {
    this.order = snapshot.tabs.map((tab) => tab.id);
    this.active = snapshot.active;
    this.groups = snapshot.groups;
    // A tab that closed or left the window leaves the selection.
    this.selected = new Set(this.order.filter((id) => this.selected.has(id)));
    // Each group's chip goes before its first tab; a collapsed group shows only its active tab.
    const tabs: HTMLElement[] = [];
    let shown = 0;
    let last: number | null = null;
    snapshot.tabs.forEach((tab, index) => {
      const group = snapshot.groups.find((g) => g.id === tab.group);
      if (group && tab.group !== last) tabs.push(this.chip(group));
      last = tab.group;
      if (hiddenByGroup(tab, snapshot.groups, snapshot.active)) return;
      tabs.push(this.tab(tab, tab.id === snapshot.active, index, group));
      shown++;
    });
    const add = h(
      "button",
      { class: "icon-button new-tab", "aria-label": t("new_tab"), title: t("new_tab"), onclick: () => this.newTab() },
      icon("add"),
    );
    const search = h(
      "button",
      { class: "icon-button tab-search", "aria-label": t("search_your_tabs"), title: t("search_your_tabs"), onclick: () => this.openSearch() },
      icon("search"),
    );
    const tail: HTMLElement[] = os() === "macos" ? [] : [this.windowButtons()];
    this.replaceChildren(h("div", { class: "tabs", role: "tablist", "aria-label": t("tabs"), "data-tauri-drag-region": "" }, ...tabs), add, search, ...tail);
    this.count = shown;
    this.relayout();
    this.querySelector(".tab.active")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }

  /** Minimize, maximize (restore while maximized) and close, made once; Tauri's drag region keeps
   * moving the window from the strip's empty space, and a double click there maximizes it. */
  private windowButtons(): HTMLElement {
    if (this.caption) return this.caption;
    const button = (action: string, label: string, glyph: string): HTMLElement =>
      h(
        "button",
        {
          class: `caption-button ${action}`,
          type: "button",
          "aria-label": label,
          title: label,
          onclick: () => void call<boolean>("window_control", { action }).then((on) => this.maximized(on)).catch(() => {}),
        },
        icon(glyph),
      );
    this.caption = h(
      "div",
      { class: "caption" },
      button("minimize", t("minimize"), "win-minimize"),
      button("maximize", t("maximize"), "win-maximize"),
      button("close", t("close"), "win-close"),
    );
    // A double click on the strip, the OS's keys or a snap change the window too.
    const state = (): void => void call<boolean>("window_control", { action: "state" }).then((on) => this.maximized(on)).catch(() => {});
    window.addEventListener("resize", state);
    state();
    return this.caption;
  }

  /** The maximize button reads Restore while the window is maximized. */
  private maximized(on: boolean): void {
    const button = this.caption?.querySelector<HTMLElement>(".maximize");
    if (!button) return;
    const label = on ? t("restore") : t("maximize");
    button.setAttribute("aria-label", label);
    button.title = label;
    button.replaceChildren(icon(on ? "win-restore" : "win-maximize"));
  }

  /** Search your tabs (the strip's button, ⌘⇧A): the overlay panel under the button. */
  openSearch(): void {
    const button = this.querySelector<HTMLElement>(".tab-search");
    if (!button) return;
    const r = button.getBoundingClientRect();
    const x = Math.max(8, Math.min(r.right, window.innerWidth - 8) - TAB_SEARCH_WIDTH);
    void call("overlay_show", { kind: "tabsearch", rect: { x, y: this.getBoundingClientRect().bottom + 4, w: TAB_SEARCH_WIDTH, h: TAB_SEARCH_HEIGHT }, data: null });
  }

  private async newTab(): Promise<void> {
    await call("tab_open", { url: "", incognito: false });
    this.onNewTab();
  }

  /** A group's chip: its colour's dot and its name (the colour's name when it has none). */
  private chip(group: TabGroup): HTMLElement {
    const name = group.title || colorName(group.color);
    const chip = h(
      "div",
      {
        class: "group-chip",
        "data-group": String(group.id),
        // A click collapses or expands the group; the right button or ⋮ opens its panel.
        onclick: (event: Event) => {
          if (!(event.target as Element).closest(".group-more")) void call("group_toggle", { id: group.id });
        },
        oncontextmenu: (event: Event) => {
          event.preventDefault();
          this.openGroupPanel(group.id, false);
        },
      },
      h(
        "button",
        { class: "group-toggle", type: "button", "aria-label": t("tab_group_x", name), "aria-expanded": String(!group.collapsed), title: name },
        h("span", { class: "dot", "aria-hidden": "true" }),
        group.title ? h("span", { class: "name" }, group.title) : null,
      ),
      h(
        "button",
        {
          class: "group-more",
          type: "button",
          "aria-label": t("more_options_for_x", name),
          title: t("more_options"),
          onclick: () => this.openGroupPanel(group.id, false),
        },
        icon("more-vert"),
      ),
    );
    return paint(chip, group);
  }

  /** The group panel (overlay kind `group`) under group `id`'s chip; `focus`: the name field takes
   * the typing (a new group). */
  openGroupPanel(id: number, focus: boolean): void {
    const group = this.groups.find((g) => g.id === id);
    const chip = this.querySelector<HTMLElement>(`.group-chip[data-group="${id}"]`);
    if (!group || !chip) return;
    const r = chip.getBoundingClientRect();
    const x = Math.max(8, Math.min(r.left, window.innerWidth - 8 - GROUP_PANEL_WIDTH));
    void call("overlay_show", {
      kind: "group",
      rect: { x, y: this.getBoundingClientRect().bottom + 4, w: GROUP_PANEL_WIDTH, h: GROUP_PANEL_HEIGHT },
      data: { group, focus },
    });
  }

  private tab(tab: TabInfo, active: boolean, index: number, group?: TabGroup): HTMLElement {
    const name = tabName(tab);
    const activate = () => {
      this.select(new Set());
      void call("tab_activate", { id: tab.id });
    };
    const click = (event: MouseEvent) => {
      const toggle = os() === "macos" ? event.metaKey : event.ctrlKey;
      if (!toggle && !event.shiftKey) return activate();
      this.select(clicked(this.selected, this.order, this.active ?? tab.id, tab.id, { toggle, range: event.shiftKey }));
    };
    const close = (event: Event) => {
      event.stopPropagation();
      void call("tab_close", { id: tab.id });
    };
    const menu = (event: Event) => {
      event.preventDefault();
      void call("tab_menu", { id: tab.id, ids: menuTargets(this.selected, this.order, tab.id) });
    };
    const el = h(
      "div",
      {
        class: `tab${active ? " active" : ""}${tab.incognito ? " incognito" : ""}${this.selected.has(tab.id) ? " selected" : ""}${group ? " in-group" : ""}`,
        "data-id": String(tab.id),
        role: "tab",
        tabindex: "0",
        "aria-selected": String(active),
        title: name,
        draggable: "true",
        onclick: click,
        onpointerenter: (event: PointerEvent) => this.hover(tab, event.currentTarget as HTMLElement, true),
        onpointerleave: () => this.hover(tab, document.body, false),
        onpointerdown: () => this.hover(tab, document.body, false),
        oncontextmenu: menu,
        ondragstart: (event: DragEvent) => {
          this.dragged = tab.id;
          event.dataTransfer?.setData("text/plain", name);
          if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
        },
        ondragend: () => {
          this.dragged = null;
        },
        ondragover: (event: DragEvent) => {
          if (this.dragged !== null) event.preventDefault();
        },
        ondrop: (event: DragEvent) => {
          event.preventDefault();
          if (this.dragged !== null && this.dragged !== tab.id) {
            void call("tab_move", { id: this.dragged, index });
          }
          this.dragged = null;
        },
        onkeydown: (event: KeyboardEvent) => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            activate();
          } else if (event.key === "Delete" || event.key === "Backspace") {
            close(event);
          } else if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
            menu(event);
          }
        },
      },
      tab.loading
        ? h("span", { class: "loading", "aria-label": t("loading") })
        : tab.favicon.startsWith("data:image/")
          ? h("img", { class: "initial favicon", src: tab.favicon, alt: "", "aria-hidden": "true" })
          : h("span", { class: "initial", "aria-hidden": "true" }, name.charAt(0).toUpperCase()),
      h("span", { class: "title" }, name),
      tab.audible ? h("span", { class: "audio", "aria-hidden": "true" }, icon("volume-up")) : null,
      h("button", { class: "close", tabindex: "-1", "aria-label": t("close_x", name), title: t("close_tab"), onclick: close }, icon("close")),
    );
    return paint(el, group);
  }
}

customElements.define("ct-tabstrip", TabStrip);
