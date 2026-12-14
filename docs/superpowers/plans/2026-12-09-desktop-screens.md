# Desktop week 34: screens and 13 languages Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The desktop app gets the phone apps' screens (Settings by group, Ad blocking, Filter lists, My filters, History, Clear browsing data, Bookmarks, Downloads, About) and shows all of its text in the 13 languages. This closes docs/08 row 34 ("Layar ... | Paritas layar") and the week 33 carry-overs: history recording, Ask before downloading, no Show for failed downloads, and clear on exit.

**Architecture:** A screen is a tab whose address is `ctbrowser://<screen>[/<sub>]`. The chrome webview draws it and fills the window while it shows, as it already does for the blocked page (layout::chrome_fills). This means screens get the chrome's IPC and no new capability. The page webview is never pointed at a `ctbrowser://` address. Screens read and write the core through `ct_call`, the same JSON door the phones use. Rust adds the per-OS pieces the core cannot do: HTTP for filter lists, the save panel, clearing site data, and opening files. Text comes from Android `strings.xml` through a generator that writes one JSON per locale. Rust loads that JSON for the native menus and hands it to the chrome.

**Tech Stack:** Tauri 2.13 (multiwebview), TypeScript 7 compiled by tsc without a bundler, ct_core (Rust), objc2 (macOS), webkit2gtk/soup3/gtk (Linux), windows 0.62 and webview2-com (Windows), Python 3 for the generator.

**Spec:**
- ADR-31: `docs/decisions/2026-12-07-desktop-tauri.md`
- `docs/superpowers/plans/2026-12-08-desktop-app.md`, Global Constraints: localization in week 34 from strings.xml, as on iOS
- docs/10 §5 and `docs/decisions/2026-12-07-settings-kategori.md`: the Settings main page lists groups only; a switch shows only once its feature works (R-26, ADR-19)
- docs/09
- The Android screens as the copy and behaviour source: `apps/android/app/src/main/kotlin/com/ctbrowser/{settings,adblock,history,bookmarks,downloads}/`

## Global Constraints

- **UI text:**
  - Every string the person sees comes from Android `res/values*/strings.xml`, with the key the Android screen uses for the same thing.
  - Desktop-only text goes in `apps/desktop/strings/values*/strings.xml`, written in all 13 locales of `tool/locales.json` (the iOS precedent: `apps/ios/strings`).
  - No English literal in TS or Rust UI code. No em dash.
- **Settings:** a setting shows on desktop only when desktop enforces it (R-26). Appearance and Accessibility stay hidden this week (no theme override, no language picker, no text zoom before week 35). These stay hidden too: suggestions, trending, Site settings, HTTPS-first, Do Not Track, GPC, WebRTC, homepage, tabs kept in memory, Wi-Fi wait, and reading list.
- **Security:**
  - The chrome capability stays `webviews: ["chrome-*"]`, and the CSP stays unchanged.
  - Page webviews still load only http, https and about:blank.
  - `ctbrowser://` is handled by the app and never loaded into a webview.
  - Page text (titles, URLs, file names) enters the DOM only as text nodes (`dom.ts h()`).
- **Dependencies:**
  - No crate that is not already in the desktop build's tree for that OS. Allowed: objc2-app-kit (macOS, via tao), gtk and soup3 (Linux, via tao/webkit2gtk), and new features of `windows`/`objc2-foundation`.
  - Each new direct dependency gets a one-line no-regret quick check in the ledger.
- **Size:** report the release binary and DMG delta against week 33 (docs/09 §8.5) in the docs task.
- **Tests:**
  - e2e runs only through `tool/desktop_e2e.sh` with `run_in_background`, hidden windows, and `CT_DESKTOP_DATA`/`CT_DESKTOP_DOWNLOADS` temp folders. Nothing writes into the owner's real folders.
  - Linux is checked with `nice -n 19 tool/linux_dev.sh` (Docker started with `open -g -a Docker`, stopped after with `docker desktop stop`). Windows is checked through `apps/desktop/wincheck/`.
- **Commits:** local commits on `native-apps`, trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. No push.

## Review Focus

- **Two windows on the same settings group:** a change in one window must not be undone by a save from the other. Every change re-reads the settings before it saves (`setSetting`, Task 3).
- **Unknown screen addresses:** an address like `ctbrowser://nope`, typed or restored from a session, gives the toolbar's error, not a blank full-window chrome. A known root with an unknown sub shows the root page (Task 2).
- **Incognito and app addresses:** an incognito tab, `about:blank` and `ctbrowser://` addresses never reach history. A screen opened from an incognito tab opens as a normal tab (Tasks 2 and 6).
- **Filter update offline or not modified:** an update with no network, or with HTTP 304, marks only the affected lists (`last_error`), keeps the old rules, and the screen leaves "Updating lists" (Task 5).
- **Download cancelled in the save panel:** leaves no record, no file and no note. Incognito always asks, even with the switch off (Task 8).

---

### Task 1: Text in 13 languages

**Files:**
- Create:
  - `tool/make_desktop_strings.py`
  - `tool/test_make_desktop_strings.py`
  - `apps/desktop/strings/values*/strings.xml` (13 folders, the `folder` values of `tool/locales.json`)
  - `apps/desktop/ui/i18n/<tag>.json` (generated)
  - `apps/desktop/src-tauri/src/i18n.rs`
  - `apps/desktop/ui/src/i18n.ts`
  - `apps/desktop/ui/test/i18n.test.mjs`
