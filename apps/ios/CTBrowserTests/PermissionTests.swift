import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Camera and microphone for sites (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.9).
@MainActor
final class PermissionTests: XCTestCase {
    private let site = "https://cam.test/room"
    private let both = ["Camera", "Microphone"]

    override func setUp() async throws {
        try TestCore.start()
        _ = try? CtCore.call("sites.resetAllSiteSettings")
    }

    override func tearDown() async throws {
        _ = try? CtCore.call("sites.resetAllSiteSettings")
    }

    private func set(_ permission: String, _ state: String) throws {
        _ = try CtCore.call("sites.setSitePermission", ["url_or_host": site, "permission": permission, "state": state])
    }

    private func stored(_ permission: String) -> String? {
        (try? CtCore.call("sites.getSiteSettings", ["url_or_host": site]) as? [String: Any])?[permission.lowercased()] as? String
    }

    /// A broker whose sheet answers `answer` and counts how often it was shown.
    private func broker(_ answer: Bool?) -> (PermissionBroker, Asked) {
        let asked = Asked()
        let broker = PermissionBroker()
        broker.ask = { site, permissions, incognito in
            asked.calls.append((site, permissions, incognito))
            return answer
        }
        return (broker, asked)
    }

    func testStoredAllowGrants() async throws {
        try set("Camera", "Allow")
        try set("Microphone", "Allow")
        let (broker, asked) = broker(false)
        let decision = await broker.decide(url: site, permissions: both, incognito: false)
        XCTAssertEqual(decision, .grant)
        XCTAssertTrue(asked.calls.isEmpty)
    }

    func testStoredBlockDenies() async throws {
        try set("Camera", "Allow")
        try set("Microphone", "Block")
        let (broker, asked) = broker(true)
        let decision = await broker.decide(url: site, permissions: both, incognito: false)
        XCTAssertEqual(decision, .deny)
        XCTAssertTrue(asked.calls.isEmpty)
    }

    func testAskStoresAnswer() async throws {
        let (broker, asked) = broker(true)
        let decision = await broker.decide(url: site, permissions: both, incognito: false)
        XCTAssertEqual(decision, .grant)
        XCTAssertEqual(asked.calls.count, 1)
        XCTAssertEqual(asked.calls.first?.permissions, both)
        XCTAssertEqual(asked.calls.first?.site, "cam.test")
        XCTAssertEqual(stored("Camera"), "Allow")
        XCTAssertEqual(stored("Microphone"), "Allow")
        // Remembered: no second sheet.
        _ = await broker.decide(url: site, permissions: both, incognito: false)
        XCTAssertEqual(asked.calls.count, 1)
        // A Block answer is remembered too.
        let (blocker, _) = self.broker(false)
        let d1 = await blocker.decide(url: "https://other.test/", permissions: ["Camera"], incognito: false)
        XCTAssertEqual(d1, .deny)
        XCTAssertEqual((try CtCore.call("sites.getSiteSettings", ["url_or_host": "other.test"]) as? [String: Any])?["camera"] as? String,
                       "Block")
    }

    /// Incognito keeps a site's Block, asks again where a normal tab allowed, and saves nothing.
    func testIncognitoAnswerNotStored() async throws {
        let (broker, asked) = broker(true)
        let d2 = await broker.decide(url: site, permissions: ["Camera"], incognito: true)
        XCTAssertEqual(d2, .grant)
        XCTAssertEqual(asked.calls.first?.incognito, true)
        XCTAssertEqual(stored("Camera"), "Default")
        try set("Camera", "Allow")
        let d3 = await broker.decide(url: site, permissions: ["Camera"], incognito: true)
        XCTAssertEqual(d3, .grant)
        XCTAssertEqual(asked.calls.count, 2)
        try set("Camera", "Block")
        let d4 = await broker.decide(url: site, permissions: ["Camera"], incognito: true)
        XCTAssertEqual(d4, .deny)
        XCTAssertEqual(asked.calls.count, 2)
    }

    func testDismissDenies() async throws {
        let (broker, asked) = broker(nil)
        let d5 = await broker.decide(url: site, permissions: both, incognito: false)
        XCTAssertEqual(d5, .deny)
        XCTAssertEqual(asked.calls.count, 1)
        XCTAssertEqual(stored("Camera"), "Default")
        XCTAssertEqual(stored("Microphone"), "Default")
        // A tab not on screen never shows the sheet.
        let d6 = await broker.decide(url: site, permissions: both, incognito: false, canAsk: false)
        XCTAssertEqual(d6, .deny)
        XCTAssertEqual(asked.calls.count, 1)
    }

