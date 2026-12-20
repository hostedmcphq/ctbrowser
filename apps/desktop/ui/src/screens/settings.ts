// Settings by group (docs/10 §5, docs/decisions/2026-12-07-settings-kategori.md; Android
// SettingsScreen.kt) in the desktop shell (docs/superpowers/specs/2026-12-12-desktop-screens-redesign-design.md):
// the sidebar lists the groups, the column shows one. Settings opens on Ad blocking, the first
// group. Only what desktop does shows (R-26): Appearance waits for theme and language on desktop.
import { call, core } from "../ipc.js";
import { engineMark, h, siteLetter } from "../dom.js";
import { t } from "../i18n.js";
import {
  ENGINES,
  RESOLVERS,
  clearKinds,
  clearOnExitWith,
  getSettings,
  ownEngineHost,
  resolverAddressOk,
  secureDnsChoice,
  setSetting,
  showDefaultTile,
  textSizes,
  type Settings,
} from "../settings.js";
import { voiceAvailable } from "../voice.js";
import { renderAdblockMain } from "./adblock.js";
import { backupSettings } from "./backup.js";
import { marked, matches } from "./find.js";
import { profilesSettings } from "./profiles.js";
import { card, go, headerSearch, note, notify, os, page, plainPage, redraw, row, selectRow, setSidebarCurrent } from "./kit.js";
import { registerScreen, registerShellView, registerSidebarFoot } from "./screen.js";

/** The languages on offer, Android's Language.kt SUPPORTED in its order, each in its own words
 * (data, not keys; src-tauri i18n.rs LANGUAGES). */
const LANGUAGES: [string, string][] = [
  ["en", "English"],
  ["id", "Bahasa Indonesia"],
  ["es-419", "Español (Latinoamérica)"],
  ["pt-BR", "Português (Brasil)"],
  ["de", "Deutsch"],
  ["fr", "Français"],
  ["ru", "Русский"],
  ["tr", "Türkçe"],
  ["ja", "日本語"],
  ["ko", "한국어"],
  ["hi", "हिन्दी"],
  ["vi", "Tiếng Việt"],
  ["ar", "العربية"],
];

export type Group = "profiles" | "search" | "privacy" | "appearance" | "tabs" | "downloads" | "accessibility" | "backup";

/** The groups' titles (literal keys, so tool/make_desktop_strings.py finds them). */
const GROUPS: Record<Group, () => string> = {
  profiles: () => t("profiles"),
  search: () => t("search"),
  privacy: () => t("privacy_and_security"),
  appearance: () => t("appearance"),
  tabs: () => t("tabs_and_browsing"),
  downloads: () => t("downloads"),
  accessibility: () => t("accessibility"),
  backup: () => t("backup_and_restore"),
};

function isGroup(sub: string): sub is Group {
  return sub in GROUPS;
}

/** The group's title, for the search's section headings. */
export function groupTitle(group: Group): string {
  return GROUPS[group]();
}

/** Toolbar button (Appearance): Share, Voice search where it works, or None. New tab and Bookmark,
 * which desktop has elsewhere, read as None (toolbar.ts shortcutShown). */
async function toolbarButton(s: Settings): Promise<HTMLElement> {
  const voice = await voiceAvailable();
  const options: [string, string][] = [["share", t("share")], ...(voice ? [["voice", t("search_by_voice")] as [string, string]] : []), ["none", t("none")]];
  const stored = String(s.toolbar_shortcut ?? "");
  return selectRow({
    title: t("toolbar_button"),
    value: options.some(([id]) => id === stored) ? stored : "none",
    options,
    onChange: (v) => void setSetting("toolbar_shortcut", v),
  });
}

