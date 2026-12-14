import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Recent tabs and the tab button menu (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.1).
@MainActor
final class RecentTabsTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/a.html": .text("<title>A</title>a", type: "text/html"),
            "/b.html": .text("<title>B</title>b", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        server.stop()
    }

    private func screen() -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return vc
    }

    private func titles(_ elements: [UIMenuElement]) -> [String] {
        elements.flatMap { ($0 as? UIMenu)?.children ?? [$0] }.map(\.title)
    }

    func testTabButtonMenuOrder() {
        let vc = screen()
        vc.browser.newTab(url: "", incognito: false)
        let items = vc.tabsMenu().compactMap { $0 as? UIAction }
        XCTAssertEqual(items.map(\.title), [L("new_tab"), L("new_incognito_tab"), L("reopen_closed_tab"), L("close_tab")])
        XCTAssertTrue(items[2].attributes.contains(.disabled), "nothing closed yet")
    }

    func testReopenRestoresUrlAndBack() async throws {
        let vc = screen()
        vc.browser.open(base + "/a.html")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.title == "A" && tab.web?.isLoading == false }
        vc.browser.open(base + "/b.html")
        try await waitUntil(20) { tab.web?.title == "B" && tab.web?.isLoading == false }
        vc.browser.newTab(url: "", incognito: false)
        vc.browser.close(tab)
        XCTAssertFalse(vc.tabsMenu().compactMap { $0 as? UIAction }[2].attributes.contains(.disabled))
        vc.reopenClosedTab()
        let back = try XCTUnwrap(vc.browser.active)
        XCTAssertFalse(back === tab)
        try await waitUntil(20) { back.web?.url?.absoluteString == self.base + "/b.html" && back.web?.isLoading == false }
        XCTAssertTrue(back.web?.canGoBack == true, "the back list came back with the tab")
        XCTAssertTrue(vc.browser.store.recent.isEmpty)
    }

    func testRecentTabsScreenListsAndOpens() throws {
        let vc = screen()
        let empty = RecentTabsScreen(host: vc)
        empty.loadViewIfNeeded()
        XCTAssertEqual(empty.titles, [L("tabs_you_close_show_up_here")])
        let tab = vc.browser.newTab(url: "", incognito: false)
        tab.url = "https://closed.example/page"
        tab.title = "Closed page"
        vc.browser.newTab(url: "", incognito: false)
        vc.browser.close(tab)
        let list = RecentTabsScreen(host: vc)
        list.loadViewIfNeeded()
        let row = try XCTUnwrap(list.item("Closed page"))
        XCTAssertEqual(row.subtitle, "closed.example")
        row.onTap?()
        XCTAssertEqual(vc.browser.active?.url, "https://closed.example/page")
        XCTAssertTrue(vc.browser.store.recent.isEmpty)
    }

    func testMenusHaveRecentTabs() {
        let vc = screen()
        vc.browser.newTab(url: "", incognito: false)
        XCTAssertTrue(titles(vc.menuElements()).contains(L("recent_tabs")))
        let switcher = TabSwitcherView(store: vc.browser.store)
        XCTAssertTrue(titles(switcher.menuElements()).contains(L("recent_tabs")))
        switcher.showIncognito = true
        XCTAssertFalse(titles(switcher.menuElements()).contains(L("recent_tabs")), "the incognito side has none")
    }
}
