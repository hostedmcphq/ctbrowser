import WebKit
import XCTest
@testable import CTBrowser

/// New windows: pop-up ads are dropped, other windows open as child tabs (docs/09 §2.5, §3.7).
@MainActor
final class PopupTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        // Only host-anchored rules block pages: the ad lives on 127.0.0.1, the opener on localhost.
        try Harness.useList("||127.0.0.1^\n")
        let page = #"""
            <a id="ad" target="_blank">ad</a><a id="ok" href="/child.html" target="_blank">ok</a>
            <script>document.getElementById('ad').href='http://127.0.0.1:'+location.port+'/bi-popup-ad.html'</script>
            """#
        server = try LocalServer(routes: [
            "/page.html": .text(page, type: "text/html"),
            "/child.html": .text("<title>child</title>child", type: "text/html"),
            "/bi-popup-ad.html": .text("ad", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        server.stop()
    }

    func testAdPopupMakesNoTab() async throws {
        let browser = try await Harness.browser(rules: false)
        let opener = try await Harness.load(browser, base + "/page.html")
        _ = try await opener.web?.evaluateJavaScript("document.getElementById('ad').click()")
        try await Task.sleep(for: .seconds(1))
        XCTAssertEqual(browser.store.tabs.count, 1)
        XCTAssertFalse(server.requested.contains("/bi-popup-ad.html"), "\(server.requested)")
    }

    func testWindowOpenMakesChildTab() async throws {
        let browser = try await Harness.browser(rules: false)
        let opener = try await Harness.load(browser, base + "/page.html")
        _ = try await opener.web?.evaluateJavaScript("document.getElementById('ok').click()")
        try await waitUntil { browser.store.tabs.count == 2 }
        let child = try XCTUnwrap(browser.store.tabs.last)
        XCTAssertEqual(child.parentId, opener.id)
        XCTAssertTrue(browser.store.active === child)
        let web = try XCTUnwrap(child.web)
        try await waitLoaded(web)
        XCTAssertEqual(web.url?.path(), "/child.html")
        XCTAssertFalse(web.configuration.userContentController === opener.web?.configuration.userContentController,
                       "each tab needs its own controller for the site switch and the shield count")
    }
}
