import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Tab switcher and sessions (DESIGN.md §5, docs/09 §2.4, §2.6).
@MainActor
final class SwitcherTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
    }

    func testSwitcherFiltersByModeAndQuery() {
        let store = TabStore(liveLimit: 3)
        store.open(url: "https://alpha.example/", incognito: false).title = "Alpha"
        store.open(url: "https://beta.example/", incognito: false).title = "Beta"
        store.open(url: "https://gamma.example/", incognito: true).title = "Gamma"
        let switcher = TabSwitcherView(store: store)
        switcher.showIncognito = false
        XCTAssertEqual(switcher.visibleTabs.map(\.title), ["Alpha", "Beta"])
        switcher.query = "alp"
        XCTAssertEqual(switcher.visibleTabs.map(\.title), ["Alpha"])
        switcher.query = "beta.example"
        XCTAssertEqual(switcher.visibleTabs.map(\.title), ["Beta"])
        switcher.query = ""
        switcher.showIncognito = true
        XCTAssertEqual(switcher.visibleTabs.map(\.title), ["Gamma"])
    }

    func testSwitcherCloseUndo() {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let second = vc.browser.newTab(url: "https://second.example/", incognito: false)
        vc.showSwitcher()
        XCTAssertFalse(vc.switcherView?.isHidden ?? true)
        XCTAssertEqual(vc.switcherView?.visibleTabs.count, 2)
        vc.closeFromSwitcher(second)
        XCTAssertEqual(vc.switcherView?.visibleTabs.count, 1)
        XCTAssertTrue(vc.undoVisible)
        vc.undoClose()
        XCTAssertEqual(vc.switcherView?.visibleTabs.count, 2)
        XCTAssertTrue(vc.browser.store.tabs.contains { $0 === second })
    }

    /// The Undo message sits where New tab was, as wide as its words, and leaves with the switcher.
    func testUndoMessageTakesTheNewTabButtonsPlace() async throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = AppNavigationController(rootViewController: vc)
        window.makeKeyAndVisible()
        defer { window.isHidden = true }
        let second = vc.browser.newTab(url: "https://second.example/", incognito: false)
        vc.showSwitcher()
        vc.closeFromSwitcher(second)
        // The keyboard guide finds its place (the bottom, no keyboard) a run loop after the window shows.
        try await waitUntil(3) {
            vc.view.layoutIfNeeded()
            return vc.view.keyboardLayoutGuide.layoutFrame.minY >= vc.view.safeAreaLayoutGuide.layoutFrame.maxY - 0.5
        }
        let button = try XCTUnwrap(vc.switcherView?.newTabButton)
        XCTAssertFalse(button.isEnabled, "New tab waits under the message")
        XCTAssertEqual(vc.snack.frame.maxY, button.convert(button.bounds, to: vc.view).maxY, accuracy: 0.5, "as low as New tab")
        XCTAssertLessThan(vc.snack.frame.width, vc.view.bounds.width * 0.75, "as wide as its words")
        XCTAssertEqual(vc.snack.frame.height, 48, accuracy: 0.5, "a short message keeps to one line")
        vc.undoClose()
        XCTAssertTrue(button.isEnabled, "New tab is back")

        vc.closeFromSwitcher(second)
        XCTAssertTrue(vc.undoVisible)
        vc.switcherView?.onSelect?(try XCTUnwrap(vc.browser.active))
        try await waitUntil(3) { vc.switcherView?.isHidden == true }
        XCTAssertFalse(vc.undoVisible, "over the page it would cover the bar")
    }

    func testSelectingCardActivatesTab() {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let first = vc.browser.active!
        vc.browser.newTab(url: "https://second.example/", incognito: false)
        vc.showSwitcher()
        vc.switcherView?.onSelect?(first)
        XCTAssertTrue(vc.browser.active === first)
    }

    func testSessionRestoresNormalTabsOnly() async throws {
        let first = BrowserViewController(autoUpdate: false, restoreSession: false)
        first.loadViewIfNeeded()
        let a = first.browser.newTab(url: "https://session-a.example/", incognito: false)
        a.title = "A"
        first.browser.newTab(url: "https://session-b.example/", incognito: false)
        first.browser.newTab(url: "https://secret.example/", incognito: true)
        first.saveSession()

        let second = BrowserViewController(autoUpdate: false, restoreSession: true)
        second.loadViewIfNeeded()
        let urls = second.browser.store.tabs.map(\.url)
        XCTAssertEqual(urls, ["https://session-a.example/", "https://session-b.example/"])
        XCTAssertFalse(second.browser.store.tabs.contains { $0.incognito })
        XCTAssertEqual(second.browser.active?.url, "https://session-b.example/",
                       "the incognito tab was active; the last normal tab takes its place")
        try await waitUntil(15) { second.browser.active?.isLive == true }  // after the filter lists
        XCTAssertEqual(second.browser.store.tabs.filter(\.isLive).count, 1, "only the active tab gets a web view")
    }
}
