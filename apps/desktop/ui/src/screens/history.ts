// History and Clear browsing data (docs/07 §3, docs/10 §4; Android History.kt): pages by day, a
// search, Remove from history, and clearing by time range. Desktop clears cookies and the cache by
// the same range (WebKit and WebView2 know when data was written), so the screen needs no warning.
import { call, core } from "../ipc.js";
import { fillIcons, h, siteLetter } from "../dom.js";
import { lang, t } from "../i18n.js";
import { hostOf } from "../types.js";
import { action, card, go, headerSearch, note, notify, page, row, selectRow, typedSearch } from "./kit.js";
import { registerScreen } from "./screen.js";

interface Visit {
  id: number;
  url: string;
  title: string;
  visited_at: number;
}

type Range = "LastHour" | "LastDay" | "LastWeek" | "All";

const HOME = "ctbrowser://history";
const PAGE = 100;

function startOfDay(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** A day's heading: Today, Yesterday, else the date in the person's language. */
export function dayLabel(ms: number, now: number = Date.now()): string {
  const days = Math.round((startOfDay(now) - startOfDay(ms)) / 86_400_000);
  if (days === 0) return t("today");
  if (days === 1) return t("yesterday");
  return new Date(ms).toLocaleDateString(lang(), { weekday: "long", year: "numeric", month: "long", day: "numeric" });
}

/** The first moment a range clears (unix ms), null for all time (core ClearRange::since). */
export function rangeSince(range: Range, now: number = Date.now()): number | null {
  switch (range) {
    case "LastHour":
      return now - 3_600_000;
    case "LastDay":
      return now - 86_400_000;
    case "LastWeek":
      return now - 7 * 86_400_000;
    default:
      return null;
  }
}

/** The site's name for a row: its host without www. */
function domain(url: string): string {
  return hostOf(url).replace(/^www\./, "") || url;
}

/** What the search field holds, kept while the app runs. */
let query = "";

registerScreen("history", async (sub, host) => {
  if (sub === "clear") return clearPage(host);
  const list = h("div", { class: "history" });
  // Clear browsing data is in the sidebar; the search is in the header.
  headerSearch({
    placeholder: t("search_history"),
    value: query,
    onInput: typedSearch(
      (q) => {
        query = q;
      },
      () => void fill(list),
      200,
    ),
  });
  const body = page(t("history"));
  body.append(list);
  host.append(body);
  await fill(list);
});

/** The visits, newest first: a search's matches, else pages of PAGE loaded as the list scrolls. */
async function fill(list: HTMLElement): Promise<void> {
  let visits: Visit[];
  try {
    visits = query.trim()
      ? await core<Visit[]>("history.searchHistory", { query: query.trim(), limit: 200 })
      : await core<Visit[]>("history.listHistory", { before_ms: null, limit: PAGE });
  } catch (error) {
    list.replaceChildren(h("p", { class: "screen-empty" }, t("history_could_not_be_read_x", String(error))));
    return;
  }
  list.replaceChildren();
  if (visits.length === 0) {
    list.append(h("p", { class: "screen-empty" }, query.trim() ? t("no_pages_match") : t("pages_you_visit_show_up_here")));
    return;
  }
  append(list, visits);
  void fillIcons(list, (hosts) => call("favicons", { hosts }));
}

let lastDay = 0;
let lastCard: HTMLElement | null = null;

function append(list: HTMLElement, visits: Visit[]): void {
  if (list.childElementCount === 0) {
    lastDay = 0;
    lastCard = null;
  }
  list.querySelector(".more")?.remove();
  const time = new Intl.DateTimeFormat(lang(), { hour: "2-digit", minute: "2-digit" });
  for (const v of visits) {
    const day = startOfDay(v.visited_at);
    if (day !== lastDay || !lastCard) {
      lastDay = day;
      lastCard = card();
      list.append(h("h2", { class: "section-title" }, dayLabel(v.visited_at)), lastCard);
    }
    lastCard.append(visitRow(v, time.format(v.visited_at)));
  }
  // The next page when the end comes into view (only for the full list, not a search).
  if (!query.trim() && visits.length === PAGE) {
    const more = h("div", { class: "more", "aria-hidden": "true" });
    list.append(more);
    const seen = new IntersectionObserver(async (entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      seen.disconnect();
      const older = await core<Visit[]>("history.listHistory", { before_ms: visits[visits.length - 1].visited_at, limit: PAGE });
      append(list, older);
    });
    seen.observe(more);
  }
}

/** A visit on one 40 px line: the time, the site's letter or icon, the title, the site. Remove
 * shows when the row is pointed at or reached by Tab. */
function visitRow(v: Visit, time: string): HTMLElement {
  const site = domain(v.url);
  const open = h(
    "button",
    { class: "row visit", type: "button", onclick: () => go(v.url) },
    h("span", { class: "row-time" }, time),
    siteLetter("site-letter small", site, hostOf(v.url)),
    h("span", { class: "row-text visit-text" }, h("span", { class: "row-title" }, v.title.trim() || site), h("span", { class: "visit-site" }, site)),
  );
  const el = h(
    "div",
    { class: "row-wrap" },
    open,
    h(
      "span",
      { class: "row-actions on-hover" },
      action("close", t("remove_from_history"), async () => {
        await core("history.deleteHistory", { ids: [v.id] });
        const box = el.parentElement;
        el.remove();
        // A day with nothing left loses its heading too.
        if (box && box.childElementCount === 0) {
          box.previousElementSibling?.remove();
          box.remove();
        }
      }),
    ),
  );
  // Cmd or Ctrl click, or the middle button: a new tab, as for links.
  open.addEventListener("auxclick", (e) => {
    if (e.button === 1) void call("tab_open", { url: v.url, incognito: false });
  });
  open.addEventListener(
    "click",
    (e) => {
      if (e.metaKey || e.ctrlKey) {
        e.stopImmediatePropagation();
        void call("tab_open", { url: v.url, incognito: false });
      }
    },
    { capture: true },
  );
  return el;
}

/** Clear browsing data: kept while the app runs, so a redraw keeps the choices. */
const clear = { range: "LastHour" as Range, history: true, cookies: true, cache: true };

async function clearPage(host: HTMLElement): Promise<void> {
  const ranges: [Range, string][] = [
    ["LastHour", t("last_hour")],
    ["LastDay", t("last_24_hours")],
    ["LastWeek", t("last_7_days")],
    ["All", t("all_time")],
  ];
  const button = h("button", { class: "button primary wide", type: "button" }, t("clear_data"));
  const sync = (): void => {
    button.disabled = !(clear.history || clear.cookies || clear.cache);
  };
  const kind = (title: string, key: "history" | "cookies" | "cache") =>
    row({
      title,
      checked: clear[key],
      onSwitch: (on) => {
        clear[key] = on;
        sync();
      },
    });
  button.addEventListener("click", async () => {
    button.disabled = true;
    button.textContent = t("clearing");
    try {
      if (clear.history) {
        await core("history.clearHistory", { range: clear.range });
        // Recent tabs are pages you viewed too.
        await call("closed_forget", { sinceMs: rangeSince(clear.range) ?? 0 });
      }
      if (clear.cookies || clear.cache) {
        await call("site_data_clear", { sinceMs: rangeSince(clear.range), cookies: clear.cookies, cache: clear.cache });
      }
      notify(t("browsing_data_cleared"));
      go(HOME);
    } catch (error) {
      notify(t("could_not_clear_x", String(error)));
      button.textContent = t("clear_data");
      sync();
    }
  });
  sync();
  const body = page(t("clear_browsing_data"));
  body.append(
    card(
      selectRow({
        title: t("time_range"),
        value: clear.range,
        options: ranges,
        onChange: (picked) => {
          clear.range = picked as Range;
        },
      }),
      kind(t("history"), "history"),
      kind(t("cookies_and_site_data"), "cookies"),
      kind(t("cached_images_and_files"), "cache"),
    ),
    note(t("bookmarks_open_tabs_and_settings_stay")),
    h("div", { class: "screen-actions" }, button),
  );
  host.append(body);
}
