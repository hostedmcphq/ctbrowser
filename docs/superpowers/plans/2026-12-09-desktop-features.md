# Desktop Features (Week 35) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the desktop app the feature set of docs/08 row 35: menus and shortcuts, find in page, print, zoom, Secure DNS, and default browser. Also add reopen closed tab and Recent tabs, which were deferred from week 33. Build on macOS first; write the Linux and Windows code and check it.

**Architecture:**
- **Menus and shortcuts:**
  - Every action has a menu item with its key. Native menus are the only path for keys while a page webview has focus (menu.rs header).
  - Items map to one `menu::Action`, so the menus and `run` cannot drift apart.
- **Find in page:** a script evaluated in the page counts and highlights matches. One script serves all three OS. The find bar takes the toolbar row, as on Android.
- **Zoom and print:** use Tauri's `Webview::set_zoom` and `Webview::print`.
- **Secure DNS:** a Rust port of Android's `net/SecureDns.kt`, a CONNECT proxy on 127.0.0.1 with DoH and a session token. Each OS points its webviews at the proxy with its own API.
- **Default browser:**
  - macOS: Launch Services, plus opened URLs.
  - Linux and Windows: URLs passed on the command line at start. Registering as a handler, and a single running instance, come with packaging in week 36.

**Tech Stack:**
- Tauri 2.13 multiwebview.
- Rust with std threads and TCP.
- objc2 0.3: AppKit, WebKit, Foundation, and Network.framework through `extern "C"`.
- webkit2gtk 3.1 and webview2-com 0.39.
- TypeScript with Web Components and no runtime dependency.

**Spec:**
- ADR-31: `docs/decisions/2026-12-07-desktop-tauri.md` §5 row 35.
- `docs/08-timeline.md` row 35.
- `docs/09-browser-design.md` §10.4 (Secure DNS) and §11 (the G4 list).
- Android sources are the behaviour and copy references:
  - `apps/android/.../net/SecureDns.kt`
  - `browser/PageActions.kt` (FindBar)
  - `history/History.kt` (RecentTabsScreen)
  - `settings/SettingsScreen.kt`

## Global Constraints

**Platforms**
- Build and test on macOS. Write the Linux and Windows code. Check Linux with `nice -n 19 tool/linux_dev.sh` (Docker, 2 cores), and Windows with `apps/desktop/wincheck`. They are tested in VMs at the end of Phase 9.
- The macOS minimum is 14 (ADR-30), so Network.framework's proxy API (macOS 14.0) is allowed. No private Apple API.

**Dependencies**
- No new crate in the dependency tree. Two crates already in it may become direct dependencies (no-regret quick check, 9 December 2026). Both add 0 B:
  - `getrandom = "0.3"`: 0.3.4 through tauri.
  - `base64 = "0.22"`: 0.22.1 through ct_core, no advisories.

**UI text**
- UI text comes from Android `strings.xml` exactly.
- Only these new desktop strings are allowed, in `apps/desktop/strings/values*/strings.xml` for all 13 languages:
  - `zoom_in` "Zoom in"
  - `zoom_out` "Zoom out"
  - `actual_size` "Actual size"
  - `move_tab_left` "Move tab left"
  - `move_tab_right` "Move tab right"
  - `secure_dns_next_start` "Secure DNS changes take effect the next time CTBrowser opens"
- Translation keys are literal, so `tool/make_desktop_strings.py --check` passes.

**Pages and IPC**
- Page webviews never get IPC.
- The find script runs only through `eval`. Its results are parsed as numbers and clamped.

**e2e tests**
- They run hidden and in the background, through `tool/desktop_e2e.sh` with `run_in_background`.
- They never write to the owner's real folders.
- They never change the system's default browser. `default_browser_set` refuses while `window::checking()`.
- A mode that changes a setting puts it back before it reports.

**Size and commits**
- Keep size flat. Report the DMG and binary deltas against week 34: DMG 3,406,068 B, binary 7,554,544 B.
- Commits are local on `native-apps`, with the trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **The proxy is not open to other local programs.** A CONNECT without the session token gets 407; after 3 tries it gets 407 and the connection closes. Any other method gets 405. The listener binds 127.0.0.1 only. Covered by Task 5's `proxy_requires_the_token` and `proxy_refuses_other_methods`.
2. **Find state follows the tab.** Switching tabs, navigating, or showing a screen closes the find bar and clears the highlights of the tab it was on. Covered by Task 3's e2e steps "navigate closes" and "switch closes".
3. **Reopen when the old window is gone.** Reopening a tab whose window has closed puts it in the focused window. With no window open (macOS), it opens a new window. Covered by Task 2's e2e step "window gone".
4. **Zoom is per tab, with a settable default.** Zoom keys on a screen or blank tab do nothing. A new tab gets the default size, and Actual size returns to the default size, not 100%. A changed default leaves tabs with their own zoom as they are. Covered by Task 4's e2e.
5. **Turning Secure DNS off takes effect at once (macOS and Linux).** After Off, the next page connects directly and the proxy's connection count does not grow. Covered by Task 6's e2e step "off is direct".

---

### Task 1: Menus and shortcuts

