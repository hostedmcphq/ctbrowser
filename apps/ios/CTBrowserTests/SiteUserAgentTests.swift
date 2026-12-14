import WebKit
import XCTest
@testable import CTBrowser

/// User agent per site on iOS (docs/decisions/2026-12-07-setelan-via.md §5.2): what the server
/// sees in `User-Agent`, after a link to another site, and under the tab's Desktop site switch.
@MainActor
final class SiteUserAgentTests: XCTestCase {
    private var server: LocalServer!
    private var port: UInt16 = 0
    private let custom = "CtTest/1.0 (custom agent)"

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/a.html": .text("<title>A</title>a", type: "text/html"),
            "/b.html": .text("<title>B</title>b", type: "text/html"),
        ])
        port = server.port
    }

    override func tearDown() async throws {
        for site in ["localhost", "127.0.0.1"] {
            _ = try? CtCore.call("sites.setSiteUserAgent", ["url_or_host": site, "value": ""])
        }
        server.stop()
    }

    private func set(_ site: String, _ value: String) throws {
        _ = try CtCore.call("sites.setSiteUserAgent", ["url_or_host": site, "value": value])
    }

    /// The `User-Agent` of every request for `path`, in order.
    private func agents(_ path: String) -> [String] {
        server.requestHeads.filter { $0.hasPrefix("GET \(path)") }.map { head in
            head.components(separatedBy: "\r\n").first { $0.lowercased().hasPrefix("user-agent:") }
                .map { String($0.dropFirst("user-agent:".count)).trimmingCharacters(in: .whitespaces) } ?? ""
        }
    }

    private var presets: [String: String] {
        (try? CtCore.call("sites.userAgentPresets") as? [String: String]) ?? [:]
    }

    func testChoiceFollowsTheSiteThenTheTabsSwitch() {
        let p = ["iphone": "I", "android": "A"]
        typealias C = SiteUserAgent.Choice
        XCTAssertEqual(SiteUserAgent.choose("", presets: p, desktopChosen: false, tabDesktop: false), C(custom: nil, desktop: false))
        XCTAssertEqual(SiteUserAgent.choose("", presets: p, desktopChosen: false, tabDesktop: true), C(custom: nil, desktop: true))
        XCTAssertEqual(SiteUserAgent.choose("android", presets: p, desktopChosen: false, tabDesktop: true), C(custom: "A", desktop: false))
        // On its own platform the iPhone choice is the device's own string.
        XCTAssertEqual(SiteUserAgent.choose("iphone", presets: p, desktopChosen: false, tabDesktop: true), C(custom: nil, desktop: false))
        XCTAssertEqual(SiteUserAgent.choose("desktop", presets: p, desktopChosen: false, tabDesktop: false), C(custom: nil, desktop: true))
        XCTAssertEqual(SiteUserAgent.choose("custom:X/1", presets: p, desktopChosen: false, tabDesktop: false), C(custom: "X/1", desktop: false))
        XCTAssertEqual(SiteUserAgent.choose("custom:", presets: p, desktopChosen: false, tabDesktop: false), C(custom: nil, desktop: false))
        // The tab's switch wins once flipped.
        XCTAssertEqual(SiteUserAgent.choose("android", presets: p, desktopChosen: true, tabDesktop: false), C(custom: nil, desktop: false))
        XCTAssertEqual(SiteUserAgent.choose("android", presets: p, desktopChosen: true, tabDesktop: true), C(custom: nil, desktop: true))
    }

    func testTheSiteGetsItsUserAgentFromTheFirstRequest() async throws {
        try set("localhost", "android")
        let browser = try await Harness.browser(rules: false)
        _ = try await Harness.load(browser, "http://localhost:\(port)/a.html")
        XCTAssertEqual(agents("/a.html"), [presets["android"] ?? "?"])
    }

    func testALinkToASiteWithAnotherUserAgentStartsOnceWithIt() async throws {
        try set("127.0.0.1", "custom:\(custom)")
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, "http://localhost:\(port)/a.html")
        let web = try XCTUnwrap(tab.web)
        let first = agents("/a.html").first ?? ""
        XCTAssertFalse(first.contains("CtTest"))
        _ = try await web.evaluateJavaScript("location.href = 'http://127.0.0.1:' + location.port + '/b.html'; 1")
        try await waitUntil { web.url?.path() == "/b.html" && !web.isLoading }
        XCTAssertEqual(agents("/b.html"), [custom], "one request, with the site's user agent")
        // Back on the first site its own user agent comes back.
        _ = try await web.evaluateJavaScript("location.href = 'http://localhost:' + location.port + '/a.html?2'; 1")
        try await waitUntil { web.url?.query() == "2" && !web.isLoading }
        XCTAssertEqual(agents("/a.html?2"), [first])
    }

    func testSiteScreenRowStoresTheChoice() async throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let screen = SiteDetailScreen(host: vc, site: "localhost")
        screen.loadViewIfNeeded()
        XCTAssertEqual(screen.tile(L("user_agent"))?.value, L("ua_default"))
        screen.setUserAgent("android")
        XCTAssertEqual(screen.tile(L("user_agent"))?.value, "Android")
        screen.setUserAgent("custom:\(custom)")
        XCTAssertEqual(screen.tile(L("user_agent"))?.value, custom)
        screen.setUserAgent("custom:a\nb")
        XCTAssertEqual(screen.snackText, L("user_agent_not_valid"))
        let stored = try CtCore.call("sites.getSiteSettings", ["url_or_host": "localhost"]) as? [String: Any]
        XCTAssertEqual(stored?["user_agent"] as? String, "custom:\(custom)")
    }

    func testTheTabsDesktopSwitchWinsOverTheSite() async throws {
        try set("localhost", "custom:\(custom)")
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, "http://localhost:\(port)/a.html")
        XCTAssertEqual(agents("/a.html"), [custom])
        browser.setDesktop(true, for: tab)
        try await waitUntil { self.agents("/a.html").count == 2 }
        let desktop = agents("/a.html")[1]
        XCTAssertFalse(desktop.contains("CtTest"))
        XCTAssertTrue(desktop.contains("Macintosh"), desktop)
    }
}
