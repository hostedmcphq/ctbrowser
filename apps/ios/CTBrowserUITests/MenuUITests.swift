import XCTest

/// The ⋯ menu's icon row ends in Settings, beside Share, all of it on screen (owner, 28 December
/// 2026, after a review: Settings sat at the bottom of a long menu).
@MainActor
final class MenuUITests: XCTestCase {
    private let app = XCUIApplication()

    func testSettingsSitsBesideShare() {
        continueAfterFailure = false
        app.launchArguments = ["-skipWelcome", "YES"]
        app.launch()
        let menu = app.buttons["More options"]
        XCTAssertTrue(menu.waitForExistence(timeout: 15))
        menu.tap()
        let settings = app.buttons["Settings"]
        let share = app.buttons["Share"]
        XCTAssertTrue(settings.waitForExistence(timeout: 5))
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = "menu"
        shot.lifetime = .keepAlways
        add(shot)
        XCTAssertTrue(settings.isHittable, "on screen, not scrolled out of the row")
        XCTAssertLessThan(abs(settings.frame.midY - share.frame.midY), 4, "in the row with Share")
        XCTAssertGreaterThan(settings.frame.minX, share.frame.maxX - 1, "right of Share")
        settings.tap()
        XCTAssertTrue(app.navigationBars["Settings"].waitForExistence(timeout: 5))
    }
}
