import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// The toolbar hides while the page scrolls (docs/decisions/2026-12-07-setelan-via.md §5.6).
@MainActor
final class ToolbarHideTests: XCTestCase {
    private var window: UIWindow?
    private var server: LocalServer!
    private var base = ""
    private var saved: [String: Any] = [:]

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        saved = AppSettings.all
        AppSettings.set("address_bar_bottom", false)
        AppSettings.set("hide_toolbar_on_scroll", true)
        server = try LocalServer(routes: [
            "/long.html": .init(type: "text/html", body: Data("""
                <meta name="viewport" content="width=device-width"><title>L</title><div style="height:6000px">long</div>
                """.utf8)),
            "/short.html": .init(type: "text/html", body: Data("<meta name=\"viewport\" content=\"width=device-width\"><title>S</title>short".utf8)),
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        for key in ["address_bar_bottom", "hide_toolbar_on_scroll"] { if let v = saved[key] { AppSettings.set(key, v) } }
        window?.rootViewController?.dismiss(animated: false)
        window?.isHidden = true
        window = nil
        server.stop()
    }

    /// The browser on screen with `path` loaded and, for the long page, scrolled away from the top.
    private func screen(_ path: String = "/long.html") async throws -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.voiceOverRunning = { false }
        let nav = AppNavigationController(rootViewController: vc)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        self.window = window
        let tab = try await Harness.load(vc.browser, base + path)
        vc.browser.activate(tab)
        vc.view.layoutIfNeeded()
        try await Task.sleep(for: .milliseconds(300))
        let web = try XCTUnwrap(tab.web)
        if path == "/long.html" { web.scrollView.contentOffset = CGPoint(x: 0, y: 800) }
        return vc
    }

    func testThresholdThenTheBarGoesWithThePage() {
        var m = BarVisibility.Motion()
        for dy in [3.0, 4.0] { m = BarVisibility.step(m, dy, height: 52) }
        XCTAssertEqual(m.offset, 0, "less than 8 pt keeps the bar")
        for dy in [4.0, 4.0] { m = BarVisibility.step(m, dy, height: 52) }
        XCTAssertEqual(m.offset, 7)
        m = BarVisibility.step(m, 200, height: 52)
        XCTAssertEqual(m.offset, 52)
        m = BarVisibility.step(m, -20, height: 52)
        XCTAssertEqual(m.offset, 32)
        XCTAssertEqual(BarVisibility.settle(30, height: 52), 52)
        XCTAssertEqual(BarVisibility.settle(20, height: 52), 0)
    }

    func testScrollingDownHidesAndUpShows() async throws {
        let vc = try await screen()
        let shownTop = vc.content.frame.minY
        vc.pageScrolled(by: 300)
        vc.barHider.settle()
        XCTAssertTrue(vc.barHider.hidden)
        XCTAssertLessThan(vc.content.frame.minY, shownTop, "the page takes the bar's room")
        XCTAssertEqual(vc.topBar.alpha, 0, accuracy: 0.01)
        vc.pageScrolled(by: -300)
        vc.barHider.settle()
        XCTAssertFalse(vc.barHider.hidden)
        XCTAssertEqual(vc.content.frame.minY, shownTop, accuracy: 0.5)
        XCTAssertEqual(vc.topBar.alpha, 1, accuracy: 0.01)
    }

    func testBottomBarHidesDownward() async throws {
        AppSettings.set("address_bar_bottom", true)
        let vc = try await screen()
        let shownBottom = vc.content.frame.maxY
        vc.pageScrolled(by: 300)
        vc.barHider.settle()
        XCTAssertTrue(vc.barHider.hidden)
        XCTAssertGreaterThan(vc.content.frame.maxY, shownBottom)
    }

    func testTheBarStaysAtTheTopOfThePage() async throws {
        let vc = try await screen()
        try XCTUnwrap(vc.browser.active?.web).scrollView.contentOffset = .zero
        vc.pageScrolled(by: 300)
        XCTAssertFalse(vc.barHider.hidden)
    }

    func testTheBarStaysOnAShortPage() async throws {
        let vc = try await screen("/short.html")
        vc.pageScrolled(by: 300)
        XCTAssertFalse(vc.barHider.hidden)
    }

    func testTheBarStaysWithVoiceOver() async throws {
        let vc = try await screen()
        vc.voiceOverRunning = { true }
        vc.pageScrolled(by: 300)
        XCTAssertFalse(vc.barHider.hidden)
    }

    func testTheBarStaysOnAnErrorPage() async throws {
        let vc = try await screen()
        vc.browser.active?.error = .network(url: base + "/long.html", code: -1009, lookup: false, domain: NSURLErrorDomain)
        vc.pageScrolled(by: 300)
        XCTAssertFalse(vc.barHider.hidden)
    }

    func testSwitchedOffTheBarStays() async throws {
        AppSettings.set("hide_toolbar_on_scroll", false)
        let vc = try await screen()
        vc.pageScrolled(by: 300)
        XCTAssertFalse(vc.barHider.hidden)
    }

    func testSettingsRowFollowsAddressBar() {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let settings = SettingsScreen(host: vc, group: "appearance")
        settings.loadViewIfNeeded()
        let titles = settings.titles
        let bar = try? XCTUnwrap(titles.firstIndex(of: L("address_bar")))
        XCTAssertEqual(bar.map { titles[$0 + 1] }, L("hide_toolbar_when_scrolling"))
    }
}
