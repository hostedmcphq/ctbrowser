# Desktop P1: UI Closer to Chrome — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the desktop app the look and the parts of a full desktop browser:
- the window in full size, with the tab strip in the title bar;
- a new tab page, omnibox suggestions, site icons and a bookmarks bar;
- omnibox and toolbar icons, a richer tab strip;
- a site panel (connection, certificate, ad blocker) and a downloads panel.

This is phase P1 of the approved parity design.

**Architecture:**
- **Overlay:** one overlay webview per window holds everything that opens over the page: suggestions, panels and the hover card. It carries the same chrome bundle and capability, and is brought above the page webviews when shown.
- **Site icons:** come from inside the page (a page script fetches the icon in the page's own connection), so they follow Secure DNS and the page's cookie jar.
- **New tab page:** the chrome draws it for blank normal tabs, as it draws screens.
- **The app's own requests** (remote suggestions, trending, filter lists) go through the Secure DNS proxy while it is on, answering its 407.

**Tech Stack:**
- Tauri 2.13 multiwebview;
- Rust;
- objc2 0.3: AppKit, WebKit, Foundation, Security through `extern "C"`;
- webkit2gtk 3.1, webview2-com 0.39;
- TypeScript with Web Components.

**Spec:** `docs/superpowers/specs/2026-12-09-desktop-chrome-ui-design.md`. Part 1 is this phase; Part 2 holds the P1 rows of the audit. Android sources are the behaviour and copy reference:
- `browser/NewTabView.kt`, `browser/Suggestions.kt`, `browser/Trending.kt`, `browser/Chrome.kt`;
- `browser/Sheets.kt` `showSiteSheet`;
- `browser/DownloadFlow.kt`, `bookmarks/Bookmarks.kt`.

## Global Constraints

- **Platforms:** macOS first. Write the Linux and Windows code; check Linux with `nice -n 19 tool/linux_dev.sh` (Docker, 2 cores) once near the end, and Windows with `apps/desktop/wincheck`. They are tested on VMs later.
- **Dependencies:** no new crate in the dependency tree; any exception goes through the no-regret-stack quick check first and gets a ledger line. No private Apple API: the Mac App Store comes next.
- **Look:** DESIGN.md tokens, type, icons (Android drawables) and MOTION 2. Layout follows desktop browser conventions; no Chrome brand or assets (docs/09 §11). antislop is active in DURING mode for every UI edit.
- **Text:** UI text comes from Android `strings.xml` exactly. New desktop strings only where Android has none: `show_all` "Show all", `zoom_window` "Zoom", `zoom_reset_to_default` "Reset to default", `show_bookmarks_bar` "Show bookmarks bar". They go in `apps/desktop/strings` for 13 languages, and `python3 -I tool/make_desktop_strings.py --check` passes in every task's tests.
- **Commands:** every new command is registered in `main.rs`, `build.rs` and `capabilities/chrome.json`. The overlay webview gets the same capability: add `"overlay-*"` to its `webviews`.
- **Privacy:**
  - Nothing new reaches the network in incognito.
  - Remote suggestions and trending only when their switches are on, and through the Secure DNS proxy when it is on.
  - Site icons are never written to disk for incognito tabs.
- **e2e:**
  - Hidden and in the background (`tool/desktop_e2e.sh`, `run_in_background`).
  - It never writes to the owner's real folders.
  - A mode that changes a setting puts it back.
  - Every task's e2e runs together with `screens` and `menus`, so the layout changes do not break them.
- **Size:** keep it flat. Report DMG and binary deltas against week 35: DMG 3,512,922 B, binary 7,787,232 B.
- **Commits:** local on `native-apps`, trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Opening a panel or the suggestion list never moves or reloads the page**, and closing it gives the page its clicks back. Covered by Task 1's e2e (`overlay`: the page's `scrollY` and load count are the same before and after open and close).
2. **Typing never loses characters to the overlay.** Focus stays in the omnibox while suggestions show; arrow keys move the highlight. Covered by Task 5's e2e (`suggest`: typed text equals the field's value after 20 fast `input` events).
3. **Incognito never asks the network for suggestions or trending, and never stores an icon.** Covered by Task 5's and Task 2's e2e (fixture log counts; favicon cache folder unchanged).
4. **A page that answers its icon with junk, a huge file or a cross-origin redirect gives the letter, not a broken image or a hang.** Covered by Task 2's unit tests on `favicons::accept` and e2e with fixture icons.
5. **The bookmarks bar toggling moves the page once, and the new tab page always shows the bar without moving any page.** Covered by Task 10's e2e (`bookmarksbar`: page bounds before and after toggle; blank tab).

