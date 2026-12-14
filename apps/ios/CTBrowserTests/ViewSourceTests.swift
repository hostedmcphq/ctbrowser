import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// View page source (docs/decisions/2026-12-05-laporan-privasi.md §5.4), as Android's
/// `ViewSourceTest` and `SourceHighlighterTest`: colours per line, the page menu and
/// `view-source:` in the omnibox, search with a count, the 2 MB cut, pages without a source, and
/// an incognito tab's own cookie on the request.
@MainActor
final class ViewSourceTests: XCTestCase {
    private var server: LocalServer!
    private var page = ""

    override func setUp() async throws {
        try TestCore.start()
        var big = Data(repeating: UInt8(ascii: "a"), count: 3 << 20)
        for i in stride(from: 99, to: big.count, by: 100) { big[i] = UInt8(ascii: "\n") }
        server = try LocalServer(routes: [
            "/": .text("<!doctype html>\n<title>Source</title>\n<p>needle</p>\n", type: "text/html; charset=utf-8"),
            "/pic.png": LocalServer.Response(type: "image/png", body: Data([0x89, 0x50, 0x4E, 0x47, 0, 0, 0, 0])),
            "/big": LocalServer.Response(type: "text/html", body: big),
            "/mega": .text(Self.mega(), type: "text/html"),
            "/echo": .text("<!doctype html><title>Echo</title><script>document.cookie='s=inc; path=/'</script>echo", type: "text/html"),
        ])
        page = "http://127.0.0.1:\(server.port)/"
    }

    override func tearDown() async throws {
        server.stop()
    }

    // MARK: Colours

    private func shown(_ source: String) -> [[String]] {
        let lines = source.split(separator: "\n", omittingEmptySubsequences: false).map { Array($0.utf16) }
        return zip(lines, SourceHighlighter.lines(source)).map { line, spans in
            spans.map { "\(String(decoding: line[$0.start..<$0.end], as: UTF16.self)):\($0.kind)" }
        }
    }

    func testTagsAttributesAndStrings() {
        XCTAssertEqual(shown("<a href=\"x\">t</a>"), [["<a:tag", "href:attr", "\"x\":string", ">:tag", "</a>:tag"]])
    }

    func testSingleQuotedStrings() {
        XCTAssertEqual(shown("<img alt='single'/>"), [["<img:tag", "alt:attr", "'single':string", "/>:tag"]])
    }

    func testACommentRunsOverLines() {
        XCTAssertEqual(shown("<!-- one\ntwo\nthree -->\n<p>"),
                       [["<!-- one:comment"], ["two:comment"], ["three -->:comment"], ["<p>:tag"]])
    }

    func testATagRunsOverLines() {
        XCTAssertEqual(shown("<div\n  class=\"a\nb\">"), [["<div:tag"], ["class:attr", "\"a:string"], ["b\":string", ">:tag"]])
    }

    func testScriptsAndStylesAreNotTags() {
        XCTAssertEqual(shown("<script>if (a<b) x='<p>'</script>"), [["<script>:tag", "</script>:tag"]])
        XCTAssertEqual(shown("<style>a>b{}</STYLE>"), [["<style>:tag", "</STYLE>:tag"]])
    }

    func testTheDoctypeIsATag() {
        XCTAssertEqual(shown("<!doctype html>\n"), [["<!doctype html>:tag"], []])
    }

    // MARK: Viewer

    private func screen() -> (BrowserViewController, UINavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    private func loaded(_ vc: BrowserViewController, _ url: String, incognito: Bool = false) async throws -> Tab {
        if incognito { vc.browser.newTab(url: url, incognito: true) } else { vc.browser.open(url) }
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.url?.absoluteString == url && tab.web?.isLoading == false && tab.error == nil }
        return tab
    }

    private func viewer(_ nav: UINavigationController) async throws -> ViewSourceScreen {
        try await waitUntil(5) { nav.topViewController is ViewSourceScreen }
        let screen = try XCTUnwrap(nav.topViewController as? ViewSourceScreen)
        screen.loadViewIfNeeded()
        try await waitUntil(20) { screen.loaded }
        return screen
    }