- Modify:
  - `apps/desktop/src-tauri/src/main.rs` (the `strings` command; rebuild the app menu after boot)
  - `apps/desktop/src-tauri/src/{menu.rs,commands.rs,build.rs}`
  - `apps/desktop/src-tauri/capabilities/chrome.json`
  - `apps/desktop/ui/src/{main.ts,toolbar.ts,tabstrip.ts,blocked.ts,incognito.ts}`
  - `apps/desktop/preview/mock.js`
  - `tool/check.sh` (runs `--check`)
- e2e: mode `i18n` in `src-tauri/src/e2e/mod.rs`. The env var `CT_DESKTOP_LOCALE` (e2e feature only) replaces the locale `boot_once` receives.

**Interfaces:**
- Produces (Rust):
  - `i18n::pick(tag: &str) -> &'static str`
  - `i18n::load(app: &AppHandle, tag: &str) -> Result<(), String>`
  - `i18n::tr(key: &str) -> String`
  - `i18n::tr_args(key: &str, args: &[&str]) -> String`
  - `i18n::tr_plural(key: &str, n: u64) -> String`
  - `i18n::category(lang: &str, n: u64) -> &'static str`
- Produces (command): `strings() -> { locale: String, rtl: bool, strings: HashMap<String,String> }`
- Produces (TS): `setStrings(locale: string, map: Record<string,string>)`, `t(key: string, ...args: (string|number)[]): string`, `plural(key: string, n: number, ...args: (string|number)[]): string`, `lang(): string`
- Placeholders are `{1}`, `{2}`, and so on. `{1}` of a plural is `n` unless args are given.

- [ ] **Step 1: Write the failing tests**
  - Python, `tool/test_make_desktop_strings.py`:
    - `placeholders("%1$s of %2$d") == "{1} of {2}"`
    - `placeholders("%s and %s") == "{1} and {2}"`
    - `placeholders("%d%%") == "{1}%"`
    - `read()` of a plurals node gives `key` (the other form) plus `key.one`
    - `used_keys()` finds `t("a_b")`, `plural("c", n)`, `tr("d")`, `tr_args("e", …)` and `tr_plural("f", n)`
  - Rust, `i18n.rs` tests:
    - `pick_maps_system_tags_to_our_locales`: `pick("id-ID")=="id"`, `pick("in")=="id"`, `pick("es-MX")=="es-419"`, `pick("pt-PT")=="pt-BR"`, `pick("en-GB")=="en"`, `pick("zh-CN")=="en"`, `pick("ar-EG")=="ar"`
    - `plural_categories_follow_cldr`: `category("en",1)=="one"`, `category("en",2)=="other"`, `category("ru",3)=="few"`, `category("ru",5)=="many"`, `category("ru",21)=="one"`, `category("ar",0)=="zero"`, `category("ar",2)=="two"`, `category("ar",11)=="many"`, `category("fr",0)=="one"`, `category("ja",1)=="other"`
    - `args_fill_numbered_places`
  - Node, `ui/test/i18n.test.mjs`:
    - `t` fills `{1}`/`{2}`
    - `plural` picks `key.one` for 1 in "en", falls back to `key` when the category key is missing, and puts n in `{1}`
- [ ] **Step 2: Run them and see them fail**
  - Run: `python3 -I -m unittest tool/test_make_desktop_strings.py; (cd apps/desktop/src-tauri && cargo test i18n); (cd apps/desktop && npm test)`
  - Expected: import or compile errors, because the modules do not exist.
- [ ] **Step 3: Write the generator `tool/make_desktop_strings.py`**
  - Input: Android `values*/strings.xml` plus `apps/desktop/strings/values*/strings.xml`. The desktop file wins on a duplicate key.
  - Keys: those found by `used_keys()` in `apps/desktop/ui/src/**/*.ts` and `apps/desktop/src-tauri/src/**/*.rs`.
  - Output: one `apps/desktop/ui/i18n/<tag>.json` per locale, with sorted keys.
  - Missing translations:
    - A key that is missing in English fails the run, and the error names the key.
    - A key that a language lacks gets English's text.
    - A key that one of the desktop files lacks fails the run (as `check_complete` does for iOS).
  - `--check` exits 1 when any JSON is out of date.
- [ ] **Step 4: Write `i18n.rs`**
  - `load` reads `i18n/<pick>.json` through `app.asset_resolver()`.
  - The map lives in a `OnceLock`, set at most once.
  - `tr` of an unknown key returns the key.
  - `category` covers the integer CLDR rules of the 13 locales.
- [ ] **Step 5: Wire the command and the menus**
  - `strings` is a chrome-only command: add it to `build.rs`, to `chrome.json` (`allow-strings`) and to `generate_handler!`.
  - `boot_once` calls `i18n::load` before `start`. It then calls `app.set_menu(menu::app_menu(app)?)` on the main thread.
- [ ] **Step 6: Write `i18n.ts` and move the chrome's text to keys**
  - `main.ts` calls `boot`, then `strings`, then `setStrings`. It then sets `<html lang dir>` (`dir="rtl"` for `ar`) and only then creates the elements.
  - Every literal in `toolbar.ts`, `tabstrip.ts`, `blocked.ts`, `incognito.ts`, `main.ts` and `menu.rs` becomes a key:
    - Reuse a strings.xml key when its English text matches. Menu bar items use sentence case, as in strings.xml.
    - Otherwise add a desktop key with 13 translations.
  - `preview/mock.js` answers `strings` with the generated `en.json`.
