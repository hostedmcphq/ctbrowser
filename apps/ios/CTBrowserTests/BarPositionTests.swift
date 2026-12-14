import UIKit
import XCTest
@testable import CTBrowser

/// The address bar at the top or the bottom (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.5).
@MainActor
final class BarPositionTests: XCTestCase {
    private var window: UIWindow?

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        AppSettings.set("address_bar_bottom", false)
    }

    override func tearDown() async throws {
        AppSettings.set("address_bar_bottom", false)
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
        vc.browser.newTab(url: "", incognito: false)
        vc.view.layoutIfNeeded()
        return vc
    }

    func testBottomBarSitsOnKeyboardGuide() throws {
        AppSettings.set("address_bar_bottom", true)
        let vc = try screen()
        XCTAssertEqual(vc.topBar.frame.maxY, vc.view.keyboardLayoutGuide.layoutFrame.minY, accuracy: 0.5)
        XCTAssertEqual(vc.content.frame.minY, vc.view.safeAreaInsets.top, accuracy: 0.5)
        XCTAssertEqual(vc.content.frame.maxY, vc.topBar.frame.minY, accuracy: 0.5)
        XCTAssertTrue(vc.topBar.barAtBottom)
        XCTAssertTrue(vc.topBar.hairlineOnTop)
    }

    func testSuggestionsAndSnackAboveBottomBar() throws {
        AppSettings.set("address_bar_bottom", true)
        let vc = try screen()
        let store = vc.browser.store
        let a = try XCTUnwrap(vc.browser.active)
        let b = vc.browser.newTab(url: "", incognito: false)
        store.add([b], to: store.newGroup(for: a))
        vc.showSnack("Saved")
        vc.view.layoutIfNeeded()
        let bar = vc.topBar.frame
        XCTAssertFalse(vc.groupStrip.isHidden)
        XCTAssertEqual(vc.groupStrip.frame.maxY, bar.minY, accuracy: 0.5, "the strip sits on the bar")
        XCTAssertEqual(vc.content.frame.maxY, vc.groupStrip.frame.minY, accuracy: 0.5)
        XCTAssertLessThanOrEqual(vc.suggestions.frame.maxY, bar.minY + 0.5)
        XCTAssertLessThanOrEqual(vc.snack.frame.maxY, bar.minY)
    }

    func testSwitchBackWithoutRestart() throws {
        let vc = try screen()
        XCTAssertEqual(vc.topBar.frame.minY, vc.view.safeAreaInsets.top, accuracy: 0.5)
        XCTAssertFalse(vc.topBar.hairlineOnTop)
        AppSettings.set("address_bar_bottom", true)
        vc.view.layoutIfNeeded()
        XCTAssertEqual(vc.topBar.frame.maxY, vc.view.keyboardLayoutGuide.layoutFrame.minY, accuracy: 0.5)
        AppSettings.set("address_bar_bottom", false)
        vc.view.layoutIfNeeded()
        XCTAssertEqual(vc.topBar.frame.minY, vc.view.safeAreaInsets.top, accuracy: 0.5)
        XCTAssertEqual(vc.content.frame.minY, vc.topBar.frame.maxY, accuracy: 0.5)
        XCTAssertFalse(vc.topBar.barAtBottom)
    }

    func testSettingsRow() async throws {
        let vc = try screen()
        let settings = SettingsScreen(host: vc, group: "appearance")
        vc.navigationController?.pushViewController(settings, animated: false)
        settings.loadViewIfNeeded()
        let row = try XCTUnwrap(settings.tile(L("address_bar")))
        XCTAssertEqual(row.value, L("top"))
        row.onTap?()
        try await waitUntil(5) { settings.presentedViewController is ChoiceSheet }
        let sheet = try XCTUnwrap(settings.presentedViewController as? ChoiceSheet)
        XCTAssertEqual(sheet.optionLabels, [L("top"), L("bottom_within_thumb_reach")])
        sheet.pick("bottom")
        XCTAssertTrue(AppSettings.bool("address_bar_bottom"))
        XCTAssertEqual(settings.tile(L("address_bar"))?.value, L("bottom"))
    }
}
