import XCTest

/// The App Review screen recording (docs/decisions/2026-12-07-ios-rilis.md §6): real taps from the
/// Home Screen through the typical flow, paced for a person to follow. Not part of the suite: it runs
/// only when `TEST_RUNNER_CT_REVIEW_FLOW` is set, from tool/ios_review_video.sh, which records the
/// simulator while `testFlow` runs. `testWarmUp` runs first so the filter lists are on the device.
@MainActor
final class ReviewFlowUITests: XCTestCase {
    private let app = XCUIApplication()

    override func setUp() async throws {
        continueAfterFailure = false
        guard ProcessInfo.processInfo.environment["CT_REVIEW_FLOW"] != nil else {
            throw XCTSkip("review recording only on request")
        }
    }

    /// First run off camera: the lists download and compile, then the app quits.
    func testWarmUp() {
        app.launchArguments = ["-skipWelcome", "YES"]
        app.launch()
        sleep(40)
        app.terminate()
    }

    /// The sheet's close button (a system Close item in its navigation bar); a changed switch
    /// takes effect with a reload when the sheet closes.
    private func dismissSheet() {
        let close = app.navigationBars.buttons.element(boundBy: app.navigationBars.buttons.count - 1)
        XCTAssertTrue(close.waitForExistence(timeout: 5))
        close.tap()
    }

    func testFlow() {
        // 1. Launch from the Home Screen.
        XCUIDevice.shared.press(.home)
        sleep(2)
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        let icon = springboard.icons["CTBrowser"]
        XCTAssertTrue(icon.waitForExistence(timeout: 10))
        // A new app lands on a later Home Screen page.
        for _ in 0..<4 where !icon.isHittable {
            springboard.swipeLeft()
            sleep(1)
        }
        icon.tap()

        // 2. Welcome: keep the defaults and start.
        let start = app.buttons["Start browsing"]
        if start.waitForExistence(timeout: 10) {
            sleep(3)
            start.tap()
        }
        sleep(2)

        // 3. A site with ads (a demo news site made for testing).
        // The new tab page's search box stands in for the address bar until it is tapped.
        let box = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'Search or type a web address'")).firstMatch
        XCTAssertTrue(box.waitForExistence(timeout: 10))
        box.tap()
        sleep(1)
        let field = app.textFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.typeText("riverside-daily.pages.dev\n")
        sleep(8)

        // 4. The shield: what was blocked on this page.
        let shield = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] 'site information'")).firstMatch
        XCTAssertTrue(shield.waitForExistence(timeout: 10))
        shield.tap()
        sleep(4)

        // 5. Blocking off for this site: the ads come back; then on again.
        let toggle = app.switches.firstMatch
        XCTAssertTrue(toggle.waitForExistence(timeout: 5))
        toggle.tap()
        sleep(2)
        dismissSheet()
        sleep(6)
        app.swipeUp()
        sleep(2)
        app.swipeDown()
        sleep(2)
        shield.tap()
        sleep(2)
        app.switches.firstMatch.tap()
        sleep(2)
        dismissSheet()
        sleep(5)

        // 6. Tabs: the switcher.
        let tabs = app.buttons.matching(NSPredicate(format: "label MATCHES '^[0-9]+ tabs?$'")).firstMatch
        tabs.tap()
        sleep(4)
        app.buttons["Back to the page"].firstMatch.tap()
        sleep(2)

        // 7. A new incognito tab, from the menu.
        app.buttons["More options"].firstMatch.tap()
        sleep(2)
        app.buttons["New incognito tab"].firstMatch.tap()
        sleep(3)
        // The incognito tab opens with the address field ready: browse a page there.
        app.textFields.firstMatch.typeText("riverside-daily.pages.dev/weather\n")
        sleep(6)

        // 8. Settings › Ad blocking.
        app.buttons["More options"].firstMatch.tap()
        sleep(2)
        app.buttons["Settings"].firstMatch.tap()
        sleep(3)
        app.cells.containing(.staticText, identifier: "Ad blocking").firstMatch.tap()
        sleep(6)
    }
}
