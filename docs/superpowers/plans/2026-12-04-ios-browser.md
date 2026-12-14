# iOS Browser (Fase 8, weeks 23–24) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the week-22 spike into a daily-usable iOS browser: tabs, incognito, shield counter and per-site switch, Android's chrome (DESIGN.md), tab switcher, new tab page, sessions.

**Architecture:** `TabStore` (pure tab logic) + `TabWebViews` (one `WKWebView` and one `WKUserContentController` per tab, delegates, rule lists, cosmetics, shield script) + `BrowserViewController` (top bar, omnibox, menu, overlays, new tab page) + `TabSwitcherView`. Rust gains a lock and `force` on `adblock.contentRules`; nothing else in Rust changes.

**Tech Stack:** Swift 6 language mode, UIKit, WebKit, XCTest, Rust 1.99.1, xcodegen 2.49.0, Xcode 27.2, iPhone 17 simulator (iOS 27.2).

**Spec:** `docs/decisions/2026-12-04-minggu23-24-ios-browser.md`.

## Global Constraints

- iOS 17.0 minimum (ADR-30). Simulator only. No commits. No new dependencies.
- Colors, type, radii, motion exactly as DESIGN.md §3–§6; fonts from `apps/android/app/src/main/res/font/atkinson_{regular,semibold}.ttf` (referenced, not copied).
- English UI text copied verbatim from Android `strings.xml`.
- No button for a feature that does not exist yet (DESIGN.md §5).
- Incognito never touches disk: no history, session, thumbnails; one shared `WKWebsiteDataStore.nonPersistent()` dropped with the last incognito tab.
- Main-frame checks only for GET, not back/forward or reload (spike ruling, NavigationTests).
- Existing tests stay green; `BrowserViewController(autoUpdate:)`, `.webView` (active tab) and `.open(_:)` keep working.

## Review Focus

1. Pop-up opened with WebKit's configuration shares the opener's `WKUserContentController`: the child tab must get its own, or site switch and shield count leak between tabs. Test in Task 4 (`testWindowOpenMakesChildTab` checks controllers differ).
2. Closing the active tab: parent first, else most recent tab of the same mode, else the other mode, else a fresh new-tab page. Test in Task 3.
3. A late shield batch from the previous page after a new navigation must not count on the new page. Guarded by a per-tab navigation generation; test in Task 5.
4. Site switch off then on: rule lists come back on the next navigation. Test in Task 5 (`testSiteToggleRestoresBlocking`).
5. Session restore with an empty URL tab (new tab page) and with incognito tabs open: incognito never saved. Test in Task 7.

---

### Task 1: Rust — lock and `force` for `adblock.contentRules`

**Files:** `rust/src/app/filters.rs`, `rust/src/infra/adblock/content_rules.rs`, `rust/src/api/adblock.rs`, `rust/src/platform/dispatch.rs`, `rust/tests/content_rules.rs`

**Interfaces:** Produces `FilterService::content_rules(&self, dir: &Path, force: bool)`, `content_rules_with_max(dir, max, force)`, `api::adblock::content_rules(dir: String, force: Option<bool>)`, dispatcher args `{dir, force?}`. `read_meta` no longer checks files; a matching key is `cached: true` unless `force`.

- [ ] Tests: `cached_without_files_until_forced` (delete files → cached, same key; force → not cached, files exist), `concurrent_calls_leave_whole_files` (4 threads × 5 forced calls with max 1 → all Ok, every listed file parses).
- [ ] Run `cargo test --test content_rules` → the two fail (signature, then NotFound race).
- [ ] Implement: static `Mutex<()>` held for the whole call; `force` skips the cache.
- [ ] `cargo test -q` → all pass.

### Task 2: iOS foundation — theme, fonts, rules files, Debug-only local networking

**Files:** Create `apps/ios/BIBrowser/UI/Theme.swift`; modify `project.yml`, `ContentRules.swift`; tests `ThemeTests.swift`, `ContentRulesTests.swift`.

**Interfaces:** `enum Theme { static func color(_ token: Token, incognito: Bool = false) -> UIColor; static func font(_ style: Style) -> UIFont }`, `Token { paper, ink, inkMuted, line, field, ledger, alert, incognitoBar, incognitoText }`, `Style { title, body, urlDomain, urlRest, label, caption, count }`. `ContentRules.prepare()` deletes `rules-*.json` after a successful compile and calls Rust with `force: true` when WebKit lost a list.

- [ ] Tests: `testFontsRegistered` (both PostScript names resolve), `testColorsMatchDesign` (paper light `#F5F6F4`, dark `#16181A`; ledger light `#0A5F4F`), `testJsonDeletedAfterCompile`, `testLostListRecompiles` (remove `bi-0` from the store → next prepare compiles, not cache).
- [ ] Implement; `UIAppFonts`. `NSAllowsLocalNetworking`: ATS does not apply to `localhost` and IP addresses, so first try removing the key; keep the suite green (the tests fetch lists from `http://localhost` through `URLSession`). If a test then fails, keep the key and ledger a ruling.
- [ ] Suite green.

### Task 3: `TabStore`

**Files:** Create `apps/ios/BIBrowser/Tabs/Tab.swift`, `Tabs/TabStore.swift`; test `TabStoreTests.swift`.

