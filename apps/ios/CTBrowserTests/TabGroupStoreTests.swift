import XCTest
@testable import CTBrowser

/// Recently closed tabs and tab groups in `TabStore` and the session
/// (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.1, §3.2).
@MainActor
final class TabGroupStoreTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
    }

    private func store(_ count: Int, incognito: Bool = false) -> (TabStore, [Tab]) {
        let store = TabStore(liveLimit: 3)
        let tabs = (0..<count).map { store.open(url: "https://t\($0).example/", incognito: incognito) }
        return (store, tabs)
    }

    func testClosedNormalTabsAreKeptNewestFirst() {
        let (store, tabs) = store(27)
        for tab in tabs { store.close(tab) }
        XCTAssertEqual(store.recent.count, TabStore.maxRecent)
        XCTAssertEqual(store.recent.first?.url, "https://t26.example/")
        XCTAssertEqual(store.recent.last?.url, "https://t2.example/")
        let private1 = store.open(url: "https://secret.example/", incognito: true)
        store.close(private1)
        XCTAssertFalse(store.recent.contains { $0.url == "https://secret.example/" })
        // A new tab page leaves nothing to reopen.
        store.close(store.open(url: "", incognito: false))
        XCTAssertEqual(store.recent.first?.url, "https://t26.example/")
    }

    func testUndoTakesTheTabOutOfRecent() {
        let (store, tabs) = store(2)
        let closed = store.close(tabs[1])
        XCTAssertEqual(store.recent.map(\.url), ["https://t1.example/"])
        store.undo(closed)
        XCTAssertTrue(store.recent.isEmpty)
    }

    func testNewGroupTakesFirstFreeColour() {
        let (store, tabs) = store(3)
        let first = store.newGroup(for: tabs[0])
        let second = store.newGroup(for: tabs[1])
        XCTAssertEqual([first.color, second.color], [0, 1])
        store.ungroup(first)
        let third = store.newGroup(for: tabs[2])
        XCTAssertEqual(third.color, 0)
        XCTAssertEqual(store.groups.count, 2)
        XCTAssertNil(tabs[0].groupId)
    }

    func testGroupKeepsItsTabsTogether() {
        let (store, tabs) = store(4)
        let group = store.newGroup(for: tabs[0])
        store.add([tabs[3]], to: group)
        XCTAssertEqual(store.tabs.map(\.id), [tabs[0], tabs[3], tabs[1], tabs[2]].map(\.id))
        let inGroup = store.open(url: "https://new.example/", incognito: false, activate: false, group: group)
        XCTAssertEqual(store.tabs(inGroup: group).map(\.id), [tabs[0].id, tabs[3].id, inGroup.id])
        XCTAssertEqual(store.tabs.firstIndex { $0 === inGroup }, 2)
    }

    func testEmptyGroupIsDropped() {
        let (store, tabs) = store(2)
        let group = store.newGroup(for: tabs[0])
        let closed = store.close(tabs[0])
        XCTAssertTrue(store.groups.isEmpty)
        // Undo brings the group back with its tab.
        store.undo(closed)
        XCTAssertEqual(store.groups.map(\.id), [group.id])
        XCTAssertEqual(tabs[0].groupId, group.id)
        store.removeFromGroup(tabs[0])
        XCTAssertTrue(store.groups.isEmpty)
    }

    func testCloseTabsUndoesTogether() {
        let (store, tabs) = store(5)
        let closed = store.closeTabs([tabs[1], tabs[2], tabs[4]])
        XCTAssertEqual(store.tabs.map(\.id), [tabs[0].id, tabs[3].id])
        store.undo(closed)
        XCTAssertEqual(store.tabs.map(\.id), tabs.map(\.id))
        let group = store.newGroup(for: tabs[0])
        store.add([tabs[1]], to: group)
        _ = store.closeGroup(group)
        XCTAssertTrue(store.groups.isEmpty)
        XCTAssertEqual(Array(store.recent.prefix(2)).map(\.url), ["https://t1.example/", "https://t0.example/"])
    }

    func testSessionKeepsGroupsAndClosedTabs() throws {
        let (store, tabs) = store(3)
        let group = store.newGroup(for: tabs[0])
        group.title = "Trip"
        store.add([tabs[1]], to: group)
        store.close(tabs[2])
        let session = store.snapshot()
        _ = try CtCore.call("settings.saveSession", ["session": session])
        let loaded = try XCTUnwrap(try CtCore.call("settings.loadSession") as? [String: Any])
        let back = TabStore(liveLimit: 3)
        back.restore(loaded)
        XCTAssertEqual(back.tabs.map(\.id), [tabs[0].id, tabs[1].id])
        XCTAssertEqual(back.groups.map(\.title), ["Trip"])
        XCTAssertEqual(back.groups.first?.color, group.color)
        XCTAssertEqual(back.tabs.map(\.groupId), [group.id, group.id])
        XCTAssertEqual(back.recent.map(\.url), ["https://t2.example/"])
    }

    func testIncognitoNeverInSession() {
        let (store, _) = store(1)
        let secret = store.open(url: "https://secret.example/", incognito: true)
        let other = store.open(url: "https://secret2.example/", incognito: true)
        let group = store.newGroup(for: secret)
        store.add([other], to: group)
        let session = store.snapshot()
        let rows = session["tabs"] as? [[String: Any]] ?? []
        XCTAssertFalse(rows.contains { ($0["url"] as? String)?.contains("secret") == true })
        XCTAssertTrue((session["groups"] as? [[String: Any]] ?? []).isEmpty)
    }

    func testReopenRestoresTheTab() async throws {
        let browser = try await Harness.browser(rules: false)
        let tab = browser.newTab(url: "", incognito: false)
        tab.url = "https://reopen.example/"
        tab.title = "Reopen"
        browser.close(tab)
        let recent = try XCTUnwrap(browser.store.recent.first)
        let back = browser.reopen(recent)
        XCTAssertEqual(back.url, "https://reopen.example/")
        XCTAssertEqual(back.title, "Reopen")
        XCTAssertTrue(browser.store.active === back)
        XCTAssertFalse(browser.store.recent.contains { $0.id == recent.id })
    }
}