/** Large files wait for Wi-Fi (Downloads; Android's options): Off, or files over 20, 100 or 500 MB. */
function wifiWait(s: Settings): HTMLElement {
  const options: [string, string][] = [["0", t("off")], ...[20, 100, 500].map((mb) => [String(mb), t("files_over_x_mb", mb)] as [string, string])];
  const stored = String(s.download_wifi_only_mb ?? 0);
  return selectRow({
    title: t("large_files_wait_for_wi_fi"),
    subtitle: t("large_files_wait_explained"),
    value: options.some(([id]) => id === stored) ? stored : "0",
    options,
    onChange: (v) => void setSetting("download_wifi_only_mb", Number(v)),
  });
}

/** Data saver (Tabs and browsing; docs/superpowers/specs/2026-12-19-data-saver-design.md): the core
 * holds images, videos and list updates back, from the next page on. */
function dataSaver(s: Settings): HTMLElement {
  return selectRow({
    title: t("data_saver"),
    subtitle: t("data_saver_explained"),
    value: ["mobile", "always"].includes(s.data_saver) ? s.data_saver : "off",
    options: [
      ["off", t("off")],
      ["mobile", t("on_metered_networks")],
      ["always", t("always")],
    ],
    onChange: (v) => void setSetting("data_saver", v),
  });
}

/** Homepage (Tabs and browsing): blank is the new tab page; an address is saved on Enter or when
 * the field loses focus, only when it starts with http:// or https:// (homepage_check). */
function homepage(s: Settings): HTMLElement {
  const stored = String(s.homepage ?? "");
  const field = h("input", {
    class: "field",
    type: "text",
    spellcheck: "false",
    autocomplete: "off",
    "aria-label": t("homepage"),
    placeholder: t("new_tab_page"),
  });
  field.value = stored;
  const problem = h("p", { class: "problem", role: "alert", hidden: true }, t("homepage_must_be_a_web_address"));
  let saved = stored;
  const use = async (): Promise<void> => {
    let home: string;
    try {
      home = await call<string>("homepage_check", { input: field.value });
    } catch {
      problem.hidden = false;
      return;
    }
    problem.hidden = true;
    if (home === saved) return;
    await setSetting("homepage", home);
    saved = home;
    field.value = home;
  };
  field.addEventListener("keydown", (e) => {
    if (e.key === "Enter") void use();
  });
  field.addEventListener("blur", () => void use());
  return h(
    "div",
    { class: "row field-row titled" },
    h("span", { class: "row-title" }, t("homepage")),
    h("div", { class: "field-line" }, field),
    problem,
  );
}

/** Saves a Secure DNS field; Windows decides the proxy when CTBrowser opens, so it says so. */
async function saveDns(field: string, value: unknown): Promise<void> {
  await setSetting(field, value);
  const info = await call<{ needs_restart: boolean }>("secure_dns_info");
  if (info.needs_restart) notify(t("secure_dns_next_start"));
  redraw();
}

/** Secure DNS and Only use Secure DNS (Android SettingsScreen.privacy, docs/09 §10.4). Custom
 * shows an address field under the select; only a valid address is saved, and the select keeps
 * Custom while the field shows. */
function secureDns(s: Settings): HTMLElement {
  const stored = String(s.secure_dns ?? "cloudflare");
  const custom = stored.startsWith("https://");
  const field = h("input", {
    class: "field",
    type: "text",
    spellcheck: "false",
    autocomplete: "off",
    "aria-label": t("custom_resolver_title"),
    placeholder: t("custom_resolver_hint"),
  });
  field.value = custom ? stored : "";
  const problem = h("p", { class: "problem", role: "alert", hidden: true }, t("secure_dns_address_must_start"));
  const use = async (): Promise<void> => {
    if (!resolverAddressOk(field.value)) {
      problem.hidden = false;
      return;
    }
    problem.hidden = true;
    await saveDns("secure_dns", field.value.trim());
  };
  field.addEventListener("keydown", (e) => {
    if (e.key === "Enter") void use();
  });
  const address = h(
    "div",
    { class: "row field-row", hidden: !custom },
    h("div", { class: "field-line" }, field, h("button", { class: "button", type: "button", onclick: () => void use() }, t("use_address"))),
    problem,
  );
  const options: [string, string][] = [["off", t("off")], ...RESOLVERS, ["custom", t("custom_resolver")]];
  return card(
    selectRow({
      title: t("secure_dns"),
      subtitle: t("secure_dns_explained"),
      value: secureDnsChoice(stored),
      options,
      onChange: async (picked) => {
        if (picked === "custom") {
          address.hidden = false;
          field.focus();
          return;
        }
        address.hidden = true;
        problem.hidden = true;
        if (picked !== stored) await saveDns("secure_dns", picked);
      },
    }),
    address,
    stored === "off"
      ? null
      : row({
          title: t("only_secure_dns"),
          subtitle: t("only_secure_dns_explained"),
          checked: !!s.secure_dns_strict,
          onSwitch: (on) => void saveDns("secure_dns_strict", on),
        }),
  );
}

