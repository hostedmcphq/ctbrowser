# Desktop P2: Page Features — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the desktop app what the phones do inside a page:
- CTBrowser's own menus for links, images and selected text;
- status pages, the certificate warning, the HTTP sign-in sheet and the camera, microphone and location sheet;
- Share, an offline copy, simplified view (reader), View page source and links to other apps;
- checks for picture-in-picture, file upload and DRM on Windows.

This is phase P2 of the approved parity design.

**Architecture:**
- **Page → app:** page scripts post `ct` messages (`pagekit::on_message`). Menus come from a new `menu.js` page script; the native menu opens at the pointer.
- **Engine events:** each OS adds what it needs to its engine file: macOS through the `CtNavigation` proxy and a new `CtUi` proxy for the UI delegate, Linux through WebKitGTK signals, Windows through WebView2 events. Every engine then calls shared, unit-tested Rust: `problem.rs`, `prompts.rs`, `page_menu.rs`.
- **What the chrome draws:**
  - Status pages, in place of the blocked page (one `problem` field on the tab).
  - Sheets (sign-in, permission, open another app) in the overlay webview.
  - View page source, as text only.
- **What stays in the page webview:** page HTML never enters the privileged chrome. Simplified view is a new document in the page webview, under a CSP that allows no script.

**Tech Stack:**
- Tauri 2.13 multiwebview, wry 0.58;
- Rust; objc2 0.3 (AppKit, WebKit, Foundation);
- webkit2gtk 3.1, webview2-com 0.39;
- TypeScript Web Components;
- Mozilla Readability 0.6.0 (Android's copy, Apache 2.0).

**Spec:** `docs/superpowers/specs/2026-12-09-desktop-chrome-ui-design.md`, Part 2, "Page" rows marked P2, and "Links to other apps".

Android sources are the behaviour and copy reference:
- `browser/PageActions.kt` (menus), `adblock/MyFilters.kt` (block rows);
- `browser/ProblemPage.kt`, `browser/PageProblem.kt`, `browser/TabWebViews.kt` (failures, sign-in);
- `browser/PermissionBroker.kt`, `browser/Reader.kt`, `browser/ViewSource.kt`;
- `BrowserActivity.kt` (open another app, offline copy, search selection).

iOS counterparts are used where they are closer to WebKit: `PageErrorView.swift` (NSURLError codes), `PageActions.swift`, `PermissionBroker.swift`, `ViewSourceScreen.swift` (highlighter).

## Global Constraints

- **Platforms:** macOS first. Write the Linux and Windows code.
  - **Linux:** a task that changes Linux code ends with `nice -n 19 tool/linux_dev.sh` (clippy plus unit tests). Start Docker with `open -g -a Docker`; quit it after with `osascript -e 'quit app "Docker"'`.
  - **Windows:** a task that changes `engine/windows.rs` or `pagekit.rs` ends with the `apps/desktop/wincheck` check (`cargo check --target x86_64-pc-windows-msvc`).
  - Both are tested on VMs later.
- **Dependencies:** no new crate in the dependency tree. Turning on more features of a crate already in the tree is fine (`objc2-app-kit`, `windows`, `webkit2gtk`); give each one a ledger line. No private Apple API: the Mac App Store comes next.
- **Look:** DESIGN.md tokens, type, icons (Android drawables) and MOTION 2. antislop is active in DURING mode for every UI edit.
- **Text:**
  - UI text comes from Android `strings.xml` exactly, found by `tool/make_desktop_strings.py` from `t("…")` and `tr("…")` calls. `python3 -I tool/make_desktop_strings.py --check` passes in every task's tests.
  - New desktop strings only by a ledgered ruling, in `apps/desktop/strings`, in all 13 languages.
  - Exception: macOS Info.plist usage descriptions are English system text.
- **Commands:** every new command is registered in `main.rs`, `build.rs` and `capabilities/chrome.json`.
- **Privacy:**
  - Nothing new reaches the network in incognito unless the person asked for it (View source, Copy image, Download).
  - App fetches (image copy, View source) go through `fetch.rs`, and through the Secure DNS proxy while it is on.
  - Incognito permission answers are never saved. A saved Block also applies in incognito.
- **e2e:**
  - Hidden and in the background (`tool/desktop_e2e.sh`, `run_in_background`, `${=M}` for several modes).
  - It never writes to the owner's real folders. A mode that changes a setting puts it back.
  - e2e never touches the owner's system. In the e2e build (`feature = "e2e"`), each of these records what would happen instead (`crate::e2e::record(kind, value)`), and the test reads the record:
    - writing the system clipboard;
    - opening another app or a URL with the OS;
    - showing the share picker;
    - an OS permission prompt (camera, microphone, location: e2e only answers Block);
    - showing a native popup menu.
  - Every task's e2e runs together with `screens menus blocked schemes`, so the menu, tab and scheme changes do not break them.
- **Size:** keep it flat. Report DMG and binary deltas against P1: DMG 3,675,653 B, binary 8,185,296 B. The DMG budget is 4 MB. Readability (≈92 KB) is compressed in the binary.
- **Commits:** local on `native-apps`, one or more per task, trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **A page with its own right-click menu keeps it** (maps, editors, games call `preventDefault`), and a right-click in an editable field keeps the system menu with Paste. Task 2 e2e: a fixture element whose handler calls `preventDefault`, plus an `<input>`, record no CTBrowser menu.
2. **A navigation that is cancelled never shows a status page.** This covers Stop, a new address typed during a load, a link that becomes a download, a navigation the blocker drops, and an app link. After a status page, a good load clears it. Task 4 e2e: download link, Stop and app link leave `problem` empty; a failed load and then a good one clear it.
3. **A sheet belongs to one request in one tab.** Switching tabs or closing the tab answers it Cancel or Block (not saved), and an answer never reaches another request. Task 6 e2e: switch tabs while the sign-in sheet shows; the page gets its 401, the overlay is hidden, and a second request asks again.
4. **Page HTML never runs in the chrome, and simplified view runs no page script.** Task 10 e2e: an article fixture with `<script>` and `onerror` sets no `window.__ct_pwned` in the page. Task 11 e2e: the source screen shows `<script>` as text, and the chrome has no `__ct_pwned`.
5. **A page cannot use the app's menu or sheets to spam the person.** At most one CTBrowser menu per 500 ms per tab, and only for the active tab of the focused window; one sheet per tab at a time. Task 2 unit test on `page_menu::Gate`; Task 8 e2e: 20 app-link navigations without a tap give one sheet.

---

### Task 1: Share

**Files:**
- Create: `src-tauri/src/share.rs`
- Create: `src-tauri/src/clipboard.rs` (text part)
- Modify: `menu.rs` (⋮ menu and macOS File menu: Share…), `commands.rs`, `ui/src/overlay.ts` (the "This page" card: a Share button between Copy link and Edit address), `e2e/features.rs`
- Test: `share.rs` unit tests, e2e mode `share`

**Interfaces:**
- Produces:
  - `share::share(app: &AppHandle, window: u32, items: Vec<ShareItem>, at: Option<(f64, f64)>)`, where `pub enum ShareItem { Url(String), File(PathBuf) }`. Called on the main thread.
  - Command `page_share(id: u32)`: shares tab `id`'s URL. The chrome's "This page" card and the ⋮ menu use it.
  - Event `page-note {text: String, action?: {label: String, tab: u32}}` to a window's chrome. main.ts shows it with `bar.note`; the action button calls `tab_activate`. Later tasks use this event for every Rust-side note.
  - `share::linux_copies() -> bool` (true on Linux): menus hide "Share image" where only a link can be copied.

**Behaviour:**
- **macOS:** `NSSharingServicePicker` with `NSURL` items (a file URL for `File`), shown relative to the chrome webview's view at `at` (the pointer, or the ⋮ button's rect), preferred edge min-Y.
- **Windows:** `IDataTransferManagerInterop::ShowShareUIForWindow(hwnd)`. Its `DataRequested` handler sets the URI, or a storage file for `File`. Turn on the needed `windows` features.
- **Linux:** a URL is copied (`clipboard::set_text`), with note `link_copied`. A file is not offered.
- Only web addresses are shared; screens, blank tabs and incognito-only states hide Share.