---

### Task 1: Window in full size, and the overlay webview

**Files:**
- Modify: `src-tauri/src/window.rs`, `layout.rs`, `menu.rs` (Window → Zoom), `capabilities/chrome.json`
- Create: `src-tauri/src/overlay.rs`, `ui/src/overlay.ts` (overlay page entry), `ui/overlay.html` (the same styles, `overlay.ts`)
- Test: `layout.rs` and `overlay.rs` unit tests, e2e modes `overlay`, `window`

**Interfaces:**
- Produces:
  - `overlay::create(app, window: &Window, n: u32)`, called by `window::create`.
  - `overlay::show(app, n, kind: &str, rect: Rect, data: serde_json::Value)`.
  - `overlay::hide(app, n)`.
  - `overlay::shown(n) -> Option<String>`, the kind.
  - Commands `overlay_show(kind, rect, data)` and `overlay_hide()`; the chrome calls them, the window is the caller's.
  - Overlay → chrome event `overlay-event {kind, action, value}`; the overlay emits it through the command `overlay_send`.
  - `layout::TITLE_INSET_MAC: f64 = 78.0`.

**Behaviour:**
- **Overlay webview:**
  - Label `overlay-w<n>`, loading `overlay.html`. It starts hidden at 1×1 at (0, 0).
  - `show` sets its rectangle (logical px, window coordinates), brings it to the top, shows it, and emits `overlay-open {kind, data}` to it.
  - Bringing to the top: re-add it to the window's content view with `reparent` to the same window after every page webview creation; the spike step decides if `reparent` keeps it last on macOS. If it does not, use objc to call `addSubview:positioned:NSWindowAbove relativeTo:nil` on its NSView, and ledger it.
  - `hide` hides it and emits `overlay-close`.
  - It closes on a window resize, a tab change, Escape in the overlay, and a click outside: the overlay webview losing focus sends `overlay-event {action:"blur"}`, except kind `suggest`, which never takes focus.
- **Window, macOS:**
  - `title_bar_style(Overlay)`, `hidden_title(true)`, `traffic_light_position(LogicalPosition::new(14.0, 18.0))`; adjust by eye in the spike.
  - The tab strip gets `padding-inline-start: 78px` on macOS. Its empty area is a drag region (`data-tauri-drag-region`; permission `core:window:allow-start-dragging`).
  - Double-clicking the empty strip zooms the window: the OS action, through Tauri's drag region.
  - The Window menu gets Zoom (`maximize_with_text(tr("zoom"))`, Android has no "zoom" string → desktop string `zoom_window` "Zoom").
- **First window:** a new window with no saved place opens at 90% of the monitor's work area, centred.

- [ ] **Step 1: Spike.**
  - Make the overlay webview with a red test page.
  - Show it over a page webview at (100, 100, 300, 200).
  - Check on macOS that it is above the page: its NSView is the last subview of the window's content view, and a click at (150, 150) lands in it (`document.elementFromPoint` answers in the overlay).
  - Do the same after a new tab is created.
  - Ledger the bring-to-top method that worked. If neither works, stop and record it: this changes the design (approach B or C).
