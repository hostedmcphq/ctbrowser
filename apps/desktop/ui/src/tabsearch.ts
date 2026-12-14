// Search your tabs (P4 Task 2; Chrome's tab search): a panel under the strip's search button with
// every window's open tabs, then Recent tabs. Typing filters by title and address; ↑/↓ move the
// highlight, Enter or a click shows the tab and its window (or brings a recent one back). Drawn in
// the overlay; Escape closes it there.
import { call } from "./ipc.js";
import { fillIcons, h, siteLetter } from "./dom.js";
import { t } from "./i18n.js";
import { hostOf } from "./types.js";

/** One open tab, as src-tauri tabs.rs `TabHit` sends it. */
export interface TabHit {
  window: number;
  id: number;
  title: string;
  url: string;
  favicon: string;
  incognito: boolean;
}

interface ClosedTab {
  seq: number;
  url: string;
  title: string;
}

/** The panel's size in the overlay. */
export const TAB_SEARCH_WIDTH = 360;
export const TAB_SEARCH_HEIGHT = 480;

/** The items whose title or address holds `q` (any case); all of them for a blank `q`. */
export function filterTabs<T extends { title: string; url: string }>(items: T[], q: string): T[] {
  const needle = q.trim().toLowerCase();
  if (needle === "") return items;
  return items.filter((i) => i.title.toLowerCase().includes(needle) || i.url.toLowerCase().includes(needle));
}

/** A row's title (the page's, else its site) and its site. */
function label(title: string, url: string): { title: string; site: string } {
  const site = url.startsWith("ctbrowser://") ? url : hostOf(url).replace(/^www\./, "");
  return { title: title.trim() || site || t("new_tab"), site };
}

export function renderTabSearch(body: HTMLElement): void {
  const field = h("input", {
    class: "ts-field",
    type: "search",
    placeholder: t("search_your_tabs"),
    "aria-label": t("search_your_tabs"),
    autocomplete: "off",
    spellcheck: "false",
  });
  const list = h("div", { class: "ts-list", role: "listbox", "aria-label": t("search_your_tabs") });
  body.append(h("div", { class: "ts-panel" }, field, list));
  let open: TabHit[] = [];
  let recent: ClosedTab[] = [];
  let pick = 0;

  const rows = () => [...list.querySelectorAll<HTMLElement>(".ts-row")];
  const highlight = () =>
    rows().forEach((r, i) => {
      r.classList.toggle("active", i === pick);
      r.setAttribute("aria-selected", String(i === pick));
      if (i === pick) r.scrollIntoView({ block: "nearest" });
    });
  const row = (title: string, url: string, key: Record<string, string>, run: () => Promise<unknown>) => {
    const l = label(title, url);
    return h(
      "button",
      { class: "ts-row", type: "button", role: "option", tabindex: "-1", ...key, onclick: () => void run().then(() => call("overlay_hide")) },
      siteLetter("site-letter small", l.site, hostOf(url)),
      h("span", { class: "ts-text" }, h("span", { class: "ts-title" }, l.title), h("span", { class: "ts-site" }, l.site)),
    );
  };
  const draw = () => {
    const tabs = filterTabs(open, field.value);
    const closed = filterTabs(recent, field.value);
    list.replaceChildren();
    if (tabs.length > 0) {
      list.append(h("div", { class: "ts-header" }, t("open_tabs")));
      for (const tab of tabs) list.append(row(tab.title, tab.url, { "data-tab": String(tab.id) }, () => call("tab_reveal", { id: tab.id })));
    }
    if (closed.length > 0) {
      list.append(h("div", { class: "ts-header" }, t("recent_tabs")));
      for (const c of closed) list.append(row(c.title, c.url, { "data-seq": String(c.seq) }, () => call("closed_reopen", { seq: c.seq })));
    }
    if (tabs.length === 0 && closed.length === 0) list.append(h("p", { class: "ts-empty" }, t("no_tabs_match")));
    pick = 0;
    highlight();
    void fillIcons(list, (hosts) => call("favicons", { hosts }));
  };

  field.addEventListener("input", draw);
  field.addEventListener("keydown", (e) => {
    const all = rows();
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && all.length > 0) {
      e.preventDefault();
      pick = (pick + (e.key === "ArrowDown" ? 1 : -1) + all.length) % all.length;
      highlight();
    } else if (e.key === "Enter") {
      e.preventDefault();
      all[pick]?.click();
    }
  });
  void Promise.all([call<TabHit[]>("tabs_all"), call<ClosedTab[]>("closed_tabs")]).then(([tabs, closed]) => {
    open = tabs;
    recent = closed;
    draw();
  });
  requestAnimationFrame(() => field.focus());
}
