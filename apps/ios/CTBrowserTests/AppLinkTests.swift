import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Links from other apps, the default browser card and links to other apps
/// (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.10).
@MainActor
final class AppLinkTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private var opened: [URL] = []
    private var opens = true

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        let page = #"""
            <a id="tel" href="tel:+62123">call</a><a id="next" href="/next.html">next</a>
            """#
        server = try LocalServer(routes: [
            "/page.html": .text(page, type: "text/html"),
            "/next.html": .text("<title>next</title>next", type: "text/html"),
            "/jump.html": .text("<script>location.href='sms:+62123'</script>", type: "text/html"),
            "/frame.html": .text(#"<iframe src="itms-apps://apps.apple.com/app/id1"></iframe>"#, type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
        opened = []
        opens = true
        ExternalApps.opener = { [weak self] url in
            self?.opened.append(url)
            return self?.opens ?? false
        }
    }

    override func tearDown() async throws {
        server.stop()
        ExternalApps.opener = nil
        DefaultBrowser.override = nil
    }

    private func screen() -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return vc
    }

    private func load(_ vc: BrowserViewController, _ path: String) async throws -> Tab {
        let tab = vc.browser.newTab(url: base + path, incognito: false)
        try await waitUntil(15) { tab.web != nil }
        try await waitLoaded(try XCTUnwrap(tab.web))
        return tab
    }

    func testParse() throws {
        func parse(_ s: String) -> AppLink? { AppLink.parse(try! XCTUnwrap(URL(string: s))) }
        XCTAssertEqual(parse("https://example.com/a?b=1"), .open(URL(string: "https://example.com/a?b=1")!))
        XCTAssertEqual(parse("http://example.com"), .open(URL(string: "http://example.com")!))
        XCTAssertEqual(parse("ctbrowser://new-tab"), .newTab)
        XCTAssertEqual(parse("ctbrowser://incognito"), .incognito)
        XCTAssertEqual(parse("ctbrowser://search"), .search)
        XCTAssertEqual(parse("CTBROWSER://Voice"), .voice)
        XCTAssertEqual(parse("ctbrowser://qr"), .qr)
        XCTAssertNil(parse("ctbrowser://unknown"))
        XCTAssertNil(parse("https://"), "no host")
        XCTAssertNil(parse("tel:+62123"))
        XCTAssertNil(parse("javascript:alert(1)"))
    }

    func testIncomingHttpOpensNewTab() throws {
        let vc = screen()
        let start = vc.browser.store.tabs.count
        let secret = vc.browser.newTab(url: "", incognito: true)
        XCTAssertTrue(vc.browser.active === secret)
        let url = try XCTUnwrap(URL(string: base + "/next.html"))
        vc.handle(.open(url))
        let tab = try XCTUnwrap(vc.browser.active)
        XCTAssertFalse(tab.incognito, "a link from another app opens in a normal tab")
        XCTAssertEqual(tab.url, url.absoluteString)
        XCTAssertEqual(vc.browser.store.tabs.count, start + 2)

        // Held while the welcome screen or the incognito lock is up, then run in order.
        vc.holdsLinks = true
        SceneDelegate.route([url, URL(string: "ctbrowser://nothing")!, URL(string: "ctbrowser://incognito")!], to: vc)
        XCTAssertEqual(vc.browser.store.tabs.count, start + 2)
        XCTAssertEqual(vc.heldLinks, [.open(url), .incognito])
        vc.holdsLinks = false
        XCTAssertTrue(vc.heldLinks.isEmpty)
        XCTAssertEqual(vc.browser.store.tabs.count, start + 4)
        XCTAssertTrue(vc.browser.active?.incognito == true)
    }

    func testSearchLinkFocusesField() throws {
        let vc = screen()
        let start = vc.browser.store.tabs.count
        let page = vc.browser.newTab(url: base + "/next.html", incognito: false)
        page.showsNewTabPage = false
        vc.handle(.search)
        let fresh = try XCTUnwrap(vc.browser.active)
        XCTAssertFalse(fresh === page)
        XCTAssertTrue(fresh.isNewTabPage)
        XCTAssertTrue(vc.topBar.isEditing)
        vc.topBar.endEditing()
        // A new tab page in view is used as it is.
        vc.handle(.search)
        XCTAssertTrue(vc.browser.active === fresh)
        XCTAssertTrue(vc.topBar.isEditing)
        vc.topBar.endEditing()

        vc.handle(.newTab)
        XCTAssertEqual(vc.browser.store.tabs.count, start + 3)
        XCTAssertTrue(vc.topBar.isEditing)
        vc.handle(.incognito)
        XCTAssertTrue(vc.browser.active?.incognito == true)
        // No camera: Scan QR code becomes Search.
        QrScanner.override = false
        defer { QrScanner.override = nil }
        let count = vc.browser.store.tabs.count
        vc.handle(.qr)
        XCTAssertEqual(vc.browser.store.tabs.count, count + 1)
        XCTAssertFalse(vc.browser.active?.incognito ?? true)
        XCTAssertTrue(vc.topBar.isEditing)
    }

    func testTappedTelOpensSystem() async throws {
        let vc = screen()
        let tab = try await load(vc, "/page.html")
        _ = try await tab.web?.evaluateJavaScript("document.getElementById('tel').click()")
        try await waitUntil(5) { !self.opened.isEmpty }
        XCTAssertEqual(opened, [URL(string: "tel:+62123")!])
        XCTAssertNil(vc.snackText, "a tap is the person's own choice: no question")
        XCTAssertEqual(tab.web?.url?.path(), "/page.html", "the page stays")

        // No app for it: say so.
        opens = false
        _ = try await tab.web?.evaluateJavaScript("document.getElementById('tel').click()")
        try await waitUntil(5) { vc.snackText != nil }
        XCTAssertEqual(vc.snackText, L("no_app_can_open_this_link"))

        // A scanned QR code with a phone number opens the same way.
        opens = true
        vc.handleScan("tel:+62999")
        try await waitUntil(5) { self.opened.last == URL(string: "tel:+62999") }
    }

    func testUntappedSchemeAsks() async throws {
        let vc = screen()
        let tab = try await load(vc, "/jump.html")
        try await waitUntil(5) { vc.snackText != nil }
        XCTAssertEqual(vc.snackText, L("this_page_wants_to_open_an_app"))
        XCTAssertTrue(opened.isEmpty, "nothing opens without the person")
        XCTAssertEqual(tab.web?.url?.path(), "/jump.html")
        XCTAssertEqual(vc.snackButton.configuration?.title, L("open"))
        vc.snackButton.sendActions(for: .touchUpInside)
        try await waitUntil(5) { !self.opened.isEmpty }
        XCTAssertEqual(opened, [URL(string: "sms:+62123")!])

        // A frame that tries an app on its own is dropped without a word.
        vc.snack.isHidden = true
        _ = try await load(vc, "/frame.html")
        try await Task.sleep(for: .milliseconds(500))
        XCTAssertNil(vc.snackText)
        XCTAssertEqual(opened.count, 1)
    }

    func testHttpsStaysInBrowser() async throws {
        for (address, external) in [
            ("https://apps.apple.com/app/id1", false), ("http://example.com", false), ("about:blank", false),
            ("data:text/html,hi", false), ("blob:https://a.example/1", false), ("file:///tmp/a.html", false),
            ("tel:1", true), ("mailto:a@b.c", true), ("sms:1", true), ("facetime:a@b.c", true), ("maps:?q=x", true),
            ("itms-apps://apps.apple.com/app/id1", true), ("whatsapp://send", true),
        ] {
            XCTAssertEqual(TabWebViews.isExternal(try XCTUnwrap(URL(string: address))), external, address)
        }
        let vc = screen()
        let tab = try await load(vc, "/page.html")
        _ = try await tab.web?.evaluateJavaScript("document.getElementById('next').click()")
        try await waitUntil(15) { tab.web?.url?.path() == "/next.html" }
        XCTAssertTrue(opened.isEmpty)
    }

    func testDefaultBrowserCard() async throws {
        let vc = screen()
        DefaultBrowser.override = false
        let settings = SettingsScreen(host: vc)
        settings.loadViewIfNeeded()
        XCTAssertEqual(settings.titles.first, L("make_ctbrowser_your_default"))
        XCTAssertEqual(settings.titles.dropFirst().first, L("ad_blocking"))
        let card = try XCTUnwrap(settings.tile(L("make_ctbrowser_your_default")))
        XCTAssertEqual(card.subtitle, L("links_from_other_apps_open_here"))
        card.onTap?()
        try await waitUntil(5) { !self.opened.isEmpty }
        XCTAssertEqual(opened, [URL(string: UIApplication.openSettingsURLString)!])

        DefaultBrowser.override = true
        let again = SettingsScreen(host: vc)
        again.loadViewIfNeeded()
        XCTAssertEqual(again.titles.first, L("ad_blocking"))
    }

    func testUrlTypesInInfoPlist() throws {
        let types = try XCTUnwrap(Bundle.main.object(forInfoDictionaryKey: "CFBundleURLTypes") as? [[String: Any]])
        let schemes = Set(types.flatMap { $0["CFBundleURLSchemes"] as? [String] ?? [] })
        XCTAssertEqual(schemes, ["http", "https", "ctbrowser"])
    }
}
