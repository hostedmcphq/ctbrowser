import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// The privacy report (docs/decisions/2026-12-05-laporan-privasi.md §5.3), as Android's
/// `PrivacyReportTest`: blocked and other sites, cookies one by one, storage item by item, closed
/// when the page changes, and an incognito tab's own cookies.
@MainActor
final class PrivacyReportTests: XCTestCase {
    private var server: LocalServer!
    private var page = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("/ads/\n")
        // The other site is the same server under another name: localhost instead of 127.0.0.1.
        let report = #"""
            <title>Report</title><p>report
            <script>document.write('<script src="http://localhost:'+location.port+'/lib.js"><\/script>')</script>
            <script src="/ads/ad.js"></script>
            <script>document.cookie='a=1; path=/'; document.cookie='b=x=y; path=/'; localStorage.setItem('k','v')</script>
            """#
        server = try LocalServer(routes: [
            "/report.html": .text(report, type: "text/html"),
            "/lib.js": .text("window.x=1", type: "application/javascript"),
            "/ads/ad.js": .text("window.y=1", type: "application/javascript"),
            "/other.html": .text("<title>Other</title>other", type: "text/html"),
            "/inc.html": .text("<title>Incognito</title><script>document.cookie='a=2; path=/'</script>inc", type: "text/html"),
        ])
        page = "http://127.0.0.1:\(server.port)/report.html"
    }

    override func tearDown() async throws {
        server.stop()
        for cookie in await WKWebsiteDataStore.default().httpCookieStore.allCookies() {
            await WKWebsiteDataStore.default().httpCookieStore.deleteCookie(cookie)
        }
    }

    private func screen() -> (BrowserViewController, UINavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    private func loaded(_ vc: BrowserViewController, _ url: String, incognito: Bool = false) async throws -> Tab {
        if incognito { vc.browser.newTab(url: url, incognito: true) } else { vc.browser.open(url) }
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.url?.absoluteString == url && tab.web?.isLoading == false && tab.error == nil }
        return tab
    }

    private func report(_ vc: BrowserViewController, _ tab: Tab, cookies: Bool = false) async throws -> PrivacyReportScreen {
        let report = PrivacyReportScreen(host: vc, tab: tab, cookies: cookies)
        report.loadViewIfNeeded()
        try await waitUntil(10) { report.loaded }
        return report
    }

    func testReportShowsBlockedAndOtherSites() async throws {
        let (vc, _) = screen()
        let tab = try await loaded(vc, page)
        try await waitUntil(10) { tab.blocked >= 1 }
        let screen = try await report(vc, tab)
        XCTAssertEqual(screen.blockedSites, ["127.0.0.1"])
        XCTAssertEqual(screen.otherSites, ["localhost"])
        XCTAssertTrue(screen.titles.contains(L("estimate_some_requests_aren_t_visible")))
        XCTAssertTrue(screen.titles.contains(L("blocked_section")))
    }

    func testOneCookieGoesTheOtherStays() async throws {
        let (vc, _) = screen()
        let tab = try await loaded(vc, page)
        let screen = try await report(vc, tab, cookies: true)
        try await waitUntil(5) { Set(screen.cookieNames) == ["a", "b"] }
        XCTAssertEqual(screen.cookieValue("b"), "x=y")
        await screen.deleteCookie("a")
        let left = await WKWebsiteDataStore.default().httpCookieStore.allCookies().filter { $0.domain == "127.0.0.1" }.map(\.name)
        XCTAssertEqual(left, ["b"])
        XCTAssertEqual(screen.cookieNames, ["b"])
    }

    func testStorageItemIsListedAndDeleted() async throws {
        let (vc, _) = screen()
        let tab = try await loaded(vc, page)
        let screen = try await report(vc, tab)
        let keys = await screen.storageKeys(.local)
        XCTAssertEqual(keys, ["k"])
        XCTAssertTrue(screen.titles.contains(L("local_storage")))
        await screen.deleteStorage(.local, "k")
        let length = try await tab.web?.evaluateJavaScript("String(localStorage.length)") as? String
        XCTAssertEqual(length, "0")
    }

    func testReportClosesWhenThePageChanges() async throws {
        let (vc, nav) = screen()
        let tab = try await loaded(vc, page)
        vc.show(.privacyReport(cookies: false))
        try await waitUntil(5) { nav.topViewController is PrivacyReportScreen }
        vc.browser.load(URL(string: "http://127.0.0.1:\(server.port)/other.html")!, in: tab)
        try await waitUntil(10) { !(nav.topViewController is PrivacyReportScreen) }
    }

    func testIncognitoUsesItsOwnCookies() async throws {
        let (vc, _) = screen()
        let tab = try await loaded(vc, "http://127.0.0.1:\(server.port)/inc.html", incognito: true)
        XCTAssertTrue(tab.incognito)
        let screen = try await report(vc, tab, cookies: true)
        try await waitUntil(5) { screen.cookieValue("a") == "2" }
        let normal = await WKWebsiteDataStore.default().httpCookieStore.allCookies().filter { $0.domain == "127.0.0.1" }
        XCTAssertTrue(normal.isEmpty, "the incognito cookie stays in its own store")
    }
}
