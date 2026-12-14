import UIKit
import XCTest
@testable import CTBrowser

/// Select tabs in the switcher (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.3).
@MainActor
final class SelectTabsTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
    }

    private func screen() -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return vc
    }

    private func tab(_ vc: BrowserViewController, _ url: String, incognito: Bool = false) -> Tab {
        let tab = vc.browser.newTab(url: "", incognito: incognito)
        tab.url = url
        tab.title = url
        return tab
    }

    private func tap(_ element: UIMenuElement?) throws {
        let action = try XCTUnwrap(element as? UIAction)
        XCTAssertFalse(action.attributes.contains(.disabled))
        action.perform(NSSelectorFromString("performWithSender:target:"), with: nil, with: nil)
    }

    private func item(_ elements: [UIMenuElement], _ title: String) -> UIMenuElement? {
        elements.flatMap { ($0 as? UIMenu)?.children ?? [$0] }.first { $0.title == title }
    }

    private var bar: (TabSwitcherView) -> [Bool] {
        { [$0.groupSelectedButton.isEnabled, $0.bookmarkSelectedButton.isEnabled, $0.closeSelectedButton.isEnabled] }
    }

    func testSelectingShowsTabsNotGroups() throws {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let b = store.open(url: "https://b.example/", incognito: false)
        let c = store.open(url: "https://c.example/", incognito: false)
        store.add([c], to: store.newGroup(for: b))
        let switcher = TabSwitcherView(store: store)
        XCTAssertEqual(switcher.entries.count, 2)

        try tap(item(switcher.menuElements(), L("select_tabs")))
        XCTAssertTrue(switcher.selecting)
        XCTAssertEqual(switcher.entries.count, 3, "every tab on its own")
        XCTAssertEqual(switcher.selectionLabel.text, LP("x_selected", 0))
        XCTAssertEqual(bar(switcher), [false, false, false])
        XCTAssertFalse(switcher.selectionLabel.isHidden)
        XCTAssertFalse(switcher.selectionBar.isHidden)
        XCTAssertTrue(switcher.newTabButton.isHidden)

        switcher.toggle(a)
        switcher.toggle(c)
        XCTAssertEqual(switcher.selected, [a.id, c.id])
        XCTAssertEqual(switcher.selectionLabel.text, LP("x_selected", 2))
        XCTAssertEqual(bar(switcher), [true, true, true])
        switcher.toggle(a)
        XCTAssertEqual(switcher.selected, [c.id])

        // ✕ leaves select mode and stays in the switcher.
        var dismissed = false
        switcher.onDismiss = { dismissed = true }
        switcher.backButton.sendActions(for: .touchUpInside)
        XCTAssertFalse(switcher.selecting)
        XCTAssertFalse(dismissed)
        XCTAssertTrue(switcher.selected.isEmpty)
        XCTAssertEqual(switcher.entries.count, 2)
        XCTAssertTrue(switcher.selectionBar.isHidden)
        XCTAssertFalse(switcher.newTabButton.isHidden)
    }

    func testCloseSelectedUndoesTogether() throws {
        let vc = screen()
        let a = tab(vc, "https://a.example/")
        let b = tab(vc, "https://b.example/")
        let c = tab(vc, "https://c.example/")
        _ = tab(vc, "https://d.example/")
        let before = vc.browser.store.tabs.map(\.id)
        vc.showSwitcher()
        let switcher = try XCTUnwrap(vc.switcherView)
        switcher.beginSelecting()
        for t in [a, b, c] { switcher.toggle(t) }
        switcher.closeSelectedButton.sendActions(for: .touchUpInside)
        XCTAssertFalse(switcher.selecting)
        XCTAssertEqual(vc.browser.store.tabs.count, before.count - 3)
        XCTAssertEqual(vc.snackText, LP("tabs_closed", 3))
        vc.undoClose()
        XCTAssertEqual(vc.browser.store.tabs.map(\.id), before)
    }

    func testBookmarkSkipsSaved() throws {
        let vc = screen()
        let id = UUID().uuidString.prefix(8).lowercased()
        let saved = "https://saved-\(id).example/"
        let fresh = "https://fresh-\(id).example/"
        _ = try CtCore.call("bookmarks.addBookmark", ["parent_id": NSNull(), "url": saved, "title": "Saved"])
        let a = tab(vc, saved)
        let b = tab(vc, fresh)
        let blank = vc.browser.newTab(url: "", incognito: false)
        vc.showSwitcher()
        let switcher = try XCTUnwrap(vc.switcherView)

        switcher.beginSelecting()
        switcher.toggle(blank)
        XCTAssertFalse(switcher.bookmarkSelectedButton.isEnabled, "a new tab page has nothing to bookmark")
        for t in [a, b] { switcher.toggle(t) }
        XCTAssertTrue(switcher.bookmarkSelectedButton.isEnabled)
        switcher.bookmarkSelectedButton.sendActions(for: .touchUpInside)
        XCTAssertFalse(switcher.selecting)
        XCTAssertEqual(vc.snackText, LP("tabs_bookmarked", 1))
        XCTAssertEqual(try CtCore.call("bookmarks.isBookmarked", ["url": fresh]) as? Bool, true)

        switcher.beginSelecting()
        switcher.toggle(a)
        switcher.bookmarkSelectedButton.sendActions(for: .touchUpInside)
        XCTAssertEqual(vc.snackText, L("already_bookmarked"))
    }

    func testGroupSelectedOneKind() throws {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let b = store.open(url: "https://b.example/", incognito: false)
        let c = store.open(url: "https://c.example/", incognito: false)
        let secret = store.open(url: "https://s.example/", incognito: true)
        let trip = store.newGroup(for: b)
        trip.title = "Trip"
        store.newGroup(for: secret).title = "Hidden"
        let switcher = TabSwitcherView(store: store)

        switcher.beginSelecting()
        switcher.toggle(a)
        XCTAssertEqual(switcher.groupSelectedMenu().children.map(\.title), [L("add_to_new_group"), L("add_to_x", "Trip")])
        switcher.toggle(c)
        let menu = switcher.groupSelectedMenu()
        XCTAssertEqual(menu.children.map(\.title), [L("add_tabs_to_new_group"), L("add_to_x", "Trip")], "only groups of its kind")
        try tap(item(menu.children, L("add_tabs_to_new_group")))
        XCTAssertFalse(switcher.selecting)
        let group = try XCTUnwrap(store.group(id: a.groupId))
        XCTAssertEqual(store.tabs(inGroup: group).map(\.id), [a.id, c.id])

        switcher.showIncognito = true
        switcher.beginSelecting()
        switcher.toggle(secret)
        XCTAssertEqual(switcher.groupSelectedMenu().children.map(\.title), [L("add_to_new_group")], "its own group is not offered")
    }

    func testModeSwitchEndsSelecting() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        _ = store.open(url: "https://s.example/", incognito: true)
        let switcher = TabSwitcherView(store: store)
        switcher.beginSelecting()
        switcher.toggle(a)
        switcher.showIncognito = true
        XCTAssertFalse(switcher.selecting)
        XCTAssertTrue(switcher.selected.isEmpty)
        XCTAssertTrue(switcher.selectionBar.isHidden)
        // Select tabs is off while the side is empty.
        let empty = TabSwitcherView(store: TabStore(liveLimit: 3))
        empty.showIncognito = true
        XCTAssertTrue((item(empty.menuElements(), L("select_tabs")) as? UIAction)?.attributes.contains(.disabled) == true)
    }
}
