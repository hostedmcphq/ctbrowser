import WebKit
import XCTest
@testable import CTBrowser

/// My scripts on iOS (docs/superpowers/specs/2026-12-19-five-features-design.md §5): on their
/// sites only, never in incognito tabs, and one broken script leaves the others running.
@MainActor
final class UserScriptsTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        clear()
        server = try LocalServer(routes: [
            "/a": .text("<!doctype html><title>Page</title><p>a</p>", type: "text/html"),
            "/b": .text("<!doctype html><title>Page</title><p>b</p>", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        clear()
        server.stop()
    }

    private func clear() {
        let list = (try? CtCore.call("scripts.list")) as? [[String: Any]] ?? []
        for s in list { _ = try? CtCore.call("scripts.delete", ["id": s["id"] as? Int ?? 0]) }
    }

    @discardableResult
    private func save(_ match: String, _ body: String, enabled: Bool = true) throws -> Int {
        let source = "// ==UserScript==\n// @match \(match)\n// ==/UserScript==\n\(body)"
        let saved = try XCTUnwrap(try CtCore.call("scripts.save", ["source": source]) as? [String: Any])
        let id = try XCTUnwrap(saved["id"] as? Int)
        if !enabled { _ = try CtCore.call("scripts.setEnabled", ["id": id, "enabled": false]) }
        return id
    }

    private func mark(_ web: WKWebView, _ key: String = "us") async throws -> String? {
        try await web.evaluateJavaScript("document.documentElement.dataset.\(key) || 'none'") as? String
    }

    private func browse(_ address: String) async throws -> BrowserViewController {
        let browser = BrowserViewController(autoUpdate: false)
        browser.loadViewIfNeeded()
        browser.open(address)
        try await waitLoaded(browser.webView)
        try await Task.sleep(for: .milliseconds(500))
        return browser
    }

    func testAScriptRunsOnItsSiteAndNotOnOtherPaths() async throws {
        try save("http://localhost/a*", "document.documentElement.dataset.us = 'a'")
        let onA = try await browse(base + "/a")
        let a = try await mark(onA.webView)
        XCTAssertEqual(a, "a")
        let onB = try await browse(base + "/b")
        let b = try await mark(onB.webView)
        XCTAssertEqual(b, "none")
    }

    func testAScriptRunsAfterARedirectToAnotherOrigin() async throws {
        try save("http://127.0.0.1/*", "document.documentElement.dataset.us = 'moved'")
        let target = "http://127.0.0.1:\(server.port)/a"
        let redirect = try LocalServer(routes: ["/go": .init(status: 302, headers: ["Location": target])])
        defer { redirect.stop() }
        let browser = try await browse("http://localhost:\(redirect.port)/go")
        XCTAssertEqual(browser.webView.url?.absoluteString, target)
        let moved = try await mark(browser.webView)
        XCTAssertEqual(moved, "moved")
    }

    func testNoScriptRunsInIncognito() async throws {
        try save("http://localhost/*", "document.documentElement.dataset.us = 'ran'")
        let browser = BrowserViewController(autoUpdate: false)
        browser.loadViewIfNeeded()
        let tab = browser.browser.newTab(url: base + "/a", incognito: true)
        try await waitUntil(15) { tab.web != nil }
        let web = try XCTUnwrap(tab.web)
        try await waitLoaded(web)
        try await Task.sleep(for: .milliseconds(500))
        let ran = try await mark(web)
        XCTAssertEqual(ran, "none")
        _ = browser.browser.closeAll(incognito: true)
    }

    func testASwitchedOffScriptDoesNotRun() async throws {
        try save("http://localhost/*", "document.documentElement.dataset.us = 'ran'", enabled: false)
        let browser = try await browse(base + "/a")
        let ran = try await mark(browser.webView)
        XCTAssertEqual(ran, "none")
    }

    func testABrokenScriptLeavesTheOthersRunning() async throws {
        try save("http://localhost/*", "throw new Error('broken on purpose')")
        try save("http://localhost/*", "document.documentElement.dataset.ok = 'yes'")
        let browser = try await browse(base + "/a")
        let ok = try await mark(browser.webView, "ok")
        XCTAssertEqual(ok, "yes")
    }

    func testTheAdBlockingScreenLeadsToMyScripts() throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.show(.adblock)
        let screen = try XCTUnwrap(nav.topViewController as? AdblockScreen)
        screen.loadViewIfNeeded()
        let tile = try XCTUnwrap(screen.tile(L("my_scripts")))
        tile.onTap?()
        XCTAssertTrue(nav.topViewController is MyScriptsScreen)
    }

    func testTheScreenSavesAScriptThatThenRuns() async throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.show(.myScripts)
        let list = try XCTUnwrap(nav.topViewController as? MyScriptsScreen)
        list.loadViewIfNeeded()
        XCTAssertTrue(list.titles.contains(L("no_scripts_yet")))
        list.add()
        let editor = try XCTUnwrap(nav.topViewController as? ScriptEditorScreen)
        editor.loadViewIfNeeded()
        editor.text.text = "// ==UserScript==\n// @match http://localhost/*\n// ==/UserScript==\ndocument.documentElement.dataset.us = 'typed'"
        editor.save()
        try await waitUntil(5) { nav.topViewController === list }
        XCTAssertTrue(list.titles.contains("http://localhost/*"), "the first site names it: \(list.titles)")
        let browser = try await browse(base + "/a")
        let typed = try await mark(browser.webView)
        XCTAssertEqual(typed, "typed")
    }

    func testAScriptWithoutASiteIsRefused() throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.show(.myScripts)
        let list = try XCTUnwrap(nav.topViewController as? MyScriptsScreen)
        list.loadViewIfNeeded()
        list.add()
        let editor = try XCTUnwrap(nav.topViewController as? ScriptEditorScreen)
        editor.loadViewIfNeeded()
        editor.text.text = "window.x = 1"
        editor.save()
        XCTAssertTrue(nav.topViewController === editor, "stays open")
        XCTAssertEqual(editor.lastError, L("script_needs_match"))
    }

    func testAnInvalidMatchGetsItsOwnMessage() throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.show(.myScripts)
        let list = try XCTUnwrap(nav.topViewController as? MyScriptsScreen)
        list.loadViewIfNeeded()
        list.add()
        let editor = try XCTUnwrap(nav.topViewController as? ScriptEditorScreen)
        editor.loadViewIfNeeded()
        editor.text.text = "// ==UserScript==\n// @match example.com\n// ==/UserScript==\nwindow.x = 1"
        editor.save()
        XCTAssertTrue(nav.topViewController === editor, "stays open")
        XCTAssertEqual(editor.lastError, L("script_bad_match"))
    }

    func testUndoPutsBackTheStoredScriptWithItsSwitch() async throws {
        try save("http://localhost/*", "document.documentElement.dataset.us = 'kept'", enabled: false)
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.show(.myScripts)
        let list = try XCTUnwrap(nav.topViewController as? MyScriptsScreen)
        list.loadViewIfNeeded()
        let tile = try XCTUnwrap(list.tile("http://localhost/*"))
        tile.onTap?()
        let editor = try XCTUnwrap(nav.topViewController as? ScriptEditorScreen)
        editor.loadViewIfNeeded()
        editor.text.text = "// ==UserScript==\n// @match http://localhost/*\n// ==/UserScript==\nwindow.unsaved = 1"
        editor.delete()
        try await waitUntil(5) { nav.topViewController === list }
        XCTAssertTrue(UserScriptRow.list().isEmpty)
        list.undoSnack()
        let back = try XCTUnwrap(UserScriptRow.list().first)
        XCTAssertFalse(back.enabled, "the switch stays off")
        XCTAssertTrue(back.source.contains("'kept'"), "the stored text, not the unsaved edit: \(back.source)")
    }
}