**Files:**
- Modify: `apps/desktop/src-tauri/src/menu.rs`, `tabs.rs` (back, forward, stop, move_by), `commands.rs` (tab_back/forward/stop call `Tabs`)
- Modify: `apps/desktop/strings/values*/strings.xml` (13 languages, the five menu strings; `secure_dns_next_start` comes in Task 6), regenerate `apps/desktop/ui/i18n/*.json`
- Test: `menu.rs` unit tests, e2e mode `menus` in `src-tauri/src/e2e/mod.rs`

**Interfaces:**
- Produces:
  - `pub enum Action` (in `menu.rs`), one variant per menu id. It includes `Screen(&'static str)` and `Tab(usize)`.
  - `pub fn action(id: &str) -> Option<Action>`.
  - `pub fn keys(id: &str) -> Option<&'static str>`: the accelerator for this OS.
  - `Tabs::back/forward/stop(&self, app, id: u32) -> Result<(), String>`.
  - `Tabs::move_by(&self, app, id: u32, delta: isize)`.
- Later tasks add their ids to `Action`, `action`, `keys`, and the menus. Task 2 adds `ReopenTab` and `Screen("ctbrowser://recent")`. Task 3 adds `Find`, `FindNext`, `FindPrevious`, `Print`. Task 4 adds `ZoomIn`, `ZoomOut`, `ZoomReset`.

The app menu as it stands after Task 4. Items marked T2–T4 are added by those tasks.

| Menu | Items (id) |
|---|---|
| CTBrowser (macOS) | About; settings; Hide, Hide others, Show all; Quit |
| File | new-tab, new-window, new-incognito-tab, reopen-tab (T2), focus-omnibox; close-tab, close-window; print (T3); Quit (not macOS) |
| Edit | Undo, Redo; Cut, Copy, Paste, Select all; find, find-next, find-previous (T3) |
| View | reload, stop; zoom-in, zoom-out, zoom-reset (T4) |
| History (`history`) | back, forward; history, recent (T2) |
| Bookmarks (`bookmarks`) | bookmark-page, bookmarks |
| Tab | next-tab, prev-tab, move-tab-left, move-tab-right; tab-1…tab-8, tab-last |
| Window | Minimize, Full screen; downloads |

`keys(id)`: one table. Ids not listed keep their current keys.

