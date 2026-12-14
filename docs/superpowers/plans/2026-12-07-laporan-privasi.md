# Privacy Report and View Source Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A per-page privacy report (blocked trackers, other sites contacted, cookies, site storage, each removable) and a page-source viewer, on Android and iOS.

**Architecture:** Rust logs every non-main-frame request per tab inside `AdblockService::check` (both platforms already call it: Android through the JNI hot path, iOS through `adblock.checkRequest` from `Shield`), and serves it grouped by registrable domain through a new JSON-door call `adblock.tabRequests`. Each platform draws the report screen from that call plus its own cookie store and a storage script run in the tab; view source re-fetches the page once with the tab's cookies and shows it with a small hand-written highlighter.

**Tech Stack:** Rust core (`rust/src/app/adblock.rs`, `app/stats.rs`, `api/adblock.rs`, `platform/dispatch.rs`); Android Kotlin Views (`ListScreen`, `Sheet`, `RecyclerView`); iOS UIKit (`ListScreen`, `UICollectionView`/`UITableView`), WebKit.

**Spec:** docs/decisions/2026-12-05-laporan-privasi.md (approved by the owner 6 December 2026 with the §7 decisions)

## Global Constraints

- No new dependency; the highlighter is written here (spec §2).
- Report data never leaves the phone and is never written to disk; memory and screen only (spec §2).
- No extra network request without a user action; view source is the only new request, made when the person opens it (spec §2).
- `check` p99 stays ≤ 150 µs (ADR-16); the logging itself ≤ 2 µs p99, measured with the bench before and after (spec §5.1).
- At most 500 hosts per tab; further hosts only raise `overflow` (spec §5.1).
- iOS numbers are an estimate and say so: "Estimate: some requests aren't visible on iPhone" (spec §5.3).
- Plain words: "tracking", "site storage"; no em dash in UI text (antislop R-02).
- New strings in `values/strings.xml` and the 12 other languages (machine-assisted, flagged for native review); iOS through `python3 -I tool/make_ios_strings.py` (spec §5.5).
- Android instrumented tests on emulator `bibrowser-test` only; iOS on the simulator only (owner).
- View source: 2 MB at most, "Showing the first 2 MB"; charset from `Content-Type`, then `<meta charset>`, then UTF-8; not 200 or not text: "Source isn't available for this page." (spec §5.4).

## Review Focus

1. The person opens the report, then the tab goes to another page: the report closes instead of showing the old page's data (spec §5.3, last line). Test in Task 3.
2. A cookie whose value holds `=` or is empty, or several cookies with one name on parent domains: the list parses each `name=value` once and deleting one leaves the rest. Test in Task 3 (unit) and Task 5.
3. View source of a 404 or of an image: "Source isn't available for this page." rather than garbage. Test in Task 4 and Task 6.
4. A page larger than 2 MB: the first 2 MB with the note, not a failure. Test in Task 4.
5. An incognito tab: its report and its source use the incognito cookies, not the normal profile's. Test in Task 3 and Task 4.

---

### Task 1: Per-tab request log and `adblock.tabRequests` (Rust)

**Files:**
- Modify: `rust/src/app/stats.rs` (log storage next to the tab counters), `rust/src/app/adblock.rs` (`check`, `check_popup`), `rust/src/api/adblock.rs` (`tab_requests`), `rust/src/platform/dispatch.rs` (name list and match arm), `rust/src/domain/model.rs` (`TabRequests`, `SiteRequests`)
- Test: `rust/tests/adblock.rs`

**Interfaces:**
- Produces: JSON call `adblock.tabRequests` with `{ "tab_id": u32, "page_url": String }` → `TabRequests { page_site: String, sites: [SiteRequests { site: String, allowed: u32, blocked: u32, tracker_like: u32, third_party: bool }], overflow: u32 }`; sorted by `blocked` desc, `allowed` desc, `site` asc. `adblock.resetTabStats` (existing) also clears the log.

