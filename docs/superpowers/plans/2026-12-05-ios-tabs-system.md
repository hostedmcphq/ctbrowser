# iOS Tabs and System (weeks 25–26 part C) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Close every "C" in the iOS column of docs/09 §11: closed tabs, groups, Select tabs, bar swipe, bar position and button, Paste and go, voice, QR, incognito lock, default browser and app links, quick actions, widget, keyboard shortcuts, Language, welcome screen.

**Architecture:** Port the Android behaviour onto the existing UIKit app. `TabStore` gains closed tabs and groups and writes them to the core session, which already stores both. The views (`TabSwitcherView`, `TopBar`, `SuggestionsView`, `SettingsScreen`) gain the matching UI. System entry points (URL contexts, quick actions, widget deep links) meet in one `AppLink` router. The widget is a new WidgetKit extension target.

**Tech Stack:** Swift 6 strict concurrency, UIKit, WebKit, WidgetKit + SwiftUI (extension only), Speech, VisionKit, LocalAuthentication, xcodegen, XCTest on the iPhone 17 / iOS 27.2 simulator.

**Spec:** `docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md`

## Global Constraints

- No new third-party dependency: system frameworks only (Speech, VisionKit, LocalAuthentication, WidgetKit).
- All text through `L("key")`. Android keys come from `strings.xml` via `tool/make_ios_strings.py`; iOS-only keys go in `apps/ios/strings/values{,-in}/strings.xml`. `tool/make_ios_strings.py --check` must pass.
- Settings keys are the core's: `address_bar_bottom`, `toolbar_shortcut` (`new_tab|share|bookmark|voice|none`, default `new_tab`), `incognito_lock`, `onboarding_done`, `filter_preset`, `search_engine`.
- Group colours: Android `GROUP_COLORS` 0x34557A, 0x6B4E71, 0x8A4F2A, 0x2E6A80, 0x7A4148, 0x4A6633; on dark chrome lifted 30% toward white.
- Closed tabs: 25 in memory, 10 in the session (core `MAX_CLOSED_TABS`). Incognito tabs never recorded.
- Swipe thresholds: start after 24 pt, act past 48 pt with the main axis over 2× the other.
- Usage descriptions in `project.yml` (English) plus `BIBrowser/InfoPlist.xcstrings` (en, id).
- Simulator only; no device, no entitlement `com.apple.developer.web-browser`.
- Test helper: `zsh /private/tmp/claude-501/s/804976838262/scratchpad/ios-test.sh <Class[/method]> ...` (prints `passed: N`, `exit=`).

## Review Focus

- Session written while a group or closed tab references an incognito tab: incognito never reaches the session (the core would store it).
- Closing the last tab of a group from any path (×, swipe, Select tabs, Close group, ⌘W) drops the group and its strip.
- Bar at the bottom while the keyboard is up, the shield panel is open, or a snack shows: nothing overlaps the bar.
- A `bibrowser://` or `http` link arriving while the app is locked on incognito or showing the welcome screen: the link waits, it does not open behind the cover.
- A scanned QR or pasted text with a `javascript:` or non-web scheme: never runs in the page; app schemes go through the ask path.

---

### Task 1: Closed tabs and groups in `TabStore` and the session

**Files:** Modify `BIBrowser/Tabs/TabStore.swift`, `BIBrowser/Tabs/Tab.swift`, `BIBrowser/Browser/Browser.swift`. Create `BIBrowser/Tabs/TabGroup.swift`. Test `BIBrowserTests/TabGroupStoreTests.swift`.

**Interfaces — Produces:**
- `final class TabGroup { let id: String; var title: String; var color: Int; var collapsed: Bool }`; `TabGroup.colors: [UInt32]`; `static func color(_ index: Int, dark: Bool) -> UIColor`.
- `Tab.groupId: String?`.
- `struct RecentTab { id, url, title, closedAt: Int64, state: Any? }`; `TabStore.recent: [RecentTab]` (25 max, newest first).
- `TabStore.groups: [TabGroup]`, `group(id:)`, `tabs(inGroup:)`, `newGroup(for:) -> TabGroup`, `add(_ tabs: [Tab], to: TabGroup)`, `removeFromGroup(_:)`, `ungroup(_:)`, `closeGroup(_:) -> [ClosedTab]`, `closeTabs(_:) -> [ClosedTab]`, `open(url:incognito:parent:activate:group:)`.
- `Browser.reopen(_ recent: RecentTab) -> Tab` (restores `interactionState`).

