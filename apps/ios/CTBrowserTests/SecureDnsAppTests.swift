import WebKit
import XCTest
@testable import CTBrowser

/// Secure DNS in the app: stores, settings, the app's own requests, a listener iOS closed
/// (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.15).
@MainActor
final class SecureDnsAppTests: XCTestCase {
    private var server: LocalServer!
    private let dns = SecureDns.shared

    override func setUp() async throws {
        try TestCore.start()
        server = try LocalServer(routes: ["/page.html": .text("<title>Page</title>page", type: "text/html")])
    }

    override func tearDown() async throws {
        server.stop()
        AppSettings.set("secure_dns_strict", false)
        AppSettings.set("secure_dns", "off")
        dns.apply(choice: "off", strict: false)
        dns.makeResolver = { DohClient(urls: $0) }
    }

    private func turnOn(_ map: [String: [String]]) async throws -> FakeResolver {
        let fake = FakeResolver(map)
        dns.makeResolver = { _ in fake }
        dns.apply(choice: "cloudflare", strict: false)
        try await waitUntil(10) { self.dns.ready && self.dns.active }
        return fake
    }

    /// Review finding 5: a background refresh turns Secure DNS on before it downloads, though no
    /// page has started.
    func testBackgroundRefreshUsesSecureDns() async throws {
        let fake = FakeResolver([:])
        dns.makeResolver = { _ in fake }
        AppSettings.set("secure_dns", "cloudflare")
        try await waitUntil(10) { self.dns.ready && self.dns.active }
        // Stored on, not running: a launch in the background shows no page that would start it.
        dns.apply(choice: "off", strict: false)
        XCTAssertFalse(dns.active)
        await FilterRefresh.networkReady()
        XCTAssertTrue(dns.ready)
        XCTAssertTrue(dns.active)
        XCTAssertEqual(dns.appSession.configuration.proxyConfigurations.count, 1)
    }

    func testOffLeavesStoresDirect() {
        dns.apply(choice: "off", strict: false)
        XCTAssertFalse(dns.active)
        XCTAssertTrue(WKWebsiteDataStore.default().proxyConfigurations.isEmpty)
        XCTAssertTrue(dns.appSession.configuration.proxyConfigurations.isEmpty)
    }

    func testOnConfiguresBothStoresAndAppSession() async throws {
        let browser = try await Harness.browser(rules: false)
        browser.newTab(incognito: true)
        _ = browser.webViews.make(for: try XCTUnwrap(browser.active))
        _ = try await turnOn([:])
        XCTAssertEqual(WKWebsiteDataStore.default().proxyConfigurations.count, 1)
        XCTAssertEqual(try XCTUnwrap(browser.webViews.incognitoStore).proxyConfigurations.count, 1)
        XCTAssertEqual(dns.appSession.configuration.proxyConfigurations.count, 1)
        dns.apply(choice: "off", strict: false)
        XCTAssertTrue(WKWebsiteDataStore.default().proxyConfigurations.isEmpty)
        XCTAssertTrue(try XCTUnwrap(browser.webViews.incognitoStore).proxyConfigurations.isEmpty)
    }

    func testBrowserPageThroughSecureDns() async throws {
        let fake = try await turnOn(["ct-dns.example": ["127.0.0.1"]])
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, "http://ct-dns.example:\(server.port)/page.html")
        XCTAssertEqual(tab.web?.title, "Page")
        XCTAssertTrue(fake.calls.contains { $0.host == "ct-dns.example" && !$0.incognito })
    }

    func testIncognitoLooksUpAsIncognitoAndForgets() async throws {
        let fake = try await turnOn(["ct-dns.example": ["127.0.0.1"]])
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, "http://ct-dns.example:\(server.port)/page.html", incognito: true)
        XCTAssertEqual(tab.web?.title, "Page")
        XCTAssertTrue(fake.calls.contains { $0.host == "ct-dns.example" && $0.incognito })
        browser.close(tab)
        XCTAssertEqual(fake.cleared, 1, "the last incognito tab closed")
    }

    func testRestartAfterListenerDies() async throws {
        _ = try await turnOn(["ct-dns.example": ["127.0.0.1"]])
        dns.proxy?.stop()
        XCTAssertEqual(dns.proxy?.isRunning, false)
        dns.restartIfNeeded()
        try await waitUntil(10) { self.dns.ready && self.dns.proxy?.isRunning == true }
        XCTAssertEqual(WKWebsiteDataStore.default().proxyConfigurations.count, 1)
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, "http://ct-dns.example:\(server.port)/page.html")
        XCTAssertEqual(tab.web?.title, "Page")
    }

    /// Settings › Privacy and security (docs/decisions/2026-12-07-settings-kategori.md).
    private func privacyRows(_ settings: SettingsScreen) -> [String] { settings.titles }

    func testSettingsPrivacyRows() {
        AppSettings.set("secure_dns", "off")  // on by default since 17 December 2026
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let settings = SettingsScreen(host: vc, group: "privacy")
        settings.loadViewIfNeeded()
        XCTAssertEqual(privacyRows(settings), [L("clear_browsing_data"), L("clear_data_on_exit"), L("site_settings"), L("always_use_secure_connections"),
                                               L("secure_dns"), L("send_do_not_track"),
                                               L("ask_sites_not_to_sell_my_data"), L("block_webrtc"), L("lock_incognito_tabs")])
        XCTAssertEqual(settings.tile(L("secure_dns"))?.value, L("off"))
        AppSettings.set("secure_dns", "cloudflare")
        settings.reload()
        XCTAssertEqual(privacyRows(settings), [L("clear_browsing_data"), L("clear_data_on_exit"), L("site_settings"), L("always_use_secure_connections"),
                                               L("secure_dns"), L("only_secure_dns"), L("send_do_not_track"),
                                               L("ask_sites_not_to_sell_my_data"), L("block_webrtc"), L("lock_incognito_tabs")])
        XCTAssertEqual(settings.tile(L("secure_dns"))?.value, "Cloudflare")
    }

    func testCustomAddressRejected() {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let settings = SettingsScreen(host: vc, group: "privacy")
        settings.loadViewIfNeeded()
        XCTAssertFalse(settings.setCustomDns("http://x"))
        XCTAssertEqual(AppSettings.string("secure_dns"), "off")
        XCTAssertEqual(settings.snackText, L("secure_dns_address_must_start"))
        XCTAssertTrue(settings.setCustomDns("https://dns.example/q"))
        XCTAssertEqual(AppSettings.string("secure_dns"), "https://dns.example/q")
        XCTAssertEqual(settings.tile(L("secure_dns"))?.value, "dns.example")
    }
}