- [ ] **Step 2: Write the failing tests.**
  - `layout::page_bounds` is unchanged by the overlay.
  - `overlay::clamp_rect` keeps a rect inside the window (unit test: a rect past the right edge is moved left, and one taller than the window is cut).
  - `window::first_place(work_area) -> (x, y, w, h)` is 90% centred.
- [ ] **Step 3: Implement** as above. `ui/src/overlay.ts` registers a `kind → render` table, empty this task except a `test` kind for e2e.
- [ ] **Step 4: Write e2e modes.**
  - **overlay:**
    - Open a fixture page and read its `scrollY` (scrolled to 300) and its load count from the fixture log.
    - Show the `test` overlay; it is the top subview, and the page keeps `scrollY` 300 with no new load.
    - Hide it; a click through `document.elementFromPoint` at the same point now lands in the page.
    - Show it, then open a new tab; it is closed (a tab change closes it).
  - **window (macOS):** the window has a hidden title and full-size content (`styleMask` contains `NSWindowStyleMaskFullSizeContentView`). The chrome's strip starts at y 0. The app menu's Window submenu holds an item for zoom.
- [ ] **Step 5: Run.** `cargo test`, clippy (both feature sets), `npm test`, strings check, then `tool/desktop_e2e.sh overlay window screens menus` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): full-size window and the overlay surface`.

### Task 2: Site icons

**Files:**
- Create: `src-tauri/src/pagekit/favicon.js`, `src-tauri/src/favicons.rs`
- Modify: `pagekit.rs` (message `favicon`), `tablist.rs` (`TabInfo.favicon: String`, data URL or empty), `tabs.rs`, `commands.rs` (`favicon(host) -> String`), `ui/src/dom.ts` (`siteIcon(url, favicon, size)`, else the letter), the lists in `screens/history.ts`, `bookmarks.ts`, `recent.ts`
- Test: `favicons.rs` unit tests, e2e mode `favicons`

**Interfaces:**
- Produces:
  - `favicons::accept(bytes: &[u8], mime: &str) -> Option<String>`: a data URL, or None for anything not a PNG, ICO, SVG, GIF, WebP or JPEG by its magic bytes (SVG by text prefix, then served as `image/svg+xml`), or over 64 KB.
  - `favicons::remember(host, data_url, incognito)`, `favicons::get(host) -> Option<String>`.
  - Commands: `favicon(host) -> String` ("" when none).

**Behaviour:**
- **The page script:** after the main frame's `load` (http(s) pages only), `favicon.js` picks the largest `link[rel~=icon]` up to 64 px (sizes attribute), else `/favicon.ico`. It fetches it with `fetch(url, {credentials: "same-origin"})`.
  - It gives up on a cross-origin opaque answer, on non-2xx, or on more than 64 KB.
  - It posts `{k:"favicon", type, data}` (base64) through `__ctPost`.
- **`pagekit::on_message`:** checks the size, runs `accept`, and hands the data URL to `tabs::favicon(id, data)`. That sets `TabInfo.favicon` and calls `favicons::remember`.
- **Cache:**
  - In memory, 500 hosts.
  - On disk `<data>/favicons/<sha256(host)>` for normal tabs only; the oldest past 500 is removed. Use the `sha2` already in the tree? Check `cargo tree`; if not, use the host itself, lower-cased, with anything but `[a-z0-9.-]` dropped.
  - A tab restored or opened later gets the icon from the cache at once, by host.
- **Incognito** keeps icons in memory for the tab only.

- [ ] **Step 1: Failing tests.**
  - `accept_takes_images_by_their_bytes`: a PNG header gives `data:image/png;base64,…`. An HTML body labelled image/png gives None. 70 KB gives None. `<svg` gives `image/svg+xml`.
  - `cache_keeps_500_hosts`.
  - `incognito_never_reaches_disk`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `favicons`.** The fixture serves `/icon-page.html` (link to `/icon.png`), `/junk-page.html` (link to an HTML body), `/big-page.html` (a 100 KB icon) and `/x-page.html` (an icon on `http://localhost:<port>`, cross-origin).
  - The tab's `favicon` becomes the PNG data URL within 10 s for the first page.
  - It stays empty for the other three.
  - An incognito tab on `/icon-page.html` gets its icon, and the disk cache folder does not change.
  - The chrome's tab shows an `img` for the first tab and the letter for the second.
