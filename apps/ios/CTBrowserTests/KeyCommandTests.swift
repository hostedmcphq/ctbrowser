import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Hardware keyboard shortcuts (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.12).
@MainActor
final class KeyCommandTests: XCTestCase {
    private var window: UIWindow?
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/a.html": .text("<title>a</title><p>apple banana apple</p>", type: "text/html"),
            "/b.html": .text("<title>b</title>b", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        server.stop()
        window?.rootViewController?.dismiss(animated: false)
        window?.isHidden = true
        window = nil
    }

    private func screen() throws -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        self.window = window
        vc.loadViewIfNeeded()
        return vc
    }

    private func command(_ vc: BrowserViewController, _ input: String, _ flags: UIKeyModifierFlags) -> UIKeyCommand? {
        vc.keyCommands?.first { $0.input == input && $0.modifierFlags == flags }
    }

    private func press(_ vc: BrowserViewController, _ input: String, _ flags: UIKeyModifierFlags = .command) throws {
        let c = try XCTUnwrap(command(vc, input, flags), "\(input) \(flags)")
        let action = try XCTUnwrap(c.action)
        XCTAssertTrue(vc.responds(to: action))
        vc.perform(action, with: c)
    }

    func testCommandsAndTitles() throws {
        let vc = try screen()
        let expected: [(String, UIKeyModifierFlags, String)] = [
            ("t", .command, L("new_tab")), ("n", [.command, .shift], L("new_incognito_tab")),
            ("w", .command, L("close_tab")), ("t", [.command, .shift], L("reopen_closed_tab")),
            ("l", .command, L("open_location")),
            ("\t", .control, L("next_tab")), ("\t", [.control, .shift], L("previous_tab")),
            ("]", [.command, .shift], L("next_tab")), ("[", [.command, .shift], L("previous_tab")),
            ("f", .command, L("find_in_page")), ("r", .command, L("reload")),
            ("[", .command, L("back")), ("]", .command, L("forward")),
        ]
        for (input, flags, title) in expected {
            let c = try XCTUnwrap(command(vc, input, flags), "\(input) \(flags)")
            XCTAssertEqual(c.discoverabilityTitle, title)
        }
        let escape = try XCTUnwrap(command(vc, UIKeyCommand.inputEscape, []))
        XCTAssertTrue(escape.wantsPriorityOverSystemBehavior)
        // The list shown while ⌘ is held names each action once.
        let shown = (vc.keyCommands ?? []).filter { !$0.attributes.contains(.hidden) }.compactMap(\.discoverabilityTitle)
        XCTAssertEqual(shown.count, Set(shown).count, "\(shown)")
        XCTAssertEqual(shown.count, 11)
        XCTAssertTrue(vc.canBecomeFirstResponder)
    }

    func testTabCommands() throws {
        let vc = try screen()
        let start = vc.browser.store.tabs.count
        try press(vc, "t")
        XCTAssertEqual(vc.browser.store.tabs.count, start + 1)
        XCTAssertTrue(vc.topBar.isEditing)
        try press(vc, UIKeyCommand.inputEscape, [])
        XCTAssertFalse(vc.topBar.isEditing)

        try press(vc, "n", [.command, .shift])
        XCTAssertTrue(vc.browser.active?.incognito == true)
        try press(vc, UIKeyCommand.inputEscape, [])
        try press(vc, "t")
        XCTAssertTrue(vc.browser.active?.incognito == true, "⌘T keeps the kind in view")
        try press(vc, UIKeyCommand.inputEscape, [])

        // Next and previous wrap around within the kind in view.
        let secrets = vc.browser.store.tabs(incognito: true)
        XCTAssertEqual(secrets.count, 2)
        vc.browser.activate(secrets[0])
        try press(vc, "\t", .control)
        XCTAssertTrue(vc.browser.active === secrets[1])
        try press(vc, "\t", .control)
        XCTAssertTrue(vc.browser.active === secrets[0])
        try press(vc, "[", [.command, .shift])
        XCTAssertTrue(vc.browser.active === secrets[1])
        try press(vc, "]", [.command, .shift])
        XCTAssertTrue(vc.browser.active === secrets[0])
        try press(vc, "\t", [.control, .shift])
        XCTAssertTrue(vc.browser.active === secrets[1])

        // ⌘W closes with Undo; ⌘⇧T brings it back.
        let closed = try XCTUnwrap(vc.browser.active)
        try press(vc, "w")
        XCTAssertNil(vc.browser.store.tab(id: closed.id))
        XCTAssertEqual(vc.snackText, L("tab_closed"))
        let normal = vc.browser.store.tabs(incognito: false).count
        let page = vc.browser.newTab(url: "", incognito: false)
        page.url = base + "/b.html"
        page.showsNewTabPage = false
        try press(vc, "w")
        XCTAssertEqual(vc.browser.store.tabs(incognito: false).count, normal)
        try press(vc, "t", [.command, .shift])
        XCTAssertEqual(vc.browser.store.tabs(incognito: false).count, normal + 1)
        XCTAssertEqual(vc.browser.active?.url, base + "/b.html")

        // ⌘L: the address, ready to type; the switcher gives way.
        vc.showSwitcher()
        try press(vc, "l")
        XCTAssertTrue(vc.switcherView?.isHidden ?? true)
        XCTAssertTrue(vc.topBar.isEditing)
        XCTAssertEqual(vc.topBar.field.text, base + "/b.html")
    }

    func testPageCommands() async throws {
        let vc = try screen()
        let tab = vc.browser.newTab(url: base + "/a.html", incognito: false)
        try await waitUntil(15) { tab.web != nil }
        let web = try XCTUnwrap(tab.web)
        try await waitLoaded(web)
        vc.browser.load(try XCTUnwrap(URL(string: base + "/b.html")), in: tab)
        try await waitUntil(15) { web.url?.path() == "/b.html" && !web.isLoading }

        try press(vc, "[")
        try await waitUntil(15) { web.url?.path() == "/a.html" && !web.isLoading }
        try press(vc, "]")
        try await waitUntil(15) { web.url?.path() == "/b.html" && !web.isLoading }
        let before = server.requestLines.filter { $0.hasSuffix("/b.html") }.count
        try press(vc, "r")
        try await waitUntil(15) { self.server.requestLines.filter { $0.hasSuffix("/b.html") }.count > before }

        let find = try XCTUnwrap(web.findInteraction)
        try press(vc, "f")
        try await waitUntil(5) { find.isFindNavigatorVisible }
        try press(vc, UIKeyCommand.inputEscape, [])
        try await waitUntil(5) { !find.isFindNavigatorVisible }
    }
}