- [ ] **Step 1: Write the failing tests.**
  - `share::sharable("https://a.example/x")` is true; `ctbrowser://settings`, `about:blank` and `file:///x` are false.
  - In `ui/test`, the "This page" card has a Share row that calls `page_share` with the tab id.
- [ ] **Step 2: Implement** `share.rs`, plus `clipboard.rs::set_text(text: &str)`:
  - macOS: `NSPasteboard.generalPasteboard` `clearContents` and `setString:forType:`.
  - Linux: `gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_text`.
  - Windows: `OpenClipboard`, `SetClipboardData(CF_UNICODETEXT)`.
  - Under `feature = "e2e"`, both `share` and `set_text` call `e2e::record` instead.
  - Wire the menu items and the card row (string `share`).
- [ ] **Step 3: e2e `share`:**
  - Open a fixture page and send ⋮ → Share.
  - The record holds `share` with the page URL (macOS) or `clipboard` with it (Linux).
  - A screen tab has no enabled Share item.
- [ ] **Step 4: Run** `cargo test`, clippy (both feature sets), `npm test`, strings check, and e2e `share screens menus blocked schemes`. Then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 5: Commit** `feat(desktop): Share (picker on macOS, share UI on Windows, copy on Linux)`.

### Task 2: Page menu: links and selected text

**Files:**
- Create: `src-tauri/src/pagekit/menu.js`, `src-tauri/src/page_menu.rs`
- Modify: `pagekit.rs` (message `menu`, `Reply::Menu`), `tabs.rs` (`page_message`, `open_behind`), `menu.rs` (popup and actions), `main.rs`, `ui/src/main.ts` (`page-note`), `e2e/fixture.rs`, `e2e/features.rs`
- Test: `page_menu.rs` and `pagekit.rs` unit tests, e2e mode `pagemenu`

**Interfaces:**
- Produces:
  - Page message `{k:"menu", h?: href, t?: link text, s?: image src, q?: selection, x: clientX, y: clientY}`.
  - `pagekit::Reply::Menu(PageMenu)`, with `pub struct PageMenu { href: Option<String>, text: Option<String>, src: Option<String>, selection: Option<String>, x: f64, y: f64 }`. Limits: href and src at most 4096 characters; text 300; selection 1000; javascript: hrefs dropped.
  - `page_menu::items(menu: &PageMenu, page_url: &str, incognito: bool, engine: &str) -> Vec<Row>`, with `pub enum Row { Item(Action, String /* label */), Separator }`. `Action` is one of: OpenNewTab, ReadLater, OpenIncognito, CopyLink, CopyLinkText, DownloadLink, ShareLink, OpenImage, DownloadImage, CopyImage, ShareImage, SearchImage(String), CopySelection, SearchSelection, BlockDomain(String), BlockLink.
  - `page_menu::Gate`: `allow(tab, now_ms) -> bool`, at most one menu per 500 ms per tab.
  - My-filter rules ported from Android `MyFilterRules`: `page_menu::rule_host(url) -> Option<String>`, `rule_link(url) -> Option<String>`, `rule_domain(host) -> String`, `offers_domain(page_site, other_site) -> bool`.
  - `menu::page_menu(app, window: u32, tab: u32, menu: PageMenu)` shows the popup at the pointer. `menu::page_menu_action(app, window, tab, action: Action)` runs a row; e2e calls it directly.
  - `Tabs::open_behind(app, opener: u32, url: &str) -> Result<u32, String>`: a new tab right after the opener, same incognito state, not activated.

**Behaviour:**
- **menu.js** (main frame, document start, page world, like `media.js`):
  - It listens to `contextmenu` on `window` in the bubble phase. When `e.defaultPrevented` is set, or the target is editable (`input`, `textarea`, `select`, `[contenteditable]`, inside one), it does nothing: the system menu shows.
  - Otherwise it reads the link (`closest('a[href]').href` and its `innerText`), the image (`closest('img')`, `currentSrc || src`) and the selection (`getSelection().toString()`, trimmed, when the click is inside a selected range).
  - When none is found it does nothing. When one is found it calls `preventDefault()` and posts the message.
