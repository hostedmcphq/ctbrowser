import WebKit
import XCTest
@testable import CTBrowser

/// Images: Always / Only on Wi-Fi / Never, and the site's own choice (docs/decisions/2026-12-07-setelan-via.md §5.5).
@MainActor
final class ImagesTests: XCTestCase {
    private static let png = Data(base64Encoded: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=")!
    private var server: LocalServer!
    private var base = ""
    private var saved: Any?

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        saved = AppSettings.all["images"]
        let dataPng = "data:image/png;base64," + Self.png.base64EncodedString()
        server = try LocalServer(routes: [
            "/page.html": .init(type: "text/html", body: Data("""
                <title>I</title><img id="net" src="/pic.png"><img id="data" src="\(dataPng)">
                """.utf8)),
            "/pic.png": .init(type: "image/png", body: Self.png),
            "/later.png": .init(type: "image/png", body: Self.png),
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        if let saved { AppSettings.set("images", saved) }
        _ = try? CtCore.call("sites.resetSiteSettings", ["url_or_host": base])
        server.stop()
    }

    /// The page, opened in a browser whose network is `expensive` (metered or Low Data Mode).
    private func open(expensive: Bool = false) async throws -> (Browser, WKWebView) {
        let browser = try await Harness.browser(rules: false)
        browser.webViews.expensive = { expensive }
        await browser.webViews.imageListReady?.value
        let tab = try await Harness.load(browser, base + "/page.html")
        try await Task.sleep(for: .milliseconds(400))
        return (browser, try XCTUnwrap(tab.web))
    }

    private var picAsked: Bool { server.requested.contains("/pic.png") }

    private func site(_ state: String) throws {
        _ = try CtCore.call("sites.setSitePermission", ["url_or_host": base, "permission": "Images", "state": state])
    }

    func testNeverLoadsNoNetworkImageButDataImagesShow() async throws {
        AppSettings.set("images", "never")
        let (_, web) = try await open()
        XCTAssertFalse(picAsked)
        let width = try await web.callAsyncJavaScript("return document.getElementById('data').naturalWidth", contentWorld: .page)
        XCTAssertEqual(width as? Int, 1, "a data: image uses no network")
    }

    func testAlwaysLoadsImages() async throws {
        AppSettings.set("images", "always")
        _ = try await open(expensive: true)
        XCTAssertTrue(picAsked)
    }

    func testSiteAllowWinsOverNever() async throws {
        AppSettings.set("images", "never")
        try site("Allow")
        _ = try await open()
        XCTAssertTrue(picAsked)
    }

    func testSiteBlockWinsOverAlways() async throws {
        AppSettings.set("images", "always")
        try site("Block")
        _ = try await open()
        XCTAssertFalse(picAsked)
    }

    func testOnlyOnWifiBlocksOnAnExpensiveNetwork() async throws {
        AppSettings.set("images", "wifi")
        _ = try await open(expensive: true)
        XCTAssertFalse(picAsked)
    }

    func testOnlyOnWifiLoadsOnAFreeNetwork() async throws {
        AppSettings.set("images", "wifi")
        _ = try await open(expensive: false)
        XCTAssertTrue(picAsked)
    }

    /// The network changes: the next images follow, and the open page does not load again.
    func testNetworkChangeAppliesToTheNextImages() async throws {
        AppSettings.set("images", "wifi")
        var expensive = true
        let (browser, web) = try await open(expensive: true)
        browser.webViews.expensive = { expensive }
        XCTAssertFalse(picAsked)
        expensive = false
        browser.webViews.refreshRules()
        _ = try await web.callAsyncJavaScript("document.body.appendChild(Object.assign(new Image(), {src: '/later.png'}))",
                                              contentWorld: .page)
        try await waitUntil { self.server.requested.contains("/later.png") }
        XCTAssertEqual(server.requested.filter { $0 == "/page.html" }.count, 1, "no reload")
    }

    func testSiteSettingsShowImages() throws {
        AppSettings.set("images", "wifi")
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let all = SiteSettingsScreen(host: vc)
        all.loadViewIfNeeded()
        XCTAssertEqual(all.tile(L("images"))?.value, L("only_on_wi_fi"))
        let one = SiteDetailScreen(host: vc, site: base)
        one.loadViewIfNeeded()
        XCTAssertEqual(one.tile(L("images"))?.value, L("only_on_wi_fi_default"))
        try site("Block")
        one.reload()
        XCTAssertEqual(one.tile(L("images"))?.value, L("blocked"))
    }
}