- [ ] **Step 7: Add the e2e mode `i18n`**
  - With `CT_DESKTOP_LOCALE=id-ID`, check:
    - the chrome's Back button `aria-label` equals the `id` text of its key
    - `menu::page_menu`'s first item text equals `tr("new_tab")` in Indonesian
    - `document.documentElement.lang == "id"`
  - Then run: `python3 -I tool/make_desktop_strings.py && python3 -I -m unittest tool/test_make_desktop_strings.py && tool/check.sh desktop`, and `tool/desktop_e2e.sh i18n` in the background.
  - Expected: all pass, and the e2e prints `"pass": true`.
- [ ] **Step 8: Commit**
  - Message: `feat(desktop): text in 13 languages from strings.xml`

### Task 2: Screen tabs (`ctbrowser://`)

**Files:**
- Create:
  - `apps/desktop/src-tauri/src/screens.rs`
  - `apps/desktop/ui/src/screens/screen.ts` (`<ct-screen>`: routes the active tab's address to a screen)
  - `apps/desktop/ui/src/screens/kit.ts`
  - `apps/desktop/ui/styles/screens.css`
- Modify:
  - `apps/desktop/src-tauri/src/{tabs.rs,layout.rs,menu.rs,commands.rs,build.rs,main.rs}`
  - `capabilities/chrome.json`
  - `apps/desktop/ui/src/{main.ts,icons.ts}`
  - `apps/desktop/ui/index.html`
- e2e: mode `screens`.

**Interfaces:**
- Produces (Rust):
  - `screens::ROOTS: [&str; 6] = ["settings","adblock","history","bookmarks","downloads","about"]`
  - `screens::parse(url: &str) -> Option<(&'static str, String)>`, giving the root and the rest after `/`
  - `screens::title(root: &str) -> String`, with the keys `settings`, `ad_blocking`, `history`, `bookmarks`, `downloads`, `about_ctbrowser`
  - `Tabs::open_screen(&self, app, window: u32, url: &str) -> Result<u32, String>`
  - command `screen_open(url: String)`, for the calling chrome's window
- Produces (TS):
  - `kit.ts`:
    - `page(title: string, back?: string): HTMLElement`, where `back` is the parent screen address
    - `card(...rows: Node[]): HTMLElement`
    - `row(opts: { icon?: string; title: string; subtitle?: string; value?: string; checked?: boolean; onSwitch?: (on: boolean) => void; onClick?: () => void }): HTMLElement`
    - `note(text: string): HTMLElement`
    - `choose(title: string, options: [string, string][], current: string): Promise<string | null>`
    - `prompt(title: string, opts: { initial?: string; placeholder?: string; action: string; multiline?: boolean }): Promise<string | null>`
    - `confirm(title: string, body: string, action: string): Promise<boolean>`
    - `go(url: string)`, which navigates the active tab
  - `screen.ts`: `registerScreen(root: string, render: (sub: string, host: HTMLElement) => void | Promise<void>)`

- [ ] **Step 1: Write the failing tests**
  - Rust `screens.rs`:
    - `parse_known_roots`: `parse("ctbrowser://settings/privacy") == Some(("settings","privacy".into()))` and `parse("ctbrowser://history") == Some(("history","".into()))`
    - `parse_rejects_unknown_and_other_schemes`: None for `ctbrowser://nope`, `https://settings`, `ctbrowser:settings`
  - `layout.rs`: `chrome_fills_the_window_for_a_screen`
  - e2e mode `screens`, through the menu handler's `settings` id:
    - the active tab's url is `ctbrowser://settings`
    - the chrome has a visible `ct-screen h1` with `tr("settings")`
    - the page webview's URL is `about:blank`
    - a second `settings` from the menu activates the same tab (the tab count is unchanged)
    - `tab_navigate(id, "ctbrowser://nope")` returns Err and the tab keeps its address
    - opening `ctbrowser://history` from an incognito tab gives a non-incognito tab
- [ ] **Step 2: Run them and see them fail**
  - Run: `cd apps/desktop/src-tauri && cargo test screens layout`
  - Expected: compile error, because `screens` is not defined.
- [ ] **Step 3: Implement `screens.rs`, then route `ctbrowser://` in `tabs.rs`**
  - Route at the one place a tab's address is loaded (navigate and lazy restore).
  - A known root sets `TabInfo.url` to the address and `title` to `screens::title`.
  - If the tab has a page webview, it is pointed at `about:blank`. `can_back` and `can_forward` are false. The tab is never incognito.
  - An unknown root returns `Err` before anything changes.
  - History recording (Task 6) must skip these addresses.
  - `layout::chrome_fills` is true for a screen.
  - `open_screen` picks the tab in this order:
    - a tab in this window with the same root, which it activates and navigates
    - else the active tab if it is a blank, non-incognito tab
    - else a new non-incognito tab
- [ ] **Step 4: Add the menus**
  - `page_menu` order: New tab, New incognito tab, New window, separator, Bookmarks, History, Downloads, separator, Reload, Close tab, separator, Ad blocking, Settings. This is DESIGN.md's order, less what desktop does not have.
  - App menu (macOS app submenu): Settings with `CmdOrCtrl+,`.
  - The other shortcuts come in week 35.
- [ ] **Step 5: Write the chrome side**
  - Write `screen.ts` and `kit.ts`, and add the needed Android drawable icons to `icons.ts`.
  - The switch is a `button role="switch" aria-checked`. The dialogs are `<dialog>` with focus trapped and Escape to cancel.
  - Unknown subs render the root.
  - `screens.css` per DESIGN.md:
    - a 680 px centred column with a 32 px top gap
    - h1 at 24 px weight 600
    - cards with `--radius-card`, background `--field`, and 1 px `--line` dividers
    - rows at least 56 px high
    - a visible focus ring
    - light, dark and incognito-neutral styles
  - The Settings home is a placeholder `page(t("settings"))` until Task 3.
- [ ] **Step 6: Run the checks**
  - Run: `tool/check.sh desktop`, then `tool/desktop_e2e.sh screens tabs session-restore` in the background.
  - Expected: all pass.
- [ ] **Step 7: Commit**
  - Message: `feat(desktop): screens open as ctbrowser:// tabs drawn by the chrome`

### Task 3: Settings by group

**Files:**
- Create:
  - `apps/desktop/ui/src/screens/settings.ts`
  - `apps/desktop/ui/src/settings.ts` (`getSettings`, `setSetting`)
  - `apps/desktop/ui/test/settings.test.mjs`
- Modify: `apps/desktop/ui/src/main.ts` (import)
- e2e: extend mode `screens`.

**Interfaces:**
- Consumes: `kit.ts`, `registerScreen` (Task 2)
- Produces (TS):
  - `getSettings(): Promise<Settings>`
  - `setSetting<K extends keyof Settings>(key: K, value: Settings[K]): Promise<Settings>`, which does get, then set, then `settings.saveSettings`
  - `ENGINES: [string, string][]`, the Android `ENGINES` list
  - `clearOnExitWith(csv: string, kind: string, on: boolean): string`, a port of Android `ClearOnExit.with`

- [ ] **Step 1: Write the failing tests**
  - `settings.test.mjs`:
    - `clearOnExitWith("history,cookies","tabs",true)=="tabs,history,cookies"`
    - `clearOnExitWith("tabs,history","tabs",false)=="history"`
    - unknown kinds are dropped
    - `setSetting` re-reads before it saves: a fake `core` whose stored settings changed between two calls keeps both changes
  - e2e `screens`:
    - clicking the Tabs and browsing row and then the Reopen tabs on start switch in the chrome flips `settings.getSettings().restore_tabs`
    - the Settings home has exactly the rows Ad blocking, Search, Privacy and security, Tabs and browsing, Downloads, About CTBrowser
- [ ] **Step 2: Run them and see them fail**
  - Run: `cd apps/desktop && npm test`
  - Expected: FAIL, because the module is not found.
- [ ] **Step 3: Implement the screen**
  - The rows, keys and icons follow `SettingsScreen.kt`, keeping only the desktop rows:
    - **home:**
      - Ad blocking, going to `ctbrowser://adblock`, with summary `on_blocking_ads_and_trackers`/`off`
      - Search, with the engine name as its summary
      - Privacy and security, Tabs and browsing and Downloads, each with its `settings_*_summary`
      - About CTBrowser, with `version_x`
    - **search:** Search engine (`choose` over `ENGINES`)
    - **privacy:**
      - Clear browsing data, going to `ctbrowser://history/clear`
      - Clear data on exit, with its four kind switches when it is on, as `clearOnExit()`
    - **tabs:** Reopen tabs on start (`restore_tabs`)
    - **downloads:**
      - Downloads, going to `ctbrowser://downloads`
      - Ask before downloading (`download_ask`), title only, because desktop does not show the size (ruling)
  - The group title comes from `SettingsScreen.title`.
  - Each subpage's `page()` has a back to `ctbrowser://settings`.
- [ ] **Step 4: Run the checks**
  - Run: `cd apps/desktop && npm test && tool/check.sh desktop`, then `tool/desktop_e2e.sh screens` in the background.
  - Expected: PASS.
- [ ] **Step 5: Commit**
  - Message: `feat(desktop): Settings by group`

### Task 4: Ad blocking and My filters screens

**Files:**
- Create: `apps/desktop/ui/src/screens/adblock.ts` (root `adblock`, subs `lists` and `my-filters`)
- Modify:
  - `apps/desktop/src-tauri/src/engine/{mod.rs,macos/mod.rs,macos/nav.rs,linux.rs}` (`refresh`)
  - `apps/desktop/src-tauri/src/commands.rs` (`adblock_refresh`)
  - `build.rs` and the capability
- e2e: mode `adblock`.

**Interfaces:**
- Produces (Rust):
  - `Engine::refresh(&self, core_dir: &Path) -> Result<(), String>`. The default is `Ok(())`, because Windows asks the core per request. On macOS and Linux it recompiles `rule_files` and swaps the lists. Open pages get the new lists at their next main-frame navigation, through a generation counter that `set_rules` compares.
  - command `adblock_refresh()`
  - `crate::core::dir() -> PathBuf`, the core folder kept from `start`
- Produces (TS): `refreshEngine(): Promise<void>`

- [ ] **Step 1: Write the failing e2e mode `adblock`**
  - On the fixture page, a rule saved through the My filters screen (`##.ct-e2e-myfilter`, typed in the screen's textarea and saved) hides `.ct-e2e-myfilter` after a reload.
  - Turning off `adblock` in the screen lets `/ads728x90.` load on the next navigation.
  - Turning off `cosmetic` stops `##.ct-e2e-generic` hiding.
  - The stats line uses `adblock.statsSummary` with `{days:7}`.
- [ ] **Step 2: Run it and see it fail**
  - Run: `tool/desktop_e2e.sh adblock` in the background.
  - Expected: FAIL, because the screen does not exist (`no ct-screen h1`).
- [ ] **Step 3: Implement `refresh` and check the cosmetic switch**
  - Implement `refresh` (macOS, Linux) and `adblock_refresh`.
  - Verify that pagekit's cosmetic injection honours `settings.cosmetic`. If it does not, gate it there and ledger the fix.
- [ ] **Step 4: Implement `adblock.ts`**
  - Copy and behaviour follow `AdblockSettingsScreen` and `MyFilters.kt`:
    - the main switch, the week's stats, Hide empty ad spaces, Blocking level (Standard/Maximum through `filters.setPreset`, then the Task 5 update), and Filter lists, going to `ctbrowser://adblock/lists` (a placeholder until Task 5)
    - My filters with how-to, line errors (`line_x_not_a_rule`), too-long, and Save/Saved
  - After saving My filters or turning a list on or off, call `refreshEngine()` and show `applies_from_the_next_page_you`.
- [ ] **Step 5: Run the checks**
  - Run: `tool/check.sh desktop`, then `tool/desktop_e2e.sh adblock block site` in the background.
  - Expected: PASS.
- [ ] **Step 6: Commit**
  - Message: `feat(desktop): Ad blocking and My filters screens`

### Task 5: Filter lists and list updates over the OS's HTTP

**Files:**
- Create:
  - `apps/desktop/src-tauri/src/fetch.rs` (per OS, with `#[cfg]` blocks or `fetch/{macos,linux,windows}.rs`)
  - `apps/desktop/src-tauri/src/updater.rs`
- Modify:
  - `apps/desktop/src-tauri/Cargo.toml`:
    - macOS: objc2-foundation features `NSURLSession`, `NSURLResponse`, `NSData`, `NSURLRequest`, `NSDictionary`
    - Linux: `soup3` at the version webkit2gtk uses
    - Windows: `windows` feature `Win32_Networking_WinHttp`
  - `commands.rs` (`filters_update`), `main.rs` (update at boot when due), `build.rs`, the capability
  - `apps/desktop/ui/src/screens/adblock.ts` (sub `lists`)
  - `src-tauri/src/e2e/fixture.rs` (`/list.txt`, `/list-304.txt`)
- e2e: mode `filters`.

**Interfaces:**
- Produces (Rust):
  - `fetch::Response { status: u16, body: Vec<u8>, etag: Option<String>, last_modified: Option<String> }`
  - `fetch::get(url: &str, headers: &[(&str, &str)]) -> Result<Response, String>`: blocking, off the main thread, no cookies, 30 s timeout
  - `updater::update(force: bool, get: &dyn Fn(&str, &[(&str,&str)]) -> Result<fetch::Response,String>) -> Result<Report, String>`, with `Report { updated: u32, failed: u32 }`. It runs, in order:
    1. `plan_update(force)`
    2. for each plan, a GET with `If-None-Match`/`If-Modified-Since`, then `apply_list`
    3. for `NeedsIncludes`, a GET of each URL and `apply_include`
    4. if anything updated, `rebuild_engine` and then `Engine::refresh` on the main thread
  - A failure is recorded by the core through `apply_list` with status 0 and an empty body (confirm that the core records `last_error` this way; otherwise ledger the path used).
  - At most one update runs at a time. A second call while one runs returns the same result when it ends.
  - command `filters_update(force: bool) -> Report`, which emits `filters-changed` to every chrome when done
- Produces (TS): `listen("filters-changed")` in the lists screen

- [ ] **Step 1: Write the failing tests**
  - Rust `fetch.rs` test `get_returns_status_body_and_validators`: a `TcpListener` thread answers `200`, `ETag: "x"`, body `abc`. Also `get_sends_conditional_headers`: the thread asserts the `If-None-Match` line and answers 304.
  - e2e `filters`, using the fixture server:
    - `filters.addCustomList` with `http://127.0.0.1:<port>/list.txt`, then `filters_update(false)`: the list's `rule_count == Some(2)` and the screen row shows `x_rules`
    - turning that list off through the screen's switch: `enabled == false` after `filters-changed`
    - a list URL on a closed port: `last_error` is set and the screen shows `last_update_failed_x`
- [ ] **Step 2: Run them and see them fail**
  - Run: `cd apps/desktop/src-tauri && cargo test fetch`
  - Expected: compile error.
- [ ] **Step 3: Implement the fetchers**
  - macOS: `NSURLSession` with `ephemeralSessionConfiguration` and `dataTaskWithRequest:completionHandler:`; a channel waits for it.
  - Linux: soup3 `Session::send_and_read`.
  - Windows: WinHTTP `WinHttpOpen`/`Connect`/`OpenRequest`/`SendRequest`/`ReceiveResponse`/`QueryHeaders`/`ReadData`.
  - Then implement `updater.rs` and the command.
  - At boot, a background thread runs `update(false)` 10 s after the first window, so it does not compete with restore.
- [ ] **Step 4: Implement the lists screen**
  - It follows `FilterListsScreen`:
    - lists by group, with switches, rule counts, the last update and errors
    - Lists you added, with Add (`prompt` for a URL), then `filters.addCustomList`, then the update
    - Update lists now, with `updating_lists` shown while it runs
  - Turning a list on runs `filters_update(false)`. Turning one off runs `filters.rebuildEngine` and then `adblock_refresh`.
- [ ] **Step 5: Run the checks**
  - Run: `cargo test fetch && tool/check.sh desktop`, then `tool/desktop_e2e.sh filters block` in the background. Linux and Windows go through linux_dev.sh clippy and wincheck.
  - Expected: PASS.
- [ ] **Step 6: Commit**
  - Message: `feat(desktop): Filter lists and list updates`

### Task 6: History, recording, and Clear browsing data

**Files:**
- Create:
  - `apps/desktop/src-tauri/src/site_data.rs`
  - `apps/desktop/ui/src/screens/history.ts` (root `history`, sub `clear`)
  - `apps/desktop/ui/test/history.test.mjs`
- Modify:
  - `apps/desktop/src-tauri/src/tabs.rs` (record on load finished, update the title)
  - `apps/desktop/src-tauri/Cargo.toml`:
    - macOS: objc2-web-kit `WKWebsiteDataStore` (present), objc2-foundation `NSDate`
    - Windows: webview2-com `ICoreWebView2Profile2`
  - `commands.rs` (`site_data_clear`), `build.rs`, the capability
- e2e: mode `history`.

**Interfaces:**
- Produces (Rust):
  - `site_data::clear(app: &AppHandle, since_ms: Option<i64>, cookies: bool, cache: bool) -> Result<(), String>`. It is called off the main thread and waits for the OS completion.
    - macOS: the default `WKWebsiteDataStore` `removeDataOfTypes:modifiedSince:`. Cookies means cookies, local and session storage, IndexedDB, WebSQL and service workers. Cache means disk, memory, fetch and offline caches.
    - Linux: `WebsiteDataManager::clear` with a timespan.
    - Windows: `ClearBrowsingDataInTimeRange`.
  - command `site_data_clear(since_ms: Option<i64>, cookies: bool, cache: bool)`
  - recording: `history::record_visit(url, title, Typed | Link, false)` when a tab's main frame finishes loading an http(s) address in a non-incognito tab. `Typed` is used when the navigation came from `tab_navigate` input. Title changes call `update_title`.
- Produces (TS):
  - `dayLabel(ms: number, now: number): string`, giving `today`/`yesterday`/a locale date
  - `rangeSince(range: "LastHour"|"LastDay"|"LastWeek"|"All", now: number): number | null`

- [ ] **Step 1: Write the failing tests**
  - `history.test.mjs`:
    - `dayLabel` for now, now−1 d and now−3 d
    - `rangeSince("LastHour", n) == n−3_600_000`
    - `rangeSince("All", n) == null`
  - e2e `history`:
    - opening the fixture `/` in a normal tab adds one entry with the fixture title
    - the same page in an incognito tab adds none
    - `ctbrowser://settings` adds none
    - the screen lists the entry under `today`
    - search narrows the list, and a miss shows `no_pages_match`
    - Remove from history removes it
    - Clear data with All time and History on empties the list and shows `browsing_data_cleared`
    - a cookie set by the fixture (`document.cookie`) is gone after clearing with Cookies and site data on (read back in a new tab)
- [ ] **Step 2: Run them and see them fail**
  - Run: `cd apps/desktop && npm test`, then `tool/desktop_e2e.sh history` in the background.
  - Expected: FAIL.
- [ ] **Step 3: Implement the Rust side**
  - Recording in `tabs.rs`, `site_data.rs`, and the command.
- [ ] **Step 4: Implement `history.ts`**
  - It follows `History.kt`: search field, entries grouped by day, and per-entry open (in this tab) and Remove from history.
  - Clear browsing data at the top goes to `ctbrowser://history/clear`, which has the time range (`choose`), History, Cookies and site data, Cached images and files, and Clear data.
  - Clearing calls `history.clearHistory` (range) and `site_data_clear`.
  - Recent tabs is left out until reopen closed tab exists (week 35).
- [ ] **Step 5: Run the checks**
  - Run: `cd apps/desktop && npm test && tool/check.sh desktop`, then `tool/desktop_e2e.sh history incognito` in the background.
  - Expected: PASS.
- [ ] **Step 6: Commit**
  - Message: `feat(desktop): History, recording and Clear browsing data`

### Task 7: Bookmarks

**Files:**
- Create: `apps/desktop/ui/src/screens/bookmarks.ts` (root `bookmarks`, sub `<folder id>`)
- Modify:
  - `apps/desktop/src-tauri/src/menu.rs`: a `page_menu` check item "Bookmark this page" (`bookmark_this_page`), checked when `bookmarks.isBookmarked`. Choosing it adds the bookmark or removes it, and the note says `bookmarked` or `bookmark_removed`.
  - `commands.rs` (`bookmarks_export`), `build.rs`, the capability
- e2e: mode `bookmarks`.

**Interfaces:**
- Produces (Rust): command `bookmarks_export() -> String`. It writes `bookmarks.html` from `bookmarks.exportHtml` into the downloads folder (`downloads::folder`), picks a unique name, and returns the path. The chrome notes `bookmarks_exported` with Show.
- Produces (TS): import is a hidden `<input type="file" accept=".html,.htm">`. Its text goes to `bookmarks.importHtml`, and the note uses the `imported_bookmarks` plural or `no_new_bookmarks_in_this_file`.

- [ ] **Step 1: Write the failing e2e mode `bookmarks`**
  - The menu handler's `bookmark-page` on the fixture tab makes `bookmarks.isBookmarked(url)` true; a second call makes it false.
  - In the screen:
    - New folder "A" (through the `prompt`'s input and confirm)
    - the bookmark moves into A (Move to, then `choose`)
    - opening folder A lists it
    - Edit changes its name
    - Delete removes it, and Undo in the note brings it back
  - Export writes a file in `CT_DESKTOP_DOWNLOADS` that contains the bookmark's URL.
- [ ] **Step 2: Run it and see it fail**
  - Run: `tool/desktop_e2e.sh bookmarks` in the background.
  - Expected: FAIL.
- [ ] **Step 3: Implement the menu item and the export command**
- [ ] **Step 4: Implement `bookmarks.ts`**
  - It follows `Bookmarks.kt`'s copy and actions: open, Open in new tab, Open in incognito tab, Edit, Move to, Delete with Undo, New folder, Import and Export.
  - The empty states are `pages_you_bookmark_show_up_here` and `this_folder_is_empty`.
  - Reading list is left out (no desktop entry point to save one yet; ruling).
- [ ] **Step 5: Run the checks**
  - Run: `tool/check.sh desktop`, then `tool/desktop_e2e.sh bookmarks` in the background.
  - Expected: PASS.
- [ ] **Step 6: Commit**
  - Message: `feat(desktop): Bookmarks`

### Task 8: Downloads screen and Ask before downloading

**Files:**
- Create:
  - `apps/desktop/src-tauri/src/save_panel.rs`
  - `apps/desktop/ui/src/screens/downloads.ts`
  - `apps/desktop/ui/test/downloads.test.mjs`
- Modify:
  - `apps/desktop/src-tauri/src/downloads.rs`: ask, `open_command`, `remove`
  - `Cargo.toml`:
    - macOS: `objc2-app-kit` at tao's version, features `NSSavePanel`, `NSPanel`, `NSWindow`, `NSResponder`, `NSView`, `NSApplication`
    - Linux: `gtk` at tao's version
    - Windows: `windows` features `Win32_UI_Shell`, `Win32_UI_Shell_Common`
  - `commands.rs` (`download_open`, `download_remove`), `build.rs`, the capability
  - `src/e2e/mod.rs`
- e2e: extend mode `download`.

**Interfaces:**
- Produces (Rust):
  - `save_panel::ask(folder: &Path, name: &str) -> Option<PathBuf>`: modal and on the main thread. Under the e2e feature, `CT_DESKTOP_SAVE_AS` (`cancel` or a file name) answers instead.
  - `downloads::open_command(path: &Path) -> (&'static str, Vec<OsString>)`: macOS `open <path>`, Windows `explorer <path>`, Linux `xdg-open <path>`
  - command `download_open(id: i64)`
  - command `download_remove(id: i64, delete_file: bool)`, which deletes the file when asked and the record
  - `handle()` on Requested: when `settings.download_ask || incognito`:
    - it calls `ask(folder, engine_name)`
    - `None` returns `false` with no record and no note
    - `Some(path)` becomes the destination as chosen, with no extra numbering
- Produces (TS): `kindOf(name: string, mime: string | null): "pages"|"images"|"videos"|"audio"|"documents"|"archives"|"other"`. The chips are All, Pages, Images, Videos, Audio, Documents, Archives and Other; APK is left out on desktop.

- [ ] **Step 1: Write the failing tests**
  - Rust `open_command_per_os`.
  - `downloads.test.mjs` `kindOf`:
    - `("a.pdf", null)=="documents"`
    - `("a.mp4","video/mp4")=="videos"`
    - `("a.zip",null)=="archives"`
    - `("a.html","text/html")=="pages"`
    - `("a.bin",null)=="other"`
  - e2e `download`, added cases:
    - with `download_ask=true` and `CT_DESKTOP_SAVE_AS=cancel`: no file, no new record, no note
    - with `CT_DESKTOP_SAVE_AS=renamed.bin`: the file is `renamed.bin` and the record names it
    - an incognito tab asks with the switch off
    - in the screen, a Failed record has no Show and no Open, and a Done one has both
    - Delete file removes both the file and the row
- [ ] **Step 2: Run them and see them fail**
  - Run: `cargo test open_command && (cd .. && npm test)`
  - Expected: FAIL.
- [ ] **Step 3: Implement the Rust side**
  - `save_panel.rs` for the three OSes, and the ask in `handle()`.
  - `downloads.rs` gets `open_command` and `remove`, plus the commands.
- [ ] **Step 4: Implement `downloads.ts`**
  - It follows `Downloads.kt`: search, chips, rows (name, size or status, date), and live updates from the `download` event.
  - Running rows show `downloading_x_2` with no cancel (wry has no cancel; ruling). Failed rows show `failed`.
  - Actions are Open, Show in folder, Delete file and Remove from list. Open and Show appear only when Done.
- [ ] **Step 5: Run the checks**
  - Run: `tool/check.sh desktop`, then `tool/desktop_e2e.sh download` in the background.
  - Expected: PASS.
- [ ] **Step 6: Commit**
  - Message: `feat(desktop): Downloads screen and Ask before downloading`

### Task 9: Clear on exit and Reopen tabs on start

**Files:**
- Modify:
  - `apps/desktop/src-tauri/src/tabs.rs`: `on_exit`, `restore`
  - `apps/desktop/src-tauri/src/main.rs` (`boot_once` order)
- Create: `apps/desktop/src-tauri/src/clear_on_exit.rs`
- e2e: modes `clear-on-exit` (two runs on one data folder, like `cache`) and `no-restore`.

**Interfaces:**
- Consumes: `site_data::clear` (Task 6), `ct_core::api::settings::get_settings`, `ct_core::api::history::clear_history`
- Produces (Rust):
  - `clear_on_exit::kinds(csv: &str) -> BTreeSet<&'static str>`, a port of Android `ClearOnExit.types`
  - `clear_on_exit::at_quit(app: &AppHandle)`: history, and the tabs session when chosen (core calls, synchronous)
  - `clear_on_exit::at_start(app: &AppHandle) -> bool`: all chosen kinds, including cookies and cache through `site_data::clear(None, …)`, before restore and before any page loads. It returns whether tabs were cleared.
  - `boot_once` order: `i18n::load`, then `start`, then `at_start` when `clear_on_exit`, then `restore` only when `restore_tabs` and tabs were not cleared.
  - `on_exit` order: `save_now`, then `quitting = true`, then `at_quit`.

- [ ] **Step 1: Write the failing tests**
  - Rust `kinds_keep_known_in_order`.
  - e2e:
    - `clear-on-exit` run 1 sets `clear_on_exit=true` with types `tabs,history,cookies`, visits the fixture (cookie and history) and quits through `exit`
    - run 2 checks: no restored fixture tab, empty history, and no cookie on the fixture page
    - `no-restore`: with `restore_tabs=false`, a saved session is not reopened (one blank tab) and the saved session is left as it was
- [ ] **Step 2: Run them and see them fail**
  - Run: `cargo test clear_on_exit`
  - Expected: compile error.
- [ ] **Step 3: Implement it**
- [ ] **Step 4: Run the checks**
  - Run: `tool/check.sh desktop`, then `tool/desktop_e2e.sh clear-on-exit no-restore session-restore session-save` in the background.
  - Expected: PASS.
- [ ] **Step 5: Commit**
  - Message: `feat(desktop): clear on exit and Reopen tabs on start`

### Task 10: About

**Files:**
- Create:
  - `apps/desktop/ui/src/screens/about.ts` (root `about`, sub `licences`)
  - `apps/desktop/ui/licences.json` (generated)
- Modify:
  - `tool/make_licenses.py`: a desktop output from `cargo metadata` of `apps/desktop/src-tauri` for the three targets, plus the fonts and icons the chrome ships
  - `commands.rs` (`about_info`), `build.rs`, the capability
  - `tool/check.sh`: the `--check` of the desktop output
- e2e: mode `about`.

**Interfaces:**
- Produces (Rust): command `about_info() -> { version: String }`, from `app.package_info()`
- Produces (TS): the About screen follows `About.kt`'s copy, with desktop rows only:
  - Version
  - Open source licences, going to `ctbrowser://about/licences`
  - Filter list authors (from `filters.listFilters`)
  - Feedback, which opens `mailto:` through the OS with the address About.kt uses, via a command `open_external(url)` that accepts only `mailto:`
  - Rate and Share diagnostics are left out (no store listing or share sheet on desktop yet)

- [ ] **Step 1: Write the failing tests**
  - `make_licenses.py --check` fails while `licences.json` is missing.
  - e2e `about`:
    - the version row shows `version_x` with the package version
    - the licences page lists `tauri` and `ct_core`
    - `open_external("https://x")` returns Err
- [ ] **Step 2: Run them and see them fail**
- [ ] **Step 3: Implement it**
- [ ] **Step 4: Run the checks**
  - Run: `tool/check.sh desktop`, then `tool/desktop_e2e.sh about` in the background.
  - Expected: PASS.
- [ ] **Step 5: Commit**
  - Message: `feat(desktop): About and licences`

### Task 11: Docs, size, and the full suite

**Files:**
- Modify:
  - `docs/09*`: desktop screens, i18n, filter updates, clear on exit and ask, and §8.5 size for week 34
  - `docs/08*`: row 34 status
  - `apps/desktop/README.md`: modes
  - `docs/decisions/2026-12-07-desktop-tauri.md`: only if a ruling changed it

- [ ] **Step 1: Build the release and DMG and measure**
  - Run: `CI=true` release and DMG in the background, with `nice`.
  - Expected: a binary and a DMG. Record the sizes and the delta against week 33.
- [ ] **Step 2: Run the full e2e suite**
  - Run: `tool/desktop_e2e.sh` with all modes in the background, then Linux clippy and wincheck.
  - Expected: all pass.
- [ ] **Step 3: Write the docs**
- [ ] **Step 4: Commit**
  - Message: `docs: apps/desktop week 34`
