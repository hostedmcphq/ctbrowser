import UIKit
import XCTest
@testable import CTBrowser

/// The group strip by the bar and "Open in new tab in group"
/// (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.2).
@MainActor
final class GroupStripTests: XCTestCase {
    private var window: UIWindow?

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
    }

    override func tearDown() async throws {
        window?.rootViewController?.dismiss(animated: false)
        window?.isHidden = true
        window = nil
    }

    private func screen(windowed: Bool = false) throws -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        if windowed {
            let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
            let window = UIWindow(windowScene: scene)
            window.rootViewController = nav
            window.makeKeyAndVisible()
            self.window = window
        }
        return vc
    }

    private func tab(_ vc: BrowserViewController, _ host: String, incognito: Bool = false) -> Tab {
        let tab = vc.browser.newTab(url: "", incognito: incognito)
        tab.url = "https://\(host)/"
        tab.title = host
        return tab
    }

    func testStripOnlyForGroupedActiveTab() throws {
        let vc = try screen()
        let store = vc.browser.store
        let a = tab(vc, "a.example")
        let b = tab(vc, "b.example")
        let c = tab(vc, "c.example")
        vc.browser.activate(b)
        let strip = vc.groupStrip
        XCTAssertTrue(strip.isHidden)

        let group = store.newGroup(for: a)
        store.add([b], to: group)
        XCTAssertFalse(strip.isHidden)
        XCTAssertEqual(strip.name, LP("tabs_count", 2))
        XCTAssertEqual(strip.chips.map(\.accessibilityLabel), ["a.example", "b.example" + L("current_tab")])
        store.update(group, title: "Trip")
        XCTAssertEqual(strip.name, "Trip")

        strip.chips[0].sendActions(for: .touchUpInside)
        XCTAssertTrue(vc.browser.active === a)
        XCTAssertEqual(strip.chips.map(\.accessibilityLabel), ["a.example" + L("current_tab"), "b.example"])

        vc.browser.activate(c)
        XCTAssertTrue(strip.isHidden, "c is in no group")
        let height = vc.groupStrip.frame.height
        vc.view.layoutIfNeeded()
        XCTAssertEqual(vc.groupStrip.frame.height, 0, "no room kept for a hidden strip (was \(height))")
    }

    func testStripPlusOpensTabInGroup() async throws {
        let vc = try screen(windowed: true)
        let store = vc.browser.store
        let a = tab(vc, "a.example")
        let b = tab(vc, "b.example")
        let group = store.newGroup(for: a)
        store.add([b], to: group)
        vc.browser.activate(a)

        vc.groupStrip.addButton.sendActions(for: .touchUpInside)
        let added = try XCTUnwrap(vc.browser.active)
        XCTAssertTrue(added.isNewTabPage)
        XCTAssertEqual(store.tabs(inGroup: group).map(\.id), [a.id, b.id, added.id])
        XCTAssertEqual(vc.groupStrip.chips.count, 3)

        vc.groupStrip.nameButton.sendActions(for: .touchUpInside)
        try await waitUntil(5) { (self.window?.rootViewController?.presentedViewController as? GroupSheet)?.group === group }
    }

    func testLinkMenuOpenInGroup() throws {
        let vc = try screen()
        let store = vc.browser.store
        let from = tab(vc, "from.example")
        let link = try XCTUnwrap(URL(string: "http://localhost:1/next"))
        let item = try XCTUnwrap(vc.pageActions.groups(for: from, link: link, touched: nil).joined().first { $0.title == L("open_in_new_tab_in_group") })
        item.run()
        let group = try XCTUnwrap(store.group(id: from.groupId), "a group made for the opener")
        let members = store.tabs(inGroup: group)
        XCTAssertEqual(members.count, 2)
        XCTAssertTrue(members.first === from)
        XCTAssertTrue(vc.browser.active === from, "the new tab waits behind")
        XCTAssertEqual(members.last?.parentId, from.id)
        XCTAssertEqual(vc.snackText, L("opened_in_group"))
        // A second link joins the same group.
        try XCTUnwrap(vc.pageActions.groups(for: from, link: link, touched: nil).joined().first { $0.title == L("open_in_new_tab_in_group") }).run()
        XCTAssertEqual(store.tabs(inGroup: group).count, 3)
        XCTAssertEqual(store.groups.count, 1)
    }
}