- [ ] **Step 5: Run** the checks and `tool/desktop_e2e.sh favicons screens history bookmarks` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): site icons from the page`.

### Task 3: Richer tab strip

**Files:**
- Modify: `ui/src/tabstrip.ts`, `ui/styles/chrome.css`, `pagekit` (audio message from `favicon.js`'s sibling `media.js`), `tablist.rs` (`TabInfo.audible: bool`), `tabs.rs`
- Create: `src-tauri/src/pagekit/media.js`
- Test: `ui/test/tabstrip.test.mjs`, e2e mode `tabstrip`

**Behaviour:**
- **Tab contents:** each tab shows `siteIcon`, or a spinner (DESIGN.md accent, MOTION 2) while `loading`. The title follows, then an audio icon (`volume_up` drawable) while `audible`, then × visible on the active tab and on hover or focus.
- **Width:**
  - Tabs share the strip: max 240 px, min 72 px.
  - Below 72 px each tab shows only its icon (the active one keeps ×).
  - Past the minimum the strip scrolls horizontally; the active tab is scrolled into view.
- **Hover card:** after 500 ms on a tab, the overlay (kind `hover`) shows the title (2 lines max) and `omnibox.displayUrl` of the address under the tab. It goes when the pointer leaves the tab.
- **Audio detection:** `media.js` posts `{k:"audible", on}` when any media element plays with sound (`!muted && volume > 0`) or all stop. It is debounced 300 ms.

- [ ] **Step 1: Failing tests.**
  - `tabstrip.test.mjs`: `tabWidth(stripWidth, count)` clamps 240..72, and `iconOnly(width)` is true below 72.
  - `pagekit` test: the `audible` message sets the flag.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `tabstrip`.**
  - A loading tab shows `.spinner`.
  - A fixture page playing a silent-but-unmuted generated audio (WebAudio oscillator, gain 0.01) sets `audible`, and the tab shows the audio icon.
  - 30 tabs make tabs icon-only and the strip scrollable, with the active tab in view.
  - Hovering (chrome `pointerenter` dispatched) for 600 ms shows the hover overlay with the title.
- [ ] **Step 5: Run** the checks and `tool/desktop_e2e.sh tabstrip tabs windows screens` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): tab strip with icons, spinner, sound and hover card`.

### Task 4: New tab page

**Files:**
- Create: `ui/src/screens/newtab.ts`
- Modify: `layout.rs` (`chrome_fills` true for a blank normal tab), `ui/src/screens/screen.ts` (renders `newtab` for a blank tab; not a `ctbrowser://` address), `ui/src/main.ts`, `ui/styles/screens.css`
- Test: `layout.rs` test, `ui/test/newtab.test.mjs`, e2e mode `newtab`

**Behaviour (Android NewTabView, DESIGN.md §5):**
- **Search capsule:** 56 px high, at about 24% of the height, with the accent search icon. Typing in it moves to the omnibox with the text (Android: the omnibox takes over). Enter searches.
- **Tiles:** 8 per row, up to 16, from `history.topSites(16)`. Each tile has the site icon (or the letter) and the title. A click opens it in this tab. When there are none: "Sites you visit often will show here" (`sites_you_visit_often_will_show`).
- **This week card:** "This week" (`this_week`), the sum of `adblock.statsSummary(7)` as "ads and trackers blocked" (`ads_and_trackers_blocked`, digits), and "Blocking level: <level>" (`blocking_level`). A click opens Ad blocking.
- **Incognito blank tabs** keep their explanation page (33).
- **The omnibox stays empty and focused** on a new tab, as now.

