import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// The long-press menu for links and images (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.2).
@MainActor
final class PageActionsTests: XCTestCase {
    func testAnOwnEngineIsItsAddressAndIsShownByItsHost() throws {
        try TestCore.start()
        let own = try XCTUnwrap(try CtCore.call("omnibox.engineAddress", ["text": "www.example.com/find?q=%s"]) as? String)
        XCTAssertEqual(own, "https://www.example.com/find?q=%s")
        XCTAssertEqual(searchEngineName(own), "example.com")
        XCTAssertEqual(searchEngineName("bing"), "Bing")
        XCTAssertNil(ownEngineHost("bing"))
        XCTAssertNil(try CtCore.call("omnibox.engineAddress", ["text": "example.com/find"]))
        XCTAssertEqual(L("search_engine_address_rule", "%s").components(separatedBy: "%s").count, 2)
    }

    private var server: LocalServer!
    private var base = ""
    private var snacks: [String] = []
    private var engine = ""
    private var ask = true

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/page.html": .text("""
                <title>Page</title>
                <a id=a href="/next.html">Next page</a>
                <a id=b href="/other.html">Other</a>
                <a id=m href="mailto:a@b.c">Mail</a>
                <a id=d href="/file.bin">File</a>
                <img id=i src="/pic.png" width=40 height=40>
                <a id=li href="/next.html"><img id=im src="/pic.png" width=40 height=40></a>
                """, type: "text/html"),
            "/next.html": .text("<title>Next</title>next", type: "text/html"),
            "/pic.png": .png,
            "/file.bin": LocalServer.Response(type: "application/octet-stream", body: Data(repeating: 1, count: 100),
                                              headers: ["Content-Disposition": "attachment; filename=\"file.bin\""]),
        ])
        base = "http://localhost:\(server.port)"
        engine = AppSettings.string("search_engine")
        AppSettings.set("search_engine", "duckduckgo")
        ask = AppSettings.bool("download_ask")
        AppSettings.set("download_ask", false)
        snacks = []
    }

    override func tearDown() async throws {
        server.stop()
        AppSettings.set("search_engine", engine)
        AppSettings.set("download_ask", ask)
    }

    private func page(incognito: Bool = false) async throws -> (Browser, Tab, PageActions, WKWebView) {
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, base + "/page.html", incognito: incognito)
        let actions = PageActions(browser: browser, snack: { [weak self] text, _, _ in self?.snacks.append(text) }, present: { _ in })
        return (browser, tab, actions, try XCTUnwrap(tab.web))
    }

    /// A touch on the element, as a finger gives one, from the page's own world.
    private func touch(_ web: WKWebView, _ id: String) async throws {
        _ = try await web.evaluateJavaScript("""
            (() => {
              let e;
              try { e = new TouchEvent('touchstart', {bubbles: true, cancelable: true}); }
              catch (_) { e = document.createEvent('TouchEvent'); e.initEvent('touchstart', true, true); }
              document.getElementById('\(id)').dispatchEvent(e);
              return 1;
            })()
            """)
    }

    private func url(_ path: String) -> URL { URL(string: base + path)! }

    private func titles(_ menu: UIMenu) -> [String] {
        menu.children.flatMap { child -> [String] in
            if let sub = child as? UIMenu { return titles(sub) }
            return [(child as? UIAction)?.title].compactMap { $0 }
        }
    }

    private func run(_ actions: PageActions, _ tab: Tab, link: URL?, touched: TouchedElement?, _ title: String) throws {
        let item = try XCTUnwrap(actions.groups(for: tab, link: link, touched: touched).joined().first { $0.title == title }, title)
        item.run()
    }

    func testLinkMenuNormalTab() async throws {
        let (_, tab, actions, web) = try await page()
        try await touch(web, "a")
        let touched = await actions.touched(in: web)
        XCTAssertEqual(touched?.href, base + "/next.html")
        XCTAssertEqual(touched?.text, "Next page")
        XCTAssertEqual(titles(actions.menu(for: tab, link: url("/next.html"), touched: touched)), [
            L("open_in_new_tab"), L("open_in_new_tab_in_group"), L("read_later"), L("open_in_incognito_tab"), L("copy_link_address"),
            L("copy_link_text"), L("download_link"), L("share_link"), L("block_link"),
        ])
    }

    func testLinkMenuIncognitoTab() async throws {
        let (_, tab, actions, web) = try await page(incognito: true)
        try await touch(web, "a")
        let touched = await actions.touched(in: web)
        XCTAssertEqual(titles(actions.menu(for: tab, link: url("/next.html"), touched: touched)), [
            L("open_in_new_incognito_tab"), L("open_in_new_tab_in_group"), L("copy_link_address"), L("copy_link_text"), L("download_link"), L("share_link"),
            L("block_link"),
        ])
    }

    func testImageMenu() async throws {
        let (_, tab, actions, web) = try await page()
        try await touch(web, "i")
        let touched = await actions.touched(in: web)
        XCTAssertNil(touched?.href)
        XCTAssertEqual(touched?.src, base + "/pic.png")
        XCTAssertEqual(titles(actions.menu(for: tab, link: nil, touched: touched)), [
            L("open_image_in_new_tab"), L("download_image"), L("copy_image"), L("share_image"),
        ])
        AppSettings.set("search_engine", "google")
        XCTAssertEqual(titles(actions.menu(for: tab, link: nil, touched: touched)).last, L("search_image_with_x", "Google"))
        XCTAssertEqual(PageActions.imageSearch("https://x.test/a b.png", engine: "google")?.url,
                       "https://lens.google.com/uploadbyurl?url=https%3A%2F%2Fx.test%2Fa%20b.png")
        XCTAssertEqual(PageActions.imageSearch("https://x.test/a.png", engine: "bing")?.url,
                       "https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:https%3A%2F%2Fx.test%2Fa.png")
        XCTAssertNil(PageActions.imageSearch("https://x.test/a.png", engine: "duckduckgo"))
    }

    func testLinkedImageMenuHasBoth() async throws {
        let (_, tab, actions, web) = try await page()
        try await touch(web, "im")
        let touched = await actions.touched(in: web)
        let menu = actions.menu(for: tab, link: url("/next.html"), touched: touched)
        // The link's rows, the image's, then Block link (same site: no Block domain).
        XCTAssertEqual(menu.children.count, 3)
        XCTAssertTrue(menu.children.allSatisfy { ($0 as? UIMenu)?.options.contains(.displayInline) == true })
        XCTAssertFalse(titles(menu).contains(L("copy_link_text")))
        XCTAssertTrue(titles(menu).contains(L("open_image_in_new_tab")))
    }

    func testCopyLinkTextAndAddress() async throws {
        let (_, tab, actions, web) = try await page()
        try await touch(web, "a")
        let touched = await actions.touched(in: web)
        try run(actions, tab, link: url("/next.html"), touched: touched, L("copy_link_text"))
        XCTAssertEqual(UIPasteboard.general.string, "Next page")
        try run(actions, tab, link: URL(string: "mailto:a@b.c"), touched: nil, L("copy_link_address"))
        XCTAssertEqual(UIPasteboard.general.string, "a@b.c")
    }

    func testOpenInNewTabBehind() async throws {
        let (browser, tab, actions, _) = try await page()
        let count = browser.store.tabs.count
        try run(actions, tab, link: url("/next.html"), touched: nil, L("open_in_new_tab"))
        XCTAssertEqual(browser.store.tabs.count, count + 1)
        XCTAssertTrue(browser.active === tab)
        XCTAssertEqual(snacks.last, L("opened_in_new_tab"))
        XCTAssertTrue(browser.store.tabs.contains { $0 !== tab && $0.url == self.base + "/next.html" })
    }

    func testDownloadLinkRecords() async throws {
        let (_, tab, actions, _) = try await page()
        func records() -> [[String: Any]] { (try? CtCore.call("downloads.listDownloads") as? [[String: Any]]) ?? [] }
        let before = Set(records().compactMap { $0["id"] as? Int64 })
        try run(actions, tab, link: url("/file.bin"), touched: nil, L("download_link"))
        var found: [String: Any]?
        try await waitUntil(15) {
            found = records().first { !before.contains($0["id"] as? Int64 ?? 0) && $0["url"] as? String == self.base + "/file.bin" }
            return found != nil
        }
        if let name = found?["local_uri"] as? String {
            try? FileManager.default.removeItem(at: DownloadManager.directory.appending(path: name))
        }
        _ = try? CtCore.call("downloads.deleteDownload", ["id": found?["id"] as Any])
    }

    func testCopyImage() async throws {
        let (_, tab, actions, _) = try await page()
        UIPasteboard.general.string = "before"
        try run(actions, tab, link: nil, touched: TouchedElement(src: base + "/pic.png"), L("copy_image"))
        try await waitUntil(15) { self.snacks.last != nil }
        XCTAssertEqual(snacks.last, L("image_copied"))
        XCTAssertNotNil(UIPasteboard.general.data(forPasteboardType: "public.png"))
    }

    func testCopyImageThatIsNotAnImage() async throws {
        let (_, tab, actions, _) = try await page()
        try run(actions, tab, link: nil, touched: TouchedElement(src: base + "/next.html"), L("copy_image"))
        try await waitUntil(15) { self.snacks.last != nil }
        XCTAssertEqual(snacks.last, L("the_image_could_not_be_loaded"))
        try run(actions, tab, link: nil, touched: TouchedElement(src: base + "/missing.png"), L("share_image"))
        try await waitUntil(15) { self.snacks.count == 2 }
        XCTAssertEqual(snacks.last, L("the_image_could_not_be_loaded"))
    }

    /// Review focus 2: a record from an earlier touch never fills in another link's menu.
    func testStaleTouchIgnored() async throws {
        let (_, tab, actions, web) = try await page()
        try await touch(web, "a")
        let touched = await actions.touched(in: web)
        let menu = actions.menu(for: tab, link: url("/other.html"), touched: touched)
        XCTAssertFalse(titles(menu).contains(L("copy_link_text")))
        XCTAssertFalse(titles(menu).contains(L("open_image_in_new_tab")))
        try run(actions, tab, link: url("/other.html"), touched: touched, L("copy_link_address"))
        XCTAssertEqual(UIPasteboard.general.string, base + "/other.html")
        // An image menu without a link ignores a record of a link.
        XCTAssertTrue(actions.groups(for: tab, link: nil, touched: touched).isEmpty)
    }
}
