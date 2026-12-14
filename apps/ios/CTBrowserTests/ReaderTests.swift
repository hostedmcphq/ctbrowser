import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Simplified view (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.5).
@MainActor
final class ReaderTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private var zoom = 100

    private static let article: String = {
        let paragraph = String(repeating: "The river town kept its old accent of floods, harvests and the names of boats. ", count: 5)
        let body = (1...8).map { "<p>\($0). \(paragraph)</p>" }.joined(separator: "\n")
        return """
            <html><head><title>Floods of the river town</title></head><body>
            <nav><a href="/">Home</a></nav>
            <article><h1>Floods of the river town</h1><p class="byline">By Ana Lestari</p>\(body)
            <p><a id=more href="/more.html">More stories</a></p></article>
            </body></html>
            """
    }()

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/article.html": .text(Self.article, type: "text/html"),
            "/page.html": .text("<title>Page</title>page", type: "text/html"),
            "/more.html": .text("<title>More</title>more", type: "text/html"),
            "/empty.html": .text("<title>Empty</title><body></body>", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
        zoom = AppSettings.int("text_zoom")
    }

    override func tearDown() async throws {
        server.stop()
        AppSettings.set("text_zoom", zoom)
    }

    private func screen() -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    private func loaded(_ vc: BrowserViewController, _ path: String) async throws -> Tab {
        vc.browser.open(base + path)
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.url?.path() == path && tab.web?.isLoading == false }
        return tab
    }

    /// The simplified view sits in the site sheet, on articles only (docs/decisions/2026-12-07-omnibox-satu-tombol.md).
    func testArticleOffersTheSimplifiedViewInTheSiteSheet() async throws {
        let (vc, _) = screen()
        let tab = try await loaded(vc, "/article.html")
        try await waitUntil(10) { tab.readerable }
        let info = vc.pageInfoScreen(for: tab)
        info.loadViewIfNeeded()
        XCTAssertNotNil(info.tile(L("simplified_view")))
        let page = try await loaded(vc, "/page.html")
        try await Task.sleep(for: .milliseconds(500))
        XCTAssertFalse(page.readerable)
        let plain = vc.pageInfoScreen(for: page)
        plain.loadViewIfNeeded()
        XCTAssertNil(plain.tile(L("simplified_view")))
        XCTAssertNotNil(plain.tile(L("block_ads_on_this_site")))
        XCTAssertNotNil(plain.tile(L("privacy_report")))
    }

    func testSimplifiedViewOpensReader() async throws {
        let (vc, nav) = screen()
        _ = try await loaded(vc, "/article.html")
        vc.showReader()
        try await waitUntil(10) { nav.topViewController is ReaderScreen }
        let reader = try XCTUnwrap(nav.topViewController as? ReaderScreen)
        reader.loadViewIfNeeded()
        try await waitUntil(10) { reader.web.title == "Floods of the river town" }
        XCTAssertFalse(reader.web.configuration.defaultWebpagePreferences.allowsContentJavaScript)
        // A link in the article closes the reader and opens in the tab.
        var opened: URL?
        let probe = ReaderScreen(article: Article(title: "T", byline: "", site: "", html: "", lang: "", rtl: false),
                                 url: base + "/article.html", incognito: false) { opened = $0 }
        XCTAssertTrue(probe.follow(URL(string: base + "/more.html")!))
        XCTAssertEqual(opened?.absoluteString, base + "/more.html")
        XCTAssertFalse(probe.follow(URL(string: "javascript:alert(1)")!))
    }

    /// As Android: Readability returns its longest attempt for any page with text, so only a page
    /// without text has no article.
    func testNoArticleSnack() async throws {
        let (vc, nav) = screen()
        _ = try await loaded(vc, "/empty.html")
        vc.showReader()
        try await waitUntil(10) { vc.snackText == L("this_page_can_t_be_simplified") }
        XCTAssertFalse(nav.topViewController is ReaderScreen)
    }

    func testReaderZoomSteps() {
        AppSettings.set("text_zoom", 290)
        let reader = ReaderScreen(article: Article(title: "T", byline: "", site: "", html: "<p>x</p>", lang: "", rtl: false),
                                  url: base + "/article.html", incognito: false) { _ in }
        reader.loadViewIfNeeded()
        XCTAssertEqual(reader.zoom, 290)
        reader.larger()
        XCTAssertEqual(reader.zoom, 300)
        XCTAssertEqual(reader.web.pageZoom, 3.0, accuracy: 0.001)
        reader.larger()
        XCTAssertEqual(reader.zoom, 300)
        reader.smaller()
        XCTAssertEqual(reader.zoom, 290)
    }

    /// The site's name sits small in the bar, as Android's reader shows it; a large title cut
    /// long publisher names ("Wikimedia Foundation, I…").
    func testReaderTitleIsSmall() {
        let reader = ReaderScreen(article: Article(title: "Cat", byline: "", site: "Wikimedia Foundation, Inc.", html: "<p>x</p>",
                                                   lang: "", rtl: false),
                                  url: base + "/article.html", incognito: false) { _ in }
        reader.loadViewIfNeeded()
        XCTAssertEqual(reader.title, "Wikimedia Foundation, Inc.")
        XCTAssertEqual(reader.navigationItem.largeTitleDisplayMode, .never)
    }

    /// Review focus 3: the article's fields never become markup.
    func testReaderEscapesMarkup() {
        let html = Reader.page(Article(title: "<script>x</script>", byline: "A & \"B\"", site: "<b>s</b>", html: "<p>body</p>",
                                       lang: "en\"><script>", rtl: true),
                               url: base + "/a", dark: false)
        XCTAssertTrue(html.contains("&lt;script&gt;x&lt;/script&gt;"))
        XCTAssertFalse(html.contains("<script>"))
        XCTAssertTrue(html.contains("&lt;b&gt;s&lt;/b&gt;"))
        XCTAssertTrue(html.contains("A &amp; &quot;B&quot;"))
        XCTAssertTrue(html.contains("<p>body</p>"))
        XCTAssertTrue(html.contains("dir=\"rtl\""))
        XCTAssertTrue(html.contains("default-src 'none'"))
        XCTAssertTrue(html.contains("#F4F5F7"))
        XCTAssertTrue(Reader.page(Article(title: "t", byline: "", site: "", html: "", lang: "", rtl: false), url: base, dark: true)
            .contains("#0E141D"))
    }
}
