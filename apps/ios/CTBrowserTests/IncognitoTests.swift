import WebKit
import XCTest
@testable import CTBrowser

/// Incognito tabs share one non-persistent data store, dropped with the last one (ADR-23 on iOS).
@MainActor
final class IncognitoTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private let cookie = "bi\(UInt32.random(in: 1...UInt32.max))=1"

    override func setUp() async throws {
        server = try LocalServer(routes: [
            "/set": .init(type: "text/html", body: Data("set".utf8), headers: ["Set-Cookie": cookie + "; Path=/"]),
            "/check": .text("check", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        server.stop()
    }

    /// Whether the last request for /check carried the cookie.
    private func lastCheckHadCookie() -> Bool {
        server.requestHeads.last { $0.hasPrefix("GET /check") }?.contains(cookie) ?? false
    }

    func testIncognitoCookieIsolated() async throws {
        let browser = try await Harness.browser(rules: false)
        try await Harness.load(browser, base + "/set", incognito: true)
        try await Harness.load(browser, base + "/check", incognito: true)
        XCTAssertTrue(lastCheckHadCookie(), "incognito tabs share one store")
        try await Harness.load(browser, base + "/check")
        XCTAssertFalse(lastCheckHadCookie(), "a normal tab must not see an incognito cookie")
    }

    func testIncognitoCookieGoneAfterLastTab() async throws {
        let browser = try await Harness.browser(rules: false)
        let first = try await Harness.load(browser, base + "/set", incognito: true)
        let second = try await Harness.load(browser, base + "/check", incognito: true)
        XCTAssertNotNil(browser.webViews.incognitoStore)
        browser.close(first)
        XCTAssertNotNil(browser.webViews.incognitoStore, "one incognito tab is still open")
        browser.close(second)
        XCTAssertNil(browser.webViews.incognitoStore)
        try await Harness.load(browser, base + "/check", incognito: true)
        XCTAssertFalse(lastCheckHadCookie())
    }

    func testIncognitoNotInHistory() async throws {
        let browser = try await Harness.browser(rules: false)
        try await Harness.load(browser, base + "/check?incognito-history", incognito: true)
        try await Task.sleep(for: .milliseconds(300))
        let rows = try CtCore.call("history.searchHistory", ["query": "incognito-history", "limit": 10]) as? [Any]
        XCTAssertEqual(rows?.count ?? 0, 0)
    }
}