- [ ] **Step 1: Failing tests.**
  - `chrome_fills` is true for `about:blank` normal tabs.
  - `newtab.test.mjs`: `weekTotal([{blocked:3},{blocked:4}])` is 7.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `newtab`.**
  - After visiting two fixture pages, a new tab shows the capsule, two tiles with the fixture titles, and the week card.
  - Clicking a tile loads it in that tab.
  - The page webview of a blank tab is hidden while the new tab page shows.
  - Typing in the capsule puts the text in the omnibox.
- [ ] **Step 5: Run** the checks and `tool/desktop_e2e.sh newtab screens incognito tabs` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): new tab page`.

### Task 5: The app's own requests through Secure DNS

**Files:**
- Modify: `src-tauri/src/fetch.rs` (proxy per OS), `secure_dns/mod.rs` (`app_proxy() -> Option<(u16, &str user, &str token)>`, user `tab`), `updater.rs` (filter lists use it)
- Test: `fetch.rs` unit test with a local CONNECT stub, e2e within `securedns`

**Behaviour:**
- While Secure DNS is on, `fetch::get_within` sends https requests through `127.0.0.1:<port>`:
  - **macOS:** `NSURLSessionConfiguration.connectionProxyDictionary` with HTTPS proxy host and port. A session delegate (an objc2 `define_class!`) answers the proxy's 407 with the token, only for a proxy challenge on 127.0.0.1 with realm `CTBrowser Secure DNS`.
  - **Linux:** a soup `Session` with a `gio::SimpleProxyResolver` for https, and `Message::authenticate` answering proxy auth the same way.
  - **Windows:** `WINHTTP_ACCESS_TYPE_NAMED_PROXY` with `https=127.0.0.1:<port>`, plus `WINHTTP_OPTION_PROXY_USERNAME`/`PASSWORD`.
- The token is never sent as a header to the site.
- This removes Task 6's week 35 ruling that filter lists use the system's DNS.

- [ ] **Step 1: Failing test.** `get_within_uses_the_proxy`:
  - A local stub accepts CONNECT. The first CONNECT has no auth, so it answers 407 with the realm.
  - On the retry it checks `Proxy-Authorization: Basic tab:<token>`, then tunnels to a local HTTP server.
  - A request to `http://` is not proxied.
  - (The stub is plain TCP; the proxied request is `https://` to a host whose name only the stub knows, so a success proves the proxy was used. The stub answers CONNECT with 200 and then closes, and the test asserts the auth header arrived.)
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e.** Extend `securedns`: with Secure DNS on, `updater::run(force)` fetches the fixture list through the proxy, and `connections()` grows.
- [ ] **Step 5: Run** the checks, `tool/desktop_e2e.sh securedns filters` in the background, and wincheck. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): app requests through Secure DNS`.

### Task 6: Omnibox suggestions

**Files:**
- Create: `ui/src/suggest.ts` (the list, drawn in the overlay), `src-tauri/src/suggest.rs` (remote and trending fetch, cache)
- Modify: `ui/src/toolbar.ts` (input → suggestions, keys, inline completion), `ui/src/overlay.ts`, `ui/src/screens/settings.ts` (Search: Search suggestions, Trending searches), `commands.rs`
- Test: `suggest.rs` unit tests, `ui/test/suggest.test.mjs`, e2e mode `suggest`

**Interfaces:**
- Produces:
  - Command `suggest(text, incognito) -> { local: Suggestion[], remote: string[] }`. Remote is empty when incognito, when `suggestions` is off, or on failure. The 150 ms debounce lives in the chrome.
  - Command `trending() -> string[]`: Android `Trending`: `https://ctbrowser.com/api/trending?geo=<country>`, 4 s, 16 KB, cached 6 h. Empty when off or incognito.
  - Command `clipboard_link() -> Option<String>`: a web address on the clipboard, else None. Read only when the omnibox gains focus.