| id | macOS | Windows, Linux |
|---|---|---|
| back / forward | `Cmd+[` / `Cmd+]` | `Alt+Left` / `Alt+Right` |
| stop | `Cmd+.` | none (Escape stays the page's) |
| history | `Cmd+Y` | `Ctrl+H` |
| bookmarks | `Alt+Cmd+B` | `Ctrl+Shift+O` |
| bookmark-page | `Cmd+D` | `Ctrl+D` |
| downloads | `Alt+Cmd+L` | `Ctrl+J` |
| reopen-tab | `Cmd+Shift+T` | `Ctrl+Shift+T` |
| move-tab-left / right | `Ctrl+Shift+PageUp` / `PageDown` | same |
| find / find-next / find-previous | `Cmd+F` / `Cmd+G` / `Cmd+Shift+G` | `Ctrl+F` / `Ctrl+G` / `Ctrl+Shift+G` |
| print | `Cmd+P` | `Ctrl+P` |
| zoom-in / zoom-out / zoom-reset | `Cmd+=` / `Cmd+-` / `Cmd+0` | `Ctrl+=` / `Ctrl+-` / `Ctrl+0` |

- [ ] **Step 1: Write the failing unit tests in `menu.rs`.**
  - `every_menu_id_has_an_action`: every id the app, page, tab, and site menus use (a `const IDS: &[&str]` beside the builders) maps through `action` to `Some`.
  - `keys_follow_the_os`: on macOS `keys("back") == Some("Cmd+[")`; elsewhere `Some("Alt+Left")`. `keys("stop")` is `None` off macOS.
  - `unknown_ids_have_no_action`: `action("nope")` is `None`.
- [ ] **Step 2: Run.** `cd apps/desktop/src-tauri && cargo test menu::`. Expected: FAIL (no `action`, no `keys`).
- [ ] **Step 3: Implement.**
  - `Action`, `action`, `keys`, and the menus as in the table.
  - `run` matches on `action(id)`.
  - Back, forward, and stop act on the active tab only when it is a web page. Each runs the same eval as today's commands (`history.back()`, `history.forward()`, `window.stop()`).
  - `move_by` clamps to the window's tab count. It does nothing for a lone tab.
  - The `history` and `bookmarks` submenus use `tr("history")` and `tr("bookmarks")`.
  - Add the five strings to the 13 desktop `strings.xml` files and run `python3 -I tool/make_desktop_strings.py`.
- [ ] **Step 4: Write e2e mode `menus`.**
  - Open fixture page A, then navigate the same tab to page B. Run `run(app, "back")`: the tab's url is A. Run `"forward"`: it is B.
  - Open tabs B and C beside A, with C active. Run `"move-tab-left"`: the order is A C B. Run `"move-tab-right"`: it is A B C.
  - Show `ctbrowser://settings` in the active tab. Run `"back"`, `"stop"`, and `"move-tab-right"`: there is no panic, and the screen stays.
  - Walk `app.menu()` and its submenus: every id in the table is present.
- [ ] **Step 5: Run.**
  - `cargo test && cargo clippy --all-targets -- -D warnings && python3 -I tool/make_desktop_strings.py --check`.
  - Then `tool/desktop_e2e.sh menus screens` in the background.
  - Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): menus and shortcuts for every action`.

### Task 2: Reopen closed tab and Recent tabs

**Files:**
- Create: `apps/desktop/src-tauri/src/closed.rs`, `apps/desktop/ui/src/screens/recent.ts`, test `ui/test/recent.test.mjs`
- Modify: `tabs.rs` (record, reopen), `session.rs` (closed tabs in and out), `screens.rs` (root `recent`), `menu.rs`, `commands.rs`, `build.rs`, `capabilities/chrome.json`, `ui/src/main.ts`, `ui/src/screens/history.ts` (clear forgets), `ui/src/icons.ts` if a drawable is missing
- Test: `closed.rs` and `session.rs` unit tests, e2e mode `recent`, extended `session-save` and `session-restore`

**Interfaces:**
- Consumes: `menu::Action` (Task 1).
- Produces:
  - `closed::Closed { seq: u32, url: String, title: String, window: u32, index: usize, closed_at: i64 }`.
  - `closed::ClosedList` with:
    - `push(&mut self, url, title, window, index, incognito, now_ms) -> bool`
    - `newest(&mut self) -> Option<Closed>`
    - `take(&mut self, seq) -> Option<Closed>`
    - `list(&self) -> Vec<Closed>` (newest first)
    - `forget_since(&mut self, ms)`
    - `clear(&mut self)`
    - `snapshots(&self) -> Vec<TabSnapshot>`
    - `load(&mut self, &TabSession)`
  - `closed::MAX_IN_MEMORY = 25`. The session keeps `ct_core::domain::model::MAX_CLOSED_TABS` (10).
  - `session::kept_url(url: &str) -> bool`, the existing rule, now public.
  - `Tabs::reopen(&self, app) -> Result<Option<u32>, String>`.
  - `Tabs::closed_list(&self) -> Vec<Closed>`.
  - `Tabs::open_closed(&self, app, id: u32, seq: u32)`.
  - `Tabs::forget_closed(&self, since_ms: i64)`.
  - `Tabs::load_closed(&self, &TabSession)`.
  - Commands:
    - `closed_tabs() -> Vec<{seq, url, title}>`
    - `closed_open(id, seq)`
    - `closed_forget(since_ms)`
  - Chrome event `closed-changed`, sent to every chrome.

- [ ] **Step 1: Write the failing unit tests.**
  - `closed.rs`:
    - `keeps_web_pages_and_screens_only`: blank, incognito, and `about:` entries are refused (`push` returns false).
    - `newest_first_and_capped_at_25`: 30 pushes keep 25, newest first.
    - `take_removes_by_seq`.
    - `forget_since_drops_newer`.
    - `snapshots_keep_ten_with_closed_at`.
    - `load_reads_closed_snapshots_only`.
  - `session.rs`: `to_session_adds_closed_tabs` (the new parameter `closed: &[TabSnapshot]` is appended) and `restore_plan_ignores_closed` (stays as is).
  - `screens.rs`: `parse("ctbrowser://recent")` is `Some(("recent", ""))`.
  - `ui/test/recent.test.mjs`: the row label of `{title: "", url: "https://a.example/x"}` is `a.example`.
- [ ] **Step 2: Run** `cargo test closed:: session:: screens::` and `npm test`. Expected: FAIL.
- [ ] **Step 3: Implement the Rust side.**
  - Recording:
    - `Tabs.closed: Mutex<ClosedList>`.
    - `close` records the tab (url, title, window, index) before removing it.
    - `window_closed` records the window's tabs in strip order, so the leftmost ends up newest.
    - Nothing is recorded once `quitting` is set.
    - Each change emits `closed-changed`.
  - `reopen` takes the newest entry:
    - Into its window when that window is still open, through `TabList::open` and then `move_to(id, window, index)`, clamped.
    - Otherwise into `focused()`.
    - With no window, into `new_window`.
    - The tab becomes active, with its title, and gets its page.
  - `open_closed(id, seq)`: tab `id`, which shows `ctbrowser://recent`, navigates to the entry's url through `navigate`, and the entry leaves the list.
  - Session:
    - `save_now` passes `closed.snapshots()`.
    - `boot_once` calls `load_closed` with the saved session after `clear_on_exit::at_start`, whether or not tabs are restored. Clearing tabs on exit deletes the session, so nothing comes back.
    - `screens::ROOTS` gains `recent`, with `title` as `tr("recent_tabs")`.
  - Menus:
    - File gets reopen-tab.
    - History gets recent.
    - The ⋮ menu gets Recent tabs after Downloads, enabled while the list is not empty.
    - The tab menu gets Reopen closed tab, enabled likewise.
- [ ] **Step 4: Implement `recent.ts`.**
  - It follows `RecentTabsScreen`: `page(t("recent_tabs"))`, then rows with the site letter, title (or domain), and domain.
  - Clicking a row calls `closed_open`.
  - The empty state is `note(t("tabs_you_close_show_up_here"))`.
  - `main.ts` refreshes the screen on `closed-changed` while it `shows("recent")`.
  - `history.ts` calls `closed_forget(since)` when the clear page clears History.
