// CTBrowser desktop chrome (ADR-31): tab strip and toolbar over the page webviews. The core starts
// with the system's language and time zone (boot), then the first tab opens.
import { call, core, listen } from "./ipc.js";
import { h, icon } from "./dom.js";
import { setStrings, t } from "./i18n.js";
// Side-effect imports define <ct-tabstrip>, <ct-toolbar>, <ct-problem> and <ct-incognito>; the
// type-only ones would be dropped by tsc.
import "./tabstrip.js";
import "./toolbar.js";
import "./findbar.js";
import "./bookmarksbar.js";
import "./problem.js";
import "./incognito.js";
import "./screens/screen.js";
import "./screens/settings.js";
import "./screens/adblock.js";
import "./screens/lists.js";
import "./screens/history.js";
import "./screens/bookmarks.js";
import "./screens/downloads.js";
import "./screens/about.js";
import "./screens/recent.js";
import "./screens/sitesettings.js";
import "./screens/privacy.js";
import { sourceFind } from "./screens/source.js";
import { voiceAvailable } from "./voice.js";
import "./screens/newtab.js";
import "./screens/welcome.js";
import type { ProblemPage } from "./problem.js";
import type { SigninData } from "./signin.js";
import type { PermissionData } from "./permission.js";
import type { AppData } from "./appsheet.js";
import type { BookmarksBar } from "./bookmarksbar.js";
import type { FindBar } from "./findbar.js";
import type { Incognito } from "./incognito.js";
import type { Screen } from "./screens/screen.js";
import { closeDialogs, setNotifier, setOmnibox, showProfile } from "./screens/kit.js";
import type { ProfileList } from "./profiles.js";
import { getSettings } from "./settings.js";
import type { TabStrip } from "./tabstrip.js";
import type { Toolbar } from "./toolbar.js";
import { Snapshot } from "./types.js";

let strip: TabStrip;
let bar: Toolbar;
let findbar: FindBar;
let bookmarksBar: BookmarksBar;
/** The address the find bar was opened on: another one closes it. */
let findUrl = "";
let activeTab: Snapshot["tabs"][number] | null = null;
let problem: ProblemPage;
let incognito: Incognito;
let screen: Screen;
let lockCover: HTMLElement;
let activeId: number | null = null;

/** The chrome's parts, made once the text is in (their labels are read when they are made). */
function build(): void {
  strip = document.createElement("ct-tabstrip") as TabStrip;
  bar = document.createElement("ct-toolbar") as Toolbar;
  problem = document.createElement("ct-problem") as ProblemPage;
  problem.hidden = true;
  incognito = document.createElement("ct-incognito") as Incognito;
  incognito.hidden = true;
  screen = document.createElement("ct-screen") as Screen;
  screen.hidden = true;
  findbar = document.createElement("ct-findbar") as FindBar;
  findbar.hidden = true;
  bookmarksBar = document.createElement("ct-bookmarksbar") as BookmarksBar;
  bookmarksBar.hidden = true;
  findbar.onClose = () => {
    bar.hidden = false;
  };
  // Locked incognito tabs (P4 Task 14): the page area covered until Touch ID or the password.
  const unlock = h("button", { class: "button primary", type: "button" }, t("unlock_incognito_tabs"));
  unlock.addEventListener("click", async () => {
    unlock.disabled = true;
    await call<boolean>("incognito_unlock").catch(() => false);
    unlock.disabled = false;
  });
  lockCover = h("div", { class: "lock-cover", hidden: true }, h("section", { class: "lock-note" }, icon("lock"), unlock));
  document.body.append(strip, bar, findbar, bookmarksBar, problem, incognito, screen, lockCover);
  strip.onNewTab = () => bar.focusOmnibox();
  setNotifier((text, action) => bar.note(text, action));
  setOmnibox((text) => bar.typeInto(text));
}

/** A web page shows in `tab`: find has something to search. */
function findable(tab: Snapshot["tabs"][number] | null): boolean {
  return !!tab && /^https?:\/\//.test(tab.url) && !tab.problem;
}

/** Find in page: the bar takes the toolbar's row (Android FindBar), for web pages only. */
function openFind(): void {
  if (!activeTab || !findable(activeTab)) return;
  findUrl = activeTab.url;
  bar.hidden = true;
  findbar.show(activeTab.id, activeTab.incognito);
}

