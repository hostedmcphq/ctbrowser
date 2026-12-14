import WebKit
import XCTest
@testable import CTBrowser

/// Main-frame checks of the spike browser follow Android: GET navigations only (docs/09 §3.7).
@MainActor
final class NavigationTests: XCTestCase {
    func testPostFormIsNotRewritten() async throws {
        try TestCore.start()
        let page = #"<form method="post" action="/submit?fbclid=1"><input name="a" value="b"></form>"#
            + "<script>document.forms[0].submit()</script>"
        let server = try LocalServer(routes: [
            "/list.txt": .text("[Adblock Plus 2.0]\n! test\n$removeparam=fbclid\n"),
            "/form.html": .text(page, type: "text/html"),
            "/submit": .text("done", type: "text/html"),
        ])
        defer { server.stop() }
        let base = "http://localhost:\(server.port)"
        _ = try await FilterUpdater().fetch(id: "easylist", url: URL(string: base + "/list.txt")!, etag: nil, lastModified: nil)
        _ = try CtCore.call("filters.rebuildEngine")
        // The rule rewrites a GET navigation, so the test can tell the two cases apart.
        XCTAssertEqual(CtCore.checkNavigation(base + "/submit?fbclid=1"), base + "/submit")

        let browser = BrowserViewController(autoUpdate: false)
        browser.loadViewIfNeeded()
        browser.open(base + "/form.html")
        let deadline = Date().addingTimeInterval(15)
        while !server.requestLines.contains(where: { $0.hasSuffix("/submit") || $0.hasSuffix("/submit?fbclid=1") }) {
            if Date() > deadline { break }
            try await Task.sleep(for: .milliseconds(100))
        }
        XCTAssertTrue(server.requestLines.contains("POST /submit?fbclid=1"), "\(server.requestLines)")
        XCTAssertFalse(server.requestLines.contains("GET /submit"), "\(server.requestLines)")
    }
}