- [ ] **Step 1: Write the failing tests** in `rust/tests/adblock.rs`, using the file's `service` and `req` helpers:
  - `request_log_groups_by_site`: on page `https://news.example/` check `https://ads.example/x.js` ×3 (blocked by the fixture list), `https://tracker.example/collect` ×1 (blocked, tracker-like), `https://cdn.news.example/a.css` ×2 (allowed, same site), `https://fonts.other.example/f.woff` ×1 (allowed). `tab_requests(7, "https://news.example/")` → `page_site == "news.example"`; first site `ads.example` with `blocked 3, allowed 0, tracker_like 0, third_party true`; `news.example` row `allowed 2, third_party false`; `other.example` `allowed 1, third_party true`; `tracker.example` `tracker_like 1`.
  - `request_log_counts_when_blocking_is_off`: `allow_site("news.example", true)`, then the same ads request → logged with `allowed 1, blocked 0`.
  - `request_log_keeps_500_hosts`: 510 distinct hosts → `sites.len() == 500` and `overflow == 10`.
  - `request_log_resets_with_the_tab`: after `stats.reset_tab(7)` → `sites` empty, `overflow 0`.
  - `closed_popup_is_logged_blocked`: `check_popup` that closes a pop-up logs its host as blocked on the opener tab.
