import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Download page and its offline copy (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.6).
@MainActor
final class OfflineTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/hello.html": .text("<title>Hello page</title><body>hello<script>window.ran = true</script></body>", type: "text/html"),
            "/plan.html": .text("<title>Q3: plan/final</title>plan", type: "text/html"),
            "/untitled.html": .text("untitled", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
        clear()
    }

    override func tearDown() async throws {
        server.stop()
        clear()
    }

    private func records() -> [[String: Any]] {
        (try? CtCore.call("downloads.listDownloads") as? [[String: Any]]) ?? []
    }

    private func clear() {
        for r in records() {
            if let name = r["local_uri"] as? String {
                try? FileManager.default.removeItem(at: DownloadManager.directory.appending(path: name))
            }
            _ = try? CtCore.call("downloads.deleteDownload", ["id": r["id"] as Any])
        }
    }

    private func screen() -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    /// `titled`: the page has a `<title>`. WebKit can report it a moment after `isLoading` turned
    /// false (simulator iOS 27.2), and the saved file is named after it.
    private func loaded(_ vc: BrowserViewController, _ path: String, titled: Bool = true) async throws -> Tab {
        vc.browser.open(base + path)
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) {
            tab.web?.url?.path() == path && tab.web?.isLoading == false && (!titled || !(tab.web?.title ?? "").isEmpty)
        }
        return tab
    }

    func testSavePageMakesWebarchive() async throws {
        let (vc, nav) = screen()
        let tab = try await loaded(vc, "/hello.html")
        let itemSaved = await vc.browser.downloads.savePage(tab)
        let item = try XCTUnwrap(itemSaved)
        XCTAssertEqual(item.fileName, "Hello page.webarchive")
        let file = DownloadManager.directory.appending(path: item.fileName)
        let size = (try FileManager.default.attributesOfItem(atPath: file.path)[.size] as? Int) ?? 0
        XCTAssertGreaterThan(size, 0)
        let record = try XCTUnwrap(records().first { ($0["id"] as? Int64) == item.id })
        XCTAssertEqual(record["status"] as? String, "Done")
        XCTAssertEqual(record["mime_type"] as? String, "application/x-webarchive")
        XCTAssertEqual(record["url"] as? String, base + "/hello.html")
        vc.show(.downloads)
        let list = try XCTUnwrap(nav.topViewController as? DownloadsScreen)
        list.loadViewIfNeeded()
        XCTAssertEqual(list.titles.last, "Hello page.webarchive", "the storage line, the tabs and the day come first")
        XCTAssertEqual(list.chipTitles, [L("all"), L("pages")], "a saved page is a page")
    }

    /// Review focus 4: a title that is not a good file name.
    func testOfflineNameFromAwkwardTitle() async throws {
        let (vc, _) = screen()
        let plan = try await loaded(vc, "/plan.html")
        let itemSaved = await vc.browser.downloads.savePage(plan)
        let item = try XCTUnwrap(itemSaved)
        XCTAssertFalse(item.fileName.contains("/"))
        XCTAssertFalse(item.fileName.contains(":"))
        XCTAssertTrue(item.fileName.hasSuffix(".webarchive"))
        let untitled = try await loaded(vc, "/untitled.html", titled: false)
        let otherSaved = await vc.browser.downloads.savePage(untitled)
        let other = try XCTUnwrap(otherSaved)
        XCTAssertEqual(other.fileName, "localhost.webarchive")
    }

    func testOpenOfflineCopy() async throws {
        let (vc, nav) = screen()
        let tab = try await loaded(vc, "/hello.html")
        let saved = await vc.browser.downloads.savePage(tab)
        XCTAssertNotNil(saved)
        let count = vc.browser.store.tabs.count
        vc.show(.downloads)
        let list = try XCTUnwrap(nav.topViewController as? DownloadsScreen)
        list.loadViewIfNeeded()
        list.item("Hello page.webarchive")?.onTap?()
        XCTAssertEqual(vc.browser.store.tabs.count, count + 1)
        let copy = try XCTUnwrap(vc.browser.active)
        XCTAssertFalse(copy === tab)
        try await waitUntil(15) { copy.offlineCopy && copy.web?.isLoading == false && copy.web?.url != nil }
        XCTAssertTrue(nav.topViewController === vc, "back on the browser")
        XCTAssertEqual(vc.topBar.hostText?.string, L("offline_copy"))
        let web = try XCTUnwrap(copy.web)
        let body = try await web.callAsyncJavaScript("return document.body.textContent", contentWorld: .defaultClient) as? String
        XCTAssertEqual(body, "hello")
        let ran = try await web.evaluateJavaScript("typeof window.ran") as? String
        XCTAssertEqual(ran, "undefined", "the offline copy runs no page script")
    }

    func testSaveNeedsAWebPage() {
        let (vc, _) = screen()
        let items = vc.menuElements().compactMap { $0 as? UIMenu }.flatMap(\.children).compactMap { $0 as? UIAction }
        XCTAssertEqual(items.first { $0.title == L("download_page") }?.attributes.contains(.disabled), true)
    }
}

