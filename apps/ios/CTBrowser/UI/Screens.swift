import UIKit

/// The data screens (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3).
enum Screen {
    /// `settingsGroup`: one group of Settings (`search`, `privacy`, `appearance`, `tabs`, `downloads`, `accessibility`).
    case settingsGroup(String)
    case settings, profiles, adblock, filterLists, myFilters, myScripts, siteSettings, site(String), bookmarks(folder: Int64?), readingList
    case history, recentTabs, clearData, downloads, about, licences, licence(group: Int, index: Int), listAuthors, diagnostics
    /// Report a broken site: the diagnostics with the active page on top.
    case siteReport
    case reader(Article, url: String, incognito: Bool)
    /// The active page's privacy report; `cookies` scrolls to its cookies (from page info).
    case privacyReport(cookies: Bool)
}

/// What a data screen needs from the browser: other screens, and pages to open.
@MainActor
protocol ScreenHost: AnyObject {
    var browser: Browser { get }
    var adblock: AdblockService { get }
    func show(_ screen: Screen)
    /// Opens `url` in the active tab and returns to the page.
    func openPage(_ url: String)
    /// Opens `url` in a new tab in the background; a snack says so.
    func openInNewTab(_ url: String, incognito: Bool)
    /// A message over the page (after a screen closed), with a button when `action` is given.
    func showSnack(_ text: String, action: String?, run: (() -> Void)?)
    /// A speech recognizer is there (Settings › Toolbar button offers voice).
    var voiceAvailable: Bool { get }
    /// The phone has a screen lock (Settings › Lock incognito tabs).
    var canLockIncognito: Bool { get }
}
