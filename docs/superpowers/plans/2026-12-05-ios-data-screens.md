# iOS Data Screens (Fase 8, weeks 25–26, part A) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Settings, Ad blocking, Site settings, Bookmarks + Reading list, History + Clear browsing data, Downloads, About on iOS, matching the Android screens.

**Architecture:** `UINavigationController` root with the browser at the bottom; one `ListScreen` base (UICollectionView list, rows: tile/switch/value/section/note) reused by every screen; `AppSettings` wraps `settings.getSettings`/`saveSettings`; strings from Android `strings.xml` through `Localizable.xcstrings`.

**Tech Stack:** Swift 6, UIKit, WebKit (`WKDownload`, `WKWebsiteDataStore`), QuickLook, Network (`NWPathMonitor`), XCTest; iPhone 17 simulator, iOS 27.2.

**Spec:** `docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md`.

## Global Constraints

- iOS 17.0 minimum. Simulator only. No new dependencies. Commit on `native-apps` after the part is done.
- English and Indonesian text verbatim from Android `strings.xml` / `values-in/strings.xml`, through `L("key")`.
- No row or button for a feature that does not work yet (DESIGN.md §5).
- Incognito: nothing written (history, downloads list still records? no: Android records incognito downloads in the Downloads folder with a warning; keep that).
- Existing 50 tests stay green.

## Review Focus

1. Global ad blocking off must also stop the shield count and lists in already-open tabs.
2. A site with JavaScript off must apply to the first navigation into it (decision before load).
3. Clear browsing data "Last hour" must not remove older cookies.
4. Download of a file named by `Content-Disposition` keeps the server's name; a clash gets " (1)".
5. Bookmark delete Undo restores position and folder.

---

### Task 1: Strings
`tool/make_ios_strings.py` → `Localizable.xcstrings` (en, id); `L()`; existing iOS strings moved. Test: `StringsTests` (en and id values for 3 keys, format arguments).

### Task 2: Screen kit, navigation, settings model
`AppSettings`, `ListScreen`, `ChoiceSheet`, prompt; `SceneDelegate` root `UINavigationController`; menu ⋯ gets Bookmarks, History, Downloads, Ad blocking, Settings, bookmark star, Add to reading list. Tests: `ScreenKitTests` (settings round trip, navigation push from menu).

### Task 3: Settings screen and applied settings
Rows per spec §3.1; theme on the window, desktop default for new tabs, homepage for ⌂, reopen tabs on start. Tests: `SettingsTests`.

### Task 4: Ad blocking and filter lists
Screens per §3.2; global off releases lists and stops counting; preset, list switch, custom list, update now. Tests: `AdblockScreenTests`.

### Task 5: Site settings
Per §3.3; JavaScript and pop-ups enforced. Tests: `SiteSettingsTests`.

### Task 6: Bookmarks and Reading list
Per §3.4. Tests: `BookmarksTests`.

### Task 7: History and Clear browsing data
Per §3.5. Tests: `HistoryTests`.

### Task 8: Downloads
Per §3.6. Tests: `DownloadsTests`.

### Task 9: About and licences
Per §3.7; `tool/make_licenses.py --ios`. Tests: `AboutTests`.

### Task 10: Docs, full check, commit
09 §11 iOS column, 08 timeline, 01 tree, decision doc §6; `tool/check.sh rust docs ios`; commit.