- **Rows** follow Android `PageActions.menu`, in this order:
  - **Link rows, for a web link:** `open_in_new_tab` (`open_in_new_incognito_tab` in incognito), then `read_later` and `open_in_incognito_tab` (normal tabs only).
  - **Link rows, for any link:** `copy_link_address`, which strips `mailto:` and `tel:`; then `copy_link_text` when there is text and no image.
  - **Link rows, for a web link:** `download_link`, then `share_link`.
  - **Image rows:** come after a separator when there are link rows. They are filled in Task 3; this task gives their labels and gating.
  - **Selection rows:** when there is no link and no image, `copy`, then `search` (Android's selection item).
  - **Block rows:** after a separator. `block_domain_x` (host without `www.`) for each link or image host of another site (`offers_domain`), then `block_link`.
- **Rulings:**
  - `open_in_new_tab_in_group` is left out until tab groups exist (P4).
  - `read_later`'s note has no View button until the reading list screen exists (P4).
- **Actions:**
  - **Open in new tab:** `open_behind`, then note `opened_in_new_tab` (or `opened_in_new_incognito_tab`) with action `switch_to_tab`.
  - **Open in incognito tab:** a new incognito tab, activated.
  - **Read later:** core `add_to_reading_list(url, title)`, title from the link text or the URL, at most 300 characters. Note `added_to_reading_list`.
  - **Copy:** `clipboard::set_text`, note `link_copied` or `text_copied`.
  - **Search:** a search for the selection with the engine from settings, opened behind, with the same note as Open in new tab.
  - **Block:** core My filters add (the API Android's `addMyFilter` calls), note `added_to_my_filters`, then `engine.refresh` as when My filters is saved.
- **Popup:** at window position (`x`·zoom, `layout::top()` + `y`·zoom), only for the active tab of the focused window, and only when `Gate` allows. Menu ids are `pm-<n>`, kept in a static map (as `bm-` ids).

- [ ] **Step 1: Write the failing tests.**
  - `page_menu` tests:
    - `a_web_link_gives_android_order`: the labels in order for a normal tab and for an incognito tab.
    - `mailto_copies_without_scheme`: CopyLink's text is `a@b.c`.
    - `javascript_links_give_no_menu`.
    - `selection_rows_only_without_link_or_image`.
    - `block_rows_skip_the_page_own_site`: same site gives no BlockDomain; `www.` is dropped from the label.
    - `gate_allows_one_menu_per_half_second`.
  - Port Android's `MyFilterRulesTest` cases.
  - `pagekit` tests: `menu_message_is_clamped` (a long href is dropped, text is cut to 300) and `menu_message_without_target_is_dropped`.
- [ ] **Step 2: Run** `cargo test page_menu pagekit`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement** as above. `menu.js` joins `static_scripts`.
- [ ] **Step 4: e2e `pagemenu`.** Fixture `/menu.html` has a link with text, a mailto link, a selected paragraph, an element whose own `contextmenu` handler calls `preventDefault`, and an `<input>`.
  - **Recorded menus:** dispatch `contextmenu` MouseEvents on each target. The recorded menus give:
    - the link's rows in order;
    - for mailto, CopyLink without `mailto:`;
    - for the selection, Copy and Search;
    - no menu for the page's own element or the input.
  - **Actions:** run Open in new tab (a new tab, not active, right after; note shown), Copy link (record holds the URL) and Block link (My filters has the rule; remove it after).
  - **Gate:** a second `contextmenu` within 500 ms records nothing.
- [ ] **Step 5: Run** the suites and e2e `pagemenu screens menus blocked schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): own page menu for links and selected text`.

### Task 3: Page menu: images and downloads

**Files:**
- Modify (image part): `src-tauri/src/clipboard.rs`
- Modify: `page_menu.rs`, `menu.rs`, `engine/mod.rs` (`download`), `engine/macos/*`, `engine/linux.rs`, `engine/windows.rs`, `fetch.rs` (image fetch), `downloads.rs`, `e2e/fixture.rs`, `e2e/features.rs`
- Test: `page_menu.rs`, `fetch.rs` unit tests, e2e mode `pagemenu` (extended)

**Interfaces:**
- Consumes: Task 1 `share::share`; Task 2 `Row`, `Action`, `page_menu_action`.
- Produces:
  - `Engine::download(&self, webview: &tauri::Webview, url: &str) -> Result<(), String>`. It reaches the same `downloads::handle` flow (Requested, then Finished) as a page download.
  - `fetch::image(url: &str, referer: &str) -> Result<(Vec<u8>, String /* mime */), String>`: no cookies, at most 10 MB (Android `MAX_IMAGE_BYTES`), mime one of png, jpeg, gif or webp.
  - `clipboard::set_image(bytes: &[u8], mime: &str) -> Result<(), String>`.

**Behaviour:**
- **Image rows (Android order):**
  - `open_image_in_new_tab` (http/https; behind, with the note);
  - `download_image` (http/https or `data:`);
  - `copy_image` (http/https);
  - `share_image` (http/https; not on Linux);
  - `search_image_with_x`, only for search engine `google` (Google Lens `https://lens.google.com/uploadbyurl?url=`) or `bing` (`https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:`), with the image URL form-encoded, opened behind.
- **Download:**
  - **macOS:** `WKWebView.startDownloadUsingRequest`. The new `WKDownload` gets a CTBrowser `WKDownloadDelegate` that builds `tauri::webview::DownloadEvent::Requested`/`Finished` and calls `downloads::handle`, the same path wry's delegate takes.
  - **Linux:** `webkit_web_view_download_uri`, which reaches wry's handler.
  - **Windows:** a page click on `<a download href>` for same-origin and `data:` URLs. Ruling: Download rows are hidden on Windows for other origins, because WebView2 has no download-a-URL call (ledger it).
- **Copy image:** `fetch::image`, then `set_image`, then note `image_copied`.
  - macOS: `NSPasteboard` data for the type's UTI.
  - Linux: `gdk_pixbuf` from the bytes, then `Clipboard::set_image`.
  - Windows: registered formats `PNG`, `JFIF`, `GIF` with the raw bytes.
  - A failed fetch shows nothing, as Android.
- **Share image:** the fetched image is written to the app's cache folder `share/` (deleted after a day, as Android's `cleanShared`), then `ShareItem::File`.

- [ ] **Step 1: Write the failing tests.**
  - `image_rows_follow_android` (with and without a link; Bing and Google search rows; DuckDuckGo gives none);
  - `data_images_download_only`;
  - `fetch::image` rejects over 10 MB and a non-image mime (unit test on the checker `image_ok(len, mime)`).
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** as above.
- [ ] **Step 4: Extend e2e `pagemenu`.**
  - Fixture `/menu.html` gets `<img src=/icon.png>` inside a link, and a plain image.
  - The recorded rows are right.
  - Download image: a finished row in `downloads_recent` in the e2e downloads folder.
  - Copy image: the record holds `clipboard-image` with mime `image/png`.
  - Search image with the engine set to `google`: a tab behind on lens.google.com (address only; the e2e never loads it, it checks the tab's URL).
- [ ] **Step 5: Run** the suites and e2e `pagemenu download screens menus blocked schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): image rows and downloads in the page menu`.

### Task 4: Status pages

**Files:**
- Create: `src-tauri/src/problem.rs`, `ui/src/problem.ts` (replaces `ui/src/blocked.ts`)
- Modify: `tablist.rs` (`TabInfo.problem` replaces `blocked_page`), `tabs.rs`, `engine/macos/nav.rs`, `engine/linux/*`, `engine/windows.rs`, `secure_dns/proxy.rs` (lookup failures), `commands.rs`, `ui/src/main.ts`, `ui/styles/chrome.css`, `e2e/fixture.rs`, `e2e/mod.rs` (`blocked`), `e2e/features.rs`
- Test: `problem.rs` unit tests, `ui/test/problem.test.mjs`, e2e mode `status`

**Interfaces:**
- Produces:
  - `pub enum Kind { Offline, NotFound, TimedOut, Refused, Redirects, SecureDns, Other, HttpNotFound, HttpServer, HttpOther, Crashed, Certificate, Blocked }`, serialised camelCase.
  - `pub struct Problem { kind: Kind, url: String, code: Option<String>, reason: Option<String> }`; `reason` is used only by Certificate.
  - `problem::from_nsurl(domain: &str, code: i64) -> Option<Kind>`, `from_gerror(domain: &str, code: i32) -> Option<Kind>`, `from_webview2(status: i32) -> Option<Kind>`, `from_http(status: u16) -> Kind`. `None` means ignore (cancelled, interrupted by policy or download).
  - `Tabs::problem(app, id, Problem)` and command `tab_problem_action(id: u32, action: String)`. Actions: `retry`, `back`, `home`, `clear_cookies_retry`, `secure_dns`, `open_anyway`.
  - `secure_dns::lookup_failed(host: &str) -> bool`: the proxy's lookup for `host` failed in the last 30 s.
  - JS: `problemSpec(p: Problem, opts: {secureDnsOff: boolean}) -> {icon, title, body, code, primary, secondary?}`.

**Behaviour:**
- **Codes:**
  - `from_nsurl` uses iOS `PageProblem.of` codes:
    - −1009, −1020, −1018 → Offline;
    - −1003, −1006 → NotFound;
    - −1001 → TimedOut;
    - −1004, −1005, −1014 → Refused;
    - −1007 → Redirects;
    - −1200…−1206 → Certificate;
    - −999 → None;
    - WebKitErrorDomain 102 (frame load interrupted) and 101 → None;
    - else Other.
  - `from_webview2`: the `COREWEBVIEW2_WEB_ERROR_STATUS` values, checked against webview2-com's constants:
    - DISCONNECTED → Offline;
    - HOST_NAME_NOT_RESOLVED → NotFound;
    - TIMEOUT → TimedOut;
    - SERVER_UNREACHABLE, CANNOT_CONNECT, CONNECTION_RESET, CONNECTION_ABORTED → Refused;
    - REDIRECT_FAILED → Redirects;
    - the certificate ones → Certificate;
    - OPERATION_CANCELED → None;
    - else Other.
  - `from_gerror`: `GResolverError` NOT_FOUND → NotFound; `GIOErrorEnum` TIMED_OUT → TimedOut; CONNECTION_REFUSED and HOST_UNREACHABLE → Refused; NETWORK_UNREACHABLE → Offline; `WebKitNetworkError` CANCELLED and `WebKitPolicyError` FRAME_LOAD_INTERRUPTED_BY_POLICY_CHANGE → None; too many redirects → Redirects.
  - Confirm the GLib domains in the Linux check by printing what the `status` fixture failures give under Xvfb when the box can run it; otherwise ledger that the codes come from the headers.
- **Where failures come from:**
  - **macOS:** `CtNavigation` implements `webView:didFailProvisionalNavigation:withError:` and `webView:didFailNavigation:withError:` for the main frame, and `webViewWebContentProcessDidTerminate:` → Crashed.
    - It also implements `webView:decidePolicyForNavigationResponse:decisionHandler:`. It records the main frame's HTTP status, then forwards to wry, which uses it for downloads.
  - **Linux:** `load-failed` → map; `web-process-terminated` → Crashed; the status comes from the main resource's response at `load-changed` Committed.
  - **Windows:** `NavigationCompleted` with `IsSuccess` false → `WebErrorStatus`; `HttpStatusCode` from args2; `ProcessFailed` (render process exited) → Crashed.
- **Empty error pages:** a 4xx/5xx main document whose page shows nothing gets the status page, after `Finished`, by Android's `EMPTY_PAGE_JS`. A site's own error page stays.
- **Secure DNS:**
  - NotFound, Refused or Other for a host with `lookup_failed` while Secure DNS is on → SecureDns.
  - With Secure DNS off, NotFound, TimedOut, Refused and Other offer `turn_on_secure_dns`.
- **Words, icons and actions** are exactly Android `ProblemPage.failure` (see the spec table). Codes show as "NSURLErrorDomain −1003", "HTTP 404" (iOS `code`).
  - Retry reloads the URL.
  - Back is the tab's Back, or the blank new tab when there is none.
  - `home` opens `ProblemPage.home(url)`.
  - `clear_cookies_retry` uses `site_data::clear` for the host, then retries.
  - `secure_dns` turns the setting on, then retries.
- **Blocked:** the blocked page becomes `Kind::Blocked` with the same words and actions as today.
- **No https:** the spec's "no https" page belongs to HTTPS-first, which is P3; `Kind::NoHttps` is added there, with Android `ProblemPage.noHttps`.
- **The tab shows a problem** like the blocked page today: the chrome fills the window while it shows. The address stays the failed URL. `Started` of the next main-frame load clears it.

- [ ] **Step 1: Write the failing tests.**
  - `problem.rs`:
    - `nsurl_codes_get_their_kind` (each listed code);
    - `cancelled_and_interrupted_are_ignored`;
    - `webview2_statuses_get_their_kind`;
    - `gerror_codes_get_their_kind`;
    - `http_statuses` (404 and 410 → HttpNotFound, 503 → HttpServer, 418 → HttpOther).
  - `problem.test.mjs`:
    - each kind's title and body keys, and its actions;
    - the Secure DNS offer only when it is off and the kind allows it;
    - `home` only off the home page.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** as above. Rename blocked → problem throughout (the command `tab_open_anyway` stays as an alias of action `open_anyway` for the existing e2e, or update that e2e).
- [ ] **Step 4: e2e `status`.**
  - **Fixture routes:** `/missing-empty` (404, empty body), `/missing-own` (404 with a page), `/error-empty` (500, empty), `/loop` (redirects to itself), and a closed port (refused).
  - **Expected kinds:**
    - empty 404 → HttpNotFound with "Go to <host>";
    - own 404 → no problem;
    - 500 → HttpServer;
    - loop → Redirects;
    - closed port → Refused.
  - **The `.invalid` lookup:** `http://ct-e2e.invalid/` gives NotFound. It is answered by the system resolver in a few ms; that is fine for e2e, since it reaches no server.
  - **Actions:** Retry on the closed port after the fixture opens it → the page loads and `problem` is cleared. Back → the page before.
  - **Cancels:** a download link, Stop during `/slow.bin`, and the blocker's drop leave `problem` empty (Review Focus 2).
- [ ] **Step 5: Run** the suites and e2e `status blocked screens menus schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): status pages for failed loads`.

### Task 5: Certificate warning

**Files:**
- Modify: `problem.rs`, `engine/macos/nav.rs`, `engine/linux/*`, `engine/windows.rs`, `ui/src/problem.ts`, `site_info.rs` (the site panel's "you chose to continue")
- Test: `problem.rs` unit tests, `ui/test/problem.test.mjs`

**Interfaces:**
- Consumes: Task 4 `Problem`, `Kind::Certificate`, `tab_problem_action`.
- Produces:
  - Action `proceed`.
  - `problem::proceeded(host) -> bool`: the host was continued to in this run; incognito and normal share it, as Android's session.
  - `problem::cert_reason(code) -> String`: the reason string key Android passes into `the_certificate_of_x_x_someone`.

**Behaviour:**
- **The warning** (Android `ProblemPage.certificate`):
  - Title `your_connection_is_not_private`.
  - Body `the_certificate_of_x_x_someone` (host, reason).
  - Go back (primary) and `continue_to_x_anyway` (alert tint).
- **Proceed:**
  - **macOS:** `CtNavigation` answers `webView:didReceiveAuthenticationChallenge:completionHandler:` for `NSURLAuthenticationMethodServerTrust`:
    - a host in `proceeded` → `UseCredential` with `credentialForTrust`;
    - otherwise default handling, which fails with −1202 and the warning.
    - Other methods go to Task 6 or are forwarded to wry.
  - **Linux:** `load-failed-with-tls-errors` → the warning. Proceed calls `webkit_web_context_allow_tls_certificate_for_host`, then reloads.
  - **Windows:** `ServerCertificateErrorDetected` (ICoreWebView2_14): proceeded hosts get `ALWAYS_ALLOW`; the others get `CANCEL` and the warning.
- **Site panel:** the site panel shows `you_chose_to_continue_although_the` for a proceeded host.

- [ ] **Step 1: Write the failing tests.**
  - `cert_reason` maps −1201 (expired or not yet valid) and −1202 (untrusted).
  - `proceeded` is per host, for this run.
  - In JS, the certificate spec has the alert tint and two actions.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Verify manually in the ledger.**
  - Ruling: no e2e. A TLS fixture would need a TLS server crate or the network.
  - Instead, a unit test drives the macOS challenge decision function `trust_decision(host, method) -> Decision` without WebKit.
- [ ] **Step 5: Run** the suites and e2e `status sitepanel screens menus`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): certificate warning with continue`.

### Task 6: Sheets and HTTP sign-in

**Files:**
- Create: `src-tauri/src/prompts.rs`
- Modify: `engine/macos/nav.rs`, `engine/linux/*`, `engine/windows.rs`, `overlay.rs` (hide → dismiss), `tabs.rs` (tab switch and close → dismiss), `commands.rs`, `ui/src/overlay.ts` (kind `signin`), `e2e/fixture.rs`, `e2e/features.rs`
- Test: `prompts.rs` unit tests, `ui/test/overlay.test.mjs`, e2e mode `signin`

**Interfaces:**
- Produces:
  - `prompts::ask(app, tab: u32, kind: &str, data: serde_json::Value, answer: Box<dyn FnOnce(Answer) + Send>) -> u64`. It shows the overlay sheet for the tab's window when the tab is active. Otherwise it answers `Answer::Dismissed` at once. A second request for the same tab dismisses the first.
  - `pub enum Answer { Dismissed, Value(serde_json::Value) }`.
  - `prompts::dismiss_tab(tab)`, `prompts::dismiss_window(window)`; called on tab switch, tab close and overlay hide.
  - Command `prompt_answer(id: u64, value: serde_json::Value)`.

**Behaviour:**
- **Sign-in sheet:**
  - Title `x_asks_you_to_sign_in` (host).
  - On http: `sign_in_not_private`.
  - Fields `user_name` and `password` (type password; autocomplete off).
  - Buttons `cancel` and `sign_in` (primary). Enter submits.
  - The overlay rect hangs under the omnibox's left edge, 340 wide.
- **Engines:**
  - **macOS:** `didReceiveAuthenticationChallenge` for `HTTPBasic`, `HTTPDigest` and `NTLM` with `previousFailureCount < 3`. The answer gives `NSURLCredential(user, password, ForSession)`; Dismissed → `CancelAuthenticationChallenge`.
    - Proxy challenges (`protectionSpace.isProxy`) go to wry as today, so the Secure DNS proxy's 407 keeps its path.
  - **Linux:** `authenticate` signal, `webkit_authentication_request_authenticate` or `_cancel`. Proxy requests are left alone.
  - **Windows:** `BasicAuthenticationRequested` (ICoreWebView2_10), with a deferral. Cancel sets `Cancel(true)`.
- **Incognito:** credentials are for the session only and never stored.

- [ ] **Step 1: Write the failing tests.**
  - `prompts`:
    - `second_request_dismisses_the_first`;
    - `background_tab_is_dismissed_at_once`;
    - `answer_reaches_only_its_request`;
    - `dismiss_tab_answers_dismissed`.
  - `overlay.test.mjs`: the sign-in sheet has the two fields, and the http note only for http.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `signin`.** Fixture `/auth` answers 401 `WWW-Authenticate: Basic realm="ct"` until the header holds `ct:pw`, then "signed in".
  - Open it; the overlay shows `signin`. Fill in and submit through the overlay; the page shows "signed in".
  - Open `/auth?2` in a new tab and switch tabs while the sheet shows: the overlay hides, and the first tab shows the 401 body (Review Focus 3).
- [ ] **Step 5: Run** the suites and e2e `signin screens menus schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): sheets and HTTP sign-in`.

### Task 7: Camera, microphone and location

**Files:**
- Create: `src-tauri/src/engine/macos/ui.rs` (`CtUi`, the UI delegate proxy)
- Modify: `engine/macos/mod.rs`, `engine/linux/*`, `engine/windows.rs`, `prompts.rs` (`permission_decision`), `ui/src/overlay.ts` (kind `permission`), `Info.plist`, `e2e/fixture.rs`, `e2e/features.rs`
- Test: `prompts.rs` unit tests, e2e mode `permission`

**Interfaces:**
- Consumes: Task 6 `prompts::ask`.
- Produces:
  - `prompts::permission_decision(states: &[PermissionState], incognito: bool, active: bool) -> Decision`, with `Decision::{Grant, Deny, Ask}`. The rules are Android `decide`: Block wins; all Allow grants; otherwise ask the active tab only; incognito treats Allow as Default.
  - `prompts::ask_permission(app, tab, origin, wanted: Vec<SitePermission>, done: Box<dyn FnOnce(bool) + Send>)`. It saves the answer with core `set_site_permission` for normal tabs.

**Behaviour:**
- **Origins:** only https, `http://localhost` and `http://127.0.0.1` may ask; others are denied (Android `secure`).
- **Sheet:**
  - Title `x_wants_to_use_y`, with the site and `your_camera_and_microphone`, `your_camera`, `your_microphone` or `your_location`.
  - Note `you_can_change_this_in_site_settings`, or `incognito_answer_not_saved`.
  - Buttons `block` and `allow` (primary).
- **macOS:**
  - `CtUi` wraps wry's UI delegate the way `CtNavigation` wraps its navigation delegate: `respondsToSelector:` and `forwardingTargetForSelector:` keep wry's `runOpenPanel` and `createWebView`.
  - It implements `webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:` (Grant/Deny/Prompt never used).
  - Info.plist gets `NSCameraUsageDescription` and `NSMicrophoneUsageDescription` (English).
  - Location: WebKit on macOS has no public prompt hook. Ruling: no location on macOS. Without the location key, pages get PERMISSION_DENIED; ledger it and update the spec row.
- **Linux:** the `permission-request` signal handles `WebKitUserMediaPermissionRequest` (camera and microphone from `is_for_video_device`/`is_for_audio_device`) and `WebKitGeolocationPermissionRequest`. It calls `webkit_permission_request_allow` or `_deny`. Other permission kinds are denied.
- **Windows:** `PermissionRequested` for Camera, Microphone and Geolocation, with a deferral. Other kinds keep WebView2's default.

- [ ] **Step 1: Write the failing tests.**
  - `permission_decision`:
    - `stored_block_denies` (also in incognito);
    - `stored_allow_grants`;
    - `incognito_asks_where_normal_allowed`;
    - `background_tab_is_denied`;
    - `default_asks`.
  - The answer is saved only for normal tabs (a test through a fake saver closure).
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `permission`** (only Block answers; Review constraint: no OS prompt).
  - Fixture `/media.html` runs `getUserMedia({video:true})` on a button click (served as `http://127.0.0.1:<port>`, an allowed origin).
  - The sheet shows; answer Block; the page reports `NotAllowedError`. Core has Camera = Block for the origin.
  - A second click denies with no sheet.
  - Reset the site setting after.
  - `respondsToSelector:` for `webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:` is still true on the page's UI delegate.
- [ ] **Step 5: Run** the suites and e2e `permission screens menus`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): camera, microphone and location sheet`.

### Task 8: Links to other apps

**Files:**
- Create: `src-tauri/src/apps.rs`
- Modify: `pagekit.rs` (`Decision::External`), `engine/macos/nav.rs`, `engine/linux/*`, `engine/windows.rs`, `ui/src/overlay.ts` (kind `app`), `e2e/mod.rs` (`schemes`), `e2e/features.rs`
- Test: `pagekit.rs`, `apps.rs` unit tests, e2e mode `applinks`

**Interfaces:**
- Consumes: Task 6 `prompts::ask`.
- Produces:
  - `pagekit::external(url) -> bool`: an absolute URL whose scheme is not http, https, about, data, blob, javascript, file or ctbrowser, and not a well-known local-only scheme (`view-source`, `chrome`, `webkit`).
  - `Decision::External(String)`, returned for main-frame navigations.
  - `apps::open(app, tab: u32, url: String, gesture: bool)`.

**Behaviour:**
- **With a tap** (macOS `WKNavigationType::LinkActivated`, Linux `webkit_navigation_action_is_user_gesture`, Windows `IsUserInitiated`), the URL opens with the OS:
  - macOS `NSWorkspace.openURL`;
  - Linux `gio::AppInfo::launch_default_for_uri`;
  - Windows `ShellExecuteW`.
- **Without a tap**, the `app` sheet asks first: `this_page_wants_to_open_an_app`, the scheme and host, and the buttons `cancel` and `open`. One sheet per tab; the rest are dropped (Review Focus 5).
- **No app for the scheme** (macOS `URLForApplicationToOpenURL` nil; Linux no default handler; Windows `ShellExecute` error): note `x_could_not_be_opened` with the scheme.
- The navigation itself is cancelled; the page stays.

- [ ] **Step 1: Write the failing tests.**
  - `pagekit`: `mailto_tel_and_app_schemes_are_external`; `web_data_blob_javascript_file_are_not`.
  - `apps`: `one_sheet_per_tab`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.** Update e2e `schemes`: a page's way to `file:` stays refused; an app scheme now gives External.
- [ ] **Step 4: e2e `applinks`.**
  - Clicking a fixture `mailto:` link records `open-with-os` for it, with no sheet.
  - `location = 'ctbrowser-test:x'` from a timer shows the `app` sheet; Cancel records nothing.
  - 20 such navigations in a loop give one sheet.
  - The page stays loaded throughout.
- [ ] **Step 5: Run** the suites and e2e `applinks schemes status screens menus`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): links to other apps`.

### Task 9: Offline copy

**Files:**
- Create: `src-tauri/src/offline.rs`
- Modify: `engine/mod.rs` (`save_page`), `engine/macos/*`, `engine/linux.rs`, `engine/windows.rs`, `menu.rs` (⋮ and File: `download_page`), `downloads.rs` (record and Open in a tab), `pagekit.rs` (`allowed` for registered offline files), `tablist.rs` (`offline: bool`), `ui/src/toolbar.ts` (chip `offline_copy`), `e2e/features.rs`
- Test: `offline.rs` unit tests, e2e mode `offline`

**Interfaces:**
- Produces:
  - `Engine::save_page(&self, webview: &tauri::Webview, path: &Path, done: Box<dyn FnOnce(Result<(), String>) + Send>)`.
  - `offline::file_name(title: &str, url: &str, ext: &str) -> String`: sanitised, at most 80 characters, unique in the folder (`name (2).ext`).
  - `offline::register(path)` and `offline::allowed(url) -> bool`: only registered file URLs load in a page webview.
  - `Tabs::open_offline(app, window, path) -> Result<u32, String>`.

**Behaviour:**
- **Saving:** "Download page" saves into the downloads folder as `.webarchive` (macOS `createWebArchiveDataWithCompletionHandler`) or `.mhtml`:
  - Linux: `webkit_web_view_save_to_file` with MHTML.
  - Windows: `CallDevToolsProtocolMethod("Page.captureSnapshot", {"format":"mhtml"})`, then the `data` string written as UTF-8.
- **Afterwards:**
  - The copy is recorded in core downloads as finished, with mime `application/x-webarchive` or `multipart/related`.
  - Note `downloaded_x` with Open.
  - Failure: note `x_could_not_be_downloaded`.
  - Incognito pages may be saved (the person asked); the file is theirs.
- **Opening:** Open (note, downloads panel or Downloads screen) of such a file opens it in a CTBrowser tab:
  - macOS `loadFileURL:allowingReadAccessToURL:` with the file itself;
  - Linux `load_uri(file://…)`;
  - Windows `Navigate(file:///…)`.
  - The omnibox shows the chip `offline_copy` and the file name, and history is not recorded.

- [ ] **Step 1: Write the failing tests.**
  - `file_name_is_safe_and_unique` (slashes, colons and control characters replaced; 80 characters; `(2)`).
  - `only_registered_files_are_allowed`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `offline`.**
  - Save a fixture page: a file appears in the e2e downloads folder with the right extension and a non-zero size, and `downloads_recent` lists it.
  - Open it: a new tab shows the page's text with `offline` true. The fixture log shows no new request for the page.
  - Delete the file and the record after.
- [ ] **Step 5: Run** the suites and e2e `offline download screens menus blocked`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): offline copy of a page`.

### Task 10: Simplified view (reader)

**Files:**
- Create: `src-tauri/src/reader.rs`, `src-tauri/src/reader.css` (Android's reader styles, copied as they are)
- Modify: `engine/mod.rs` (`load_html`), `engine/macos/*`, `engine/linux.rs`, `engine/windows.rs`, `tablist.rs` (`reader: bool`), `tabs.rs`, `menu.rs` (`show_simplified_view` / `close_simplified_view`, `smaller_text` / `larger_text`), `ui/src/toolbar.ts` (reader button state), `e2e/fixture.rs`, `e2e/features.rs`
- Test: `reader.rs` unit tests, e2e mode `reader`

**Interfaces:**
- Produces:
  - `reader::script() -> String`: Readability-readerable plus Readability, from `apps/android/app/src/main/assets/js/readability/` by `include_str!`, each wrapped in a function as Android does. It returns JSON `{title, byline, site, html, lang, rtl}`, or `null` when the page is not readerable.
  - `reader::document(article: &Article, text_size: u32) -> String`: a full HTML document. `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src http: https: data:; media-src http: https:; style-src 'unsafe-inline'">`, the inlined `reader.css`, `lang` and `dir` from the article.
  - `Engine::load_html(&self, webview, html: &str, base_url: &str)`:
    - macOS `loadHTMLString:baseURL:`;
    - Linux `load_alternate_html`;
    - Windows `NavigateToString`; Readability's HTML has absolute URLs.

**Behaviour:**
- **Show:** "Show simplified view" runs the script in the page.
  - With a result: the page webview loads the reader document with the page URL as base, and `reader` = true. The omnibox keeps the page URL; `record` skips the reader load.
  - With `null`: note `this_page_can_t_be_simplified`.
- **Close:** "Close simplified view" reloads the page URL.
- **Text size:** steps 80–200 % by 10, a core setting if Android has one, else the tab's own. Rebuild the document on change.
- **Ruling:** the spec says "drawn by the chrome like a screen". The chrome's CSP (`img-src 'self' data:`) would drop the images, and page HTML must not enter the privileged chrome. So the reader is a separate document in the page webview, full height under the chrome, with the same Readability and styles. Ledger it.

- [ ] **Step 1: Write the failing tests.**
  - `document_has_no_script_policy` (the CSP meta is present and first in `<head>`);
  - `document_escapes_title` (`<b>` in the title becomes text);
  - `rtl_article_sets_dir`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `reader`.** Fixture `/article.html`: a long article with an image, a `<script>window.__ct_pwned=1</script>` and an `<img onerror="window.__ct_pwned=2">`.
  - Show simplified view: the page has the article title in `h1`, the image, and no `__ct_pwned`. `reader` is true.
  - Close: the original page is back.
  - `/page.html` (short) gives the note and no reader.
- [ ] **Step 5: Run** the suites and e2e `reader screens menus`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): simplified view`.

### Task 11: View page source

**Files:**
- Create: `ui/src/screens/source.ts`, `ui/src/highlight.ts` (port of iOS `SourceHighlighter`)
- Modify: `screens.rs` (root `source`, allowed in incognito tabs), `tabs.rs` (`open_source`), `commands.rs` (`page_source`), `fetch.rs` (with cookies), `menu.rs` (⋮ and View: `view_page_source`, ⌥⌘U / Ctrl+U), `e2e/fixture.rs`, `e2e/features.rs`
- Test: `ui/test/highlight.test.mjs`, `fetch.rs` unit test, e2e mode `source`

**Interfaces:**
- Produces:
  - `Tabs::open_source(app, tab: u32) -> Result<u32, String>`: a new tab next to `tab`, in its incognito state, at `ctbrowser://source/<url>`.
  - Command `page_source(id: u32) -> Result<String, String>`. It fetches the tab's URL with `Webview::cookies_for_url` from the opener tab's webview (off the main thread) as a `Cookie` header, through `fetch.rs` and Secure DNS. At most Android's limit (check `ViewSource.kt`, else 5 MB), decoded UTF-8 with Latin-1 fallback.
  - JS `highlight(source: string) -> Span[]`, where `Span = {text, kind: "tag"|"attr"|"value"|"comment"|"text"}`.

**Behaviour:**
- **The screen:** numbered lines and the highlighter's colours from DESIGN tokens.
  - Find (⌘F in this screen): counts and next/previous, like the find bar.
  - `wrap_lines` toggle, if Android has the string; else wrap is always on.
  - Copy (`copy`) through `navigator.clipboard` on the button click.
- **Text only:** every span is a text node; nothing is parsed as HTML.
- **Errors:** a fetch error shows `this_page_did_not_load` with Retry.

- [ ] **Step 1: Write the failing tests.**
  - `highlight.test.mjs`: tags, attributes, quoted values, comments, `<script>` content as text; the iOS test cases ported.
  - `fetch.rs`: `cookie_header` joins name=value pairs and skips invalid ones.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `source`.**
  - Fixture `/echo-cookie.html` returns its source with the request's Cookie header written in a comment.
  - A cookie is set by `/set-cookie`; the source tab shows it (cookies sent), with line numbers.
  - `<script>window.__ct_pwned=1</script>` shows as text, and the chrome has no `__ct_pwned`.
  - In an incognito tab the cookie of the normal tab is absent, and the source tab is incognito.
- [ ] **Step 5: Run** the suites and e2e `source screens menus incognito`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): view page source`.

### Task 12: Checks (picture-in-picture, file upload, DRM on Windows), docs, sizes

**Files:**
- Modify: `e2e/features.rs` (mode `pip`), `engine/windows.rs` (DRM, if the API exists), `docs/09-browser-design.md` §11.8 and the parity status, `docs/08-timeline.md`, `apps/desktop/README.md`, the spec's Part 2 rows that the rulings changed
- Test: e2e mode `pip`, the full suite

**Behaviour:**
- **PiP (macOS):** the e2e checks `document.pictureInPictureEnabled === true` and `HTMLVideoElement.prototype.webkitSupportsPresentationMode` on a fixture video. If both hold, no app code is needed. If not, ledger the finding and stop: this changes the spec.
- **File upload:** Task 7's e2e checked that `runOpenPanel` is still answered. Linux and Windows are VM-checked later; note it in the docs.
- **DRM on Windows:**
  - Look up WebView2's PlayReady support with Context7.
  - With a documented way to know a site asks for protected content, use the permission sheet with `x_wants_to_play_protected_content` and `protected_content_explained`, saved as `ProtectedMedia`.
  - Without one, ledger the ruling "tidak on Windows" and update the spec row.
- **Docs:** docs/09 §11.8 gets the P2 features and the rulings. docs/08 marks P2. The README lists the new e2e modes.
- **Sizes:** release DMG (`CI=true`) and binary sizes against P1, in docs/09 §8.5.

- [ ] **Step 1:** e2e `pip`. Expected: PASS.
- [ ] **Step 2:** DRM research and its ruling or code, then wincheck.
- [ ] **Step 3:** Full suite: `cargo test`, clippy (both feature sets), `npm test`, strings check, core `cargo test`. Then every e2e mode in the background. Then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 4:** Release DMG (`CI=true cargo tauri build --bundles dmg`); record the sizes.
- [ ] **Step 5:** Commit `docs: desktop P2`.
