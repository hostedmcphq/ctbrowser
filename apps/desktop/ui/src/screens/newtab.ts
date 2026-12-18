// The new tab page (DESIGN.md §5; Android NewTabView.kt): a large search box, custom and frequent
// site tiles, and this week's blocking. No feed and no news (product rule). Drawn by the chrome for
// a blank normal tab (screen.ts screenOf); the omnibox keeps the typing.
import { core, call } from "../ipc.js";
import { fillIcons, h, icon, siteLetter } from "../dom.js";
import { t } from "../i18n.js";
import { digits } from "../format.js";
import { getSettings, type Settings } from "../settings.js";
import { hostOf } from "../types.js";
import { toggleVoice, voiceAvailable } from "../voice.js";
import { confirm, fields, go, notify, redraw, rowMenu, typeInOmnibox } from "./kit.js";
import { registerScreen } from "./screen.js";

interface TopSite {
  host: string;
  url: string;
  title: string;
}

interface HomeShortcut {
  title: string;
  url: string;
}

/** Adds HTTPS when needed and accepts only bounded HTTP(S) addresses with a host. */
export function normalizeShortcutUrl(value: string): string | null {
  const input = value.trim();
  if (!input) return null;
  const candidate = input.includes("://") ? input : `https://${input}`;
  if (candidate.length > 2048) return null;
  try {
    const url = new URL(candidate);
    return (url.protocol === "http:" || url.protocol === "https:") && url.hostname ? url.href : null;
  } catch {
    return null;
  }
}

async function saveHomeShortcuts(settings: Settings, shortcuts: HomeShortcut[]): Promise<void> {
  settings.home_shortcuts = shortcuts;
  await core("settings.saveSettings", { settings });
}

async function addHomeShortcut(): Promise<void> {
  const values = await fields(t("add"), [
    { label: t("name"), value: "" },
    { label: t("address"), value: "https://" },
  ], t("add"));
  if (!values) return;
  const title = values[0].trim();
  const url = normalizeShortcutUrl(values[1]);
  if (!url) {
    notify(t("invalid_website_address"));
    return;
  }
  if (!title || title.length > 64) {
    notify(t("invalid_shortcut_name"));
    return;
  }

  try {
    const settings = await getSettings();
    const shortcuts = settings.home_shortcuts ?? [];
    if (shortcuts.length >= 32) {
      notify(t("too_many_shortcuts"));
      return;
    }
    if (shortcuts.some((shortcut) => normalizeShortcutUrl(shortcut.url) === url)) {
      notify(t("shortcut_already_added"));
      return;
    }
    await saveHomeShortcuts(settings, [...shortcuts, { title, url }]);
    redraw();
  } catch {
    notify(t("could_not_save_settings"));
  }
}

async function removeHomeShortcut(shortcut: HomeShortcut): Promise<void> {
  if (!await confirm(t("delete"), t("remove_shortcut_question", shortcut.title), t("delete"))) return;
  try {
    const settings = await getSettings();
    await saveHomeShortcuts(settings, (settings.home_shortcuts ?? []).filter((item) => item.url !== shortcut.url));
    redraw();
  } catch {
    notify(t("could_not_save_settings"));
  }
}

function openTileInNewTab(url: string, incognito: boolean): void {
  void call("tab_open", { url, incognito }).catch((error: unknown) =>
    notify(error instanceof Error ? error.message : String(error)),
  );
}

function showTileMenu(removeLabel: string, remove: () => void, url: string): void {
  rowMenu(
    [
      { id: "new-tab", label: t("open_in_new_tab") },
      { id: "incognito", label: t("open_in_incognito_tab") },
      { id: "remove", label: removeLabel },
    ],
    (id) => {
      if (id === "new-tab") openTileInNewTab(url, false);
      else if (id === "incognito") openTileInNewTab(url, true);
      else if (id === "remove") remove();
    },
  );
}

async function removeSiteHistory(site: TopSite): Promise<void> {
  if (!await confirm(t("remove_from_history"), t("delete_site_history_question", site.host), t("delete"))) return;
  try {
    await core("history.deleteHistoryForHost", { host: site.host });
    redraw();
  } catch (error) {
    notify(t("could_not_remove_history_x", error instanceof Error ? error.message : String(error)));
  }
}