**Interfaces:** `@MainActor final class Tab` (`id`, `runtimeId: Int32`, `incognito`, `desktop`, `url`, `title`, `parentId`, `lastActiveAt`, `web: WKWebView?`, `interactionState: Any?`, `thumbnail: UIImage?`, `blockedPage: String?`, `blocked: Int`, `trackers: Int`, `generation: Int`, `isLive`). `@MainActor final class TabStore` with `tabs`, `active`, `open(url:incognito:parent:activate:) -> Tab`, `activate(_:)`, `close(_:) -> ClosedTab`, `undo(_:)`, `closeAll(incognito:)`, `tabs(incognito:)`, `freezeVictims() -> [Tab]`, `static liveLimit(ramMb:setting:)`, `snapshot() -> [String: Any]`, `restore(_:)`, `onChange`.

- [ ] Tests: `testOpenActivates`, `testCloseActivatesParent`, `testCloseActivatesMostRecentSameMode`, `testCloseLastIncognitoGoesToNormal`, `testUndoRestoresPosition`, `testLiveLimitFromRam` (3072→3, 6144→5, 8192→8, setting 2→2), `testFreezeVictimIsOldestBackground`, `testSnapshotRoundTripSkipsIncognito` (through `settings.saveSession`/`loadSession`).
- [ ] Implement; suite green.

### Task 4: `TabWebViews` — per-tab web views, incognito store, pop-ups, blocked page, history

**Files:** Create `apps/ios/BIBrowser/Browser/TabWebViews.swift`; modify `Cosmetics.swift` (extra scripts), `BrowserViewController.swift` (uses it); tests `IncognitoTests.swift`, `PopupTests.swift`, `BlockedPageTests.swift`.

**Interfaces:** `@MainActor protocol TabWebViewsDelegate: AnyObject { func tabDidChange(_ tab: Tab); func openChild(of opener: Tab, configuration: WKWebViewConfiguration, request: URLRequest) -> WKWebView? }`. `TabWebViews.make(for tab: Tab, configuration: WKWebViewConfiguration? = nil) -> WKWebView`, `release(_ tab: Tab)` (drops the incognito store with the last incognito tab), `setRules(_ lists: [WKContentRuleList])`, `allowOnce(site:)`, `incognitoStore: WKWebsiteDataStore?` (for tests).

- [ ] Tests: `testIncognitoCookieIsolated` (cookie set in incognito not sent from a normal tab), `testIncognitoStoreDroppedWithLastTab`, `testAdPopupMakesNoTab`, `testWindowOpenMakesChildTab` (child has `parentId`, own controller), `testBlockedPageShownAndOpenAnyway`.
- [ ] Implement; suite green.

### Task 5: Shield counter and per-site switch

**Files:** Create `apps/ios/BIBrowser/Adblock/Shield.swift`; modify `TabWebViews.swift`; test `ShieldTests.swift`.

**Interfaces:** `Shield.script: String` (page world, main frame), handler `biRes` with body `{"g": generation, "r": [[url, kind]]}`; `kind` ∈ `img script css frame xhr beacon` → `Accept` `image/*`, `*/*`, `text/css`, `text/html`, `application/json`, `*/*`. Updates `tab.blocked`/`tab.trackers` from `adblock.tabStats`, then `tabDidChange`.

- [ ] Tests: `testBlockedImageCounted` (blocked ≥ 1, image not loaded), `testSiteOffLoadsAndCountsZero`, `testSiteToggleRestoresBlocking`, `testStaleBatchIgnored` (generation mismatch adds nothing).
- [ ] Implement; suite green.

### Task 6: Chrome — top bar, omnibox, shield sheet, menu, new tab page, overlays

**Files:** Create `UI/TopBar.swift`, `UI/ShieldCounterView.swift`, `UI/ShieldSheet.swift`, `UI/Suggestions.swift`, `UI/NewTabView.swift`, `UI/BlockedPageView.swift`; rewrite `BrowserViewController.swift`; test `ChromeTests.swift`.

**Interfaces:** `BrowserViewController(autoUpdate: Bool = !Core.isTesting, restoreSession: Bool = !Core.isTesting)`, `store: TabStore`, `webView: WKWebView` (active), `open(_:)`, `newTab(incognito:)`, `menuElements() -> [UIMenuElement]`, `topBar: TopBar` (`hostText`, `tabCount`, `blockedCount`).

- [ ] Tests: `testHostShownDomainFirst`, `testTabCountFollowsMode`, `testMenuItems` (palette Back/Forward/Reload/Share; New tab, New incognito tab, Desktop site), `testTypingOpensAddress`, `testNewTabPageTopSites`, `testEdgeSwipeBackClosesChildTab` (calls the handler).
- [ ] Implement; suite green.

### Task 7: Tab switcher and sessions

**Files:** Create `UI/TabSwitcherView.swift`; modify `BrowserViewController.swift`, `SceneDelegate.swift`; tests `SwitcherTests.swift`, `SessionTests.swift`.

**Interfaces:** `TabSwitcherView(store:)` with `showIncognito: Bool`, `query: String`, `visibleTabs: [Tab]`, `onSelect`, `onClose`, `onNewTab`; `BrowserViewController.saveSession()`, restore in `viewDidLoad` when `restoreSession`.

- [ ] Tests: `testSwitcherFiltersByModeAndQuery`, `testSwitcherCloseUndo`, `testSessionRestoresNormalTabsOnly`.
- [ ] Implement; suite green.

### Task 8: Docs and full check

**Files:** `docs/09-browser-design.md` (§3.8 iOS facts), `docs/08-timeline.md` (weeks 23–24 row), `docs/00-index.md`, `docs/01-architecture.md` (repo tree), decision doc §6 results.

- [ ] `tool/check.sh rust docs ios` → green; record numbers.