function render(snapshot: Snapshot): void {
  activeId = snapshot.active;
  strip.render(snapshot);
  const active = snapshot.tabs.find((t) => t.id === snapshot.active) ?? null;
  activeTab = active;
  // Another tab, another page, a screen: the find bar closes and its tab loses the highlights.
  if (findbar.tabId !== null && (findbar.tabId !== active?.id || active?.url !== findUrl || !findable(active))) {
    findbar.close();
  }
  bar.render(active);
  bookmarksBar.render(active);
  const locked = snapshot.locked && !!active?.incognito;
  const covering = locked && lockCover.hidden;
  lockCover.hidden = !locked;
  problem.render(locked ? null : active);
  incognito.render(locked ? null : active);
  screen.render(locked ? null : active);
  if (covering) (lockCover.querySelector("button") as HTMLButtonElement).focus();
}

/** The avatar and Settings › Profiles as the profiles are now; another active one (`running` of its
 * downloads on their way) also ends what was asked about the old one's lists. */
async function profilesChanged(running: number): Promise<void> {
  const list = await call<ProfileList>("profiles_list");
  const other = showProfile(list.active);
  if (other) {
    closeDialogs();
    bar.profileOpened(running);
  }
  bar.setProfile(list);
  // A list drawn before this was known was searched for the other profile.
  if (screen.shows("settings") || (other && (screen.shows("history") || screen.shows("downloads")))) screen.refresh();
}