/** Ads and trackers blocked over the days given (`adblock.statsSummary`). */
export function weekTotal(days: { requests_blocked: number }[]): number {
  return days.reduce((sum, d) => sum + (d.requests_blocked || 0), 0);
}

/** The blocking level's name, as the Ad blocking screen says it. */
function levelName(preset: string): string {
  if (preset === "maksimal") return t("maximum");
  if (preset === "standar") return t("standard");
  return preset;
}

registerScreen("newtab", async (_sub, host) => {
  const field = h("input", {
    class: "ntp-field",
    type: "text",
    spellcheck: "false",
    autocomplete: "off",
    placeholder: t("search_or_type_a_web_address"),
    "aria-label": t("search_or_type_a_web_address"),
  });
  // Android: the omnibox takes over as soon as one types.
  field.addEventListener("input", () => {
    const text = field.value;
    field.value = "";
    if (text) typeInOmnibox(text);
  });
  const tiles = h("div", { class: "ntp-tiles" });
  const week = h("button", { class: "ntp-week", type: "button", onclick: () => go("ctbrowser://adblock") });
  const capsule = h("label", { class: "ntp-capsule" }, icon("search"), field);
  host.append(h("div", { class: "ntp" }, capsule, tiles, week));
  // Voice search: what is heard goes into the omnibox, as typing here does.
  void voiceAvailable().then((on) => {
    if (!on) return;
    const mic = h("button", { class: "ntp-mic", type: "button", "aria-label": t("search_by_voice"), title: t("search_by_voice"), onclick: () => toggleVoice() });
    mic.append(icon("mic"));
    capsule.append(mic);
  });
  const [top, days, s] = await Promise.all([
    core<TopSite[]>("history.topSites", { limit: 16 }).catch(() => [] as TopSite[]),
    core<{ requests_blocked: number }[]>("adblock.statsSummary", { days: 7 }).catch(() => []),
    getSettings(),
  ]);
  const shortcuts = s.home_shortcuts ?? [];
  if (top.length === 0 && shortcuts.length === 0) {
    tiles.append(h("p", { class: "ntp-empty" }, t("sites_you_visit_often_will_show")));
  }
  for (const shortcut of shortcuts) {
    const tile = h(
      "button",
      { class: "ntp-tile", type: "button", title: shortcut.url, onclick: () => go(shortcut.url) },
      siteLetter("ntp-icon", shortcut.title, hostOf(shortcut.url)),
      h("span", { class: "ntp-name" }, shortcut.title),
    );
    tile.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      showTileMenu(t("remove_from_list"), () => void removeHomeShortcut(shortcut), shortcut.url);
    });
    tiles.append(tile);
  }
  for (const site of top) {
    const name = site.title.trim() || site.host.replace(/^www\./, "");
    const tile = h(
      "button",
      { class: "ntp-tile", type: "button", title: site.url, onclick: () => go(site.url) },
      siteLetter("ntp-icon", name, hostOf(site.url)),
      h("span", { class: "ntp-name" }, name),
    );
    tile.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      showTileMenu(t("remove_from_history"), () => void removeSiteHistory(site), site.url);
    });
    tiles.append(tile);
  }
  tiles.append(
    h(
      "button",
      { class: "ntp-tile ntp-add", type: "button", title: t("add"), "aria-label": t("add"), onclick: () => void addHomeShortcut() },
      h("span", { class: "ntp-add-icon" }, icon("add")),
      h("span", { class: "ntp-name" }, t("add")),
    ),
  );
  void fillIcons(tiles, (hosts) => call("favicons", { hosts }));
  week.append(
    h("span", { class: "ntp-week-label" }, t("this_week")),
    h("span", { class: "ntp-week-count" }, digits(weekTotal(days))),
    h("span", { class: "ntp-week-sub" }, t("ads_and_trackers_blocked")),
    h("span", { class: "ntp-week-level" }, `${t("blocking_level")}: ${levelName(String(s.filter_preset))}`),
  );
});