- [ ] **Step 1:** Write `TabGroupStoreTests`:
  - `testClosedNormalTabsAreKeptNewestFirst`: 27 tabs closed → `recent.count == 25`; first is the last closed; incognito never appears.
  - `testNewGroupTakesFirstFreeColour`: two groups → colours 0 and 1; ungroup the first → a third group takes 0.
  - `testEmptyGroupIsDropped`: close the only tab of a group → `groups` empty.
  - `testSessionKeepsGroupsAndClosedTabs`: snapshot JSON has `group_id`, `groups`, rows with `closed_at`; `restore` into a fresh store gives the same groups, members and `recent` urls.
  - `testCloseTabsUndoesTogether`: `closeTabs` of 3 → `undo` of the result brings all 3 back in order.
  - `testIncognitoNeverInSession`: an incognito group → no row, no group in the snapshot.
- [ ] **Step 2:** Run `ios-test.sh TabGroupStoreTests`. Expected: build fails (no `TabGroup`).
- [ ] **Step 3:** Implement. Snapshot: open tabs with `group_id`, then up to 25 recent rows as `closed_at` rows (the core keeps 10), and groups used by normal tabs. Restore: rows with `closed_at` go to `recent`.
- [ ] **Step 4:** Run `ios-test.sh TabGroupStoreTests TabStoreTests ChromeTests`. Expected: pass.

### Task 2: Recent tabs and the tab button menu

**Files:** Create `BIBrowser/Screens/RecentTabsScreen.swift`. Modify `BrowserViewController.swift` (`tabsMenu`, `menuElements`), `UI/Screens.swift` (`Screen.recentTabs`), `TabSwitcherView.swift` (menu). Test `BIBrowserTests/RecentTabsTests.swift`.

**Interfaces — Consumes:** Task 1 `recent`, `Browser.reopen`. **Produces:** `BrowserViewController.reopenClosedTab()`.

- [ ] **Step 1:** Write tests:
  - `testTabButtonMenuOrder`: titles = New tab, New incognito tab, Reopen closed tab, Close tab; Reopen is disabled with nothing closed.
  - `testReopenRestoresUrlAndBack`: tab A then B in the same tab, close it, reopen → url B and `canGoBack`.
  - `testRecentTabsScreenListsAndOpens`: rows show title and domain; tapping opens and removes the row; empty → `no_recently_closed_tabs`.
  - `testMenusHaveRecentTabs`: both ⋮ and the switcher menu list `recent_tabs`.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `ios-test.sh RecentTabsTests ChromeTests`. Expected: pass.

### Task 3: Groups in the switcher and the group sheet

**Files:** Modify `UI/TabSwitcherView.swift` (entries, group card, long press), `BrowserViewController.swift`. Create `UI/GroupSheet.swift` (`GroupSheet`, `NameGroupSheet`, colour row). Test `BIBrowserTests/TabGroupUITests.swift` (XCTest, not XCUI).

**Interfaces — Produces:**
- `TabSwitcherView.entries: [SwitcherEntry]` where `enum SwitcherEntry { case tab(Tab), group(TabGroup, [Tab]) }`.
- `GroupSheet(host:, group:)` with `rename(_:)`, `setColor(_:)`, `newTabInGroup()`, `ungroup()`, `closeGroup()`.
- `TabSwitcherView.cardMenu(for: Tab) -> UIMenu` (Add to group ▸ New group / existing groups of its kind; Remove from group).

- [ ] **Step 1:** Write tests:
  - `testGroupIsOneCard`: 2 grouped plus 1 free tab → 2 entries, the group at its first tab's place.
  - `testGroupCardTitle`: shows `x_tabs` while unnamed.
  - `testCardMenuAddsToNewAndExistingGroup`: only groups of the same kind are offered.
  - `testGroupSheetRenameColourUngroupClose`: Close group asks first, then puts the tabs into `recent`.
  - `testNewTabGroupFromSwitcherMenu`: a new tab in its own group; the name sheet is presented with the field first responder.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement. The card preview is a 2×2 grid of thumbnails (`Thumbnails.image(for:)`, initials tile when missing).
- [ ] **Step 4:** Run `ios-test.sh TabGroupUITests TabGroupStoreTests ChromeTests`. Expected: pass.

### Task 4: Select tabs

**Files:** Modify `TabSwitcherView.swift`, `BrowserViewController.swift`. Test `BIBrowserTests/SelectTabsTests.swift`.

**Interfaces — Produces:** `TabSwitcherView.selecting: Bool`, `selected: Set<String>`, `beginSelecting()`, `endSelecting()`; callbacks `onCloseTabs([Tab])`, `onBookmarkTabs([Tab])`, `onGroupTabs([Tab])`.