**Behaviour (Android Suggestions, Chrome):**
- **Rows, top first:**
  1. While focused on a page: "This page", with the address and the actions Copy link, Share (P2: copy only until then) and Edit address.
  2. When the clipboard holds a web address: "Link you copied", plus the address.
  3. Local matches with their icons, the best first.
  4. Remote suggestions with the search icon.
  5. With the field empty: Trending searches ("Trending in <country>" header, `trending_in_x`).
- **Inline completion:** the top local match's `inline_completion` is added selected after the caret, never while deleting.
- **Keys:**
  - ↑/↓ move the highlight and put the row's text in the field.
  - Enter opens the highlighted row, else navigates the field.
  - Escape closes the list, then restores the address.
  - Tab accepts the completion.
- **Placement:** the overlay's rect is under the omnibox, its width, height by rows (max 10 rows).

- [ ] **Step 1: Failing tests.**
  - `suggest.rs`:
    - `remote_off_when_incognito_or_switch_off`;
    - `trending_parse_and_cache_expiry` (6 h);
    - `clipboard_link_only_takes_web_addresses`.
  - `suggest.test.mjs`:
    - `rows()` orders this-page, copied link, local, remote;
    - `completion("kom", "kompas.com")` gives `pas.com`, and none when the text shrank.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `suggest`.**
  - After visiting `/page.html` (title "Page"), typing `127` shows the overlay with a local row for it and the completion.
  - ↓ then Enter opens it.
  - 20 fast `input` events leave the field equal to the typed text (Review Focus 2).
  - In an incognito tab, typing gives local rows only; the fixture log gets no `/suggest`. Fixture: the search engine set to a custom fixture engine through the e2e map for `suggest_request_url`; if the core has no custom engine, map DuckDuckGo's suggest host to the fixture as `updater.rs` maps lists.
  - Search suggestions off gives no remote request either.
  - Focusing an empty omnibox with Trending on calls the fixture's `/api/trending` (e2e map) and shows its rows.
- [ ] **Step 5: Run** the checks and `tool/desktop_e2e.sh suggest screens incognito` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): omnibox suggestions, trending and paste and go`.

### Task 7: Omnibox icons and toolbar buttons

**Files:**
- Modify: `ui/src/toolbar.ts`, `ui/styles/chrome.css`, `menu.rs` (site menu replaced by the panel in Task 8; until then the shield opens it), `tablist.rs` (`TabInfo.zoom: u32`, 0 when at default)
- Create: `ui/src/screens/bookmark-sheet.ts` (edit sheet: name, folder, Remove, Done; Android `Screens.bookmarkStar`)
- Test: `ui/test/toolbar.test.mjs`, e2e mode `toolbar`

**Behaviour:**
- **Star:** at the omnibox's right end, filled (`star_fill`) when the page is bookmarked.
  - A click on an unsaved page saves it to the top folder ("Bookmarked" note). On a saved page it opens the edit sheet (`edit_bookmark`) in the overlay: name, folder (`choose`), Remove, Done.
  - ⌘D does the same as the click.
- **Zoom icon:** shows when `TabInfo.zoom` ≠ 0 (`zoom_in` or `zoom_out` drawable by direction). A click resets to the default; its label is "Reset to default".
- **Shield button:** in the toolbar after the omnibox, with the blocked count as its badge (moved from the site button). The site button keeps the connection icon only. A click opens the site panel (Task 8); until then, the existing site menu.
- **Downloads button:** shows after the first download of the run. It spins (accent ring) while a download runs, and opens the downloads panel (Task 9); until then, the Downloads screen.

- [ ] **Step 1: Failing tests.** `toolbar.test.mjs`: `badgeText(0)` is "", `badgeText(150)` is "99+", and `zoomIcon(115, 100)` is `zoom-in`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `toolbar`.**
  - The star is empty on a fixture page. A click saves it (`bookmarks.isBookmarked`), and the star fills.
  - A second click opens the edit sheet in the overlay; Remove takes the bookmark out.
  - Zoom in shows the zoom icon; a click resets to 100 and hides it.
  - The shield badge shows the fixture page's blocked count.
  - After a fixture download, the downloads button shows.
- [ ] **Step 5: Run** the checks and `tool/desktop_e2e.sh toolbar zoom bookmarks download screens` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): star, zoom icon, shield and downloads buttons`.

