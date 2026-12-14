import WebKit
import XCTest
@testable import CTBrowser

/// Tab rules of docs/09 §2 on iOS (docs/decisions/2026-12-04-minggu23-24-ios-browser.md §3.2).
@MainActor
final class TabStoreTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
    }

    func testOpenActivates() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        XCTAssertTrue(store.active === a)
        let b = store.open(url: "", incognito: false, activate: false)
        XCTAssertTrue(store.active === a)
        XCTAssertEqual(store.tabs.map(\.id), [a.id, b.id])
        XCTAssertNotEqual(a.runtimeId, b.runtimeId)
    }

    func testChildOpensAfterParent() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let b = store.open(url: "https://b.example/", incognito: false)
        let child = store.open(url: "https://c.example/", incognito: false, parent: a)
        XCTAssertEqual(store.tabs.map(\.id), [a.id, child.id, b.id])
        XCTAssertEqual(child.parentId, a.id)
    }

    func testCloseActivatesParent() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let b = store.open(url: "https://b.example/", incognito: false)
        let child = store.open(url: "https://c.example/", incognito: false, parent: a)
        store.activate(b)
        store.activate(child)
        store.close(child)
        XCTAssertTrue(store.active === a)
    }

    func testCloseActivatesMostRecentSameMode() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let b = store.open(url: "https://b.example/", incognito: false)
        let i = store.open(url: "https://i.example/", incognito: true)
        store.activate(a)
        store.activate(i)
        store.activate(b)
        store.close(b)
        XCTAssertTrue(store.active === a, "the incognito tab was active later but is the other mode")
    }

    func testCloseLastIncognitoGoesToNormal() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let i = store.open(url: "https://i.example/", incognito: true)
        store.close(i)
        XCTAssertTrue(store.active === a)
        store.close(a)
        XCTAssertNil(store.active)
        XCTAssertTrue(store.tabs.isEmpty)
    }

    func testUndoRestoresPositionAndActive() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        let b = store.open(url: "https://b.example/", incognito: false)
        let c = store.open(url: "https://c.example/", incognito: false)
        store.activate(b)
        let closed = store.close(b)
        XCTAssertFalse(store.active === b)
        store.undo(closed)
        XCTAssertEqual(store.tabs.map(\.id), [a.id, b.id, c.id])
        XCTAssertTrue(store.active === b)
    }

    func testCloseAllOfOneMode() {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        store.open(url: "https://i.example/", incognito: true)
        store.open(url: "https://j.example/", incognito: true)
        let closed = store.closeAll(incognito: true)
        XCTAssertEqual(closed.count, 2)
        XCTAssertEqual(store.tabs.map(\.id), [a.id])
        XCTAssertTrue(store.active === a)
    }

    func testLiveLimitFromRam() {
        XCTAssertEqual(TabStore.liveLimit(ramMb: 3072, setting: 0), 3)
        XCTAssertEqual(TabStore.liveLimit(ramMb: 6144, setting: 0), 5)
        XCTAssertEqual(TabStore.liveLimit(ramMb: 8192, setting: 0), 8)
        XCTAssertEqual(TabStore.liveLimit(ramMb: 8192, setting: 2), 2)
    }

    func testFreezeVictimIsOldestBackground() {
        let store = TabStore(liveLimit: 2)
        let tabs = (0..<4).map { store.open(url: "https://\($0).example/", incognito: false) }
        for t in tabs { t.web = WKWebView() }
        store.activate(tabs[1])
        store.activate(tabs[0])
        store.activate(tabs[3])
        // Activation order now: 2 (oldest, from open), 1, 0, 3 (active).
        XCTAssertEqual(store.freezeVictims().map(\.id), [tabs[2].id, tabs[1].id])
    }

    func testSnapshotRoundTripSkipsIncognito() throws {
        let store = TabStore(liveLimit: 3)
        let a = store.open(url: "https://a.example/", incognito: false)
        a.title = "A"
        let ntp = store.open(url: "", incognito: false)
        store.open(url: "https://secret.example/", incognito: true)
        store.activate(ntp)
        _ = try CtCore.call("settings.saveSession", ["session": store.snapshot()])
        let loaded = try XCTUnwrap(CtCore.call("settings.loadSession") as? [String: Any])

        let restored = TabStore(liveLimit: 3)
        restored.restore(loaded)
        // A new tab page is not stored (Rust keeps tabs with an address only, like Android).
        XCTAssertEqual(restored.tabs.map(\.url), ["https://a.example/"])
        XCTAssertEqual(restored.tabs.map(\.id), [a.id])
        XCTAssertEqual(restored.tabs.first?.title, "A")
        XCTAssertTrue(restored.active?.id == a.id)
        XCTAssertTrue(restored.tabs.allSatisfy { !$0.isLive && !$0.incognito })
    }
}