- [ ] **Step 2: Run** `cargo test --test adblock request_log` — Expected: FAIL (`tab_requests` does not exist).
- [ ] **Step 3: Implement.** `StatsService::log(tab_id, host: &str, blocked: bool, tracker_like: bool)` stores host → counts per tab in the existing `tabs` mutex map (one lock per request, no allocation for a known host); `reset_tab` clears it. `AdblockService::check` logs every non-main-frame request on every return path (blocking off, page excepted, no engine, allowed, blocked); `tracker_like` counts blocked tracker-like requests only (ruling: the report's "N tracking" sits under Blocked). The host is taken with the existing `host_of`; grouping into registrable domains happens in `tab_requests`, not on the hot path.
- [ ] **Step 4: Run** `cargo test --test adblock` — Expected: all pass, the old `stats_count_per_tab` included.
- [ ] **Step 5: Measure** `cargo run --release --example bench_check` before (stash) and after; record p99 of `check` and the difference in the ledger. Expected: p99 ≤ 150 µs, difference ≤ 2 µs.
- [ ] **Step 6: Commit** `feat(core): per-tab request log and adblock.tabRequests`.

### Task 2: Strings for both platforms

**Files:** `apps/android/app/src/main/res/values*/strings.xml` (13), then `python3 -I tool/make_ios_strings.py`.

- [ ] **Step 1:** Add, after `try_again`, the keys: `privacy_report` "Privacy report", `x_blocked_x_other_sites` "%1$s blocked · %2$s other sites contacted", `estimate_some_requests_aren_t_visible` "Estimate: some requests aren't visible on iPhone", `blocked_section` "Blocked", `other_sites_contacted` "Other sites contacted", `cookies` "Cookies", `site_storage` "Site storage", `nothing_was_blocked_on_this_page` "Nothing was blocked on this page.", `this_page_didn_t_contact_other_sites` "This page didn't contact other sites.", `x_requests` (plurals "%1$d request"/"%1$d requests"), `x_requests_x_tracking` "%1$s, %2$s tracking", `deleting_a_cookie_can_sign_you_out` "Deleting a cookie can sign you out of this site.", `this_site` "This site", `third_party_cookies_are_blocked_here` "Third-party cookies are blocked on this site.", `delete_all_cookies` "Delete all cookies", `delete_all_site_data` "Delete all site data", `local_storage` "Local storage", `session_storage` "Session storage", `databases` "Databases", `cache_storage` "Cache storage", `service_workers` "Service workers", `x_items` (plurals "%1$d item"/"%1$d items"), `and_x_more_sites` "And %1$s more sites", `view_page_source` "View page source", `this_is_what_the_site_sends` "This is what the site sends. Scripts can change the page after it loads.", `showing_the_first_2_mb` "Showing the first 2 MB", `source_isn_t_available` "Source isn't available for this page.", `wrap_lines` "Wrap lines", `copy_all` "Copy all", `delete_x` "Delete %1$s", `no_cookies` "This site has no cookies.", `nothing_stored` "This site stores nothing here."; translate into the 12 others with the app's own terms per language.
- [ ] **Step 2: Run** `python3 -I tool/check_l10n.py` and `python3 -I tool/make_ios_strings.py --check` after regenerating — Expected: `l10n ok`, `ios strings ok`.
- [ ] **Step 3: Commit** `feat: privacy report strings in 13 languages`.

### Task 3: Android report screen and its entry points

**Files:**
- Create: `apps/android/app/src/main/kotlin/net/billiongroup/bibrowser/browser/PrivacyReport.kt` (`PrivacyReportScreen`, `SiteCookies`, `SiteStorage`)
- Modify: `browser/Sheets.kt` (shield sheet row; site-info "Cookies and site data" opens the report at Cookies; `SiteData.cookieNames` reused by `SiteCookies`), `browser/BrowserActivity.kt` (`openPrivacyReport(section)`), `tabs/TabStore.kt` (`BiCore.resetTab` when a tab closes)
- Test: `apps/android/app/src/test/kotlin/net/billiongroup/bibrowser/browser/SiteCookiesTest.kt`, `apps/android/app/src/androidTest/kotlin/net/billiongroup/bibrowser/PrivacyReportTest.kt`

**Interfaces:**
- Consumes: `adblock.tabRequests` (Task 1), strings (Task 2).
- Produces: `BrowserActivity.openPrivacyReport(cookies: Boolean = false)`; `SiteCookies.parse(header: String): List<Pair<String, String>>`, `SiteCookies.list(url, manager): List<Pair<String,String>>`, `SiteCookies.delete(url, name, manager)`; `SiteStorage.READ_JS` returning `{local:[{k,n}], session:[{k,n}], idb:[name], caches:[name], sw:int}` and `SiteStorage.deleteJs(kind, key)`.

- [ ] **Step 1: Write the failing unit test** `SiteCookiesTest`: `parse("a=1; b=x=y; c=; d")` → `[a to "1", b to "x=y", c to "", d to ""]`; duplicates kept in order.
- [ ] **Step 2: Write the failing instrumented test** `PrivacyReportTest` (custom list installed and restored as `AdblockPageTest` does, with the rule `/ads/` on its own fixture): a `FixtureServer` page at `http://127.0.0.1:<port>/` loads `http://localhost:<port>/lib.js` (third party), `/ads/ad.js` (blocked) and runs `document.cookie='a=1'; document.cookie='b=x=y'; localStorage.setItem('k','v')`. Tests:
  - `theReportShowsBlockedAndOtherSites`: shield sheet → "Privacy report" → rows `127.0.0.1` under Blocked ("1 request") and `localhost` under Other sites contacted.
  - `oneCookieGoesTheOtherStays`: the report lists `a` and `b`; delete `a` → `CookieManager.getCookie` holds `b=x=y` only.
  - `storageItemIsListedAndDeleted`: Local storage "1 item" → open → `k` → delete → `localStorage.length == 0` in the page.
  - `theReportClosesWhenThePageChanges`: report open, tab navigates to `/other` → the report is gone.
  - `incognitoUsesItsOwnCookies`: the same page in an incognito tab sets `a=2`; its report shows `a` with value `2`.
- [ ] **Step 3: Run** `./gradlew :app:testDevDebugUnitTest --tests '*SiteCookiesTest'` and the instrumented class on `emulator-5554` — Expected: FAIL (classes missing).
- [ ] **Step 4: Implement** the screen per spec §5.3 (header: site, "N blocked · M other sites contacted"; sections Blocked, Other sites contacted, Cookies with the logout note, third-party line or per-site groups when the site allows third-party cookies, Delete all cookies; Site storage rows only when non-zero, each opening a list with per-item delete; Delete all site data through `SiteData.delete` with a confirm sheet, then the page reloads). Cookies come from the tab's profile `CookieManager` (incognito profile for incognito tabs). The storage script runs in the tab's WebView main frame. The report captures the tab id and URL when opened and pops itself when `pageChanged` reports another URL for that tab. Shield sheet: a "Privacy report" row under the counts, present when blocking is off too. Site info: the cookies row opens the report scrolled to Cookies.
- [ ] **Step 5: Run** both test classes — Expected: PASS. Then `tool/check.sh android` — Expected: `check ok`.
- [ ] **Step 6: Commit** `feat(android): privacy report`.

### Task 4: Android view source

**Files:**
- Create: `browser/ViewSource.kt` (`ViewSourceScreen`, `SourceHighlighter`), `core/Http.kt` (`fetchText`)
- Modify: `browser/BrowserActivity.kt` (menu item "View page source" for `http(s)` pages; `submit`/`navigate` turn `view-source:<url>` into `openViewSource(url)`)
- Test: `test/.../browser/SourceHighlighterTest.kt`, `androidTest/.../ViewSourceTest.kt`

**Interfaces:**
- Produces: `Http.fetchText(url: String, headers: Map<String,String>, limit: Int = 2 shl 20): Http.Text(status: Int, body: String, truncated: Boolean, textual: Boolean)`; `SourceHighlighter.lines(source: String): List<List<Span>>` with `Span(start: Int, end: Int, kind: Kind)` and `Kind { TAG, ATTR, STRING, COMMENT }`; `BrowserActivity.openViewSource(url: String)`.

- [ ] **Step 1: Write the failing unit test** `SourceHighlighterTest`: `<a href="x">t</a>` → TAG `<a`, ATTR `href`, STRING `"x"`, TAG `>`, TAG `</a>`; a comment opened on line 1 and closed on line 3 marks lines 1–3 COMMENT; `'single'` strings are STRING.
- [ ] **Step 2: Write the failing instrumented test** `ViewSourceTest` with a `FixtureServer`: `/` HTML containing `needle`; menu "View page source" opens the viewer showing line 1 `<!doctype html>` and search "needle" reports `1/1`; typing `view-source:<base>` in the omnibox opens the viewer; `/missing` (404) and `/pic.png` (image) show "Source isn't available for this page."; a 3 MB `/big` shows "Showing the first 2 MB"; an incognito tab's source request carries the incognito cookie (the fixture echoes the `Cookie` header into the page).
- [ ] **Step 3: Run** — Expected: FAIL.
- [ ] **Step 4: Implement.** `fetchText` reads up to `limit` bytes (stops reading, sets `truncated`), returns `textual` from `Content-Type` (`text/*`, `application/xhtml+xml`, `application/xml`, `application/json`, `application/javascript`), decodes with the header charset, else `<meta charset>` in the first 1 KB, else UTF-8; it goes through `Http.proxy` (Secure DNS) like other app requests and sends the tab's `Cookie`, the WebView's User-Agent and `Accept-Language`. The viewer is a `RecyclerView` of lines (monospace, line numbers, spans from `SourceHighlighter`), the sentence from spec §5.4 on top, a search bar with count and step, menu items Wrap lines (on by default) and Copy all; lines are selectable.
- [ ] **Step 5: Measure** open time of a 1 MB fixture on the emulator (`SystemClock` from tap to first frame of the list); record in the ledger. Redmi Note 8 measurement waits for the owner's permission (memory rule).
- [ ] **Step 6: Run** tests and `tool/check.sh android` — Expected: PASS, `check ok`.
- [ ] **Step 7: Commit** `feat(android): view page source`.

### Task 5: iOS report screen and entry points

**Files:**
- Create: `apps/ios/BIBrowser/Screens/PrivacyReportScreen.swift`
- Modify: `UI/Screens.swift` (`case privacyReport(cookies: Bool)`), `Browser/BrowserViewController.swift` (`show` case, shield panel row), `UI/ShieldPanel.swift` (`onReport`), `Screens/PageInfoScreen.swift` (cookies row opens the report), `Browser/Browser.swift` (`resetTab` on close)
- Test: `apps/ios/BIBrowserTests/PrivacyReportTests.swift`

**Interfaces:**
- Consumes: `adblock.tabRequests`, strings.
- Produces: `PrivacyReportScreen(host: ScreenHost, tab: Tab, cookies: Bool)` with test hooks `blockedSites: [String]`, `otherSites: [String]`, `cookieNames: [String]`, `deleteCookie(_ name: String) async`, `storageKeys(_ kind) async -> [String]`, `deleteStorage(_ kind, key) async`.

- [ ] **Step 1: Write the failing tests** (same fixture idea as Task 3 with `LocalServer` on `127.0.0.1` and `localhost`, list from `Harness.useList("||127.0.0.1^$script,third-party\n/ads/\n")` or an equivalent rule): `testReportShowsBlockedAndOtherSites` (and the estimate line), `testOneCookieGoesTheOtherStays` (WebKit store keeps `b`), `testStorageItemIsListedAndDeleted`, `testReportClosesWhenThePageChanges`, `testIncognitoUsesItsOwnCookies`.
- [ ] **Step 2: Run** `xcodebuild test … -only-testing:BIBrowserTests/PrivacyReportTests` — Expected: FAIL.
- [ ] **Step 3: Implement** the screen like Task 3 with iOS data: cookies from the tab's `WKWebsiteDataStore.httpCookieStore` with expiry and Secure/HttpOnly in the subtitle, `deleteCookie(_:)` per cookie; storage through `callAsyncJavaScript` in `.defaultClient`; the estimate line under the header; entry from the shield panel and from page info.
- [ ] **Step 4: Run** the class, then `tool/check.sh ios` — Expected: PASS, `check ok: ios`.
- [ ] **Step 5: Commit** `feat(ios): privacy report`.

### Task 6: iOS view source

**Files:**
- Create: `Screens/ViewSourceScreen.swift` (`ViewSourceScreen`, `SourceHighlighter` port with the same spans), `Net/SourceFetch.swift`
- Modify: `BrowserViewController.swift` (menu "View page source"; omnibox `view-source:` opens the viewer)
- Test: `BIBrowserTests/ViewSourceTests.swift`

**Interfaces:**
- Produces: `SourceFetch.text(url: URL, tab: Tab, limit: Int = 2 << 20) async -> SourceFetch.Result(status, body, truncated, textual)`; `SourceHighlighter.lines(_:)` same contract as Task 4.

- [ ] **Step 1: Write the failing tests** mirroring Task 4: highlighter unit cases; fixture page shows line 1 and finds `needle` 1/1; `view-source:` from the omnibox; 404 and image unavailable; 3 MB truncated; incognito cookie used.
- [ ] **Step 2: Run** — Expected: FAIL.
- [ ] **Step 3: Implement.** Ruling: `URLSession` with `SecureDns.shared`'s session configuration and the tab store's cookies (`HTTPCookie.requestHeaderFields`) and the web view's User-Agent, streaming with `bytes(for:)` so the 2 MB cut keeps what arrived; the spec named `WKDownload`, which cannot hand back a partial file. Viewer: collection of lines with numbers and spans, search bar with count and step, Wrap lines and Copy all in a menu.
- [ ] **Step 4: Run** the class and `tool/check.sh ios` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(ios): view page source`.

### Task 7: Docs, full checks, device install

**Files:** `docs/09-browser-design.md` §11.4 (rows "Laporan privasi", "View source", Android and iOS columns), `docs/06-mobile-app.md`, `docs/03-api-spec.md` §6.2 (`adblock.tabRequests`, logging in `check`), `docs/07-security.md` (report data stays on the phone; view source fetches again on the person's action), `docs/10-design-system.md` (report and viewer rows), `docs/08-timeline.md` (note), spec version line (done).

- [ ] **Step 1:** Write the doc changes with version bumps.
- [ ] **Step 2: Run** `tool/check.sh rust android docs`, `ANDROID_SERIAL=emulator-5554 tool/check.sh android-device`, `tool/check.sh ios` — Expected: all `check ok`, 0 failures.
- [ ] **Step 3: Commit** `docs: privacy report and view source`.
- [ ] **Step 4:** Report the bench and timing numbers, the rulings and the strings awaiting native review; offer the devRelease install on the Redmi (installs on the owner's phones need the owner's word).
