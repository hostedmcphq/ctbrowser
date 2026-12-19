import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Downloads (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.6).
@MainActor
final class DownloadsTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private var ask = true

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/get": LocalServer.Response(type: "application/pdf", body: Data("%PDF-1.4 report".utf8),
                                         headers: ["Content-Disposition": "attachment; filename=\"report.pdf\""]),
            "/archive.zip": LocalServer.Response(type: "application/zip", body: Data(repeating: 7, count: 2048)),
            "/notes.txt": .text("hello notes"),
            "/slow.zip": LocalServer.Response(type: "application/zip", body: Data(repeating: 7, count: 4096), promised: 1_000_000),
            "/page.html": .text("<a id=l href=\"/notes.txt\" download=\"my notes.txt\">get</a>", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
        ask = AppSettings.bool("download_ask")
        AppSettings.set("download_ask", false)
        clear()
    }

    override func tearDown() async throws {
        server.stop()
        clear()
        AppSettings.set("download_ask", ask)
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

    private func file(_ name: String) -> String? {
        try? String(contentsOf: DownloadManager.directory.appending(path: name), encoding: .utf8)
    }

    private func screen() -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    /// The record of the next finished download.
    private func done(after start: () -> Void) async throws -> [String: Any] {
        let before = Set(records().compactMap { $0["id"] as? Int64 })
        start()
        var found: [String: Any]?
        try await waitUntil(15) {
            found = self.records().first { !before.contains($0["id"] as? Int64 ?? 0) && $0["status"] as? String == "Done" }
            return found != nil
        }
        return try XCTUnwrap(found)
    }

    /// Review focus 4: the server's name stays; a second copy gets " (1)".
    func testAttachmentKeepsServerName() async throws {
        let (vc, _) = screen()
        let first = try await done { vc.browser.open(base + "/get") }
        XCTAssertEqual(first["file_name"] as? String, "report.pdf")
        XCTAssertEqual(file("report.pdf"), "%PDF-1.4 report")
        let second = try await done { vc.browser.open(base + "/get") }
        XCTAssertEqual(second["file_name"] as? String, "report (1).pdf")
        XCTAssertNotNil(file("report (1).pdf"))
    }

    func testTypeThePageCannotShow() async throws {
        let (vc, _) = screen()
        let record = try await done { vc.browser.open(base + "/archive.zip") }
        XCTAssertEqual(record["file_name"] as? String, "archive.zip")
        XCTAssertEqual(record["total_bytes"] as? Int64, 2048)
    }

    func testDownloadAttributeLink() async throws {
        let (vc, _) = screen()
        vc.browser.open(base + "/page.html")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { tab.web?.url != nil && tab.web?.isLoading == false }
        let record = try await done {
            tab.web?.evaluateJavaScript("document.getElementById('l').click()")
        }
        XCTAssertEqual(record["file_name"] as? String, "my notes.txt")
        XCTAssertEqual(file("my notes.txt"), "hello notes")
    }

    func testAskNamesTheFileFirst() async throws {
        AppSettings.set("download_ask", true)
        let (vc, nav) = screen()
        let window = UIWindow(frame: UIScreen.main.bounds)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        defer { window.isHidden = true }
        let downloads = vc.browser.downloads
        vc.browser.open(base + "/get")
        try await waitUntil(15) { downloads.asking == "report.pdf" }
        let sheet = try XCTUnwrap(nav.presentedViewController as? Sheet)
        XCTAssertEqual(sheet.title, L("download_file"))
        XCTAssertEqual(sheet.fields.first?.text, "report.pdf")
        XCTAssertTrue(records().isEmpty, "nothing saved before the answer")
        sheet.fields.first?.text = "Q3 report.pdf"
        let record = try await done { sheet.press(L("download")) }
        XCTAssertEqual(record["file_name"] as? String, "Q3 report.pdf")
        XCTAssertNotNil(file("Q3 report.pdf"))

        vc.browser.open(base + "/get")
        try await waitUntil(15) { downloads.asking != nil && (nav.presentedViewController as? Sheet)?.isBeingPresented == false }
        (nav.presentedViewController as? Sheet)?.press(L("cancel"))
        try await waitUntil(5) { downloads.asking == nil }
        XCTAssertEqual(records().count, 1, "Cancel saves nothing")
    }

    /// Two downloads at once: the second question waits for the first answer.
    func testTwoQuestionsDoNotMixUp() async throws {
        AppSettings.set("download_ask", true)
        let (vc, nav) = screen()
        let window = UIWindow(frame: UIScreen.main.bounds)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        defer { window.isHidden = true }
        let downloads = vc.browser.downloads
        func question() async throws -> Sheet {
            try await waitUntil(15) { downloads.asking != nil && (nav.presentedViewController as? Sheet)?.isBeingPresented == false }
            return try XCTUnwrap(nav.presentedViewController as? Sheet)
        }
        vc.browser.open(base + "/get")
        let first = try await question()
        XCTAssertEqual(first.fields.first?.text, "report.pdf")
        vc.browser.newTab(url: base + "/archive.zip", incognito: false)
        try await waitUntil(15) { self.server.requested.contains("/archive.zip") }
        try await Task.sleep(for: .seconds(2))
        XCTAssertTrue(nav.presentedViewController === first)
        let saved = try await done { first.press(L("download")) }
        XCTAssertEqual(saved["file_name"] as? String, "report.pdf")
        let second = try await question()
        XCTAssertEqual(second.fields.first?.text, "archive.zip")
        let other = try await done { second.press(L("download")) }
        XCTAssertEqual(other["file_name"] as? String, "archive.zip")
        XCTAssertEqual(records().count, 2)
    }

    /// A cancelled download leaves "Running" at once, and the part of its file goes.
    func testCancelEndsADownload() async throws {
        let (vc, _) = screen()
        let downloads = vc.browser.downloads
        vc.browser.open(base + "/slow.zip")
        try await waitUntil(15) { downloads.all().first?.status == "Running" }
        let item = try XCTUnwrap(downloads.all().first), path = try XCTUnwrap(downloads.file(of: item)).path
        try await waitUntil(5) { FileManager.default.fileExists(atPath: path) }
        downloads.cancel(item)
        try await waitUntil(5) { downloads.all().first?.status == "Cancelled" }
        try await waitUntil(5) { !FileManager.default.fileExists(atPath: path) && downloads.progress(of: item.id) == nil }
    }

    func testScreenRenameAndDelete() async throws {
        let (vc, nav) = screen()
        let menu = vc.menuElements().flatMap { ($0 as? UIMenu)?.children ?? [$0] }.map(\.title)
        XCTAssertTrue(menu.contains(L("downloads")))
        _ = try await done { vc.browser.open(base + "/get") }
        vc.show(.downloads)
        let list = try XCTUnwrap(nav.topViewController as? DownloadsScreen)
        list.loadViewIfNeeded()
        XCTAssertEqual(list.titles.last, "report.pdf", "the storage line, the tabs and the day come first")
        XCTAssertEqual(list.item("report.pdf")?.subtitle?.hasSuffix("localhost"), true, "size, then where it came from")

        list.rename(title: "report.pdf", to: "final.pdf")
        XCTAssertEqual(list.titles.last, "final.pdf")
        XCTAssertNil(file("report.pdf"))
        XCTAssertEqual(file("final.pdf"), "%PDF-1.4 report")
        XCTAssertEqual(records().first?["file_name"] as? String, "final.pdf")

        list.deleteFile(title: "final.pdf")
        XCTAssertNil(file("final.pdf"))
        XCTAssertTrue(records().isEmpty)
        XCTAssertEqual(list.titles, [L("files_you_download_show_up_here")])
        XCTAssertEqual(list.snackText, L("deleted_x_2", "final.pdf"))
    }

    /// A finished file of the screen's own: a core record and its bytes in the Downloads folder.
    private func make(_ name: String, _ mime: String, _ data: Data) throws {
        let record = try XCTUnwrap(CtCore.call("downloads.createDownload", [
            "url": "\(base)/x", "file_name": name, "mime": mime, "system_id": NSNull(), "incognito": false,
        ]) as? [String: Any])
        try FileManager.default.createDirectory(at: DownloadManager.directory, withIntermediateDirectories: true)
        try data.write(to: DownloadManager.directory.appending(path: name))
        _ = try CtCore.call("downloads.updateDownloadStatus", [
            "id": record["id"] as Any, "status": "Done", "total": data.count, "local_uri": name,
        ])
    }

    func testKindComesFromTheMimeTypeThenTheName() {
        XCTAssertEqual(DownloadKind.of(mime: "image/jpeg", fileName: "a.bin"), .image)
        XCTAssertEqual(DownloadKind.of(mime: "video/mp4", fileName: "clip"), .video)
        XCTAssertEqual(DownloadKind.of(mime: "application/vnd.android.package-archive", fileName: "x"), .apk)
        XCTAssertEqual(DownloadKind.of(mime: "application/pdf", fileName: "x"), .document)
        XCTAssertEqual(DownloadKind.of(mime: "application/zip", fileName: "x"), .archive)
        XCTAssertEqual(DownloadKind.of(mime: "application/x-webarchive", fileName: "x"), .page)
        for mime in [nil, "", "application/octet-stream"] {
            XCTAssertEqual(DownloadKind.of(mime: mime, fileName: "godownload.apk"), .apk)
            XCTAssertEqual(DownloadKind.of(mime: mime, fileName: "logs.tar.gz"), .archive)
            XCTAssertEqual(DownloadKind.of(mime: mime, fileName: "salted_egg.MP4"), .video)
            XCTAssertEqual(DownloadKind.of(mime: mime, fileName: "report.docx"), .document)
            XCTAssertEqual(DownloadKind.of(mime: mime, fileName: "Article.webarchive"), .page)
            XCTAssertEqual(DownloadKind.of(mime: mime, fileName: "data.bin"), .other)
        }
        let day = DateComponents(calendar: Calendar(identifier: .gregorian), year: 2026, month: 12, day: 4).date!
        XCTAssertEqual(DownloadKind.dayLabel(day, locale: Locale(identifier: "id")), "4 Des 2026")
        XCTAssertEqual(DownloadKind.dayLabel(day, locale: Locale(identifier: "en_US")), "Dec 4, 2026")
    }

    /// The downloads page (docs/decisions/2026-12-06-halaman-unduhan.md): storage used, a tab for
    /// each kind there is, today's heading, "size • site", a picture card, tabs and search filter.
    func testPageGroupsFilesByKindAndDay() async throws {
        try make("photo.png", "image/png", LocalServer.Response.png.body)
        try make("report.csv", "text/csv", Data("a,b\n1,2\n".utf8))
        try make("game.apk", "application/vnd.android.package-archive", Data(repeating: 1, count: 2048))
        try make("bundle.zip", "application/zip", Data(repeating: 2, count: 1024))
        let (vc, nav) = screen()
        vc.show(.downloads)
        let list = try XCTUnwrap(nav.topViewController as? DownloadsScreen)
        list.loadViewIfNeeded()

        XCTAssertTrue(list.storageText.contains(DownloadManager.size(Int64(LocalServer.Response.png.body.count + 8 + 2048 + 1024))), list.storageText)
        XCTAssertEqual(list.chipTitles, [L("all"), L("images"), L("documents"), L("apk"), L("archives")], "a tab for each kind there is")
        XCTAssertTrue(list.titles.contains(DownloadKind.dayLabel(Date(), locale: Locale.current)), "today's heading")
        XCTAssertEqual(list.item("report.csv")?.subtitle?.hasSuffix(" • localhost"), true, "size • site")
        try await waitUntil(10) { list.hasThumbnail("photo.png") }

        list.select(.apk)
        XCTAssertTrue(list.titles.contains("game.apk"))
        XCTAssertFalse(list.titles.contains("report.csv"))
        list.select(nil)
        list.search("bundle")
        XCTAssertTrue(list.titles.contains("bundle.zip"))
        XCTAssertFalse(list.titles.contains("game.apk"))
        list.search("nothing-like-it")
        XCTAssertTrue(list.titles.contains(L("no_downloads_match")))
    }

    /// A file deleted in the Files app leaves the list; Files sees the Downloads folder.
    func testFilesAppSide() async throws {
        XCTAssertEqual(Bundle.main.object(forInfoDictionaryKey: "UIFileSharingEnabled") as? Bool, true)
        XCTAssertEqual(Bundle.main.object(forInfoDictionaryKey: "LSSupportsOpeningDocumentsInPlace") as? Bool, true)
        let (vc, _) = screen()
        _ = try await done { vc.browser.open(base + "/get") }
        try FileManager.default.removeItem(at: DownloadManager.directory.appending(path: "report.pdf"))
        let list = DownloadsScreen(host: vc)
        list.loadViewIfNeeded()
        XCTAssertEqual(list.titles, [L("files_you_download_show_up_here")])
        XCTAssertTrue(records().isEmpty)
    }
}