/** The search engine, and one of the person's own (docs/09 §11.2): Custom address shows a field
 * under the select; only an address with `%s` where the search words go is saved. */
function searchEngine(s: Settings): HTMLElement[] {
  const host = ownEngineHost(s.search_engine);
  const value = host ? "custom" : ENGINES.some(([id]) => id === s.search_engine) ? s.search_engine : "duckduckgo";
  const rule = t("search_engine_address_rule", "%s");
  const field = h("input", {
    class: "field",
    type: "text",
    spellcheck: "false",
    autocomplete: "off",
    "aria-label": rule,
    placeholder: "https://example.com/search?q=%s",
  });
  field.value = host ? s.search_engine : "";
  const problem = h("p", { class: "problem", role: "alert", hidden: true }, rule);
  const save = async (engine: string): Promise<void> => {
    await setSetting("search_engine", engine);
    redraw();
  };
  const use = async (): Promise<void> => {
    const address = await core<string | null>("omnibox.engineAddress", { text: field.value });
    problem.hidden = address !== null;
    if (address !== null) await save(address);
  };
  field.addEventListener("keydown", (e) => {
    if (e.key === "Enter") void use();
  });
  const address = h(
    "div",
    { class: "row field-row", hidden: !host },
    h("div", { class: "field-line" }, field, h("button", { class: "button", type: "button", onclick: () => void use() }, t("use_address"))),
    problem,
  );
  return [
    selectRow({
      title: t("search_engine"),
      mark: host ? siteLetter("site-letter small", host, host) : engineMark(value),
      value,
      options: [...ENGINES, ["custom", host || t("custom_address")]],
      onChange: async (picked) => {
        address.hidden = picked !== "custom";
        if (picked === "custom") field.focus();
        else await save(picked);
      },
    }),
    address,
  ];
}