async function start(): Promise<void> {
  // macOS: the window buttons sit at the left of the tab strip (src-tauri/src/window.rs).
  if (/Mac/.test(navigator.userAgent)) document.documentElement.classList.add("mac");
  await call("boot", { locale: navigator.language, utcOffsetMinutes: -new Date().getTimezoneOffset() });
  const text = await call<{ locale: string; rtl: boolean; strings: Record<string, string> }>("strings");
  setStrings(text.locale, text.strings);
  document.documentElement.lang = text.locale;
  document.documentElement.dir = text.rtl ? "rtl" : "ltr";
  build();
  await listen<Snapshot>("tabs-changed", render);
  await listen<{ running: number }>("profiles-changed", (e) => void profilesChanged(e.running).catch(() => {}));
  await profilesChanged(0).catch(() => {});
  // View › Show bookmarks bar, and the bookmarks themselves (P1 Task 10).
  await listen<{ on: boolean }>("bookmarks-bar", (e) => bookmarksBar.setOn(e.on));
  await listen<null>("bookmarks-changed", () => void bookmarksBar.reload());
  await listen<{ action: string; id: number }>("bookmarks-bar-action", (e) => void bookmarksBar.act(e.action, e.id));
  bookmarksBar.setOn(await getSettings().then((s) => s.bookmarks_bar === true).catch(() => false));
  // Settings › Appearance › Toolbar button (P4 Task 9).
  const voice = await voiceAvailable();
  bar.setVoice(voice);
  await listen<{ text: string; done: boolean }>("voice", (e) => bar.heard(e.text, e.done));
  await listen<{ value: string }>("toolbar-button", (e) => bar.setShortcut(e.value, voice));
  bar.setShortcut(await getSettings().then((s) => String(s.toolbar_shortcut ?? "")).catch(() => ""), voice);
  await listen<null>("focus-omnibox", () => bar.focusOmnibox());
  // The menus' Find in page, Next match and Previous match.
  await listen<{ action: "open" | "next" | "previous" }>("find", (e) => {
    // View page source searches its own text.
    if (screen.shows("source") && sourceFind(e.action)) return;
    if (e.action === "open" || findbar.tabId === null) openFind();
    else findbar.step(e.action);
  });
  await listen<{ tab: number }>("popup-blocked", (e) => {
    if (e.tab === activeId) bar.note(t("pop_up_ad_blocked"));
  });
  // A download from a tab of this window (docs/09 §6): Show opens its folder with the file selected.
  await listen<{ id: number; state: "started" | "done" | "failed" | "saved" | "saved-cut" | "not-saved" | "taking" | "waiting"; name: string }>("download", (e) => {
    // The Downloads screen follows its files.
    if (screen.shows("downloads")) screen.refresh();
    // Full-page screenshot: until it is there, the page is gone or Cancel (page_shot.rs, at most 40 s).
    if (e.state === "taking") return bar.note(t("taking_full_page_screenshot"), { label: t("cancel"), run: () => void call("shot_cancel") }, 45_000);
    // Download page (Task 9 of the P2 plan): the copy is there at once; Open shows it in a tab.
    const open = { label: t("open"), run: () => void call("download_open", { id: e.id }) };
    if (e.state === "saved") return bar.note(t("downloaded_x", e.name), open);
    if (e.state === "saved-cut") return bar.note(t("downloaded_x_without_its_end", e.name), open);
    if (e.state === "not-saved") return bar.note(t("x_could_not_be_saved", e.name));
    // Large files wait for Wi-Fi: the file is in Downloads, Paused.
    if (e.state === "waiting") {
      bar.downloadEvent(e.state);
      return bar.note(`${e.name}: ${t("paused_waiting_for_the_network")}`);
    }
    bar.downloadEvent(e.state);
    if (e.state === "started") bar.note(t("downloading_x", e.name));
    else if (e.state === "done") bar.note(t("downloaded_x", e.name), { label: t("show"), run: () => void call("download_show", { id: e.id }) });
    else bar.note(t("x_could_not_be_downloaded", e.name));
  });
  // The overlay's suggestion list (Task 6 of the P1 plan).
  await listen<{ kind: string; action: string; index?: number }>("overlay-event", (e) => {
    if (e.kind === "suggest") bar.suggestEvent(e);
    else if (e.kind === "bookmark") bar.bookmarkChanged(e.action);
    else if (e.kind === "profiles") bar.note(t("could_not_change_profile"));
  });
  await listen<{ kind: string; back: boolean }>("overlay-closed", (e) => {
    if (e.kind === "suggest") bar.suggestClosed();
    if (e.kind === "profiles" && e.back) bar.focusProfile();
  });
  // A page asks for a sheet (Task 6 of the P2 plan): the app sends it for the active tab only.
  await listen<{ id: number; kind: string; data: Record<string, unknown> }>("prompt", (e) => {
    if (e.kind === "signin") bar.showSignin({ id: e.id, ...e.data } as SigninData);
    if (e.kind === "permission") bar.showPermission({ id: e.id, ...e.data } as PermissionData);
    if (e.kind === "app") bar.showApp({ id: e.id, ...e.data } as AppData);
  });
  // ⌘D on a saved page: the edit sheet, as the star.
  await listen<null>("bookmark-edit", () => void bar.editBookmark());
  // A short message from the app (Bookmark this page).
  // `tab`: a tab opened behind; Switch shows it.
  // `undo`: a rule Block element stored; Undo takes it out again.
  // `closed`: the person closed tabs; Undo brings them back.
  // `site`: the data saver lets it through now; Undo puts its earlier choice for Images back.
  await listen<{ text: string; tab?: number; undo?: string; closed?: boolean; site?: string; images?: string }>("note", (e) => {
    const { tab, undo, site, images } = e;
    if (site !== undefined) {
      const back = async () => {
        await core("sites.setSitePermission", { url_or_host: site, permission: "Images", state: images });
        await call("site_changed", { site });
      };
      return bar.note(e.text, { label: t("undo"), run: () => void back() });
    }
    if (e.closed) return bar.note(e.text, { label: t("undo"), run: () => void call("tab_undo_close") });
    if (undo !== undefined) return bar.note(e.text, { label: t("undo"), run: () => void call("filter_undo", { rule: undo }) });
    bar.note(e.text, tab === undefined ? undefined : { label: t("switch_to_tab"), run: () => void call("tab_activate", { id: tab }) });
  });
  // File › Search your tabs (⌘⇧A): the strip's panel.
  await listen<null>("search-tabs", () => strip.openSearch());
  // A new group (the tab menu) opens its panel with the name field focused (P4 Task 5).
  await listen<{ id: number; focus: boolean }>("group-panel", (e) => strip.openGroupPanel(e.id, e.focus));
  // A tab was closed or reopened: Recent tabs draws again.
  await listen<null>("closed-changed", () => {
    if (screen.shows("recent")) screen.refresh();
  });
  // Lists finished downloading: a screen showing them draws again.
  await listen<unknown>("filters-changed", () => screen.refresh());
  const snapshot = await call<Snapshot>("tabs");
  if (snapshot.tabs.length === 0) {
    // The first run opens the welcome page (P4 Task 12); else the new tab page, typing ready.
    const first = await call<string>("first_url").catch(() => "");
    const id = await call<number>("tab_open", { url: "", incognito: false });
    if (first) await call("tab_navigate", { id, input: first });
    else bar.focusOmnibox();
  } else {
    render(snapshot);
  }
}

start().catch((error) => {
  // Before the text is in, `t` gives the key; the error itself still shows.
  document.body.replaceChildren(h("p", { class: "fatal", role: "alert" }, t("ctbrowser_could_not_start", String(error))));
});
