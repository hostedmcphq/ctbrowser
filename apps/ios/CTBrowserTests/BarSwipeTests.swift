import UIKit
import XCTest
@testable import CTBrowser

/// Swipes on the address bar (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.4).
@MainActor
final class BarSwipeTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
    }

    func testDecide() {
        XCTAssertEqual(BarSwipe.decide(dx: -60, dy: 5, barAtBottom: false), .next)
        XCTAssertEqual(BarSwipe.decide(dx: 60, dy: 5, barAtBottom: false), .previous)
        XCTAssertNil(BarSwipe.decide(dx: 30, dy: 0, barAtBottom: false), "too short")
        XCTAssertNil(BarSwipe.decide(dx: -60, dy: 40, barAtBottom: false), "not sideways enough")
        XCTAssertEqual(BarSwipe.decide(dx: 0, dy: 60, barAtBottom: false), .switcher)
        XCTAssertEqual(BarSwipe.decide(dx: 0, dy: -60, barAtBottom: true), .switcher)
        XCTAssertNil(BarSwipe.decide(dx: 0, dy: 60, barAtBottom: true), "away from the page")
        XCTAssertNil(BarSwipe.decide(dx: 0, dy: -60, barAtBottom: false), "away from the page")
        XCTAssertNil(BarSwipe.decide(dx: 50, dy: 55, barAtBottom: false), "diagonal")
    }

    func testSwipeMovesWithinMode() throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        let browser = vc.browser
        let a = browser.newTab(url: "", incognito: false)
        let b = browser.newTab(url: "", incognito: false)
        let secret = browser.newTab(url: "", incognito: true)
        let c = browser.newTab(url: "", incognito: false)
        browser.activate(a)
        vc.barSwiped(.next)
        XCTAssertTrue(browser.active === b)
        vc.barSwiped(.next)
        XCTAssertTrue(browser.active === c, "the incognito tab is skipped")
        vc.barSwiped(.next)
        XCTAssertTrue(browser.active === c, "the last tab stays")
        vc.barSwiped(.previous)
        XCTAssertTrue(browser.active === b)
        browser.activate(secret)
        vc.barSwiped(.previous)
        XCTAssertTrue(browser.active === secret, "the only incognito tab")
        vc.barSwiped(.switcher)
        XCTAssertEqual(vc.switcherView?.isHidden, false)
        XCTAssertEqual(vc.switcherView?.showIncognito, true)
    }

    /// Past the last tab nothing moves; the bar gives a small bounce instead (spec §4).
    func testASwipePastTheLastTabBounces() throws {
        try XCTSkipIf(UIAccessibility.isReduceMotionEnabled, "no motion asked for")
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        let window = UIWindow(frame: UIScreen.main.bounds)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        defer { window.isHidden = true }
        window.layoutIfNeeded()
        XCTAssertNotNil(vc.view.window, "on the screen")
        XCTAssertNotNil(vc.topBar.window, "the bar on the screen")
        let last = vc.browser.newTab(url: "", incognito: false)
        vc.browser.activate(last)
        vc.topBar.layer.removeAllAnimations()
        vc.barSwiped(.next)
        XCTAssertTrue(vc.browser.active === last)
        XCTAssertFalse(vc.topBar.layer.animationKeys()?.isEmpty ?? true, "a bounce")
    }

    func testBarPanOnlyWhileNotEditing() {
        let bar = TopBar()
        XCTAssertTrue(bar.gestureRecognizers?.contains { $0 === bar.swipe } == true)
        XCTAssertTrue(bar.gestureRecognizerShouldBegin(bar.swipe))
        bar.beginEditing(text: "")
        XCTAssertFalse(bar.gestureRecognizerShouldBegin(bar.swipe))
    }
}
