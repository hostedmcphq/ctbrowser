// The desktop shell around every screen (docs/superpowers/specs/2026-12-12-desktop-screens-redesign-design.md):
// a header with the screen's name, its search box and actions; a sidebar where the screen has
// sections; one content column. `placeOf` is the spec's address table; `buildShell` draws the frame
// and the screen's renderer fills `.screen-body`.
import { h, icon } from "../dom.js";
import { t } from "../i18n.js";

export type ShellKind = "settings" | "history" | "bookmarks" | "downloads" | "privacy" | "none";

export interface Place {
  shell: ShellKind;
  /** The sidebar item that is current, or null (no sidebar, or a search showing). */
  item: string | null;
}

export interface SidebarItem {
  id: string;
  label: string;
  icon: string;
  url: string;
  /** Indent level (Bookmarks' folder tree). */
  depth?: number;
}

const GROUPS = ["search", "privacy", "appearance", "tabs", "downloads", "accessibility"];

/** Whether this system keeps profiles apart (macOS): Settings lists them only then. */
let profiles = false;

export function setProfilesShown(on: boolean): void {
  profiles = on;
}

export function profilesShown(): boolean {
  return profiles;
}

/** Which shell draws `ctbrowser://<root>/<sub>`, and its current sidebar item. */
export function placeOf(root: string, sub: string): Place {
  switch (root) {
    case "settings":
      return { shell: "settings", item: GROUPS.includes(sub) || (profiles && sub === "profiles") ? sub : "adblock" };
    case "adblock":
      return { shell: "settings", item: "adblock" };
    case "site-settings":
      return { shell: "settings", item: "privacy" };
    case "about":
      return { shell: "settings", item: "about" };
    case "history":
      return { shell: "history", item: sub === "clear" ? "clear" : "history" };
    case "recent":
      return { shell: "history", item: "recent" };
    case "bookmarks":
      return { shell: "bookmarks", item: /^\d+$/.test(sub) || sub === "reading" ? sub : "root" };
    case "downloads":
      return { shell: "downloads", item: null };
    case "privacy":
      return { shell: "privacy", item: null };
    default:
      return { shell: "none", item: null };
  }
}

/** The sidebar a shell starts with (literal keys, so tool/make_desktop_strings.py finds them). */
export function sidebarItems(shell: ShellKind): SidebarItem[] {
  const group = (id: string, label: string, name: string): SidebarItem => ({ id, label, icon: name, url: `ctbrowser://settings/${id}` });
  switch (shell) {
    case "settings":
      return [
        { id: "adblock", label: t("ad_blocking"), icon: "shield", url: "ctbrowser://adblock" },
        ...(profiles ? [group("profiles", t("profiles"), "person")] : []),
        group("search", t("search"), "search"),
        group("privacy", t("privacy_and_security"), "lock"),
        group("appearance", t("appearance"), "contrast"),
        group("tabs", t("tabs_and_browsing"), "tab"),
        group("downloads", t("downloads"), "download"),
        group("accessibility", t("accessibility"), "eyeglasses"),
        { id: "about", label: t("about_ctbrowser"), icon: "info", url: "ctbrowser://about" },
      ];
    case "history":
      return [
        { id: "history", label: t("history"), icon: "history", url: "ctbrowser://history" },
        { id: "recent", label: t("recent_tabs"), icon: "tab", url: "ctbrowser://recent" },
        { id: "clear", label: t("clear_browsing_data"), icon: "delete-sweep", url: "ctbrowser://history/clear" },
      ];
    case "bookmarks":
      return [
        { id: "root", label: t("bookmarks"), icon: "folder", url: "ctbrowser://bookmarks" },
        { id: "reading", label: t("reading_list"), icon: "article", url: "ctbrowser://bookmarks/reading" },
      ];
    default:
      return [];
  }
}

/** The name in the header. */
export function shellName(shell: ShellKind): string {
  switch (shell) {
    case "settings":
      return t("settings");
    case "history":
      return t("history");
    case "bookmarks":
      return t("bookmarks");
    case "downloads":
      return t("downloads");
    case "privacy":
      return t("privacy_report");
    default:
      return "";
  }
}