### Task 8: Site panel

**Files:**
- Create: `ui/src/sitepanel.ts` (overlay kind `site`), `src-tauri/src/site_info.rs` (connection, certificate per OS)
- Modify: `commands.rs` (`site_info(id)`, `site_cookies_delete(id)`), `site_data.rs` (cookies of one site: count and delete), `toolbar.ts` (site button and shield open the panel)
- Test: `site_info.rs` unit test (certificate summary from a DER fixture where the OS API allows; otherwise the struct's serialisation), `ui/test/sitepanel.test.mjs`, e2e mode `sitepanel`

**Behaviour (Android `showSiteSheet`, same strings):**
- **Head:** the site's domain. Then "Connection is secure" (`connection_is_secure`, lock) or "Connection is not secure" (`connection_is_not_secure`, warning) with "This site does not use encryption…" (`this_site_does_not_use_encryption`).
- **Certificate block:**
  - Fields: Issued to, Issued by, Valid until (`issued_to`, `issued_by`, `valid_until`).
  - macOS: from `WKWebView.serverTrust` via Security framework (`SecTrustCopyCertificateChain`, `SecCertificateCopySubjectSummary`, `SecCertificateCopyValues` for not-after), all public C API.
  - Other systems: "Certificate details are not available for this site" (`certificate_details_are_not_available_for`).
- **Ad blocking:** "Block ads on this site" switch, the count line (`ads_and_trackers_blocked_on_this`), and blocked and trackers numbers. A change shows "Reload page" (`reload_page`).
- **Cookies and site data:** the count (`cookies_and_site_data`) and a delete action. It asks first, as Android, and reuses `site_data.rs` for that site only.
- **Links:** Ad blocking settings (`ad_blocking_settings`). Site settings is shown disabled until P3 (R-26: hidden instead, decided when P3 adds it).

- [ ] **Step 1: Failing tests.** `sitepanel.test.mjs`: `connectionLine("https://a")` is secure, `http://` is not secure, and `certificateRows(null)` gives the not-available line.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `sitepanel`.**
  - On the http fixture page the panel says not secure, with no certificate block.
  - The switch turns blocking off for the site, and Reload page shows.
  - Cookies: a fixture page sets a cookie; the panel counts 1, and delete makes it 0.
  - Escape closes the panel, and the page is unchanged (Review Focus 1).
  - macOS certificate: covered by the unit test (no https fixture).
- [ ] **Step 5: Run** the checks and `tool/desktop_e2e.sh sitepanel site shield screens` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): site panel with connection, certificate and ad blocking`.

### Task 9: Downloads panel, progress and cancel

**Files:**
- Create: `ui/src/downloadspanel.ts` (overlay kind `downloads`)
- Modify: `downloads.rs` (progress by polling the destination file's size every 500 ms while running; total from `Content-Length` where the OS gives it, else unknown), `commands.rs` (`downloads_recent()`, `download_cancel(id)`), `main.ts`
- Test: `downloads.rs` unit test (progress text), e2e within `downloads`

**Behaviour:**
- **The panel** lists the last 5 downloads: icon by kind, name, and a status line ("x of y", or "x" without a total, or Done, or Failed), plus Open and Show for Done ones.
- **"Show all"** opens the Downloads screen.
- **Cancel:**
  - Running downloads get a cancel action where the engine allows it. macOS: wry gives no handle → check `tauri::webview::DownloadEvent`. If no cancel exists, ledger a ruling and show no cancel.
  - The Android string `cancel_download_of_x` is used where it exists.

- [ ] **Step 1: Failing test.** `progress_text` gives "1.2 MB of 3.4 MB", or "1.2 MB" without a total.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e.** Extend `downloads`: during a slow fixture download (the fixture streams 1 MB over 3 s), the panel shows a growing size, then Done with Open and Show.
- [ ] **Step 5: Run** the checks and `tool/desktop_e2e.sh downloads download toolbar` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): downloads panel with progress`.