- [ ] **Step 5: Write e2e mode `recent`.**
  1. **Reopen:** open A and B (B active) and close B. `run("reopen-tab")`: B is back at index 1, active, with B's url.
  2. **Recent screen:** close A and B. Open `ctbrowser://recent`: the chrome shows 2 rows, newest first. Click the first row: the screen tab now shows that url and the list has 1 entry.
  3. **Window gone:** open a second window with one tab C, then close that window. `run("reopen-tab")`: C opens in window 1.
  4. **Incognito:** close an incognito tab. `closed_tabs()` does not list it.
  5. **Session:** extend `session-save` to close one fixture tab before saving, and `session-restore` to find it in `closed_tabs()`.
- [ ] **Step 6: Run.** `cargo test && npm test`, then `tool/desktop_e2e.sh recent session-save session-restore session-off` in the background. Expected: PASS.
- [ ] **Step 7: Commit.** `feat(desktop): reopen closed tab and Recent tabs`.

### Task 3: Find in page and print

**Files:**
- Create: `apps/desktop/src-tauri/src/pagekit/find.js`, `apps/desktop/ui/src/findbar.ts`, test `ui/test/findbar.test.mjs`
- Modify: `pagekit.rs` (`find_script`), `tabs.rs` (`find`, `print`), `commands.rs` (`tab_find`), `menu.rs`, `build.rs`, `capabilities/chrome.json`, `ui/src/main.ts`, `ui/src/toolbar.ts` (hidden while finding), `ui/styles/chrome.css`, `ui/src/icons.ts` (`keyboard-arrow-up`, `keyboard-arrow-down`, `find-in-page`, `print` from the Android drawables)
- Test: `pagekit.rs` unit test, e2e mode `find`

**Interfaces:**
- Consumes: `menu::Action` (Task 1).
- Produces:
  - `pagekit::find_script(action: &str, query: &str) -> String`, where the action is `search`, `next`, `previous`, or `clear`.
  - `Tabs::find(&self, app, id, action, query) -> Result<Found, String>`, with `#[derive(Serialize)] pub struct Found { total: u32, index: u32 }`.
  - `Tabs::print(&self, app, id) -> Result<(), String>`.
  - Command `tab_find(id, action, query) -> Found`.
  - Chrome event `find` with payload `{ action: "open" | "next" | "previous" }`.
  - `findbar.ts` exports `countText(total: number, index: number): string` and `<ct-findbar>`.

**`find.js`** is one function expression `(action, query) => {total, index}`:
- Its state lives on `window[Symbol.for("ctbrowser.find")]`.
- **search:**
  - Walk the visible text nodes of `document.body`. Skip `script`, `style`, `noscript`, and `template`, and elements where `checkVisibility()` is false when that method exists.
  - Join them into one lowercased string and find every occurrence of the lowercased query, at most 1000.
  - Map each occurrence back to a `Range`, which may span text nodes.
  - Highlight with `CSS.highlights` under `ct-find` (all matches) and `ct-find-current`. The colours come from one constructed sheet in `document.adoptedStyleSheets`, added once:
    - matches `#ffe866`
    - current match `#ff9c3a`
    - text `inherit`
    - Purpose: the conventional find colours, readable on most pages.
  - Without `CSS.highlights`, the current match becomes the page selection.
  - The current match is the first one. Scroll it into view at the vertical centre.
- **next and previous:** wrap around.
- **clear:** removes the highlights and the state.
- With no match, `index` is 0.