/** Each group's cards, in Android's order; the Settings search draws them too. */
export const GROUP_RENDERERS: Record<Group, (s: Settings) => Promise<HTMLElement[]>> = {
  profiles: profilesSettings,
  search: async (s) => [
    card(
      ...searchEngine(s),
      row({
        title: t("search_suggestions"),
        subtitle: t("sends_what_you_type_to_your"),
        checked: s.suggestions !== false,
        onSwitch: (on) => void setSetting("suggestions", on),
      }),
      row({
        title: t("trending_searches"),
        subtitle: t("trending_searches_explained"),
        checked: s.trending !== false,
        onSwitch: (on) => void setSetting("trending", on),
      }),
    ),
  ],
  privacy: async (s) => {
    const kinds = clearKinds(s.clear_on_exit_types);
    const kindRows = !s.clear_on_exit
      ? []
      : (
          [
            ["tabs", t("open_tabs")],
            ["history", t("history")],
            ["cookies", t("cookies_and_site_data")],
            ["cache", t("cached_images_and_files")],
          ] as const
        ).map(([kind, title]) =>
          row({
            title,
            checked: kinds.has(kind),
            onSwitch: async (on) => {
              const now = await getSettings();
              await setSetting("clear_on_exit_types", clearOnExitWith(now.clear_on_exit_types, kind, on));
            },
          }),
        );
    const cards = [
      card(
        row({ title: t("clear_browsing_data"), subtitle: t("history_cookies_and_cached_files"), onClick: () => go("ctbrowser://history/clear") }),
        row({ title: t("site_settings"), subtitle: t("site_settings_explained"), onClick: () => go("ctbrowser://site-settings") }),
        row({
          title: t("always_use_secure_connections"),
          subtitle: t("always_use_secure_connections_explained"),
          checked: s.https_first !== false,
          onSwitch: (on) => void setSetting("https_first", on),
        }),
      ),
      secureDns(s),
      card(
        row({ title: t("send_do_not_track"), subtitle: t("send_do_not_track_explained"), checked: !!s.do_not_track, onSwitch: (on) => void setSetting("do_not_track", on) }),
        row({ title: t("ask_sites_not_to_sell_my_data"), subtitle: t("global_privacy_control"), checked: s.gpc !== false, onSwitch: (on) => void setSetting("gpc", on) }),
        row({ title: t("block_webrtc"), subtitle: t("block_webrtc_explained"), checked: !!s.block_webrtc, onSwitch: (on) => void setSetting("block_webrtc", on) }),
      ),
      card(
        row({
          title: t("clear_data_on_exit"),
          subtitle: t("clear_data_on_exit_ios"),
          checked: s.clear_on_exit,
          onSwitch: async (on) => {
            await setSetting("clear_on_exit", on);
            redraw();
          },
        }),
        ...kindRows,
      ),
      // Lock incognito tabs when you leave (P4 Task 14): macOS asks Touch ID or the password.
      ...(os() === "macos"
        ? [
            card(
              row({
                title: t("lock_incognito_tabs"),
                subtitle: t("lock_incognito_tabs_explained_mac"),
                checked: !!s.incognito_lock,
                onSwitch: (on) => void setSetting("incognito_lock", on),
              }),
            ),
          ]
        : []),
    ];
    // Safe Browsing is always on, as on Android (no switch): WebKit's fraudulent-site warning on
    // macOS, SmartScreen on Windows; WebKitGTK has none.
    if (os() === "linux") cards.push(note(t("safe_browsing_not_on_linux")));
    return cards;
  },
  // Appearance (P4 Task 7), between Privacy and security and Tabs and browsing as on Android. A
  // new language reloads the chrome (src-tauri appearance.rs).
  appearance: async (s) => [
    card(
      selectRow({
        title: t("theme"),
        value: ["light", "dark"].includes(s.theme) ? s.theme : "system",
        options: [
          ["system", t("same_as_device")],
          ["light", t("light")],
          ["dark", t("dark")],
        ],
        onChange: (v) => void setSetting("theme", v),
      }),
      selectRow({
        title: t("language"),
        value: LANGUAGES.some(([tag]) => tag === s.language) ? s.language : "",
        options: [["", t("device_language")], ...LANGUAGES],
        onChange: (v) => void setSetting("language", v),
      }),
      await toolbarButton(s),
    ),
  ],
  tabs: async (s) => [
    card(
      row({
        title: t("reopen_tabs_on_start"),
        subtitle: t("incognito_tabs_never_reopen"),
        checked: s.restore_tabs,
        onSwitch: (on) => void setSetting("restore_tabs", on),
      }),
      // Tabs kept in memory (P4 Task 6): past it, the oldest background tabs reload when picked.
      selectRow({
        title: t("tabs_kept_in_memory"),
        value: String(s.max_live_tabs),
        options: [
          ["0", t("automatic_from_this_device_s_memory")],
          ...Array.from({ length: 19 }, (_, i): [string, string] => [String(i + 2), String(i + 2)]),
        ],
        onChange: (v) => void setSetting("max_live_tabs", Number(v)),
      }),
      homepage(s),
    ),
    card(dataSaver(s)),
  ],
  downloads: async (s) => [
    card(
      row({ title: t("downloads"), subtitle: t("files_you_downloaded"), onClick: () => go("ctbrowser://downloads") }),
      row({ title: t("ask_before_downloading"), checked: s.download_ask, onSwitch: (on) => void setSetting("download_ask", on) }),
      wifiWait(s),
    ),
  ],
  backup: backupSettings,
  accessibility: async (s) => [
    card(
      selectRow({
        title: t("text_size"),
        subtitle: t("text_size_explained"),
        value: String(Number(s.text_zoom ?? 100)),
        options: textSizes(),
        onChange: async (picked) => {
          await setSetting("text_zoom", Number(picked));
          redraw();
        },
      }),
    ),
  ],
};

