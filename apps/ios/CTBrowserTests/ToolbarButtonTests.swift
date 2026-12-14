import UIKit
import XCTest
@testable import CTBrowser

/// Settings › Toolbar button (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.5).
@MainActor
final class ToolbarButtonTests: XCTestCase {
    private var window: UIWindow?

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        AppSettings.set("toolbar_shortcut", "new_tab")
    }

    override func tearDown() async throws {
        AppSettings.set("toolbar_shortcut", "new_tab")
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
        vc.view.layoutIfNeeded()
        return vc
    }

    /// A tab that shows a web address without loading it.
    private func page(_ vc: BrowserViewController, _ url: String) -> Tab {
        let tab = vc.browser.newTab(url: "", incognito: false)
        tab.url = url
        tab.title = "Page"
        vc.browser.activate(tab)
        return tab
    }

    func testEachKindShowsItsIcon() {
        let bar = TopBar()
        let cases: [(String, Bool, String, String)] = [
            ("new_tab", false, "plus.square", L("new_tab")),
            ("share", false, "square.and.arrow.up", L("share")),
            ("bookmark", false, "star", L("bookmark_this_page")),
            ("bookmark", true, "star.fill", L("edit_bookmark")),
            ("voice", false, "mic", L("search_by_voice")),
        ]
        for (kind, saved, symbol, label) in cases {
            bar.setShortcut(kind, bookmarked: saved)
            XCTAssertFalse(bar.shortcutButton.isHidden, kind)
            XCTAssertEqual(bar.shortcutSymbol, symbol, kind)
            XCTAssertEqual(bar.shortcutButton.accessibilityLabel, label, kind)
        }
        bar.setShortcut("none", bookmarked: false)
        XCTAssertTrue(bar.shortcutButton.isHidden)
        bar.layoutIfNeeded()
        XCTAssertEqual(bar.shortcutButton.frame.width, 0, "no gap left")
    }

    func testShortcutActions() async throws {
        let vc = try screen()
        let id = UUID().uuidString.prefix(8).lowercased()
        let url = "https://star-\(id).example/"
        _ = page(vc, url)
        XCTAssertEqual(vc.topBar.shortcutKind, "new_tab", "the default")
        let count = vc.browser.store.tabs.count
        vc.topBar.shortcutButton.sendActions(for: .touchUpInside)
        XCTAssertEqual(vc.browser.store.tabs.count, count + 1)
        XCTAssertEqual(vc.browser.active?.isNewTabPage, true)
        XCTAssertTrue(vc.topBar.isEditing)
        vc.topBar.endEditing()

        _ = page(vc, url)
        AppSettings.set("toolbar_shortcut", "bookmark")
        XCTAssertEqual(vc.topBar.shortcutSymbol, "star")
        vc.topBar.shortcutButton.sendActions(for: .touchUpInside)
        XCTAssertEqual(try CtCore.call("bookmarks.isBookmarked", ["url": url]) as? Bool, true)
        XCTAssertEqual(vc.topBar.shortcutSymbol, "star.fill")

        AppSettings.set("toolbar_shortcut", "share")
        XCTAssertTrue(vc.topBar.shortcutButton.isEnabled)
        vc.topBar.shortcutButton.sendActions(for: .touchUpInside)
        try await waitUntil(5) { self.window?.rootViewController?.presentedViewController is UIActivityViewController }
        vc.dismiss(animated: false)

        vc.browser.newTab(url: "", incognito: false)
        XCTAssertFalse(vc.topBar.shortcutButton.isEnabled, "nothing to share on the new tab page")
    }

    func testVoiceFallsBackWithoutRecognizer() throws {
        let vc = try screen()
        _ = page(vc, "https://voice.example/")
        vc.voiceAvailable = false
        AppSettings.set("toolbar_shortcut", "voice")
        XCTAssertEqual(vc.topBar.shortcutKind, "new_tab")
        vc.voiceAvailable = true
        XCTAssertEqual(vc.topBar.shortcutKind, "voice")
        AppSettings.set("toolbar_shortcut", "none")
        XCTAssertTrue(vc.topBar.shortcutButton.isHidden)
    }

    func testSettingsRowChoices() async throws {
        let vc = try screen()
        vc.voiceAvailable = false
        let settings = SettingsScreen(host: vc, group: "appearance")
        vc.navigationController?.pushViewController(settings, animated: false)
        settings.loadViewIfNeeded()
        let row = try XCTUnwrap(settings.tile(L("toolbar_button")))
        XCTAssertEqual(row.value, L("new_tab"))
        row.onTap?()
        try await waitUntil(5) { settings.presentedViewController is ChoiceSheet }
        let sheet = try XCTUnwrap(settings.presentedViewController as? ChoiceSheet)
        XCTAssertEqual(sheet.optionLabels, [L("new_tab"), L("share"), L("bookmark_this_page"), L("none")], "no voice without a recognizer")
        sheet.pick("share")
        XCTAssertEqual(AppSettings.string("toolbar_shortcut"), "share")
        XCTAssertEqual(settings.tile(L("toolbar_button"))?.value, L("share"))
        try await waitUntil(5) { settings.presentedViewController == nil }

        vc.voiceAvailable = true
        settings.reload()
        settings.tile(L("toolbar_button"))?.onTap?()
        try await waitUntil(5) { (settings.presentedViewController as? ChoiceSheet)?.optionLabels.contains(L("search_by_voice")) == true }
    }
}
