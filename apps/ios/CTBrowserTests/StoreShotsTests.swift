import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// App Store screenshots (docs/marketing/store-shots.md, tool/ios_store_shots.sh): the real app on
/// the demo news site `riverside-daily.pages.dev`, the same scenes as Android's StoreShotsTest, with
/// the real filter lists downloaded on a fresh core. Not part of the suite: it needs the network and
/// runs only when `TEST_RUNNER_CT_STORE_SHOTS` names a folder. The script runs it once per language
/// (`-testLanguage`); for each picture the test writes `<name>.ready` and waits for the script to
/// save `<name>.png` with `simctl io screenshot`, so the status bar is the simulator's own.
@MainActor
final class StoreShotsTests: XCTestCase {
    private static let base = "https://riverside-daily.pages.dev/"
    private var window: UIWindow?
    private var out: URL!

    override func tearDown() async throws {
        window?.isHidden = true
        window = nil
    }

    func testCapture() async throws {
        guard let dir = ProcessInfo.processInfo.environment["CT_STORE_SHOTS"], !dir.isEmpty else {
            throw XCTSkip("store screenshots only on request")
        }
        out = URL(fileURLWithPath: dir, isDirectory: true)
        try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
        try TestCore.start()
        let vc = BrowserViewController(autoUpdate: true, restoreSession: false)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = AppNavigationController(rootViewController: vc)
        AppSettings.applyTheme(to: window)
        window.makeKeyAndVisible()
        self.window = window

        // The real lists, downloaded and compiled into WebKit before the first page (the starter
        // rules alone do not know the demo site's ads).
        try await waitUntil(20) { vc.adblock.updating }
        try await waitUntil(240) { !vc.adblock.updating }
        XCTAssertNil(vc.adblock.lastError)
        let home = try await open(vc, Self.base)

        // 1. The page info sheet over the clean page: what it blocked here.
        vc.showPageInfo()
        try await snap("1_shield")
        await dismissSheets(vc)

        // 2. The same page, clean and then with blocking off for the site.
        try await snap("2_clean")
        vc.browser.setSiteEnabled(false, for: home)
        try await loaded(home, counted: false)
        try await Task.sleep(for: .seconds(2))  // the ad script adds its sticky banner
        try await snap("3_ads")
        vc.browser.setSiteEnabled(true, for: home)
        try await loaded(home, counted: true)

        // 3. Tabs: three more articles, each with its picture, then the switcher.
        for path in ["weather", "bakeries", "football"] { _ = try await open(vc, Self.base + path) }
        for tab in vc.browser.store.tabs where tab.isNewTabPage { _ = vc.browser.close(tab) }
        for tab in vc.browser.store.tabs(incognito: false) + [home] {
            vc.browser.activate(tab)
            try await loaded(tab, counted: true)
            try await Task.sleep(for: .milliseconds(600))
            Thumbnails.capture(tab)
        }
        vc.showSwitcher()
        try await snap("4_tabs")

        // 4. A new incognito tab, without the keyboard.
        vc.switcherView?.onSelect?(home)  // leaves the switcher the app's way
        try await Task.sleep(for: .milliseconds(800))
        _ = vc.browser.newTab(incognito: true)
        try await snap("5_incognito")
        _ = vc.browser.closeAll(incognito: true)
        vc.browser.activate(home)

        // 5. Ad blocking settings.
        vc.show(.adblock)
        try await Task.sleep(for: .seconds(1))
        try await snap("6_adblock")
    }

    /// `url` in a new tab, loaded and filtered (the shield counted something).
    private func open(_ vc: BrowserViewController, _ url: String) async throws -> Tab {
        let tab = vc.browser.newTab(url: url, incognito: false)
        try await loaded(tab, counted: true)
        return tab
    }

    private func loaded(_ tab: Tab, counted: Bool) async throws {
        try await waitUntil(30) { tab.web != nil }
        try await waitLoaded(try XCTUnwrap(tab.web), seconds: 45)
        if counted {
            try await waitUntil(30) { tab.blocked > 0 }
        }
        try await Task.sleep(for: .seconds(1))  // pictures and fonts
    }

    private func dismissSheets(_ vc: BrowserViewController) async {
        await withCheckedContinuation { done in
            guard let root = vc.navigationController, root.presentedViewController != nil else { return done.resume() }
            root.dismiss(animated: false) { done.resume() }
        }
        try? await Task.sleep(for: .milliseconds(500))
    }

    /// Asks the script for a picture of the screen as it is now, and waits for it.
    private func snap(_ name: String) async throws {
        try await Task.sleep(for: .milliseconds(900))
        let png = out.appendingPathComponent("\(name).png")
        try? FileManager.default.removeItem(at: png)
        try Data().write(to: out.appendingPathComponent("\(name).ready"))
        try await waitUntil(30) { FileManager.default.fileExists(atPath: png.path(percentEncoded: false)) }
    }
}
