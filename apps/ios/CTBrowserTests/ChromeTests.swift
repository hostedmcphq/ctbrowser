import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// The Android top bar on iOS (DESIGN.md §5, docs/decisions/2026-12-04-minggu23-24-ios-browser.md §3.1).
@MainActor
final class ChromeTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("/bi-chrome-ad.png\n")
        server = try LocalServer(routes: [
            "/page.html": .text("<title>Page</title>page", type: "text/html"),
            // A fresh query each load: the memory cache must not hide whether WebKit blocks it.
            "/ad.html": .text(#"<script>document.write('<img src="/bi-chrome-ad.png?'+Math.random()+'">')</script>"#,
                              type: "text/html"),
            "/bi-chrome-ad.png": .png,
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        server.stop()
    }

    private func screen() -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        return vc
    }

    func testHostShownDomainFirst() {
        let bar = TopBar()
        bar.showAddress("https://news.kompas.com/read/2026/12/04/abc", incognito: false)
        let text = try? XCTUnwrap(bar.hostText)
        XCTAssertEqual(text?.string, "news.kompas.com")
        let muted = text?.attribute(.foregroundColor, at: 0, effectiveRange: nil) as? UIColor
        let ink = text?.attribute(.foregroundColor, at: 6, effectiveRange: nil) as? UIColor
        let light = UITraitCollection(userInterfaceStyle: .light)
        XCTAssertEqual(muted?.resolvedColor(with: light), Theme.color(.inkMuted).resolvedColor(with: light))
        XCTAssertEqual(ink?.resolvedColor(with: light), Theme.color(.ink).resolvedColor(with: light))
    }

    func testTabCountFollowsMode() {
        let vc = screen()
        vc.browser.newTab(incognito: false)
        XCTAssertEqual(vc.topBar.tabCount, 2, "the start tab and this one")
        vc.browser.newTab(incognito: true)
        XCTAssertEqual(vc.topBar.tabCount, 1)
        XCTAssertTrue(vc.topBar.isIncognito)
    }

    /// Cold start: the tab from the last session loads only once the filter lists are in WebKit.
    func testRestoredTabWaitsForFilters() async throws {
        let last = Browser(liveLimit: 3)
        _ = last.store.open(url: base + "/ad.html", incognito: false, parent: nil, activate: true)
        XCTAssertTrue(last.saveSession())
        let vc = BrowserViewController(autoUpdate: false, restoreSession: true)
        vc.loadViewIfNeeded()
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { tab.web?.url?.path() == "/ad.html" && tab.web?.isLoading == false }
        try await waitUntil { tab.blocked >= 1 }
        XCTAssertEqual(server.requested.filter { $0.hasPrefix("/bi-chrome-ad.png") }.count, 0)
    }

    /// Before the first lists reach WebKit nothing loads; then the waiting tab loads with them.
    func testLoadsWaitForRules() async throws {
        let last = Browser(liveLimit: 3)
        _ = last.store.open(url: base + "/ad.html", incognito: false, parent: nil, activate: true)
        XCTAssertTrue(last.saveSession())
        let browser = Browser(liveLimit: 3, waitForRules: true)
        browser.restoreSession()
        let tab = try XCTUnwrap(browser.active)
        try await Task.sleep(for: .seconds(1))
        XCTAssertFalse(server.requested.contains("/ad.html"), "loaded before the lists")
        browser.setRules(try await Harness.compiledRules())
        try await waitUntil(15) { tab.web?.url?.path() == "/ad.html" && tab.web?.isLoading == false }
        try await waitUntil { tab.blocked >= 1 }
        XCTAssertEqual(server.requested.filter { $0.hasPrefix("/bi-chrome-ad.png") }.count, 0)
    }

    /// Tests compile their lists away from the app's WebKit store: after a test run the app must
    /// not recompile its own lists, which leaves the first page without them.
    func testAppRuleStoreUntouched() async throws {
        let file = FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask)[0]
            .appending(path: "WebKit/\(Bundle.main.bundleIdentifier ?? "")/ContentRuleLists/ContentRuleList-bi-0")
        let stamp = { try? FileManager.default.attributesOfItem(atPath: file.path())[.modificationDate] as? Date }
        let before = stamp()
        let vc = screen()
        vc.browser.open(base + "/page.html")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { tab.web?.url != nil && tab.web?.isLoading == false }
        XCTAssertEqual(stamp(), before, "the app's rule list was written by a test")
    }

    func testMenuItems() {
        let vc = screen()
        let elements = vc.menuElements()
        let palette = elements.first as? UIMenu
        XCTAssertTrue(palette?.options.contains(.displayAsPalette) ?? false)
        XCTAssertEqual(palette?.children.map(\.title), ["Back", "Forward", "Reload", "Bookmark this page", "Share", "Settings"])
        let titles = elements.dropFirst().flatMap { ($0 as? UIMenu)?.children ?? [$0] }.map(\.title)
        XCTAssertEqual(titles, ["New tab", "New incognito tab", "Bookmarks", "History", "Recent tabs", "Downloads", "Find in page", "View page source", "Add to reading list", "Simplified view", "Download page", "Full-page screenshot", "Print", "Desktop site", "Block element", "Ad blocking", "Report a broken site"])
    }

    func testTypingOpensAddress() async throws {
        let vc = screen()
        vc.submit(base + "/page.html")
        try await waitUntil { vc.browser.active?.title == "Page" }
        XCTAssertEqual(vc.topBar.hostText?.string, "localhost")
        XCTAssertFalse(vc.newTabView.isHidden == false && vc.browser.active?.isNewTabPage == false)
    }

    func testNewTabPageShowsTopSites() throws {
        for _ in 0..<3 {
            _ = try CtCore.call("history.recordVisit", ["url": "https://ct-top-site.example/", "title": "Top", "transition": "Typed", "incognito": false])
        }
        let vc = screen()
        XCTAssertFalse(vc.newTabView.isHidden)
        XCTAssertTrue(vc.newTabView.tileTitles.contains("ct-top-site.example"), "\(vc.newTabView.tileTitles)")
    }

    func testNewTabPageShowsSavedCustomShortcutAndAddTile() {
        let previous = AppSettings.all["home_shortcuts"]
        defer { if let previous { AppSettings.set("home_shortcuts", previous) } }
        XCTAssertTrue(AppSettings.set("home_shortcuts", [["title": "My site", "url": "https://custom.example/"]]))
        let vc = screen()
        XCTAssertTrue(vc.newTabView.tileTitles.contains("My site"))
        XCTAssertTrue(vc.newTabView.tileTitles.contains(L("add")))
    }

    func testNewTabTileMenusOfferOpenAndRemoveActions() throws {
        let vc = screen()
        let shortcut = try XCTUnwrap(vc.newTabView.onShortcutMenu?("My site", "https://custom.example/"))
        let history = try XCTUnwrap(vc.newTabView.onSiteHistoryMenu?("https://history.example/", "history.example"))
        let expectedShortcut = [L("open_in_new_tab"), L("open_in_incognito_tab"), L("remove_from_list")]
        let expectedHistory = [L("open_in_new_tab"), L("open_in_incognito_tab"), L("remove_from_history")]
        XCTAssertEqual(shortcut.children.compactMap { ($0 as? UIAction)?.title }, expectedShortcut)
        XCTAssertEqual(history.children.compactMap { ($0 as? UIAction)?.title }, expectedHistory)
    }

    /// The mark and the wordmark over the field, voice in it where there is a recognizer, and the
    /// week with its blocking level from the first day (owner, 7 December 2026).
    func testNewTabPageCarriesTheMarkAndTheWeek() {
        let vc = screen()
        let ntp = vc.newTabView
        XCTAssertFalse(ntp.isHidden)
        XCTAssertTrue(ntp.showsBrand)
        XCTAssertFalse(ntp.weekHidden, "the week shows with nothing blocked yet too")
        XCTAssertEqual(ntp.levelText, L(AppSettings.all["filter_preset"] as? String == "maksimal" ? "maximum" : "standard"))
        XCTAssertEqual(ntp.micButton.isHidden, !vc.voiceAvailable)
    }

    func testCounterFollowsTab() {
        let vc = screen()
        let tab = try? XCTUnwrap(vc.browser.active)
        tab?.blocked = 7
        tab?.url = "https://example.org/"
        vc.browser.tabDidChange(tab!)
        XCTAssertEqual(vc.topBar.blockedCount, 7)
    }

    /// One site button (docs/decisions/2026-12-07-omnibox-satu-tombol.md): tune on https, the
    /// warning on http, the blocked count as a badge of at most "99+", none while blocking is off.
    func testSiteButtonIconAndBadge() {
        let bar = screen().topBar
        bar.showAddress("https://example.org/", incognito: false)
        XCTAssertEqual(bar.connectionSymbol, "slider.horizontal.3")
        bar.showAddress("http://example.org/", incognito: false)
        XCTAssertEqual(bar.connectionSymbol, "exclamationmark.triangle.fill")
        bar.setBlocked(12, on: true)
        XCTAssertEqual(bar.badgeText, "12")
        XCTAssertEqual(bar.connectionButton.accessibilityLabel, L("not_secure_site_information") + ". " + LP("ads_blocked_on_page", 12, "12"))
        bar.setBlocked(150, on: true)
        XCTAssertEqual(bar.badgeText, "99+")
        bar.setBlocked(0, on: true)
        XCTAssertNil(bar.badgeText)
        bar.setBlocked(5, on: false)
        XCTAssertNil(bar.badgeText, "no badge while blocking is off for the site")
        bar.showAddress("", incognito: false)
        bar.setBlocked(5, on: true)
        XCTAssertNil(bar.badgeText, "no site button on the new tab page")
    }

    func testBlockedPageOverlay() {
        let vc = screen()
        let tab = vc.browser.active!
        tab.blockedPage = "https://ads.example/x"
        vc.browser.tabDidChange(tab)
        XCTAssertFalse(vc.blockedView.isHidden)
        XCTAssertTrue(vc.blockedView.bodyText.contains("ads.example"))
        tab.blockedPage = nil
        vc.browser.tabDidChange(tab)
        XCTAssertTrue(vc.blockedView.isHidden)
    }

    func testEdgeSwipeBackClosesChildTab() async throws {
        let vc = screen()
        let parent = try await Harness.load(vc.browser, base + "/page.html")
        let child = vc.browser.newTab(url: base + "/page.html", incognito: false, parent: parent)
        try await waitLoaded(try XCTUnwrap(child.web))
        vc.edgeSwipeBack()
        XCTAssertFalse(vc.browser.store.tabs.contains { $0 === child })
        XCTAssertTrue(vc.browser.active === parent)
    }
}