    func testTheMenuOpensTheSourceAndSearchCounts() async throws {
        let (vc, nav) = screen()
        _ = try await loaded(vc, page)
        let items = vc.menuElements().compactMap { $0 as? UIMenu }.flatMap(\.children).compactMap { $0 as? UIAction }
        let item = try XCTUnwrap(items.first { $0.title == L("view_page_source") })
        XCTAssertFalse(item.attributes.contains(.disabled))
        vc.openViewSource(page)
        let source = try await viewer(nav)
        XCTAssertEqual(source.line(1), "<!doctype html>")
        XCTAssertTrue(source.notes.contains(L("this_is_what_the_site_sends")))
        source.find("NEEDLE")
        try await waitUntil(5) { source.countText == L("x_of_y", 1, 1) }
    }

    func testViewSourceInTheOmniboxOpensTheViewer() async throws {
        let (vc, nav) = screen()
        let tab = try await loaded(vc, page)
        vc.submit("view-source:" + page)
        let source = try await viewer(nav)
        XCTAssertEqual(source.line(3), "<p>needle</p>")
        XCTAssertEqual(tab.web?.url?.absoluteString, page, "the tab stays on its page")
    }

    func testErrorsAndImagesHaveNoSource() async throws {
        let (vc, nav) = screen()
        _ = try await loaded(vc, page)
        for path in ["missing", "pic.png"] {
            vc.openViewSource(page + path)
            let source = try await viewer(nav)
            XCTAssertTrue(source.notes.contains(L("source_isn_t_available")), path)
            XCTAssertNil(source.line(1), path)
            nav.popViewController(animated: false)
        }
    }

    func testABigPageIsCutAt2Mb() async throws {
        let (vc, nav) = screen()
        _ = try await loaded(vc, page)
        vc.openViewSource(page + "big")
        let source = try await viewer(nav)
        XCTAssertTrue(source.notes.contains(L("showing_the_first_2_mb")))
        XCTAssertEqual(source.line(1)?.count, 99)
    }

    func testAMegabyteOpensQuickly() async throws {
        let (vc, nav) = screen()
        _ = try await loaded(vc, page)
        let start = Date()
        vc.openViewSource(page + "mega")
        let source = try await viewer(nav)
        let ms = Int(Date().timeIntervalSince(start) * 1000)
        print("CT_BENCH view source 1 MB: \(ms) ms")
        XCTAssertNotNil(source.line(1))
        XCTAssertLessThan(ms, 5000)
    }

    /// About 1 MB of ordinary markup in 10 000 lines (Android `ViewSourceTest.mega`).
    private static func mega() -> String {
        var s = "<!doctype html>\n<html><head><title>Mega</title></head><body>\n"
        var i = 0
        while s.utf8.count < 1 << 20 {
            s += "<div class=\"row r\(i)\" data-x='\(i)'><!-- row --><a href=\"/p/\(i)\">Item \(i)</a> some text for the row</div>\n"
            i += 1
        }
        return s + "</body></html>\n"
    }

    func testAnIncognitoTabSendsItsOwnCookie() async throws {
        let (vc, nav) = screen()
        let tab = try await loaded(vc, page + "echo", incognito: true)
        XCTAssertTrue(tab.incognito)
        vc.openViewSource(page + "echo")
        _ = try await viewer(nav)
        let heads = server.requestHeads.filter { $0.hasPrefix("GET /echo ") }
        XCTAssertEqual(heads.count, 2, "the page, then the source")
        XCTAssertTrue(heads.last?.components(separatedBy: "\r\n").contains("Cookie: s=inc") == true, heads.last ?? "")
        let normal = await WKWebsiteDataStore.default().httpCookieStore.allCookies().filter { $0.name == "s" }
        XCTAssertTrue(normal.isEmpty, "the incognito cookie stays in its own store")
    }
}
