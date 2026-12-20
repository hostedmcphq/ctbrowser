// A fake app for preview/index.html: three tabs (blank, a page, one loading) and the core's
// domain-first address. ?incognito=1 makes the page tab incognito. ?url=ctbrowser://settings/privacy
// (any screen address) makes the first tab that screen, with the small fixed data below, so the
// screens can be looked at in a browser (docs/superpowers/plans/2026-12-12-desktop-screens-redesign.md).
const params = new URLSearchParams(location.search);
const incognito = params.has("incognito");
const screen = params.get("url");
const tab = (id, url, title, extra = {}) => ({ id, url, title, loading: false, incognito: false, can_back: false, can_forward: false, problem: null,
  blocked: 0, trackers: 0, site_enabled: true, favicon: "", audible: false, zoom: 0, offline: false, reader: false, readerable: false, ...extra });
const snapshot = {
  tabs: [
    tab(1, screen ?? "about:blank", ""),
    tab(2, "https://www.riverside-daily.pages.dev/weather", "Weekend weather: sunny, with a light wind from the sea", { can_back: true, incognito }),
    tab(3, "https://news.example.com/", "", { loading: true }),
  ],
  groups: [],
  active: screen ? 1 : 2,
};
const now = Date.now();
const hour = 3_600_000;
let settings = {
  adblock: true, search_engine: "duckduckgo", suggestions: true, trending: true, https_first: true,
  secure_dns: "off", secure_dns_strict: false, do_not_track: false, gpc: true, block_webrtc: false,
  clear_on_exit: false, clear_on_exit_types: "", restore_tabs: true, text_zoom: 100, download_ask: false,
  filter_preset: "Standard", bookmarks_bar: false,
};
const core = {
  "settings.getSettings": () => settings,
  "settings.saveSettings": (a) => void (settings = a.settings),
  "omnibox.displayUrl": () => ({ sub: "www.", domain: "riverside-daily.pages.dev", rest: "/weather" }),
  "adblock.engineStatus": () => ({ Ready: { rules: 182_340, lists: 12, built_at_ms: now - 2 * hour } }),
  "adblock.statsSummary": () => [{ requests_blocked: 412 }, { requests_blocked: 380 }],
  "adblock.myFilters": () => ({ text: "||ads.example.net^\nnews.example.com##.promo", rules: 2 }),
  "filters.listFilters": () => [
    { id: "easylist", title: "EasyList", url: "", group: "ads", enabled: true, builtin: true, rule_count: 61_000, last_updated_at: now - 2 * hour, last_error: null },
    { id: "easyprivacy", title: "EasyPrivacy", url: "", group: "privacy", enabled: true, builtin: true, rule_count: 42_000, last_updated_at: now - 2 * hour, last_error: null },
  ],
  "history.listHistory": () => [
    { id: 3, url: "https://www.riverside-daily.pages.dev/weather", title: "Weekend weather: sunny, with a light wind from the sea", visited_at: now - hour },
    { id: 2, url: "https://docs.example.org/guide/start", title: "Getting started", visited_at: now - 3 * hour },
    { id: 1, url: "https://news.example.com/", title: "News", visited_at: now - 30 * hour },
  ],
  "history.searchHistory": () => [],
  "bookmarks.listFolders": () => [
    { id: 1, parent_id: null, is_folder: true, url: null, title: "", position: 0 },
    { id: 4, parent_id: 1, is_folder: true, url: null, title: "Reading", position: 0 },
  ],
  "bookmarks.listChildren": (a) =>
    a.parent_id === 4
      ? [{ id: 6, parent_id: 4, is_folder: false, url: "https://docs.example.org/guide/start", title: "Getting started", position: 0 }]
      : [
          { id: 4, parent_id: 1, is_folder: true, url: null, title: "Reading", position: 0 },
          { id: 5, parent_id: 1, is_folder: false, url: "https://www.riverside-daily.pages.dev/weather", title: "Weekend weather", position: 1 },
        ],
  "downloads.listDownloads": () => [
    { id: 2, url: "https://files.example.org/report.pdf", file_name: "report.pdf", mime_type: "application/pdf", total_bytes: 1_240_000, status: "Done", local_uri: "/tmp/report.pdf", created_at: now - hour },
    { id: 1, url: "https://files.example.org/big.zip", file_name: "big.zip", mime_type: "application/zip", total_bytes: null, status: "Failed", local_uri: null, created_at: now - 26 * hour },
  ],
  "sites.listSiteSettings": () => [],
  "sites.getSiteSettings": (a) => ({ host: a.url_or_host, adblock: true, user_agent: "" }),
};
const calls = {
  tabs: () => snapshot,
  about_info: () => ({ version: "0.1.0" }),
  default_browser: () => ({ supported: true, is_default: false }),
  filters_updating: () => false,
  secure_dns_info: () => ({ needs_restart: false }),
  favicons: () => ({}),
  closed_tabs: () => [],
  downloads_recent: () => [],
  screen_menu: () => null,
  privacy_report: () => ({
    site: "https://news.example.com/",
    blocked: 3,
    blocked_sites: [{ site: "ads.example.net", count: 3, trackers: 2 }],
    other_sites: [{ site: "cdn.example.org", count: 12, trackers: 0 }],
    overflow: 0,
    cookies: [{ name: "session", value: "a1b2c3" }],
    same_page: true,
  }),
  privacy_storage: () => ({ local: [{ key: "theme", size: 4, value: "dark" }], session: [], idb: [], caches: [], sw: [] }),
};
window.__TAURI_INTERNALS__ = {
  metadata: { currentWebview: { label: "chrome-w1" } },
  transformCallback: () => 1,
  invoke: async (cmd, args) => {
    // The app hands the chrome its text (src-tauri/src/i18n.rs); the preview reads the English file.
    if (cmd === "strings") return { locale: "en", rtl: false, strings: await (await fetch("../ui/i18n/en.json")).json() };
    if (cmd === "plugin:event|listen") return 1;
    if (cmd === "ct_call") {
      const run = core[args.method];
      return JSON.stringify({ ok: run ? (run(JSON.parse(args.args ?? "{}")) ?? null) : null });
    }
    return calls[cmd] ? calls[cmd](args) : null;
  },
};
