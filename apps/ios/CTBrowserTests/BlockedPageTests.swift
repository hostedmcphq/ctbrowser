import WebKit
import XCTest
@testable import CTBrowser

/// A page a filter blocks shows the blocked page; Open anyway loads it (docs/09 §3.4). Only
/// host-anchored rules block documents, so the blocked page lives on 127.0.0.1 and the start
/// page on localhost.
@MainActor
final class BlockedPageTests: XCTestCase {
    private var server: LocalServer!
    private var start = ""
    private var blocked = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("||127.0.0.1^\n")
        server = try LocalServer(routes: [
            "/start.html": .text("start", type: "text/html"),
            "/bi-blocked-page.html": .text("<title>opened</title>opened", type: "text/html"),
        ])
        start = "http://localhost:\(server.port)/start.html"
        blocked = "http://127.0.0.1:\(server.port)/bi-blocked-page.html"
    }

    override func tearDown() async throws {
        server.stop()
    }

    func testBlockedPageShownAndOpenAnyway() async throws {
        let browser = try await Harness.browser()
        let tab = try await Harness.load(browser, start)
        browser.open(blocked, in: tab)
        try await waitUntil { tab.blockedPage != nil }
        XCTAssertEqual(tab.blockedPage, blocked)
        XCTAssertFalse(server.requested.contains("/bi-blocked-page.html"))

        // WebKit's rules block the host too; Open anyway lifts them for it.
        browser.openAnyway(tab)
        XCTAssertNil(tab.blockedPage)
        try await waitUntil { tab.web?.url?.absoluteString == self.blocked && tab.web?.isLoading == false }
        XCTAssertTrue(server.requested.contains("/bi-blocked-page.html"))
        XCTAssertEqual(tab.title, "opened")
    }

    func testGoBackLeavesBlockedPage() async throws {
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, start)
        browser.open(blocked, in: tab)
        try await waitUntil { tab.blockedPage != nil }
        XCTAssertTrue(browser.back(tab))
        XCTAssertNil(tab.blockedPage)
        XCTAssertEqual(tab.url, start)
    }
}