### Task 10: Bookmarks bar

**Files:**
- Modify: rust core `domain/model.rs` and `app/settings.rs` (`bookmarks_bar: bool`, default false, plus the storage test), `layout.rs` (`CHROME_H` 88, or `CHROME_H_BAR` 116 while the bar shows on a page), `tabs.rs` (relayout when the setting changes), `menu.rs` (View → Show bookmarks bar, ⌘⇧B / Ctrl+Shift+B), `ui/src/bookmarksbar.ts`, `ui/styles/chrome.css`
- Test: core `tests/storage.rs`, `layout.rs` tests, e2e mode `bookmarksbar`

**Behaviour:**
- **The bar** is 28 px under the toolbar. It holds the top-level bookmarks (icon and title, max 160 px each), then folders.
- **Clicks:** a folder opens a native menu of its bookmarks. A bookmark opens in this tab, or in a new tab with ⌘/Ctrl-click or the middle button.
- **Overflow:** items that do not fit go to a » native menu.
- **Where it shows:** on the new tab page always, as part of the drawn page. On pages only when `bookmarks_bar` is on; then page bounds start at 116.
- **Toggle:** ⌘⇧B / Ctrl+Shift+B, and the View menu item (checked).

- [ ] **Step 1: Failing tests.**
  - Core: `bookmarks_bar_defaults_off_and_saves`.
  - `layout::page_bounds_with_bar` is (0, 116, w, h-116).
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `bookmarksbar`.**
  - With two bookmarks, the new tab page shows the bar with both.
  - On a page, the bar is hidden and the page is at y 88.
  - ⌘⇧B shows it, and the page moves to y 116 once (one `Resized` of the page webview, read from its bounds).
  - Clicking a bar item loads it.
  - The mode puts `bookmarks_bar` back.
- [ ] **Step 5: Run.** `cd rust && cargo test`, the desktop checks, and `tool/desktop_e2e.sh bookmarksbar newtab bookmarks screens menus` in the background. Expected: PASS.
- [ ] **Step 6: Commit.** `feat(desktop): bookmarks bar`.

### Task 11: Docs, full suite, sizes, Linux

- [ ] **Step 1: Linux.** `nice -n 19 tool/linux_dev.sh` runs clippy and the unit tests of `favicons`, `suggest`, `fetch` and `site_info`. Then wincheck. Docker is stopped after.
- [ ] **Step 2: Full e2e suite** in the background: every README mode plus the new `overlay`, `window`, `favicons`, `tabstrip`, `newtab`, `suggest`, `toolbar`, `sitepanel` and `bookmarksbar`.
- [ ] **Step 3: Sizes.** DMG with `CI=true`, in the background; record the deltas.
- [ ] **Step 4: Docs.**
  - docs/09: new §11.8 "Desktop P1", and §11.7's G4 list replaced by the parity table's status.
  - docs/09 §8.5: sizes.
  - docs/08: the desktop rows now P1–P4 before packaging, with P1's status.
  - README: modes.
  - Run `tool/check.sh desktop docs`. Expected: pass.
- [ ] **Step 5: Commit.** `docs: desktop P1`.