export interface ShellParts {
  root: HTMLElement;
  header: HTMLElement;
  name: HTMLElement;
  /** Where the screen's search box goes (empty until the screen puts one). */
  search: HTMLElement;
  actions: HTMLElement;
  /** Null for a shell without sections (Downloads, Privacy report). */
  sidebar: HTMLElement | null;
  /** The sidebar's foot (Settings: the default browser box). */
  foot: HTMLElement | null;
  content: HTMLElement;
  /** The column the screen draws into. */
  body: HTMLElement;
}

/** Whether `shell` has a sidebar. */
export function hasSidebar(shell: ShellKind): boolean {
  return shell === "settings" || shell === "history" || shell === "bookmarks";
}

/** Draws the sidebar's items; `go` follows one. */
export function fillSidebar(nav: HTMLElement, items: SidebarItem[], current: string | null, go: (url: string) => void): void {
  const list = nav.querySelector(".shell-items") as HTMLElement;
  list.replaceChildren(
    ...items.map((i) => {
      const item = h(
        "button",
        {
          class: "shell-item",
          type: "button",
          "data-id": i.id,
          "aria-current": i.id === current ? "page" : false,
          title: i.label,
          onclick: () => go(i.url),
        },
        icon(i.icon),
        h("span", { class: "shell-item-label" }, i.label),
      );
      // Through the style object: the chrome's CSP (style-src 'self') drops style attributes.
      if (i.depth) item.style.setProperty("--depth", String(i.depth));
      return item;
    }),
  );
}

/**
 * The frame of a screen. The sidebar folds into a drawer in a narrow window (screens.css): the
 * Menu button opens it, Escape, a click outside it or picking an item closes it.
 */
export function buildShell(place: Place, go: (url: string) => void): ShellParts {
  const sided = hasSidebar(place.shell);
  const title = shellName(place.shell);
  const name = sided ? h("span", { class: "shell-name" }, title) : h("h1", { class: "shell-name", tabindex: "-1" }, title);
  const menu = sided
    ? h("button", { class: "icon-button shell-menu", type: "button", "aria-label": t("menu"), title: t("menu"), "aria-expanded": "false" }, icon("menu"))
    : null;
  const search = h("div", { class: "shell-search" });
  const actions = h("div", { class: "shell-actions" });
  const header = h("header", { class: "shell-header" }, h("div", { class: "shell-title" }, menu, name), search, actions);
  const body = h("div", { class: "screen-body" });
  const content = h("div", { class: "shell-content" }, body);
  const foot = sided ? h("div", { class: "shell-foot" }) : null;
  const sidebar = sided ? h("nav", { class: "shell-sidebar", "aria-label": title }, h("div", { class: "shell-items" }), foot) : null;
  const root = h("div", { class: `shell${sided ? " sided" : ""}` }, header, sidebar, content);
  if (sidebar && menu) {
    const close = (focusMenu: boolean): void => {
      if (root.dataset.drawer !== "open") return;
      delete root.dataset.drawer;
      menu.setAttribute("aria-expanded", "false");
      if (focusMenu) menu.focus();
    };
    menu.addEventListener("click", () => {
      if (root.dataset.drawer === "open") return close(true);
      root.dataset.drawer = "open";
      menu.setAttribute("aria-expanded", "true");
      ((sidebar.querySelector('[aria-current="page"]') ?? sidebar.querySelector("button")) as HTMLElement | null)?.focus();
    });
    root.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && root.dataset.drawer === "open") {
        e.stopPropagation();
        close(true);
      }
    });
    root.addEventListener("pointerdown", (e) => {
      const at = e.target as Node;
      if (root.dataset.drawer === "open" && !sidebar.contains(at) && !menu.contains(at)) close(false);
    });
    sidebar.addEventListener("click", (e) => {
      if ((e.target as HTMLElement).closest(".shell-item")) close(false);
    });
  }
  if (sidebar) fillSidebar(sidebar, sidebarItems(place.shell), place.item, go);
  return { root, header, name, search, actions, sidebar, foot, content, body };
}
