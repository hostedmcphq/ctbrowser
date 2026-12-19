import AVFoundation
import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Safe Browsing, text size, force zoom, picture-in-picture and Search for selected text
/// (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.12–§3.14).
@MainActor
final class PageSettingsTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private var saved: [String: Any] = [:]

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/page.html": .text("<title>Page</title><p id=p>kucing lucu</p><input id=f value='anjing besar'>", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
        saved = AppSettings.all
        AppSettings.set("search_engine", "duckduckgo")
    }

    override func tearDown() async throws {
        server.stop()
        for key in ["text_zoom", "force_zoom", "search_engine"] {
            if let value = saved[key] { AppSettings.set(key, value) }
        }
    }

    func testNewWebViewConfiguration() async throws {
        AppSettings.set("force_zoom", true)
        let browser = try await Harness.browser(rules: false)
        let first = try await Harness.load(browser, base + "/page.html")
        let zoomed = try XCTUnwrap(first.web)
        XCTAssertTrue(zoomed.configuration.preferences.isFraudulentWebsiteWarningEnabled)
        XCTAssertTrue(zoomed.configuration.allowsPictureInPictureMediaPlayback)
        XCTAssertTrue(zoomed.configuration.ignoresViewportScaleLimits)
        AppSettings.set("force_zoom", false)
        let second = try await Harness.load(browser, base + "/page.html")
        let plain = try XCTUnwrap(second.web)
        XCTAssertFalse(plain.configuration.ignoresViewportScaleLimits)
        XCTAssertTrue(plain.configuration.preferences.isFraudulentWebsiteWarningEnabled)
    }

    func testTextSizeAppliesToLiveTabs() async throws {
        AppSettings.set("text_zoom", 100)
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, base + "/page.html")
        let web = try XCTUnwrap(tab.web)
        XCTAssertEqual(web.pageZoom, 1, accuracy: 0.001)
        let loads = server.requested.count
        AppSettings.set("text_zoom", 150)
        try await waitUntil { abs(web.pageZoom - 1.5) < 0.001 }
        XCTAssertEqual(server.requested.count, loads, "no reload")
        // A web view made later starts at the setting.
        let next = try await Harness.load(browser, base + "/page.html")
        let later = try XCTUnwrap(next.web)
        XCTAssertEqual(later.pageZoom, 1.5, accuracy: 0.001)
    }

    /// Page sound plays with the Ring/Silent switch on silent. No background audio since App
    /// Review 2.5.4 (BackgroundRefreshTests.testOnlyFetchBackgroundMode).
    func testPlaybackAudioSession() {
        XCTAssertEqual(AVAudioSession.sharedInstance().category, .playback)
    }

    func testSearchSelection() async throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        vc.browser.open(base + "/page.html")
        let page = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { page.web?.title == "Page" }
        let web = try XCTUnwrap(page.web)
        _ = try await web.evaluateJavaScript("""
            (() => { const t = document.getElementById('p').firstChild, r = document.createRange();
              r.setStart(t, 0); r.setEnd(t, 6); getSelection().removeAllRanges(); getSelection().addRange(r); return 1; })()
            """)
        let count = vc.browser.store.tabs.count
        await vc.searchSelection()
        XCTAssertEqual(vc.browser.store.tabs.count, count + 1)
        let opened = try XCTUnwrap(vc.browser.active)
        XCTAssertFalse(opened === page)
        XCTAssertTrue(opened.url.contains("q=kucing"), opened.url)
        // Selected text inside a text field counts too.
        _ = try await web.evaluateJavaScript("(() => { const f = document.getElementById('f'); f.focus(); f.setSelectionRange(0, 6); return 1; })()")
        vc.browser.activate(page)
        await vc.searchSelection()
        XCTAssertTrue(vc.browser.active?.url.contains("q=anjing") == true, vc.browser.active?.url ?? "")
        // Nothing selected: no tab.
        _ = try await web.evaluateJavaScript("(() => { document.activeElement.blur(); getSelection().removeAllRanges(); return 1; })()")
        vc.browser.activate(page)
        let before = vc.browser.store.tabs.count
        await vc.searchSelection()
        XCTAssertEqual(vc.browser.store.tabs.count, before)
    }

    func testAccessibilitySection() throws {
        AppSettings.set("text_zoom", 100)
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        let settings = SettingsScreen(host: vc, group: "accessibility")
        settings.loadViewIfNeeded()
        XCTAssertEqual(Array(settings.titles.prefix(2)), [L("text_size"), L("force_enable_zoom")])
        XCTAssertEqual(settings.tile(L("text_size"))?.value, L("x_percent", 100))
        XCTAssertEqual(settings.tile(L("force_enable_zoom"))?.isOn, AppSettings.bool("force_zoom"))
    }
}