- [ ] **Step 1:** Write tests:
  - `testSelectingShowsTabsNotGroups`: entries are tabs while selecting.
  - `testCloseSelectedUndoesTogether`: snack `x_tabs_closed`; Undo restores 3.
  - `testBookmarkSkipsSaved`: snack `x_tabs_bookmarked` counts only new ones.
  - `testGroupSelectedOneKind`.
  - `testModeSwitchEndsSelecting`.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement. The head shows `x_selected` and ✕; the bottom bar has three buttons, disabled with none selected.
- [ ] **Step 4:** Run `ios-test.sh SelectTabsTests TabGroupUITests`. Expected: pass.

### Task 5: Group strip and "Open in new tab in group"

**Files:** Create `UI/GroupStrip.swift`. Modify `BrowserViewController.swift` (layout under or over the bar), `Browser/PageActions.swift` (link item). Test `BIBrowserTests/GroupStripTests.swift`.

**Interfaces — Produces:** `GroupStrip.show(group: TabGroup?, tabs: [Tab], active: Tab?)`, `onSelect(Tab)`, `onNewTab()`, `onOpenGroup()`.

- [ ] **Step 1:** Write tests:
  - `testStripOnlyForGroupedActiveTab`.
  - `testStripPlusOpensTabInGroup`.
  - `testLinkMenuOpenInGroup`: from an ungrouped tab, the new tab and its opener share a new group; the new tab is not active.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `ios-test.sh GroupStripTests PageActionsTests`. Expected: pass.

### Task 6: Bar swipe

**Files:** Create `UI/BarSwipe.swift` (pure decision). Modify `TopBar.swift` (pan recognizer), `BrowserViewController.swift`. Test `BIBrowserTests/BarSwipeTests.swift`.

**Interfaces — Produces:** `enum BarSwipe { static func decide(dx: CGFloat, dy: CGFloat, barAtBottom: Bool) -> Action? }` with `enum Action { case next, previous, switcher }`; `TopBar.onSwipe: ((BarSwipe.Action) -> Void)?`.

- [ ] **Step 1:** Write tests:
  - `testDecide`: (−60, 5) → next; (60, 5) → previous; (30, 0) → nil; (−60, 40) → nil; (0, 60, top) → switcher; (0, −60, bottom) → switcher; (0, 60, bottom) → nil.
  - `testSwipeMovesWithinMode`: next from the last tab stays; the order is the list order.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement. Pan begins only when not editing, past 24 pt. Slide animation 200 ms unless Reduce Motion.
- [ ] **Step 4:** Run `ios-test.sh BarSwipeTests ChromeTests`. Expected: pass.

### Task 7: Address bar position

**Files:** Modify `BrowserViewController.swift` (two constraint sets), `TopBar.swift` (hairline on the top edge when at the bottom), `SettingsScreen.swift`. Test `BIBrowserTests/BarPositionTests.swift`.

- [ ] **Step 1:** Write tests:
  - `testBottomBarSitsOnKeyboardGuide`: after layout, `topBar.frame.maxY == view.keyboardLayoutGuide.layoutFrame.minY`; `content.frame.minY == safe top`.
  - `testSuggestionsAndSnackAboveBottomBar`.
  - `testSwitchBackWithoutRestart`.
  - `testSettingsRow`: `address_bar` with values `top` / `bottom_within_thumb_reach`.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement. Observe `.biSettingsChanged` for `address_bar_bottom`.
- [ ] **Step 4:** Run `ios-test.sh BarPositionTests SettingsTests ChromeTests PageErrorTests`. Expected: pass.

### Task 8: Toolbar button

**Files:** Modify `TopBar.swift` (`shortcutButton`), `BrowserViewController.swift`, `SettingsScreen.swift`. Test `BIBrowserTests/ToolbarButtonTests.swift`.

**Interfaces — Produces:** `TopBar.setShortcut(_ kind: String, bookmarked: Bool)`, `TopBar.shortcutButton`.

- [ ] **Step 1:** Write tests:
  - `testEachKindShowsItsIcon`: `none` hides it.
  - `testShortcutActions`: new_tab → new tab with keyboard; bookmark → star toggles; share → activity sheet presented.
  - `testVoiceFallsBackWithoutRecognizer`.
  - `testSettingsRowChoices`.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `ios-test.sh ToolbarButtonTests SettingsTests ChromeTests`. Expected: pass.

### Task 9: Paste and go and QR

