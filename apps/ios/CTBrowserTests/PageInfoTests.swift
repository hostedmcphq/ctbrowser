import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// The page info sheet (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.7).
@MainActor
final class PageInfoTests: XCTestCase {
    private var plain: LocalServer!
    private var tls: LocalServer!
    private var window: UIWindow?

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        let page = LocalServer.Response.text("<title>Page</title>page", type: "text/html")
        plain = try LocalServer(routes: [
            "/page.html": page,
            "/cookies.html": .text("<title>Cookies</title><script>document.cookie='a=1; path=/'; document.cookie='b=2; path=/'</script>",
                                   type: "text/html"),
        ])
        tls = try LocalServer(routes: ["/page.html": page], tls: true)
    }

    override func tearDown() async throws {
        window?.isHidden = true
        window = nil
        plain.stop()
        tls.stop()
    }

    private func screen() -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return vc
    }

    private func loaded(_ vc: BrowserViewController, _ url: String) async throws -> Tab {
        vc.browser.open(url)
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.url?.absoluteString == url && tab.web?.isLoading == false && tab.error == nil }
        return tab
    }

    private func info(_ vc: BrowserViewController, _ tab: Tab) -> PageInfoScreen {
        let info = PageInfoScreen(host: vc, tab: tab)
        info.loadViewIfNeeded()
        return info
    }

    func testHttpPageInfo() async throws {
        let vc = screen()
        let tab = try await loaded(vc, "http://localhost:\(plain.port)/page.html")
        let screen = info(vc, tab)
        XCTAssertEqual(screen.titles.first, L("connection_is_not_secure"))
        XCTAssertTrue(screen.titles.contains(L("cookies_and_site_data")))
        XCTAssertTrue(screen.titles.contains(L("block_ads_on_this_site")))
        XCTAssertFalse(screen.titles.contains(L("issued_to")), "no certificate rows for http")
    }

    func testCookieCountAndClear() async throws {
        let vc = screen()
        let tab = try await loaded(vc, "http://localhost:\(plain.port)/cookies.html")
        let screen = info(vc, tab)
        let count = await screen.cookieCount()
        XCTAssertEqual(count, 2)
        await screen.clearSiteData()
        let after = await screen.cookieCount()
        XCTAssertEqual(after, 0)
        try await waitUntil(5) { screen.tile(L("cookies_and_site_data"))?.value == LP("cookies_count", 0) }
    }

    /// Clear empties this origin's storage only (Android `WebStorage.deleteOrigin`), not every
    /// origin WebKit files under the same registrable domain: here another port of localhost.
    func testClearKeepsOtherOriginsStorage() async throws {
        let other = try LocalServer(routes: ["/page.html": .text("<title>Other</title>other", type: "text/html")])
        defer { other.stop() }
        let vc = screen()
        let tab = try await loaded(vc, "http://localhost:\(plain.port)/page.html")
        let second = vc.browser.newTab(url: "http://localhost:\(other.port)/page.html", incognito: false)
        try await waitUntil(20) { second.web?.title == "Other" && second.web?.isLoading == false }
        _ = try await XCTUnwrap(second.web).evaluateJavaScript("localStorage.setItem('k', 'other'); 1")
        vc.browser.activate(tab)
        let web = try XCTUnwrap(tab.web)
        _ = try await web.evaluateJavaScript("localStorage.setItem('k', 'page'); 1")
        await info(vc, tab).clearSiteData()
        try await waitUntil(10) { !web.isLoading }
        let mine = try await web.evaluateJavaScript("String(localStorage.getItem('k'))") as? String
        XCTAssertEqual(mine, "null")
        let otherWeb = try XCTUnwrap(second.web)
        otherWeb.reload()
        try await Task.sleep(for: .milliseconds(100))
        try await waitUntil(10) { !otherWeb.isLoading }
        let theirs = try await otherWeb.evaluateJavaScript("String(localStorage.getItem('k'))") as? String
        XCTAssertEqual(theirs, "other")
    }

    func testBypassedCertificateShowsDetails() async throws {
        let vc = screen()
        vc.browser.webViews.allowCertificate(host: "localhost")
        let tab = try await loaded(vc, "https://localhost:\(tls.port)/page.html")
        XCTAssertTrue(tab.certificateBypassed)
        let screen = info(vc, tab)
        XCTAssertEqual(screen.titles.first, L("certificate_not_valid"))
        XCTAssertNil(screen.tile(L("issued_to")), "the certificate waits on the second level")
        let connection = screen.connectionScreen()
        connection.loadViewIfNeeded()
        XCTAssertEqual(connection.tile(L("issued_to"))?.subtitle, "localhost")
        XCTAssertNotNil(connection.tile(L("valid_until"))?.subtitle, "iOS 18 and later")
        // On screen too, not only in the rows (a value without a tap action was never drawn).
        XCTAssertTrue(try shown(connection, row: L("issued_to")).contains("localhost"))
    }

    /// Two levels (owner, 7 December 2026: the sheet opens small): the connection and the blocked
    /// split are one row each in the summary and open their details in the same sheet.
    func testSummaryOpensDetailsOnASecondLevel() async throws {
        let vc = screen()
        let tab = try await loaded(vc, "http://localhost:\(plain.port)/page.html")
        let screen = PageInfoScreen(host: vc, tab: tab)
        let nav = UINavigationController(rootViewController: screen)
        screen.loadViewIfNeeded()
        XCTAssertFalse(screen.titles.contains(L("this_site_does_not_use_encryption")), "the explanation waits on the second level")
        screen.tap(try XCTUnwrap(screen.titles.firstIndex(of: L("connection_is_not_secure"))))
        let connection = try XCTUnwrap(nav.topViewController as? ListScreen)
        connection.loadViewIfNeeded()
        XCTAssertEqual(connection.title, L("connection_is_not_secure"))
        XCTAssertTrue(connection.titles.contains(L("this_site_does_not_use_encryption")))
        nav.popViewController(animated: false)
        XCTAssertEqual(screen.tile(L("block_ads_on_this_site"))?.value, "0", "the page's count beside the switch")
        screen.tap(try XCTUnwrap(screen.titles.firstIndex(of: L("block_ads_on_this_site"))))
        let blocked = try XCTUnwrap(nav.topViewController as? ListScreen)
        blocked.loadViewIfNeeded()
        XCTAssertEqual(blocked.title, L("ad_blocking"))
        XCTAssertNotNil(blocked.tile(L("ad_blocking_settings")))
    }

    /// The texts drawn in the row titled `title`.
    private func shown(_ screen: ListScreen, row title: String) throws -> [String] {
        func labels(_ view: UIView) -> [String] { (((view as? UILabel)?.text).map { [$0] } ?? []) + view.subviews.flatMap(labels) }
        screen.view.frame = CGRect(x: 0, y: 0, width: 402, height: 2000)
        screen.view.layoutIfNeeded()
        let list = try XCTUnwrap(screen.view.subviews.compactMap { $0 as? UICollectionView }.first)
        list.layoutIfNeeded()
        let cell = try XCTUnwrap(list.visibleCells.first { labels($0).contains(title) }, title)
        return labels(cell)
    }

    func testConnectionIconOpensInfo() async throws {
        let vc = screen()
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = vc.navigationController
        window.makeKeyAndVisible()
        self.window = window
        _ = try await loaded(vc, "http://localhost:\(plain.port)/page.html")
        XCTAssertEqual(vc.topBar.connectionButton.accessibilityLabel, L("not_secure_site_information"))
        vc.topBar.connectionButton.sendActions(for: .touchUpInside)
        try await waitUntil(5) {
            (vc.navigationController?.presentedViewController as? UINavigationController)?.viewControllers.first is PageInfoScreen
        }
        vc.navigationController?.dismiss(animated: false)
    }
}
