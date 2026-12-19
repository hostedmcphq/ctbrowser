import WebKit
import XCTest
@testable import CTBrowser

/// Host and generic cosmetic filtering in the spike browser (docs/decisions/2026-12-04-minggu22-ios-spike.md §4.3).
@MainActor
final class CosmeticsTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        let page = """
            <div class="ct-host-ad">h</div><div class="ct-ip-ad">i</div><div class="ct-generic-ad">g</div>
            <div class="ct-proc-ad">Sponsored</div><div class="ct-proc-news">News</div>
            """
        server = try LocalServer(routes: [
            "/list.txt": .text("[Adblock Plus 2.0]\n! test\nlocalhost##.ct-host-ad\nlocalhost##div:has-text(Sponsored)\n127.0.0.1##.ct-ip-ad\n##.ct-generic-ad\n"),
            "/page.html": .text(page, type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
        let updated = try await FilterUpdater().fetch(
            id: "easylist", url: URL(string: base + "/list.txt")!, etag: nil, lastModified: nil)
        XCTAssertTrue(updated)
        _ = try CtCore.call("filters.rebuildEngine")
    }

    override func tearDown() async throws {
        server.stop()
    }

    private func display(_ web: WKWebView, _ selector: String) async throws -> String? {
        try await web.evaluateJavaScript("getComputedStyle(document.querySelector('\(selector)')).display") as? String
    }

    private func browse(_ address: String) async throws -> BrowserViewController {
        let browser = BrowserViewController(autoUpdate: false)
        browser.loadViewIfNeeded()
        browser.open(address)
        try await waitLoaded(browser.webView)
        try await Task.sleep(for: .seconds(1))
        return browser
    }

    func testHostAndGenericHidden() async throws {
        let browser = try await browse(base + "/page.html")
        let hostAd = try await display(browser.webView, ".ct-host-ad")
        let genericAd = try await display(browser.webView, ".ct-generic-ad")
        let ipAd = try await display(browser.webView, ".ct-ip-ad")
        XCTAssertEqual(hostAd, "none")
        XCTAssertEqual(genericAd, "none")
        XCTAssertEqual(ipAd, "block", "a rule for another host must not apply")
    }

    /// A procedural rule hides only the element whose text matches (docs/superpowers/specs/2026-12-19-five-features-design.md §3).
    func testProceduralRuleHidesOnlyTheMatch() async throws {
        let browser = try await browse(base + "/page.html")
        let sponsored = try await display(browser.webView, ".ct-proc-ad")
        let news = try await display(browser.webView, ".ct-proc-news")
        XCTAssertEqual(sponsored, "none")
        XCTAssertEqual(news, "block")
    }

    func testCosmeticAfterCrossHostRedirect() async throws {
        let target = "http://127.0.0.1:\(server.port)/page.html"
        let redirect = try LocalServer(routes: ["/go": .init(status: 302, headers: ["Location": target])])
        defer { redirect.stop() }
        let browser = try await browse("http://localhost:\(redirect.port)/go")
        XCTAssertEqual(browser.webView.url?.absoluteString, target)
        let ipAd = try await display(browser.webView, ".ct-ip-ad")
        XCTAssertEqual(ipAd, "none")
    }
}