    /// The sheet a site's request shows: its title, note and buttons.
    func testSheetTexts() async throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let window = UIWindow(windowScene: try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene))
        window.rootViewController = AppNavigationController(rootViewController: vc)
        window.makeKeyAndVisible()
        defer { window.isHidden = true }
        let answer = Task { await vc.askPermission(site: "cam.test", permissions: ["Camera", "Microphone"], incognito: false) }
        var sheet: Sheet?
        try await waitUntil {
            sheet = vc.navigationController?.presentedViewController as? Sheet
            return sheet?.isBeingPresented == false
        }
        XCTAssertEqual(sheet?.title, L("x_wants_to_use_y", "cam.test", L("your_camera_and_microphone")))
        XCTAssertEqual(sheet?.messages, [L("you_can_change_this_in_site_settings")])
        XCTAssertEqual(sheet?.choices, [L("block"), L("allow")])
        sheet?.press(L("allow"))
        let allowed = await answer.value
        XCTAssertEqual(allowed, true)

        // Swiped away: no answer, and the next request can ask again.
        let second = Task { await vc.askPermission(site: "cam.test", permissions: ["Camera"], incognito: false) }
        try await waitUntil { (vc.navigationController?.presentedViewController as? Sheet)?.isBeingPresented == false }
        vc.navigationController?.dismiss(animated: false)
        let none = await second.value
        XCTAssertNil(none)
        XCTAssertEqual(PermissionBroker.label(["Camera"]), L("your_camera"))
        XCTAssertEqual(PermissionBroker.label(["Microphone"]), L("your_microphone"))
    }

    /// A page asks while a sheet of the app's is on its way out: the question waits for that, it
    /// is not refused.
    func testAQuestionWaitsForASheetOnItsWayOut() async throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let window = UIWindow(windowScene: try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene))
        window.rootViewController = AppNavigationController(rootViewController: vc)
        window.makeKeyAndVisible()
        defer { window.isHidden = true }
        let nav = try XCTUnwrap(vc.navigationController)
        for old in [Sheet(), ProfileSheet(host: vc)] {
            if type(of: old) == Sheet.self { old.heading("Old") }
            nav.present(old, animated: false)
            try await waitUntil(5) { nav.presentedViewController === old && !old.isBeingPresented }
            old.close()
            XCTAssertTrue(old.isBeingDismissed)
            let answer = Task { await vc.askPermission(site: "cam.test", permissions: ["Camera"], incognito: false) }
            try await waitUntil(5) {
                guard let new = nav.presentedViewController as? Sheet, new !== old else { return false }
                return !new.isBeingPresented
            }
            (nav.presentedViewController as? Sheet)?.press(L("allow"))
            let allowed = await answer.value
            XCTAssertEqual(allowed, true)
            try await waitUntil(5) { nav.presentedViewController == nil }
        }
    }

    func testUsageDescriptionsPresent() throws {
        let texts = [
            "NSCameraUsageDescription": "Scans QR codes, and sites you allow can use the camera, for example for video calls.",
            "NSMicrophoneUsageDescription": "Sites you allow can use the microphone, for example for calls and voice search.",
            "NSLocationWhenInUseUsageDescription": "Sites you allow can use your location, for example for maps.",
            // The share sheet's Save Image (Share image, a downloaded image in Quick Look) ends
            // the app without it.
            "NSPhotoLibraryAddUsageDescription": "Images you save from the share sheet go to your photo library.",
        ]
        for (key, text) in texts {
            XCTAssertNotNil(Bundle.main.object(forInfoDictionaryKey: key), key)
            let en = try XCTUnwrap(Bundle.main.path(forResource: "en", ofType: "lproj").flatMap(Bundle.init(path:)), "en.lproj")
            XCTAssertEqual(en.localizedString(forKey: key, value: nil, table: "InfoPlist"), text)
            let id = try XCTUnwrap(Bundle.main.path(forResource: "id", ofType: "lproj").flatMap(Bundle.init(path:)), "id.lproj")
            XCTAssertNotEqual(id.localizedString(forKey: key, value: nil, table: "InfoPlist"), text, key)
        }
    }

    func testSiteDetailShowsCameraAndMicrophone() throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        let detail = SiteDetailScreen(host: vc, site: site)
        detail.loadViewIfNeeded()
        XCTAssertEqual(detail.tile(L("camera"))?.value, L("ask_default"))
        XCTAssertEqual(detail.tile(L("microphone"))?.value, L("ask_default"))
        detail.setPermission("Camera", "Block")
        XCTAssertEqual(detail.tile(L("camera"))?.value, L("blocked"))
        XCTAssertEqual(SiteSettingsScreen.summary(["host": "cam.test", "camera": "Block"]), L("x_blocked", L("camera")))
        // Settings › Site settings names them too.
        XCTAssertTrue(L("site_settings_explained_ios").contains(L("camera").lowercased()))
        XCTAssertTrue(L("site_settings_explained_ios").contains(L("microphone").lowercased()))
        let list = SiteSettingsScreen(host: vc)
        list.loadViewIfNeeded()
        XCTAssertEqual(Array(list.titles.prefix(5)), [L("all_sites"), L("javascript"), L("pop_ups_and_redirects"),
                                                      L("images"), L("camera_microphone_location_ask")])
    }
}

/// What the sheet was asked, in order.
@MainActor
private final class Asked {
    var calls: [(site: String, permissions: [String], incognito: Bool)] = []
}