- [ ] **Step 1: Write the failing tests.**
  - `pagekit::find_script_quotes_the_query`: a query with `"`, `\`, and `</script>` appears only as a JSON string literal.
  - `findbar.test.mjs`: `countText(3, 0) === "1/3"` (strings `x_of_y`), and `countText(0, 0) === "0/0"`.
- [ ] **Step 2: Run** `cargo test pagekit:: && npm test`. Expected: FAIL.
- [ ] **Step 3: Implement the Rust side.**
  - `Tabs::find` works only on a web tab. It calls `eval_with_callback(find_script(..))` and waits up to 2 s on a channel. It parses `{total,index}`, with `total` at most 1000 and `index < total` or 0.
  - `Tabs::print` works only on a web tab and calls `webview.print()`.
    - While `window::checking()`, it instead pushes the id onto `static PRINTED: Mutex<Vec<u32>>`, which e2e reads, and returns Ok. The modal print panel cannot be driven hidden.
    - An error gives `menu::note(.., tr("this_page_could_not_be_printed"))`.
  - Menus:
    - `find`, `find-next`, and `find-previous` emit `find` to the focused window's chrome.
    - `print` acts on the active tab.
    - The ⋮ menu gets Find in page and Print after Close tab, enabled for web pages.
- [ ] **Step 4: Implement `<ct-findbar>`.**
  - It is laid out like Android's FindBar: a field with the placeholder `find_in_page`, the count (`x_of_y`, with `aria-label` `match_x_of_y`), Previous match, Next match, and Close find in page.
  - It sits where the toolbar was; the toolbar is hidden while finding, as on Android.
  - Typing searches.
  - Keys: Enter goes to the next match, Shift+Enter to the previous one, and Escape closes the bar.
  - When the query has no match, the count gets the alert colour (class `none`).
  - `main.ts` opens it on `find` `open`, and only for a web tab. `next` and `previous` open it when it is closed, else step.
  - It closes, with `clear` on the tab it was on, when:
    - the active tab changes
    - the active tab's url changes
    - the tab shows a screen, the blocked page, or a blank page
- [ ] **Step 5: Write e2e mode `find`.**
  - Fixture `/find.html` contains `alpha beta alpha <b>al</b>pha gamma`.
  - `run("find")`: the find bar is shown and focused in the chrome.
  - Set the field to `alpha` and fire `input`. The count reads `1/3`, and the page's `CSS.highlights.get("ct-find").size` is 3.
  - `run("find-next")`: `2/3`. Two `"find-previous"` runs: `3/3`, which shows the wrap.
  - Query `zzz`: `0/0` with class `none`.
  - **navigate closes:** the tab goes to another fixture page; the bar is hidden and the toolbar shows.
  - **switch closes:** open the bar on tab 1 and activate tab 2; the bar is hidden. Back on tab 1, `ct-find` has size 0.
  - **print:** `run("print")` on a web tab adds that tab's id to `PRINTED`. On a screen tab, `PRINTED` does not grow.
- [ ] **Step 6: Run.** `cargo test && npm test`, then `tool/desktop_e2e.sh find menus` in the background. Expected: PASS.
- [ ] **Step 7: Commit.** `feat(desktop): find in page and print`.

### Task 4: Zoom and Accessibility

**Files:**
- Create: `apps/desktop/src-tauri/src/zoom.rs`
- Modify: `tabs.rs` (zoom per tab), `commands.rs` (`ct_call` gets `app`, then `settings_applied`), `main.rs` (`pub fn settings_applied`), `menu.rs`, `ui/src/screens/settings.ts` (Accessibility group), `ui/src/icons.ts` (`eyeglasses`, `format-size`), `ui/test/settings.test.mjs`
- Test: `zoom.rs` unit tests, e2e mode `zoom`

**Interfaces:**
- Consumes: `menu::Action` (Task 1).
- Produces:
  - `zoom::SIZES: [u32; 11] = [50, 75, 90, 100, 115, 130, 150, 175, 200, 250, 300]`, Android's Text size choices.
  - `zoom::step(current: u32, up: bool) -> u32`: the next size above or below `current`. At either end it stays put.
  - `Tabs::zoom_by(app, id, up)`, `Tabs::zoom_reset(app, id)`, `Tabs::apply_default_zoom(app)`.
  - `crate::settings_applied(app: &AppHandle)`: main thread; Task 6 adds Secure DNS to it.
  - TS `textSizes(): [string, string][]` in `settings.ts`, giving id and label.

- [ ] **Step 1: Write the failing tests.**
  - `zoom::steps_through_android_sizes`:
    - `step(100, true) == 115`
    - `step(100, false) == 90`
    - `step(300, true) == 300`
    - `step(50, false) == 50`
    - `step(110, true) == 115` (a value between two sizes)
  - `settings.test.mjs`: `textSizes()[3]` is `["100", "100%"]`.
- [ ] **Step 2: Run** `cargo test zoom:: && npm test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - `Tabs.zoom: Mutex<HashMap<u32, u32>>`, in percent. A tab with no entry follows `settings.text_zoom`.
  - `create_webview` applies the tab's size after `page::create`, through `set_zoom(pct / 100.0)`.
  - `zoom_by` and `zoom_reset` work only on web tabs. They set the size, then `menu::note(.., tr_args("x_percent", ..))`.
  - `zoom_reset` removes the tab's entry, so the tab goes back to the default.
  - `ct_call(app, method, args)`: after a successful `settings.saveSettings` (the answer has `ok`), call `settings_applied`, which runs `apply_default_zoom`. Sync commands run on the main thread.
  - Menus: View gets zoom-in, zoom-out, and zoom-reset.
  - Settings:
    - The home page gets the Accessibility group (`eyeglasses`, subtitle `text_size`), between Downloads and About.
    - The group page has a Text size row (`format-size`, subtitle `text_size_explained`, value `x_percent`). It opens `choose(t("text_size"), textSizes(), …)`.
- [ ] **Step 4: Write e2e mode `zoom`.**
  - Read the fixture tab's `innerWidth` as `w`.
  - `run("zoom-in")`: `innerWidth` is within ±2 of `w / 1.15`, and the chrome note reads `115%`.
  - `run("zoom-reset")`: `w` again.
  - Save `text_zoom = 150` through `settings.saveSettings` and `settings_applied`. The open tab is at `w / 1.5`, and so is a new tab.
  - A tab first set with zoom-in keeps 115%.
  - On a screen tab, `run("zoom-in")` changes nothing and shows no note.
  - The mode puts `text_zoom` back to 100.
