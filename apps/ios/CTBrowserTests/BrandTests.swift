import UIKit
import XCTest
@testable import CTBrowser

/// The app is CTBrowser (docs/decisions/2026-12-07-rebrand-ctbrowser.md §5).
final class BrandTests: XCTestCase {
    func testBundleNameAndVersion() {
        XCTAssertEqual(Bundle.main.bundleIdentifier, "com.ctbrowser.dev")
        XCTAssertEqual(Bundle.main.object(forInfoDictionaryKey: "CFBundleDisplayName") as? String, "CTBrowser")
        // The same version as Android: tool/check_ios_version.py compares it with build.gradle.kts.
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
        let parts = version.split(separator: ".").compactMap { Int($0) }
        XCTAssertEqual(parts.count, 3, version)
        // Android's versionCode (docs/06 §16): 100000 + major×10000 + minor×100 + patch.
        let code = parts.count == 3 ? 100000 + parts[0] * 10000 + parts[1] * 100 + parts[2] : -1
        XCTAssertEqual(Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String, String(code), "Android's versionCode")
    }

    /// No background modes: App Review rejected `audio` under 2.5.4 (19 December 2026), since a
    /// page's sound stops when the app leaves the screen.
    func testNoBackgroundModes() {
        XCTAssertNil(Bundle.main.object(forInfoDictionaryKey: "UIBackgroundModes"))
    }

    func testQuickActionsUseTheNewScheme() throws {
        XCTAssertEqual(AppLink.parse(try XCTUnwrap(URL(string: "ctbrowser://new-tab"))), .newTab)
        XCTAssertNil(AppLink.parse(try XCTUnwrap(URL(string: "bibrowser://new-tab"))))
    }

    @MainActor
    func testWelcomeShowsTheWordmark() throws {
        XCTAssertNotNil(UIImage(named: "Wordmark"))
        let welcome = WelcomeScreen(adblock: nil) {}
        welcome.loadViewIfNeeded()
        let marks = imageViews(in: welcome.view).filter { $0.accessibilityLabel == "CTBrowser" }
        XCTAssertEqual(marks.count, 1)
        XCTAssertNotNil(marks.first?.image)
    }

    @MainActor
    private func imageViews(in view: UIView) -> [UIImageView] {
        var found = view.subviews.flatMap { imageViews(in: $0) }
        if let image = view as? UIImageView { found.append(image) }
        return found
    }
}
