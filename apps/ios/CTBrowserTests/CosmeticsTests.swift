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
            <div class="ct-proc-ip">Sponsored</div><div class="ct-has"><span>Sponsored</span></div><div class="ct-has-not"><span>News</span></div>
            """
        server = try LocalServer(routes: [
            "/list.txt": .text("[Adblock Plus 2.0]\n! test\nlocalhost##.ct-host-ad\nlocalhost##div:has-text(Sponsored)\n127.0.0.1##.ct-ip-ad\n127.0.0.1##div.ct-proc-ip:has-text(Sponsored)\n127.0.0.1##div:has(> span:has-text(Sponsored))\n##.ct-generic-ad\n"),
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

    /// Review finding 3: after a redirect to another host the procedural rules hold, :has around
    /// :has-text included.
    func testProceduralAfterCrossHostRedirect() async throws {
        let target = "http://127.0.0.1:\(server.port)/page.html"
        let redirect = try LocalServer(routes: ["/go": .init(status: 302, headers: ["Location": target])])
        defer { redirect.stop() }
        let browser = try await browse("http://localhost:\(redirect.port)/go")
        XCTAssertEqual(browser.webView.url?.absoluteString, target)
        let proc = try await display(browser.webView, ".ct-proc-ip")
        let has = try await display(browser.webView, ".ct-has")
        let other = try await display(browser.webView, ".ct-has-not")
        XCTAssertEqual(proc, "none")
        XCTAssertEqual(has, "none")
        XCTAssertEqual(other, "block")
    }

    /// Review finding 2: when no host script was prepared, the fallback runs the procedural rules
    /// of the payload too, not only its CSS.
    func testFallbackRunsProceduralRules() async throws {
        _ = try await browse("http://127.0.0.1:\(server.port)/page.html")
        let config = WKWebViewConfiguration()
        let cosmetics = Cosmetics.bundled()
        cosmetics.attach(config.userContentController)
        let web = WKWebView(frame: CGRect(x: 0, y: 0, width: 320, height: 480), configuration: config)
        web.load(URLRequest(url: try XCTUnwrap(URL(string: "http://127.0.0.1:\(server.port)/page.html"))))
        try await waitLoaded(web)
        var css: String?
        var proc: String?
        for _ in 0..<50 {
            // Asking for an element that is not there yet fails: ask again.
            css = try? await display(web, ".ct-ip-ad")
            proc = try? await display(web, ".ct-proc-ip")
            if css == "none", proc == "none" { break }
            try await Task.sleep(for: .milliseconds(100))
        }
        XCTAssertEqual(css, "none", "the fallback ran")
        XCTAssertEqual(proc, "none")
        let has = try await display(web, ".ct-has")
        let other = try await display(web, ".ct-has-not")
        XCTAssertEqual(has, "none")
        XCTAssertEqual(other, "block")
        withExtendedLifetime(cosmetics) {}
    }
}