- [ ] **Step 5: Run.** `cargo test && npm test`, then `tool/desktop_e2e.sh zoom screens` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): zoom and Accessibility text size`.

### Task 5: Secure DNS proxy and DoH (pure Rust)

**Files:**
- Create: `apps/desktop/src-tauri/src/secure_dns/{mod.rs,dns.rs,doh.rs,proxy.rs}`
- Modify: `fetch.rs` (`get_within`, macOS session kept per timeout), `Cargo.toml` (`getrandom`, `base64`), `apps/desktop/wincheck` (include the module)
- Test: unit tests in each new file

**Interfaces:**
- Produces:
  - `secure_dns::RESOLVERS: [(&str, &str, &[&str]); 4]`: id, label, and urls, exactly Android's `DOH_RESOLVERS`.
  - `secure_dns::urls_for(choice: &str) -> Option<Vec<String>>`.
  - `secure_dns::apply(choice: &str, strict: bool) -> Option<u16>`: the proxy's port while on.
  - `secure_dns::port() -> Option<u16>`, `secure_dns::token() -> &'static str`, `secure_dns::clear_incognito()`, `secure_dns::connections() -> u64` (tunnels opened, for e2e).
  - `secure_dns::REALM = "CTBrowser Secure DNS"`, `USER_NORMAL = "tab"`, `USER_INCOGNITO = "incognito"`.
  - `dns::question(host, qtype) -> Result<Vec<u8>, String>`.
  - `dns::answers(msg: &[u8], qtype) -> Result<(Vec<IpAddr>, i64), String>`, where `-1` means server failure.
  - `doh::Doh::new(urls, transport: fn(&str, &[u8]) -> Result<Vec<u8>, String>)` and `Doh::lookup(&self, host, incognito) -> Vec<IpAddr>`.
  - `proxy::Proxy::start(token, resolver: Arc<dyn Fn(&str, bool) -> Vec<IpAddr> + Send + Sync>) -> io::Result<Proxy>`, `Proxy::port()`.
  - `proxy::dial(addrs, port, stagger, deadline) -> Option<TcpStream>` and `proxy::target(authority) -> Option<(String, u16)>`.
  - `fetch::get_within(url, headers, timeout) -> Result<Response, String>`.

Behaviour is Android's `SecureDns.kt` line for line, with these differences:
- **DoH request:** GET `url?dns=<base64url, no padding>` with `Accept: application/dns-message` (RFC 8484 §4.1). Every server must support GET, and the OS clients can make it.
- **Lookups:** A and AAAA run in parallel on two threads.
- **Timeout:** 4 s per query.
- **Token:** 18 bytes from `getrandom`, base64url.

Everything else is exactly Android's:
- the TTL clamp of 30–3600 s
- 2000 cached names per cache, with one cache for normal tabs and one for incognito
- a resolver marked down for 30 s after a failure
- the 407 sequence, ending in 407 and close after the 3rd try
- 405, 400, 502, 504, and 200 Connection Established
- 8 KB request head
- dialing at most 4 addresses, IPv4 first, 1 s stagger, 10 s deadline
- strict mode gives 502; otherwise the system DNS (`ToSocketAddrs`)

- [ ] **Step 1: Write the failing tests.**
  - `dns`:
    - `question_encodes_labels`: `example.com`, type A → `[0,0,1,0,0,1,0,0,0,0,0,0,7,'e'…,3,'c','o','m',0,0,1,0,1]`.
    - `question_rejects_long_labels`.
    - `answers_read_a_aaaa_and_ttl`, from a hand-built response with a compression pointer and a CNAME first.
    - `answers_flag_servfail` gives -1.
    - `answers_never_panic_on_truncated_input`: every prefix of a valid message gives `Err` or `Ok`, never a panic.
  - `doh`:
    - `caches_by_ttl_and_tab_kind`: a counting fake transport is called once for two normal lookups. An incognito lookup asks again.
    - `skips_a_down_resolver_for_30_s`.
    - `servfail_tries_the_next_resolver`.
  - `proxy`. The tests run a real proxy on 127.0.0.1 with a fake resolver and a local echo server.
    - `proxy_requires_the_token`: no `Proxy-Authorization` gives 407 three times, then 407 and close. A wrong token behaves the same. User `tab` with the right token gives `200 Connection Established`, and the echo round trip works.
    - `proxy_refuses_other_methods`: `GET http://x/ HTTP/1.1` gives 405.
    - `strict_without_answer_is_502`.
    - `bad_target_is_400`: `CONNECT ../x:1`.
    - `dial_takes_the_first_that_connects`: a closed port plus the echo port connects in under 1.5 s.
    - `target_parses_host_and_port`.
  - `fetch::get_within_times_out`: a listener that never answers gives `Err` in less than timeout + 1 s.
- [ ] **Step 2: Run** `cargo test secure_dns:: fetch::`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - The proxy uses std only: `TcpListener` on `127.0.0.1:0`, a thread per connection, and two copy threads per tunnel with `shutdown` at the ends.
  - `apply` keeps one proxy for the process, and swaps the `Doh` and the strict flag behind an `RwLock`. Off sets `Doh` to `None`. The proxy keeps running in system-DNS pass-through, for Windows (Task 6), and stops being used on macOS and Linux.
  - The real transport is `fetch::get_within(.., 4 s)`.
  - macOS `fetch` keeps one `NSURLSession` per timeout value for the process, so DoH reuses its TLS connection. It is wrapped in a `Send + Sync` holder with a note, because NSURLSession is thread-safe.
- [ ] **Step 4: Run.**
  - `cargo test && cargo clippy --all-targets -- -D warnings`
  - `nice -n 19 tool/linux_dev.sh` (clippy plus `cargo test secure_dns:: fetch::` in the container)
  - wincheck clippy
  - Expected: PASS.
- [ ] **Step 5: Commit.** `feat(desktop): Secure DNS proxy with DNS over HTTPS`.

### Task 6: Secure DNS in the webviews and Settings

