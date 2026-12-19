import UIKit
import XCTest
@testable import CTBrowser

/// Tab groups in the switcher and the group sheets
/// (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.2).
@MainActor
final class TabGroupUITests: XCTestCase {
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

    private var presented: UIViewController? {
        window?.rootViewController?.presentedViewController
    }

    private func tab(_ vc: BrowserViewController, _ host: String, incognito: Bool = false) -> Tab {
        let tab = vc.browser.newTab(url: "", incognito: incognito)
        tab.url = "https://\(host)/"
        tab.title = host
        return tab
    }

    /// Runs a menu item the way a tap does.
    private func tap(_ element: UIMenuElement?) throws {
        let action = try XCTUnwrap(element as? UIAction)
        XCTAssertFalse(action.attributes.contains(.disabled))
        action.perform(NSSelectorFromString("performWithSender:target:"), with: nil, with: nil)
    }

    private func item(_ menu: UIMenu, _ title: String) -> UIMenuElement? {
        menu.children.flatMap { ($0 as? UIMenu)?.children ?? [$0] }.first { $0.title == title }
    }

    func testGroupIsOneCard() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let b = store.open(url: "https://b.example/", incognito: false)
        let c = store.open(url: "https://c.example/", incognito: false)
        let group = store.newGroup(for: b)
        store.add([c], to: group)
        let switcher = TabSwitcherView(store: store)
        XCTAssertEqual(switcher.entries.count, 2)
        guard case .tab(let first) = switcher.entries.first, case .group(let g, let members) = switcher.entries.last else {
            return XCTFail("a tab, then the group")
        }
        XCTAssertTrue(first === a)
        XCTAssertTrue(g === group)
        XCTAssertEqual(members.map(\.id), [b.id, c.id])
        // A search shows the matching tabs on their own.
        switcher.query = "c.example"
        guard case .tab(let found) = switcher.entries.first, switcher.entries.count == 1 else { return XCTFail("one tab card") }
        XCTAssertTrue(found === c)
        // The incognito side never shows a normal group.
        switcher.query = ""
        switcher.showIncognito = true
        XCTAssertTrue(switcher.entries.isEmpty)
    }

    func testGroupCardTitle() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let b = store.open(url: "https://b.example/", incognito: false)
        let group = store.newGroup(for: a)
        store.add([b], to: group)
        let card = GroupCard(frame: CGRect(x: 0, y: 0, width: 180, height: 240))
        card.show(group, tabs: [a, b], active: false)
        XCTAssertEqual(card.name, LP("tabs_count", 2))
        XCTAssertEqual(card.accessibilityLabel, L("tab_group_x", LP("tabs_count", 2)))
        group.title = "Trip"
        card.show(group, tabs: [a, b], active: true)
        XCTAssertEqual(card.name, "Trip")
        XCTAssertEqual(card.accessibilityLabel, L("tab_group_x", "Trip") + L("current_tab"))
    }

    func testCardMenuAddsToNewAndExistingGroup() throws {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let b = store.open(url: "https://b.example/", incognito: false)
        let c = store.open(url: "https://c.example/", incognito: false)
        let secret = store.open(url: "https://s.example/", incognito: true)
        let secret2 = store.open(url: "https://s2.example/", incognito: true)
        let trip = store.newGroup(for: b)
        trip.title = "Trip"
        let hidden = store.newGroup(for: secret)
        hidden.title = "Hidden"
        let switcher = TabSwitcherView(store: store)

        let menu = switcher.cardMenu(for: a)
        let add = try XCTUnwrap(menu.children.first as? UIMenu)
        XCTAssertEqual(add.title, L("add_to_group"))
        XCTAssertEqual(add.children.map(\.title), [L("add_to_new_group"), L("add_to_x", "Trip")], "only groups of its kind")
        XCTAssertNil(item(menu, L("remove_from_group")))
        XCTAssertEqual((switcher.cardMenu(for: secret2).children.first as? UIMenu)?.children.map(\.title),
                       [L("add_to_new_group"), L("add_to_x", "Hidden")])

        try tap(item(menu, L("add_to_x", "Trip")))
        XCTAssertEqual(store.tabs(inGroup: trip).map(\.id), [b.id, a.id])
        XCTAssertEqual(switcher.entries.count, 2, "the group card and c")

        try tap(item(switcher.cardMenu(for: c), L("add_to_new_group")))
        let fresh = try XCTUnwrap(store.group(id: c.groupId))
        XCTAssertFalse(fresh === trip)
        XCTAssertEqual(fresh.color, 2, "the first colour no group uses")

        let grouped = switcher.cardMenu(for: a)
        XCTAssertFalse((grouped.children.first as? UIMenu)?.children.map(\.title).contains(L("add_to_x", "Trip")) ?? true,
                       "its own group is not offered")
        try tap(item(grouped, L("remove_from_group")))
        XCTAssertNil(a.groupId)
        XCTAssertEqual(store.tabs(inGroup: trip).map(\.id), [b.id])
    }

    func testGroupSheetRenameColourUngroupClose() async throws {
        let vc = try screen(windowed: true)
        let store = vc.browser.store
        let a = tab(vc, "a.example")
        let b = tab(vc, "b.example")
        let c = tab(vc, "c.example")
        let group = store.newGroup(for: a)
        store.add([b], to: group)

        let sheet = GroupSheet(host: vc, group: group)
        sheet.loadViewIfNeeded()
        XCTAssertEqual(sheet.name, LP("tabs_count", 2))
        XCTAssertEqual(sheet.members, ["a.example", "b.example"])
        sheet.rename("Trip")
        XCTAssertEqual(group.title, "Trip")
        XCTAssertEqual(sheet.name, "Trip")
        sheet.setColor(4)
        XCTAssertEqual(group.color, 4)

        sheet.newTabInGroup()
        let added = try XCTUnwrap(vc.browser.active)
        XCTAssertEqual(added.groupId, group.id)
        XCTAssertTrue(added.isNewTabPage)
        XCTAssertEqual(store.tabs(inGroup: group).count, 3)

        // Ungroup leaves the tabs open.
        let other = store.newGroup(for: c)
        let ungroupSheet = GroupSheet(host: vc, group: other)
        ungroupSheet.ungroup()
        XCTAssertNil(c.groupId)
        XCTAssertTrue(store.tabs.contains { $0 === c })
        XCTAssertFalse(store.groups.contains { $0 === other })

        // Close group asks first, then its tabs go to Recent tabs.
        vc.present(sheet, animated: false)
        try await waitUntil(5) { self.presented === sheet }
        sheet.closeGroup()
        try await waitUntil(5) {
            let question = sheet.presentedViewController as? Sheet
            return question?.title == LP("close_tabs_question", 3) && question?.isBeingPresented == false
        }
        XCTAssertEqual(store.tabs(inGroup: group).count, 3, "nothing closed before the answer")
        (sheet.presentedViewController as? Sheet)?.press(L("close_group"))
        try await waitUntil(5) { store.tabs(inGroup: group).isEmpty }
        XCTAssertFalse(store.groups.contains { $0 === group })
        XCTAssertEqual(Set(store.recent.prefix(2).map(\.url)), ["https://a.example/", "https://b.example/"])
        try await waitUntil(5) { self.presented == nil }
    }

    func testNewTabGroupFromSwitcherMenu() async throws {
        let vc = try screen(windowed: true)
        _ = tab(vc, "a.example")
        vc.showSwitcher()
        let switcher = try XCTUnwrap(vc.switcherView)
        let menu = UIMenu(children: switcher.menuElements())
        let count = vc.browser.store.tabs.count
        try tap(item(menu, L("new_tab_group")))
        XCTAssertEqual(vc.browser.store.tabs.count, count + 1)
        let tab = try XCTUnwrap(vc.browser.active)
        let group = try XCTUnwrap(vc.browser.store.group(id: tab.groupId))
        XCTAssertEqual(vc.browser.store.tabs(inGroup: group).map(\.id), [tab.id])
        XCTAssertTrue(switcher.isHidden)
        try await waitUntil(5) { (self.presented as? NameGroupSheet)?.fields.first?.isFirstResponder == true }
        let sheet = try XCTUnwrap(presented as? NameGroupSheet)
        sheet.fields.first?.text = "Work"
        sheet.pickColor(3)
        sheet.save()
        XCTAssertEqual(group.title, "Work")
        XCTAssertEqual(group.color, 3)
        try await waitUntil(5) { self.presented == nil }

        switcher.showIncognito = true
        XCTAssertNil(item(UIMenu(children: switcher.menuElements()), L("new_tab_group")), "the normal side only")
    }
}
