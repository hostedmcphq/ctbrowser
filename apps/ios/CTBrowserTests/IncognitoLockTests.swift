import UIKit
import XCTest
@testable import CTBrowser

/// A screen lock the test controls: the simulator has no passcode to evaluate.
@MainActor
final class FakeAuthenticator: Authenticator {
    var canAuthenticate = true
    var answer = true
    private(set) var asked = 0

    func authenticate(reason: String) async -> Bool {
        asked += 1
        return answer
    }
}

/// Incognito lock (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.9).
@MainActor
final class IncognitoLockTests: XCTestCase {
    private var saved = false

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        saved = AppSettings.bool("incognito_lock")
        AppSettings.set("incognito_lock", true)
    }

    override func tearDown() async throws {
        AppSettings.set("incognito_lock", saved)
    }

    private func screen(_ auth: FakeAuthenticator) -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        vc.incognitoLock = IncognitoLock(authenticator: auth)
        return vc
    }

    func testSettingNeedsDeviceLock() throws {
        let auth = FakeAuthenticator()
        auth.canAuthenticate = false
        let vc = screen(auth)
        AppSettings.set("incognito_lock", false)
        let settings = SettingsScreen(host: vc, group: "privacy")
        settings.loadViewIfNeeded()
        let row = try XCTUnwrap(settings.tile(L("lock_incognito_tabs")))
        XCTAssertEqual(row.subtitle, L("lock_incognito_tabs_explained"))
        XCTAssertEqual(row.isOn, false)
        row.onSwitch?(true)
        XCTAssertEqual(settings.snackText, L("lock_incognito_needs_a_screen_lock"))
        XCTAssertFalse(AppSettings.bool("incognito_lock"))
        XCTAssertEqual(settings.tile(L("lock_incognito_tabs"))?.isOn, false, "the switch goes back off")

        auth.canAuthenticate = true
        try XCTUnwrap(settings.tile(L("lock_incognito_tabs"))).onSwitch?(true)
        XCTAssertTrue(AppSettings.bool("incognito_lock"))
        XCTAssertEqual(settings.tile(L("lock_incognito_tabs"))?.isOn, true)
    }

    func testLocksAfterBackground() {
        let auth = FakeAuthenticator()
        let lock = IncognitoLock(authenticator: auth)
        lock.appDidEnterBackground(hasIncognito: false)
        XCTAssertFalse(lock.locked, "nothing to hide")
        lock.appDidEnterBackground(hasIncognito: true)
        XCTAssertTrue(lock.locked)

        AppSettings.set("incognito_lock", false)
        let off = IncognitoLock(authenticator: auth)
        off.appDidEnterBackground(hasIncognito: true)
        XCTAssertFalse(off.locked, "the setting is off")

        AppSettings.set("incognito_lock", true)
        auth.canAuthenticate = false
        let noLock = IncognitoLock(authenticator: auth)
        noLock.appDidEnterBackground(hasIncognito: true)
        XCTAssertFalse(noLock.locked, "no screen lock to open it with")

        // The screen locks when the app goes to the background.
        auth.canAuthenticate = true
        let vc = screen(auth)
        vc.browser.newTab(url: "", incognito: true)
        NotificationCenter.default.post(name: UIScene.didEnterBackgroundNotification, object: nil)
        XCTAssertTrue(vc.incognitoLock.locked)
    }

    func testCoverOverIncognitoTabAndSwitcherSide() throws {
        let auth = FakeAuthenticator()
        let vc = screen(auth)
        let normal = try XCTUnwrap(vc.browser.active)
        let secret = vc.browser.newTab(url: "", incognito: true)
        XCTAssertTrue(vc.lockView.isHidden)
        vc.incognitoLock.appDidEnterBackground(hasIncognito: true)
        XCTAssertFalse(vc.lockView.isHidden)
        XCTAssertEqual(vc.lockView.titleLabel.text, L("incognito_tabs_are_locked"))
        XCTAssertEqual(vc.lockView.unlockButton.configuration?.title, L("unlock"))
        XCTAssertTrue(vc.content.accessibilityElementsHidden, "VoiceOver cannot read what is covered")

        vc.browser.activate(normal)
        XCTAssertTrue(vc.lockView.isHidden, "normal tabs are never covered")
        vc.browser.activate(secret)
        XCTAssertFalse(vc.lockView.isHidden)

        vc.showSwitcher()
        let switcher = try XCTUnwrap(vc.switcherView)
        XCTAssertTrue(switcher.showIncognito)
        XCTAssertFalse(switcher.lockView.isHidden)
        switcher.showIncognito = false
        XCTAssertTrue(switcher.lockView.isHidden)
        switcher.showIncognito = true
        XCTAssertFalse(switcher.lockView.isHidden)
        XCTAssertTrue(switcher.lockView.otherTabsButton.isHidden, "the switcher has its own side switch")
        switcher.onDismiss?()

        // See other tabs: the newest normal tab.
        vc.lockView.otherTabsButton.sendActions(for: .touchUpInside)
        XCTAssertTrue(vc.browser.active === normal)
        XCTAssertTrue(vc.lockView.isHidden)
    }

    func testUnlockSuccessAndFailure() async throws {
        let auth = FakeAuthenticator()
        let vc = screen(auth)
        _ = vc.browser.newTab(url: "", incognito: true)
        vc.incognitoLock.appDidEnterBackground(hasIncognito: true)

        auth.answer = false
        vc.lockView.unlockButton.sendActions(for: .touchUpInside)
        try await waitUntil(5) { auth.asked == 1 }
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertTrue(vc.incognitoLock.locked)
        XCTAssertFalse(vc.lockView.isHidden)

        auth.answer = true
        vc.lockView.unlockButton.sendActions(for: .touchUpInside)
        try await waitUntil(5) { !vc.incognitoLock.locked }
        XCTAssertTrue(vc.lockView.isHidden)
        XCTAssertFalse(vc.content.accessibilityElementsHidden)
        // Open until the app leaves again.
        vc.browser.activate(try XCTUnwrap(vc.browser.store.tabs(incognito: false).first))
        vc.browser.activate(try XCTUnwrap(vc.browser.store.tabs(incognito: true).first))
        XCTAssertTrue(vc.lockView.isHidden)
    }

    func testLinkWaitsWhileLocked() async throws {
        let auth = FakeAuthenticator()
        let vc = screen(auth)
        _ = vc.browser.newTab(url: "", incognito: true)
        vc.incognitoLock.appDidEnterBackground(hasIncognito: true)

        // A normal tab opens at once.
        let url = try XCTUnwrap(URL(string: "http://localhost:1/x"))
        vc.handle(.open(url))
        XCTAssertEqual(vc.browser.active?.url, url.absoluteString)
        XCTAssertFalse(vc.browser.active?.incognito ?? true)
        XCTAssertTrue(vc.incognitoLock.locked)

        // A new incognito tab waits behind the lock.
        let secrets = vc.browser.store.tabs(incognito: true).count
        vc.handle(.incognito)
        XCTAssertEqual(vc.heldLinks, [.incognito])
        XCTAssertEqual(vc.browser.store.tabs(incognito: true).count, secrets)
        XCTAssertTrue(vc.browser.active?.incognito == true)
        XCTAssertFalse(vc.lockView.isHidden)

        vc.lockView.unlockButton.sendActions(for: .touchUpInside)
        try await waitUntil(5) { vc.heldLinks.isEmpty }
        XCTAssertEqual(vc.browser.store.tabs(incognito: true).count, secrets + 1)
        XCTAssertTrue(vc.browser.active?.incognito == true)
        XCTAssertTrue(vc.lockView.isHidden)
    }

    func testFaceIdUsageDescription() throws {
        let key = "NSFaceIDUsageDescription"
        XCTAssertNotNil(Bundle.main.object(forInfoDictionaryKey: key))
        let id = try XCTUnwrap(Bundle.main.path(forResource: "id", ofType: "lproj").flatMap(Bundle.init(path:)))
        XCTAssertNotEqual(id.localizedString(forKey: key, value: nil, table: "InfoPlist"), key)
    }
}