**Files:**
- Create: `apps/desktop/src-tauri/src/secure_dns/{macos.rs,linux.rs,windows.rs}`
- Modify: `main.rs` (apply at boot before restore, `settings_applied`), `incognito.rs` (configure the incognito store, `clear_incognito` on release), `page.rs`/`engine/linux.rs` (configure each page webview), `window.rs` (Windows browser args), `engine/windows.rs` (proxy credentials), `commands.rs` (`secure_dns_info`), `build.rs`, `capabilities/chrome.json`, `ui/src/screens/settings.ts`, `ui/src/icons.ts` (`dns`), strings (`secure_dns_next_start` × 13), `e2e/fixture.rs` (`/dns-query`, `/dns-fail`, `/dns-page`), `e2e/mod.rs`
- Test: `ui/test/settings.test.mjs`, e2e mode `securedns`

**Interfaces:**
- Consumes: Task 5's `secure_dns::*` and Task 4's `settings_applied`.
- Produces:
  - macOS: `secure_dns::macos::configure(store: &WKWebsiteDataStore, user: &str)`. It sets `proxyConfigurations` by KVC, as wry does, to one `nw_proxy_config_create_http_connect` for 127.0.0.1:port with:
    - `nw_proxy_config_set_username_and_password(user, token)`
    - excluded domains `localhost`, `127.0.0.1`, and `::1`
    - an empty array when off
  - Linux: `secure_dns::linux::configure(webview: &webkit2gtk::WebView, incognito: bool)`.
    - It sets `WebsiteDataManager::set_network_proxy_settings(Custom, …)` with https only (`add_proxy_for_scheme("https", …)`), ignoring the same hosts, or `Default` when off.
    - It connects `authenticate` once per webview. A request with `is_for_proxy()` and realm `REALM` gets `Credential::new(user, token, ForSession)`.
  - Windows: `secure_dns::windows::browser_args(data_dir: &Path) -> String`.
    - It returns wry's default arguments, plus `--proxy-server=https=127.0.0.1:<port>` when the marker file `<data>/secure-dns` says on.
    - It is decided once per process, because every WebView2 on one data folder must share its arguments.
    - The proxy gives credentials through `BasicAuthenticationRequested` when the challenge names `REALM`.
  - Command `secure_dns_info() -> { needs_restart: bool }`, true only on Windows when the saved choice differs from the process's.
  - TS `resolverLabel(choice: string): string` and `resolverAddressOk(text: string): boolean` in `settings.ts`.

- [ ] **Step 1: Write the failing tests.**
  - `settings.test.mjs`:
    - `resolverLabel("off") === t("off")`
    - `resolverLabel("quad9") === "Quad9"`
    - `resolverLabel("https://dns.example/q") === "dns.example"`
    - `resolverAddressOk("http://x")` is false, and `resolverAddressOk("https://x/q")` is true
  - e2e `securedns` as in Step 5. Expected: FAIL.
- [ ] **Step 2: Implement the OS sides.**
  - **macOS:** `boot_once` calls `secure_dns::apply` from the saved settings right after `start`, before restore and the first page. It then configures `WKWebsiteDataStore::defaultDataStore()` and, when it exists, the incognito store. `incognito::configuration` configures a new store as user `incognito`.
  - **Linux:** configure in `page::create` before `navigate`. `settings_applied` configures every open page webview again.
  - **Windows:** `window::create` and `page::create` pass `browser_args`. `settings_applied` writes the marker and swaps the DoH. The proxy keeps running with the system DNS when the choice is off.
  - **All OS:** `incognito::release` calls `clear_incognito`.
- [ ] **Step 3: Implement the Settings rows.**
  - Privacy and security gets a card under Clear browsing data with these rows, as in Android `SettingsScreen.privacy`:
    - **Secure DNS:** icon `dns`, subtitle `secure_dns_explained`, value `resolverLabel`.
      - It opens `choose` with Off, Cloudflare, Quad9, AdGuard, Google, and `custom_resolver`.
      - Custom opens `prompt(t("custom_resolver_title"), {placeholder: t("custom_resolver_hint"), confirm: t("use_address")})`.
      - An address that does not start with `https://` gives the note `secure_dns_address_must_start` and is not saved.
    - **Only use Secure DNS:** subtitle `only_secure_dns_explained`, a switch, shown while Secure DNS is on.
  - After a change, if `secure_dns_info().needs_restart`, show the note `secure_dns_next_start`.
- [ ] **Step 4: Fixture.**
  - `/dns-query?dns=…`: decode the question. Names ending in `.e2e.test` get one A record, 127.0.0.1, TTL 60. Any other name gets an answer with no records.
  - `/dns-fail`: 500.
  - `/dns-page`: a page titled `dns ok`.
  - In e2e, the DoH transport maps `https://e2e.test/<path>` to the fixture, as `updater.rs` does.
- [ ] **Step 5: Write e2e mode `securedns`.**
  - **on:** save `secure_dns = "https://e2e.test/dns-query"`, which the core accepts, then call `settings_applied`. Open `http://dns.e2e.test:<port>/dns-page`. The tab title becomes `dns ok` within 10 s and `connections()` grows. Only the proxy can resolve that name, through DoH, with the token.
  - **strict:** save `https://e2e.test/dns-fail` with strict on. Open `http://nx.e2e.test:<port>/dns-page`. The fixture log sees no `/dns-page` request from it within 5 s.
  - **off is direct:** save `off`. Open `http://127.0.0.1:<port>/dns-page`. Its title becomes `dns ok`, and `connections()` is unchanged.
  - **settings screen:** in the chrome, Privacy and security shows the Secure DNS row with value `Off`.
  - The mode saves `secure_dns = "off"` and `secure_dns_strict = false` on every path before it reports.
