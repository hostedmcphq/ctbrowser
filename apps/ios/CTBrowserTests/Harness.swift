import WebKit
import XCTest
@testable import CTBrowser

/// Filters and a browser for tests, without the app's own data (TestCore).
@MainActor
enum Harness {
    /// `text` becomes the only stored list (as "easylist") and the engine is rebuilt.
    static func useList(_ text: String) throws {
        _ = try CtCore.applyList(id: "easylist", status: 200, body: Data(("[Adblock Plus 2.0]\n! test\n" + text).utf8),
                                 etag: nil, lastModified: nil)
        _ = try CtCore.call("filters.rebuildEngine")
    }

    /// A browser with the current lists compiled into WebKit rules in a store of its own.
    static func browser(rules: Bool = true) async throws -> Browser {
        try TestCore.start()
        let browser = Browser(liveLimit: 3)
        if rules { browser.setRules(try await compiledRules()) }
        return browser
    }

    /// The current lists compiled into WebKit rules, in a store of their own.
    static func compiledRules() async throws -> [WKContentRuleList] {
        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        let compiled = ContentRules(store: WKContentRuleListStore(url: tmp)!,
                                    defaults: UserDefaults(suiteName: tmp.lastPathComponent)!,
                                    dir: TestCore.dataDir.appendingPathComponent("content_rules", isDirectory: true))
        return try await compiled.prepare()
    }

    /// Opens `url` in a new tab and waits for it to load.
    @discardableResult
    static func load(_ browser: Browser, _ url: String, incognito: Bool = false) async throws -> Tab {
        let tab = browser.newTab(url: url, incognito: incognito)
        try await waitUntil(15) { tab.web != nil }  // the app's browser waits for its filter lists
        try await waitLoaded(try XCTUnwrap(tab.web))
        return tab
    }
}
