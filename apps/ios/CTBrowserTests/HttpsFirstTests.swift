import WebKit
import XCTest
@testable import CTBrowser

/// HTTPS-first and Do Not Track (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.10, §3.11).
@MainActor
final class HttpsFirstTests: XCTestCase {
    private var plain: LocalServer!
    private var tls: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        plain = try LocalServer(routes: [
            "/page.html": .text("<title>Page</title>page", type: "text/html"),
            "/link.html": .text("<title>Link</title><a id=l href=\"/page.html\">next</a>", type: "text/html"),
        ])
        base = "http://localhost:\(plain.port)"
        tls = try LocalServer(routes: [
            "/r": .init(status: 302, headers: ["Location": base + "/page.html"]),
        ], tls: true)
    }

    override func tearDown() async throws {
        plain.stop()
        tls.stop()
        AppSettings.set("https_first", true)
        AppSettings.set("do_not_track", false)
    }

    func testUpgradeRules() async throws {
        let browser = try await Harness.browser(rules: false)
        let web = browser.webViews
        func up(_ s: String) -> String { web.upgrade(URL(string: s)!).absoluteString }
        XCTAssertEqual(up("http://example.com/a?b=1"), "https://example.com/a?b=1")
        for same in ["http://example.com:8080/", "http://192.168.1.1/", "http://printer.local/", "http://intranet/",
                     "http://a.test/", "http://router.home.arpa/", "http://[::1]/", "https://x.com/"] {
            XCTAssertEqual(up(same), same)
        }
        AppSettings.set("https_first", false)
        XCTAssertEqual(up("http://example.com/"), "http://example.com/")
    }

    func testHttpsTryFailsToWarningThenHttp() async throws {
        let browser = try await Harness.browser(rules: false)
        let tab = browser.newTab(incognito: false)
        let original = URL(string: base + "/page.html")!
        browser.loadTryingHttps(original: original, https: URL(string: "https://localhost:\(plain.port)/page.html")!, in: tab)
        try await waitUntil(20) { tab.error != nil }
        XCTAssertEqual(tab.error, .noHttps(url: original.absoluteString))
        XCTAssertNil(tab.httpsTry)
        browser.continueToHttp(tab)
        try await waitUntil(20) { tab.web?.title == "Page" }
        XCTAssertNil(tab.error)
        XCTAssertTrue(browser.webViews.httpAllowed.contains("localhost"))
    }

    func testHttpsTryRedirectingBackWarns() async throws {
        let browser = try await Harness.browser(rules: false)
        browser.webViews.allowCertificate(host: "localhost")
        let tab = browser.newTab(incognito: false)
        let original = URL(string: base + "/page.html")!
        browser.loadTryingHttps(original: original, https: URL(string: "https://localhost:\(tls.port)/r")!, in: tab)
        try await waitUntil(20) { tab.error != nil }
        XCTAssertEqual(tab.error, .noHttps(url: original.absoluteString))
        try await Task.sleep(for: .milliseconds(500))
        XCTAssertEqual(tls.requested, ["/r"], "no redirect loop")
    }

    func testWarningPageButtons() async throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let tab = try XCTUnwrap(vc.browser.active)
        let original = URL(string: base + "/page.html")!
        vc.browser.loadTryingHttps(original: original, https: URL(string: "https://localhost:\(plain.port)/page.html")!, in: tab)
        try await waitUntil(20) { tab.error != nil }
        XCTAssertEqual(vc.errorView.titleText, L("this_site_doesn_t_support_a_secure_connection"))
        XCTAssertEqual(vc.errorView.buttonTitles, [L("go_back"), L("continue_to_site")])
        vc.errorView.tapSecondary()
        try await waitUntil(20) { tab.web?.title == "Page" }
    }

    private func head(for path: String) -> String? {
        plain.requestHeads.last { $0.hasPrefix("GET \(path) ") }
    }

    func testDntOnTypedNotOnLinks() async throws {
        AppSettings.set("do_not_track", true)
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, base + "/link.html")
        XCTAssertTrue(head(for: "/link.html")?.contains("\r\nDNT: 1") == true, head(for: "/link.html") ?? "")
        _ = try await tab.web?.evaluateJavaScript("document.getElementById('l').click()")
        try await waitUntil(15) { tab.web?.title == "Page" }
        XCTAssertFalse(head(for: "/page.html")?.contains("DNT") ?? true)
        AppSettings.set("do_not_track", false)
        browser.open(base + "/link.html?again", in: tab)
        try await waitUntil(15) { self.head(for: "/link.html?again") != nil }
        XCTAssertFalse(head(for: "/link.html?again")?.contains("DNT") ?? true)
    }

    func testPrivacyRowsOrder() {
        AppSettings.set("secure_dns", "cloudflare")  // the default; other tests' tearDown turns it off
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let settings = SettingsScreen(host: vc, group: "privacy")
        settings.loadViewIfNeeded()
        XCTAssertEqual(settings.titles, [
            L("clear_browsing_data"), L("clear_data_on_exit"), L("site_settings"), L("always_use_secure_connections"), L("secure_dns"), L("only_secure_dns"), L("send_do_not_track"), L("ask_sites_not_to_sell_my_data"),
            L("block_webrtc"), L("lock_incognito_tabs"),
        ])
        settings.tile(L("send_do_not_track"))?.onSwitch?(true)
        XCTAssertTrue(AppSettings.bool("do_not_track"))
    }
}