registerScreen("settings", async (sub, host) => {
  if (!isGroup(sub)) return renderAdblockMain(host);
  const s = await getSettings();
  const body = page(GROUPS[sub]());
  body.append(...(await GROUP_RENDERERS[sub](s)));
  host.append(body);
});

/** The search text, kept across a redraw (a setting changed from the results); and the address it
 * was typed on, so going to another page starts without it. */
let query = "";
let queryAt = "";

/** The rows of a page's cards whose title or subtitle matches `q`, titles marked; a Secure DNS
 * address field travels with its select. */
function hitsIn(nodes: HTMLElement[], q: string): HTMLElement[] {
  const hits: HTMLElement[] = [];
  for (const node of nodes) {
    const cards = node.classList.contains("card") ? [node] : [...node.querySelectorAll<HTMLElement>(".card")];
    for (const c of cards) {
      for (const child of [...c.children] as HTMLElement[]) {
        const title = child.querySelector(".row-title");
        if (!title) continue;
        const text = title.textContent ?? "";
        if (!matches(`${text} ${child.querySelector(".row-sub")?.textContent ?? ""}`, q)) continue;
        title.replaceChildren(...marked(text, q));
        hits.push(child);
        const next = child.nextElementSibling;
        if (next instanceof HTMLElement && next.classList.contains("field-row")) hits.push(next);
      }
    }
  }
  return hits;
}

/** Every page's matching rows under the page's name: Ad blocking, then the groups in sidebar order. */
async function results(host: HTMLElement, q: string): Promise<void> {
  const s = await getSettings();
  const adblock = h("div");
  await renderAdblockMain(adblock);
  const pages: [string, HTMLElement[]][] = [[t("ad_blocking"), [adblock]]];
  for (const group of Object.keys(GROUPS).filter(isGroup)) pages.push([GROUPS[group](), await GROUP_RENDERERS[group](s)]);
  const body = plainPage();
  for (const [name, nodes] of pages) {
    const hits = hitsIn(nodes, q);
    if (hits.length > 0) body.append(h("h2", { class: "group-title" }, name), card(...hits));
  }
  if (body.childElementCount === 0) body.append(h("p", { class: "screen-empty" }, t("no_settings_match")));
  host.append(body);
}

// Search settings, in the header of every Settings-shell page; while there is a search, the
// column shows its results and no sidebar item is current. The address does not change.
registerShellView("settings", async (host, address) => {
  if (address !== queryAt) query = "";
  headerSearch({
    placeholder: t("search_settings"),
    value: query,
    onInput: (q) => {
      query = q;
      queryAt = address;
      redraw();
    },
  });
  if (query.trim() === "") return false;
  setSidebarCurrent(null);
  await results(host, query);
  return true;
});

// Android SettingsScreen's default browser tile; on desktop it sits under the Settings sidebar
// until CTBrowser is the default.
registerSidebarFoot("settings", async () => {
  const browser = await call<{ supported: boolean; is_default: boolean }>("default_browser");
  if (!showDefaultTile(browser)) return null;
  return h(
    "div",
    { class: "shell-default" },
    h("p", {}, t("links_from_other_apps_open_here")),
    h(
      "button",
      {
        class: "button",
        type: "button",
        onclick: async () => {
          try {
            await call("default_browser_set");
          } catch {
            // macOS said no, or the person kept the other browser: the offer stays.
          }
          redraw();
        },
      },
      t("make_ctbrowser_your_default"),
    ),
  );
});