- [ ] **Step 6: Run.**
  - `npm test && cargo test && cargo clippy --all-targets -- -D warnings`
  - `tool/desktop_e2e.sh securedns incognito screens` in the background
  - `nice -n 19 tool/linux_dev.sh`
  - wincheck clippy
  - Expected: PASS.
- [ ] **Step 7: Commit.** `feat(desktop): Secure DNS for pages, Settings rows`.

### Task 7: Default browser and opened links

**Files:**
- Create: `apps/desktop/src-tauri/Info.plist` (merged into the bundle by Tauri), `apps/desktop/src-tauri/src/default_browser.rs`, `apps/desktop/src-tauri/src/opened.rs`
- Modify: `main.rs` (`RunEvent::Opened`, argv at boot), `commands.rs` (`default_browser`, `default_browser_set`), `build.rs`, `capabilities/chrome.json`, `Cargo.toml` (objc2-app-kit `NSWorkspace`, objc2-foundation `NSBundle`), `ui/src/screens/settings.ts`, `ui/test/settings.test.mjs`
- Test: `opened.rs` unit tests, e2e mode `opened`

**Interfaces:**
- Produces:
  - `opened::from_args(args: &[String]) -> Vec<String>`: the http and https arguments, in order.
  - `opened::open(app, urls: Vec<String>)`: queued until boot has restored the session, then opened as new tabs in the focused window, or a new window if none is open. The last one is active.
  - `opened::booted(app)`: called at the end of `boot_once`.
  - `default_browser::supported() -> bool` (macOS true).
  - `default_browser::is_default() -> bool`.
  - `default_browser::set(done: impl FnOnce(Result<(), String>) + 'static)`.
  - Commands:
    - `default_browser() -> { supported, is_default }`
    - `default_browser_set() -> Result<(), String>`, which is `Err` while `window::checking()`

- [ ] **Step 1: Write the failing tests.**
  - `opened::from_args_keeps_web_addresses`: `["ctbrowser", "-psn_0_1", "https://a.example/", "file:///etc/passwd", "http://b.example"]` gives the two web addresses.
  - `settings.test.mjs`: the default tile shows only when `{supported: true, is_default: false}` (`showDefaultTile`).
- [ ] **Step 2: Run** `cargo test opened:: && npm test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - `Info.plist` declares:
    - `CFBundleURLTypes`: URL name `Web site URL`, schemes `http` and `https`, role `Viewer`.
    - `CFBundleDocumentTypes`: `public.html` and `public.xhtml`, role `Viewer`.
  - macOS:
    - `is_default` compares `NSWorkspace.URLForApplicationToOpenURL(https://example.com)` with `NSBundle.mainBundle.bundleURL`.
    - `set` calls `setDefaultApplicationAtURL:toOpenURLsWithScheme:completionHandler:` for `http`, then `https`, where macOS asks the person.
  - `RunEvent::Opened { urls }` goes to `opened::open`.
  - At boot, all OS open `from_args(std::env::args())`.
  - Settings home: a tile at the top (`open-in-browser`, `make_ctbrowser_your_default`, subtitle `links_from_other_apps_open_here`, accent). It shows only when supported and not default. Clicking it calls `default_browser_set` and then draws again.
  - Linux and Windows: `supported()` is false, so there is no tile, until week 36 registers the app as a handler.
- [ ] **Step 4: Write e2e mode `opened`.**
  - Call `opened::open` with two fixture urls and one `file:` url after boot. Two new tabs open with those urls, the second is active, and nothing opens for `file:`.
  - `default_browser_set` returns `Err`, so nothing changes on this Mac.
  - `default_browser()` reports `supported: true`.
- [ ] **Step 5: Run.** `cargo test && npm test`, then `tool/desktop_e2e.sh opened screens` in the background, then wincheck and Linux clippy. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): default browser and opened links`.

### Task 8: Docs, full suite, sizes

**Files:**
- Modify: `docs/09-browser-design.md` (new §11.7), `docs/08-timeline.md` (row 35 and G4 desktop), `docs/07-security.md` (Secure DNS on desktop under the existing Secure DNS section), `apps/desktop/README.md` (e2e modes, keys table)

- [ ] **Step 1: Full e2e suite.** Run every mode in the README in the background, plus the new `menus`, `recent`, `find`, `zoom`, `securedns`, and `opened`. Expected: all pass. The first `cache` run is the fill run.
- [ ] **Step 2: Sizes.** Build the DMG with `CI=true`, in the background. Record the DMG and binary bytes and their delta against week 34.
- [ ] **Step 3: Docs.**
  - 09 §11.7 "Desktop: fitur (minggu 35)" describes what was built. It also has a table of the §11 rows by desktop status: **ada**, **tidak** (with the reason), or **belum** (desktop backlog). This is the honest G4-desktop list.
  - 08 row 35 gets its status and the G4-desktop result.
  - README gets the new modes and the keys table.
  - Run `tool/check.sh desktop docs`. Expected: pass.
- [ ] **Step 4: Commit.** `docs: apps/desktop week 35`.
