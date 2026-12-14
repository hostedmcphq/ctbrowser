import WebKit
import XCTest
@testable import CTBrowser

/// Clear data on exit on iOS (docs/decisions/2026-12-07-setelan-via.md §5.3): at a cold start,
/// before tabs come back and before any page loads.
@MainActor
final class ClearOnExitTests: XCTestCase {
    private var saved: [String: Any] = [:]

    override func setUp() async throws {
        try TestCore.start()
        saved = AppSettings.all
    }

    override func tearDown() async throws {
        for key in ["clear_on_exit", "clear_on_exit_types", "restore_tabs"] {
            if let value = saved[key] { AppSettings.set(key, value) }
        }
        _ = try? CtCore.call("settings.saveSession", ["session": [:] as [String: Any]])
    }

    /// History, a saved session with an open and a closed tab, and a cookie.
    private func plant() async throws {
        _ = try CtCore.call("history.recordVisit", [
            "url": "https://planted.example/", "title": "Planted", "transition": "Typed", "incognito": false,
        ])
        _ = try CtCore.call("settings.saveSession", ["session": [
            "tabs": [
                ["tab_id": "t-open", "position": 0, "url": "https://planted.example/", "title": "Planted", "scroll_y": 0,
                 "is_active": true, "group_id": NSNull()],
                ["tab_id": "t-closed", "position": 0, "url": "https://closed.example/", "title": "Closed", "closed_at": 1],
            ],
            "groups": [],
        ] as [String: Any]])
        let cookie = try XCTUnwrap(HTTPCookie(properties: [
            .domain: "planted.example", .path: "/", .name: "ct", .value: "1", .expires: Date().addingTimeInterval(3600),
        ]))
        await WKWebsiteDataStore.default().httpCookieStore.setCookie(cookie)
    }

    private func history() throws -> [[String: Any]] {
        (try CtCore.call("history.listHistory", ["before_ms": NSNull(), "limit": 50]) as? [[String: Any]] ?? [])
            .filter { ($0["url"] as? String)?.contains("planted.example") == true }
    }

    private func plantedCookies() async -> [HTTPCookie] {
        await WKWebsiteDataStore.default().httpCookieStore.allCookies().filter { $0.domain.contains("planted.example") }
    }

    private func coldStart() -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: true, welcome: false)
        vc.loadViewIfNeeded()
        return vc
    }

    func testTypesAreReadFromTheCommaList() {
        XCTAssertEqual(ClearOnExit.types("tabs,history,cookies,cache"), ["tabs", "history", "cookies", "cache"])
        XCTAssertEqual(ClearOnExit.types(" cache , junk,"), ["cache"])
        XCTAssertEqual(ClearOnExit.with("cache", "tabs", true), "tabs,cache")
        XCTAssertEqual(ClearOnExit.with("tabs,history,cookies,cache", "cookies", false), "tabs,history,cache")
    }

    func testAColdStartClearsBeforeTabsComeBack() async throws {
        try await plant()
        AppSettings.set("restore_tabs", true)
        AppSettings.set("clear_on_exit", true)
        AppSettings.set("clear_on_exit_types", "tabs,history,cookies,cache")
        let vc = coldStart()
        XCTAssertFalse(vc.browser.store.tabs.contains { $0.url.contains("planted.example") }, "no tab came back")
        XCTAssertTrue(vc.browser.store.recent.isEmpty, "the closed list is empty too")
        XCTAssertTrue(try history().isEmpty)
        await vc.clearedAtStart?.value
        let cookies = await plantedCookies()
        XCTAssertTrue(cookies.isEmpty)
    }

    func testOnlyTheChosenKindsGo() async throws {
        try await plant()
        AppSettings.set("restore_tabs", true)
        AppSettings.set("clear_on_exit", true)
        AppSettings.set("clear_on_exit_types", "cookies")
        let vc = coldStart()
        await vc.clearedAtStart?.value
        XCTAssertTrue(vc.browser.store.tabs.contains { $0.url.contains("planted.example") })
        XCTAssertFalse(try history().isEmpty)
        let cookies = await plantedCookies()
        XCTAssertTrue(cookies.isEmpty)
    }

    func testOffClearsNothing() async throws {
        try await plant()
        AppSettings.set("restore_tabs", true)
        AppSettings.set("clear_on_exit", false)
        let vc = coldStart()
        XCTAssertNil(vc.clearedAtStart)
        XCTAssertTrue(vc.browser.store.tabs.contains { $0.url.contains("planted.example") })
        XCTAssertFalse(try history().isEmpty)
        let cookies = await plantedCookies()
        XCTAssertFalse(cookies.isEmpty)
        await WKWebsiteDataStore.default().httpCookieStore.deleteCookie(cookies[0])
    }

    func testSettingsShowTheKindsOnlyWhenOn() throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false, welcome: false)
        vc.loadViewIfNeeded()
        AppSettings.set("clear_on_exit", false)
        let screen = SettingsScreen(host: vc, group: "privacy")
        screen.loadViewIfNeeded()
        XCTAssertEqual(screen.tile(L("clear_data_on_exit"))?.subtitle, L("clear_data_on_exit_ios"))
        XCTAssertNil(screen.tile(L("open_tabs")))
        screen.tile(L("clear_data_on_exit"))?.onSwitch?(true)
        screen.reload()
        XCTAssertEqual(screen.tile(L("open_tabs"))?.isOn, true)
        screen.tile(L("cached_images_and_files"))?.onSwitch?(false)
        XCTAssertEqual(AppSettings.string("clear_on_exit_types"), "tabs,history,cookies")
    }
}