**Files:** Modify `UI/SuggestionsView.swift`, `TopBar.swift` (capsule accessory buttons while editing an empty field), `BrowserViewController.swift`, `project.yml` + `InfoPlist.xcstrings` (camera text mentions QR). Create `Browser/QrScanner.swift`. Test `BIBrowserTests/PasteQrTests.swift`.

**Interfaces — Produces:** `SuggestionsView.showPaste(_ on: Bool)`; `QrScanner.isAvailable: Bool` (overridable for tests); `BrowserViewController.handleScan(_ text: String)`, `scanQr()`.

- [ ] **Step 1:** Write tests:
  - `testPasteRowOnlyWithUrl`: `UIPasteboard.general.url = …` → a `UIPasteControl` row; strings only → none.
  - `testPasteSubmits`: the `paste(itemProviders:)` path with a URL → the active tab loads it.
  - `testQrButtonHiddenWhenUnsupported`.
  - `testHandleScan`: url opens, text searches, `tel:` goes to the app-link path, `javascript:` searches as text.
  - Update `testUsageDescriptionsPresent`: the camera text mentions QR codes.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `ios-test.sh PasteQrTests PermissionTests ChromeTests`. Expected: pass.

### Task 10: Voice search

**Files:** Create `Browser/VoiceSearch.swift`, `UI/VoiceSheet.swift`. Modify `TopBar.swift` (mic), `BrowserViewController.swift`, `project.yml` + `InfoPlist.xcstrings` (`NSSpeechRecognitionUsageDescription`). Test `BIBrowserTests/VoiceSearchTests.swift`.

**Interfaces — Produces:** `protocol SpeechSource { var isAvailable: Bool; func start(_ partial: @escaping (String, Bool) -> Void) throws; func stop() }`; `VoiceSearch(source:)` with `onResult(String)`; `BrowserViewController.voiceSearch()`; `voiceSource` (injectable).

- [ ] **Step 1:** Write tests (fake `SpeechSource`):
  - `testUnavailableHidesMic`.
  - `testFinalResultSubmits`.
  - `testSilenceSubmitsAfterTwoSeconds`: the delay is injectable.
  - `testCancelSendsNothing`.
  - `testSheetTexts`: `listening`.
  - `testUsageDescription`.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement the real `SpeechSource` on `SFSpeechRecognizer(locale:)` with `requiresOnDeviceRecognition = supportsOnDeviceRecognition`.
- [ ] **Step 4:** Run `ios-test.sh VoiceSearchTests PermissionTests ToolbarButtonTests`. Expected: pass.

### Task 11: Incoming links, default browser, links to other apps

**Files:** Create `App/AppLink.swift`. Modify `App/SceneDelegate.swift`, `BrowserViewController.swift`, `Browser/TabWebViews.swift` (scheme policy), `SettingsScreen.swift` (default card), `project.yml` (`CFBundleURLTypes`: http, https, bibrowser). Test `BIBrowserTests/AppLinkTests.swift`.

**Interfaces — Produces:**
- `enum AppLink { case open(URL), newTab, incognito, search, voice, qr }`; `static func parse(_ url: URL) -> AppLink?`.
- `BrowserViewController.handle(_ link: AppLink)` queues the link while the welcome screen or the incognito lock is up.
- `TabWebViewsDelegate.tab(_:wantsExternal:tapped:)`.

- [ ] **Step 1:** Write tests:
  - `testParse`: http, https, `bibrowser://search` and the rest; `bibrowser://unknown` gives nil.
  - `testIncomingHttpOpensNewTab`.
  - `testSearchLinkFocusesField`.
  - `testTappedTelOpensSystem`: an injected opener records the URL.
  - `testUntappedSchemeAsks`: snack `open_in_another_app`.
  - `testHttpsStaysInBrowser`.
  - `testDefaultBrowserCard`: shown unless `isDefaultBrowser` says yes.
  - `testUrlTypesInInfoPlist`.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement. Check `UIApplication.isDefault(_:)` in the SDK headers first. If it is missing, rule in the ledger and keep the card always shown.
- [ ] **Step 4:** Run `ios-test.sh AppLinkTests SettingsTests NavigationTests PageActionsTests`. Expected: pass.

### Task 12: Quick actions and the search widget

**Files:**
- Modify `App/SceneDelegate.swift`, `App/AppDelegate.swift` (dynamic items), and `project.yml`: new target `BIBrowserWidget` (`app-extension`, WidgetKit), embedded in `BIBrowser`.
- Create `BIBrowserWidget/SearchWidget.swift` and `BIBrowserWidget/Info.plist` (`NSExtensionPointIdentifier` `com.apple.widgetkit-extension`).
- Test `BIBrowserTests/QuickActionTests.swift`.

