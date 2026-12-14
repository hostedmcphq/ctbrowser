import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// History and Clear browsing data (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.5).
@MainActor
final class HistoryTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
        _ = try CtCore.call("history.clearHistory", ["range": "All"])
    }

    override func tearDown() async throws {
        _ = try? CtCore.call("history.clearHistory", ["range": "All"])
    }

    private func visit(_ url: String, _ title: String) throws {
        _ = try CtCore.call("history.recordVisit", ["url": url, "title": title, "transition": "Link", "incognito": false])
    }

    private func screen() -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    func testVisitsUnderDayHeading() throws {
        try visit("https://news.example/a", "News A")
        Thread.sleep(forTimeInterval: 0.005) // two visits in one millisecond have no order
        try visit("https://shop.example/", "Shop")
        let (vc, nav) = screen()
        let menu = vc.menuElements().flatMap { ($0 as? UIMenu)?.children ?? [$0] }.map(\.title)
        XCTAssertTrue(menu.contains(L("history")))
        vc.show(.history)
        let list = try XCTUnwrap(nav.topViewController as? HistoryScreen)
        list.loadViewIfNeeded()
        XCTAssertEqual(list.titles, [L("today"), "Shop", "News A"])
        XCTAssertEqual(list.item("News A")?.subtitle, "news.example")
        XCTAssertNotNil(list.item("Shop")?.trailingText, "the time")
    }

    func testSearchAndRemove() throws {
        try visit("https://news.example/a", "News A")
        try visit("https://shop.example/", "Shop")
        let (vc, _) = screen()
        let list = HistoryScreen(host: vc)
        list.loadViewIfNeeded()
        list.search("news")
        XCTAssertEqual(list.titles.filter { $0 != L("today") }, ["News A"])
        list.search("nothing-like-this")
        XCTAssertEqual(list.titles, [L("no_pages_match")])
        list.search("")
        list.remove(title: "Shop")
        XCTAssertEqual(list.titles, [L("today"), "News A"])
        let left = (try CtCore.call("history.searchHistory", ["query": "shop", "limit": 10]) as? [Any]) ?? []
        XCTAssertTrue(left.isEmpty, "the page goes with all its visits")
    }

    func testOpensInNewTabFromMenu() throws {
        try visit("https://news.example/a", "News A")
        let (vc, _) = screen()
        let list = HistoryScreen(host: vc)
        list.loadViewIfNeeded()
        let before = vc.browser.store.tabs.count
        list.openInNewTab(title: "News A")
        XCTAssertEqual(vc.browser.store.tabs.count, before + 1)
        XCTAssertEqual(vc.browser.store.tabs.last?.url, "https://news.example/a")
    }

    func testClearRangeStartsAt() {
        let now = Date(timeIntervalSince1970: 1_000_000)
        XCTAssertEqual(ClearData.since("LastHour", now: now), now.addingTimeInterval(-3600))
        XCTAssertEqual(ClearData.since("LastDay", now: now), now.addingTimeInterval(-86400))
        XCTAssertEqual(ClearData.since("LastWeek", now: now), now.addingTimeInterval(-7 * 86400))
        XCTAssertEqual(ClearData.since("All", now: now), .distantPast)
    }

    /// Review focus 3: a time range keeps cookies older than its start.
    func testRangeKeepsOlderCookies() async throws {
        let id = UUID()
        let store = WKWebsiteDataStore(forIdentifier: id)
        let old = try XCTUnwrap(HTTPCookie(properties: [.name: "old", .value: "1", .domain: "old.example", .path: "/",
                                                        .expires: Date().addingTimeInterval(86400)]))
        await store.httpCookieStore.setCookie(old)
        try await Task.sleep(for: .seconds(2))
        let start = Date()
        let new = try XCTUnwrap(HTTPCookie(properties: [.name: "new", .value: "1", .domain: "new.example", .path: "/",
                                                        .expires: Date().addingTimeInterval(86400)]))
        await store.httpCookieStore.setCookie(new)
        await ClearData.clearSiteData(since: start, cookies: true, cache: false, store: store)
        let names = await store.httpCookieStore.allCookies().map(\.name)
        XCTAssertEqual(names, ["old"])
        try? await WKWebsiteDataStore.remove(forIdentifier: id)
    }

    func testClearHistoryRange() async throws {
        try visit("https://news.example/a", "News A")
        let (vc, nav) = screen()
        vc.show(.clearData)
        let clear = try XCTUnwrap(nav.topViewController as? ClearDataScreen)
        clear.loadViewIfNeeded()
        XCTAssertEqual(clear.tile(L("time_range"))?.value, L("last_hour"), "Last hour by default")
        clear.setSiteData(false)
        let ok = await clear.clear()
        XCTAssertTrue(ok)
        let left = (try CtCore.call("history.listHistory", ["before_ms": NSNull(), "limit": 10]) as? [Any]) ?? []
        XCTAssertTrue(left.isEmpty)
    }
}
