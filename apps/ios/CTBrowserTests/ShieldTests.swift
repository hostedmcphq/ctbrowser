import WebKit
import XCTest
@testable import CTBrowser

/// Shield counter and per-site switch (docs/decisions/2026-12-04-minggu23-24-ios-browser.md §2).
@MainActor
final class ShieldTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("/bi-shield-ad.png\n")
        // A fresh query each load: the memory cache must not hide whether WebKit blocks it.
        let page = #"""
            <img src="/ok.png"><script>document.write('<img id="ad" src="/bi-shield-ad.png?'+Math.random()+'">')</script>
            """#
        server = try LocalServer(routes: [
            "/page.html": .text(page, type: "text/html"),
            "/plain.html": .text("plain", type: "text/html"),
            // Keeps adding ads while the next page is on its way.
            "/busy.html": .text(#"""
                <script>setInterval(() => { const i = document.createElement('img');
                i.src = '/bi-shield-ad.png?' + Math.random(); document.body.appendChild(i) }, 100)</script>
                """#, type: "text/html"),
            "/slow.html": LocalServer.Response(type: "text/html", body: Data("slow".utf8), delay: 2),
            "/anchor.html": .text(page + ##"<a id="j" href="#end">jump</a><p style="height:3000px"></p><p id="end">end</p>"##,
                                  type: "text/html"),
            "/ok.png": .png,
            "/bi-shield-ad.png": .png,
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        _ = try? CtCore.call("adblock.setSiteEnabled", ["url_or_host": "localhost", "enabled": true])
        server.stop()
    }

    private var adRequests: Int {
        server.requested.filter { $0.hasPrefix("/bi-shield-ad.png") }.count
    }

    func testBlockedImageCounted() async throws {
        let browser = try await Harness.browser()
        let tab = try await Harness.load(browser, base + "/page.html")
        try await waitUntil { tab.blocked >= 1 }
        XCTAssertEqual(adRequests, 0)
        XCTAssertTrue(server.requested.contains("/ok.png"))
    }

    func testSiteOffLoadsAndCountsZero() async throws {
        let browser = try await Harness.browser()
        let tab = try await Harness.load(browser, base + "/page.html")
        try await waitUntil { tab.blocked >= 1 }
        browser.setSiteEnabled(false, for: tab)
        try await waitUntil { self.adRequests == 1 }
        try await Task.sleep(for: .seconds(1))
        XCTAssertEqual(tab.blocked, 0)
    }

    func testSiteToggleRestoresBlocking() async throws {
        let browser = try await Harness.browser()
        let tab = try await Harness.load(browser, base + "/page.html")
        browser.setSiteEnabled(false, for: tab)
        try await waitUntil { self.adRequests == 1 }
        browser.setSiteEnabled(true, for: tab)
        try await waitUntil { tab.blocked >= 1 }
        try await Task.sleep(for: .seconds(1))
        XCTAssertEqual(adRequests, 1, "WebKit lists must be back after the switch is on again")
    }

    /// The old page keeps posting while the next one loads; the next page starts at 0.
    func testSlowNextPageStartsAtZero() async throws {
        let browser = try await Harness.browser()
        let tab = try await Harness.load(browser, base + "/busy.html")
        try await waitUntil { tab.blocked >= 1 }
        browser.load(URL(string: base + "/slow.html")!, in: tab)
        try await waitUntil { tab.web?.url?.path() == "/slow.html" && tab.web?.isLoading == false }
        try await Task.sleep(for: .seconds(1))
        XCTAssertEqual(tab.blocked, 0, "ads of the previous page counted on the next one")
    }

    /// A link to a place in the same page is not a new page: the count stays.
    func testInPageLinkKeepsCount() async throws {
        let browser = try await Harness.browser()
        let tab = try await Harness.load(browser, base + "/anchor.html")
        try await waitUntil { tab.blocked >= 1 }
        let before = tab.blocked
        _ = try await tab.web?.evaluateJavaScript("document.getElementById('j').click(); location.hash")
        try await waitUntil { tab.web?.url?.fragment() == "end" }
        try await Task.sleep(for: .seconds(1))
        XCTAssertEqual(tab.blocked, before)
    }

    func testStaleBatchIgnored() async throws {
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, base + "/plain.html")
        let ad = [(url: base + "/bi-shield-ad.png", kind: "img")]
        await Shield.count(ad, source: base + "/plain.html", tab: tab, generation: tab.generation - 1)
        XCTAssertEqual(tab.blocked, 0)
        await Shield.count(ad, source: base + "/plain.html", tab: tab, generation: tab.generation)
        XCTAssertEqual(tab.blocked, 1)
    }
}