**Interfaces — Consumes:** Task 11 `AppLink`. **Produces:** `QuickActions.items(qr: Bool, voice: Bool) -> [UIApplicationShortcutItem]`; `AppLink.from(shortcut:)`.

- [ ] **Step 1:** Write tests:
  - `testItemsFollowSupport`.
  - `testShortcutTypesMapToLinks`.
  - `testWidgetIsEmbedded`: `Bundle.main.builtInPlugInsURL` contains `BIBrowserWidget.appex`.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement. Widget families: `.systemSmall`, `.systemMedium`, `.accessoryCircular`, `.accessoryRectangular`; `widgetURL` / `Link` to `bibrowser://…`.
- [ ] **Step 4:** Run `ios-test.sh QuickActionTests AppLinkTests`. Expected: pass; the build includes the extension.

### Task 13: Keyboard shortcuts

**Files:** Modify `BrowserViewController.swift`. Test `BIBrowserTests/KeyCommandTests.swift`.

- [ ] **Step 1:** Write tests:
  - `testCommandsAndTitles`: inputs and modifiers per spec §3.12, each with a discoverability title.
  - `testActions`: invoke each selector → expected effect (new tab, close, reopen, focus, next/previous, find, reload, back, forward, escape).
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `ios-test.sh KeyCommandTests ChromeTests`. Expected: pass.

### Task 14: Incognito lock

**Files:** Create `Browser/IncognitoLock.swift` (`Authenticator` protocol, `LAContext` implementation, cover view). Modify `BrowserViewController.swift`, `TabSwitcherView.swift` (incognito side covered), `SettingsScreen.swift`, `project.yml` + `InfoPlist.xcstrings` (`NSFaceIDUsageDescription`). Test `BIBrowserTests/IncognitoLockTests.swift`.

**Interfaces — Produces:** `protocol Authenticator { var canAuthenticate: Bool; func authenticate(reason: String) async -> Bool }`; `IncognitoLock(authenticator:)` with `locked`, `appDidEnterBackground(hasIncognito:)`, `unlock() async -> Bool`.

- [ ] **Step 1:** Write tests:
  - `testSettingNeedsDeviceLock`: snack `lock_incognito_needs_a_screen_lock`.
  - `testLocksAfterBackground`: only with incognito tabs and the setting on.
  - `testCoverOverIncognitoTabAndSwitcherSide`.
  - `testUnlockSuccessAndFailure`.
  - `testLinkWaitsWhileLocked`: an `AppLink.open` handled while locked opens after unlock, or at once when it is for a normal tab.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `ios-test.sh IncognitoLockTests SettingsTests ChromeTests`. Expected: pass.

### Task 15: Welcome screen and Language

**Files:** Create `Screens/WelcomeScreen.swift`. Modify `App/SceneDelegate.swift` or `BrowserViewController.swift` (present on first run), `SettingsScreen.swift` (Language row). Test `BIBrowserTests/WelcomeTests.swift`.

- [ ] **Step 1:** Write tests:
  - `testShownOnlyBeforeOnboardingDone`.
  - `testStartBrowsingSavesChoices`: `filter_preset`, `search_engine`, `onboarding_done`.
  - `testDefaultsPreselected`: DuckDuckGo, Standard.
  - `testLanguageRowShowsAppLanguage`.
- [ ] **Step 2:** Run. Expected: fail.
- [ ] **Step 3:** Implement. Modal full screen, `isModalInPresentation = true`.
- [ ] **Step 4:** Run `ios-test.sh WelcomeTests SettingsTests`. Expected: pass.

### Task 16: Docs, measurements, screenshots, full suite

**Files:** `docs/09-browser-design.md` (§11 iOS column), `docs/08-timeline.md`, `docs/01-architecture.md` (tree: new files, widget target), spec §7.

- [ ] **Step 1:** Measure the size of `BIBrowserWidget.appex` and of the app in the simulator build.
- [ ] **Step 2:** Take simulator screenshots: switcher with a group, group strip, bottom bar with keyboard, welcome, Select tabs. Fix defects with RED→GREEN tests.
- [ ] **Step 3:** Update the docs.
- [ ] **Step 4:** Run `tool/check.sh rust docs ios`. Expected: `check ok: rust docs ios`.
- [ ] **Step 5:** Commit `feat(ios): tabs and system (weeks 25-26 part C)`.
