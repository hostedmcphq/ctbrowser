import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Bookmarks and Reading list (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.4).
@MainActor
final class BookmarksTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: ["/page.html": .text("<title>Saved page</title>page", type: "text/html")])
        base = "http://localhost:\(server.port)"
        clear()
    }

    override func tearDown() async throws {
        server.stop()
        clear()
    }

    private func clear() {
        let nodes = (try? CtCore.call("bookmarks.listChildren", ["parent_id": NSNull()]) as? [[String: Any]]) ?? []
        let reading = (try? CtCore.call("bookmarks.listReadingList") as? [[String: Any]]) ?? []
        for n in nodes + reading { _ = try? CtCore.call("bookmarks.deleteBookmark", ["id": n["id"] as Any]) }
    }

    @discardableResult
    private func add(_ url: String, _ title: String, in folder: Int64? = nil) throws -> Int64 {
        let node = try CtCore.call("bookmarks.addBookmark", ["parent_id": folder.map { $0 as Any } ?? NSNull(), "url": url, "title": title])
        return try XCTUnwrap((node as? [String: Any])?["id"] as? Int64)
    }

    private func folder(_ title: String) throws -> Int64 {
        let node = try CtCore.call("bookmarks.addFolder", ["parent_id": NSNull(), "title": title])
        return try XCTUnwrap((node as? [String: Any])?["id"] as? Int64)
    }

    private func titles(in folder: Int64?) -> [String] {
        let nodes = (try? CtCore.call("bookmarks.listChildren", ["parent_id": folder.map { $0 as Any } ?? NSNull()]) as? [[String: Any]]) ?? []
        return nodes.compactMap { $0["title"] as? String }
    }

    private func screen() -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    func testFoldersFirstThenPages() throws {
        try add("https://a.example/", "A page")
        _ = try folder("Work")
        let (vc, nav) = screen()
        vc.show(.bookmarks(folder: nil))
        let list = try XCTUnwrap(nav.topViewController as? BookmarksScreen)
        list.loadViewIfNeeded()
        XCTAssertEqual(list.titles, [L("reading_list"), "Work", "A page"])
        XCTAssertEqual(list.item("A page")?.subtitle, "a.example")
    }

    /// Review focus 5: Undo puts a deleted bookmark back in its folder, at its place.
    func testDeleteUndoRestoresPlace() throws {
        let work = try folder("Work")
        for t in ["One", "Two", "Three"] { try add("https://\(t.lowercased()).example/", t, in: work) }
        let (vc, _) = screen()
        let list = BookmarksScreen(host: vc, folder: work)
        list.loadViewIfNeeded()
        list.delete(title: "Two")
        XCTAssertEqual(titles(in: work), ["One", "Three"])
        XCTAssertEqual(list.snackText, L("deleted_x", "Two"))
        list.undoSnack()
        XCTAssertEqual(titles(in: work), ["One", "Two", "Three"])
        XCTAssertEqual(list.titles, ["One", "Two", "Three"])
    }

    func testFolderDeleteAsksFirst() throws {
        _ = try folder("Work")
        let (vc, nav) = screen()
        let window = UIWindow(frame: UIScreen.main.bounds)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        vc.show(.bookmarks(folder: nil))
        let list = try XCTUnwrap(nav.topViewController as? BookmarksScreen)
        list.loadViewIfNeeded()
        list.delete(title: "Work")
        XCTAssertTrue(list.presentedViewController is UIAlertController)
        XCTAssertEqual(titles(in: nil), ["Work"], "nothing gone before the answer")
        window.isHidden = true
    }

    func testImportExportRoundTrip() throws {
        let work = try folder("Work")
        try add("https://one.example/", "One", in: work)
        try add("https://two.example/", "Two")
        let html = try XCTUnwrap(BookmarksScreen.exportHtml())
        clear()
        XCTAssertEqual(BookmarksScreen.importHtml(Data(html.utf8)), 2)
        XCTAssertEqual(titles(in: nil), ["Work", "Two"])
        XCTAssertEqual(BookmarksScreen.importHtml(Data(html.utf8)), 0, "nothing new the second time")
        XCTAssertNil(BookmarksScreen.importHtml(Data([0xFF, 0xFE, 0x00])), "not a bookmarks file")
    }

    func testMenuStarSavesThePage() async throws {
        let (vc, _) = screen()
        vc.browser.open(base + "/page.html")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { tab.web?.url != nil && tab.web?.isLoading == false && tab.title == "Saved page" }
        let palette = { (vc.menuElements().first as? UIMenu)?.children.map(\.title) ?? [] }
        XCTAssertTrue(palette().contains(L("bookmark_this_page")))
        vc.bookmarkStar()
        XCTAssertEqual(try CtCore.call("bookmarks.isBookmarked", ["url": tab.url]) as? Bool, true)
        XCTAssertEqual(titles(in: nil), ["Saved page"])
        XCTAssertTrue(palette().contains(L("edit_bookmark")))
    }

    func testReadingListUnreadUntilOpened() async throws {
        let (vc, nav) = screen()
        vc.browser.open(base + "/page.html")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { tab.web?.url != nil && tab.web?.isLoading == false && tab.title == "Saved page" }
        let menu = vc.menuElements().flatMap { ($0 as? UIMenu)?.children ?? [$0] }.map(\.title)
        XCTAssertTrue(menu.contains(L("add_to_reading_list")))
        vc.addToReadingList()
        vc.show(.readingList)
        let list = try XCTUnwrap(nav.topViewController as? ReadingListScreen)
        list.loadViewIfNeeded()
        XCTAssertEqual(list.titles, [L("unread"), "Saved page"])
        list.tap(1)
        XCTAssertEqual(list.titles, ["Saved page"], "no headings once all are read (Android)")
        XCTAssertTrue(nav.topViewController === vc, "the page opens in the browser")
        vc.addToReadingList()
        let reading = (try CtCore.call("bookmarks.listReadingList") as? [Any]) ?? []
        XCTAssertEqual(reading.count, 1, "one URL, one entry")
    }

    func testAlreadyBookmarkedStaysOutOfReadingList() async throws {
        let (vc, _) = screen()
        vc.browser.open(base + "/page.html")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { tab.web?.url != nil && tab.web?.isLoading == false }
        try add(tab.url, "Saved page")
        vc.addToReadingList()
        XCTAssertEqual((try CtCore.call("bookmarks.listReadingList") as? [Any])?.count, 0)
    }
}
