import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// My filters on iOS (docs/decisions/2026-12-07-setelan-via.md §5.1): the user's own WebKit list,
/// a user `@@` over the lists, Block domain and Block link, and the element picker.
@MainActor
final class MyFiltersTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private var window: UIWindow?

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("/ct-listed-ad.png\n")
        _ = try CtCore.call("adblock.setMyFilters", ["text": ""])
        let page = #"""
            <img src="/ct-mine.png"><img src="/ct-listed-ad.png"><img src="/ok.png">
            <div id="main-ad">a</div><div class="promo card x8f3k2a9" style="height:40px">p</div>
            <div class="ct-hide-me">h</div><ul><li>one</li><li>two</li></ul>
            """#
        server = try LocalServer(routes: [
            "/page.html": .text(page, type: "text/html"),
            "/ct-mine.png": .png,
            "/ct-listed-ad.png": .png,
            "/ok.png": .png,
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        _ = try? CtCore.call("adblock.setMyFilters", ["text": ""])
        window?.isHidden = true
        window = nil
        server.stop()
    }

    private func requested(_ path: String) -> Bool { server.requested.contains { $0.hasPrefix(path) } }

    private func myLines() throws -> [String] {
        let mine = try CtCore.call("adblock.myFilters") as? [String: Any]
        return (mine?["text"] as? String ?? "").split(separator: "\n").map(String.init)
    }

    private func display(_ web: WKWebView, _ selector: String) async throws -> String? {
        try await web.evaluateJavaScript("getComputedStyle(document.querySelector('\(selector)')).display") as? String
    }

    private func screen() async throws -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        self.window = window
        vc.view.layoutIfNeeded()
        vc.open(base + "/page.html")
        try await waitLoaded(vc.webView)
        return vc
    }

    // MARK: WebKit lists

    func testUserRuleBlocksARequest() async throws {
        _ = try CtCore.call("adblock.setMyFilters", ["text": "/ct-mine.png\n"])
        let browser = try await Harness.browser()
        _ = try await Harness.load(browser, base + "/page.html")
        try await waitUntil { self.requested("/ok.png") }
        try await Task.sleep(for: .milliseconds(300))
        XCTAssertFalse(requested("/ct-mine.png"), "the user's rule blocks")
        XCTAssertFalse(requested("/ct-listed-ad.png"), "the list still blocks")
    }

    func testUserExceptionFreesAListBlock() async throws {
        _ = try CtCore.call("adblock.setMyFilters", ["text": "@@/ct-listed-ad.png\n"])
        let browser = try await Harness.browser()
        _ = try await Harness.load(browser, base + "/page.html")
        try await waitUntil { self.requested("/ct-listed-ad.png") }
    }

    func testUserElementRuleHides() async throws {
        _ = try CtCore.call("adblock.setMyFilters", ["text": "localhost##.ct-hide-me\n"])
        let browser = try await Harness.browser()
        let tab = try await Harness.load(browser, base + "/page.html")
        let web = try XCTUnwrap(tab.web)
        let hidden = try await display(web, ".ct-hide-me")
        let shown = try await display(web, "#main-ad")
        XCTAssertEqual(hidden, "none")
        XCTAssertEqual(shown, "block")
    }

    /// A new rule compiles My filters' small list again, not the lists'.
    func testUserListCompilesOnItsOwn() async throws {
        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        let rules = ContentRules(store: try XCTUnwrap(WKContentRuleListStore(url: tmp)),
                                 defaults: try XCTUnwrap(UserDefaults(suiteName: tmp.lastPathComponent)),
                                 dir: TestCore.dataDir.appendingPathComponent("content_rules", isDirectory: true))
        var ids = try await rules.prepare().map(\.identifier)
        XCTAssertFalse(ids.contains(ContentRules.userId))
        _ = try CtCore.call("adblock.addMyFilter", ["rule": "/ct-mine.png"])
        ids = try await rules.prepare().map(\.identifier)
        XCTAssertTrue(ids.contains(ContentRules.userId))
        XCTAssertEqual(rules.last?.fromCache, true, "the lists stay as compiled")
        _ = try CtCore.call("adblock.removeMyFilter", ["rule": "/ct-mine.png"])
        ids = try await rules.prepare().map(\.identifier)
        XCTAssertFalse(ids.contains(ContentRules.userId))
    }

    // MARK: Long press

    func testBlockDomainForAnotherSiteAndBlockLink() async throws {
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, base + "/page.html")
        var snacks: [(String, (() -> Void)?)] = []
        var changed = 0
        let actions = PageActions(browser: browser, snack: { text, _, run in snacks.append((text, run)) }, present: { _ in })
        actions.myFiltersChanged = { changed += 1 }
        func titles(_ link: String) -> [String] {
            actions.groups(for: tab, link: URL(string: link), touched: nil).joined().map(\.title)
        }
        let own = titles(base + "/next.html")
        XCTAssertEqual(own.last, L("block_link"))
        XCTAssertFalse(own.contains(L("block_domain_x", "localhost")), "never the page's own site")
        XCTAssertTrue(titles("mailto:a@b.c").allSatisfy { $0 != L("block_link") })

        let other = "http://127.0.0.1:9/x.html"
        let item = try XCTUnwrap(actions.groups(for: tab, link: URL(string: other), touched: nil).joined()
            .first { $0.title == L("block_domain_x", "127.0.0.1") })
        item.run()
        XCTAssertEqual(try myLines(), ["||127.0.0.1^"])
        XCTAssertEqual(changed, 1)
        XCTAssertEqual(snacks.first?.0, L("added_to_my_filters"))
        // Undo takes out that line and nothing else.
        _ = try CtCore.call("adblock.addMyFilter", ["rule": "/kept.png"])
        snacks.first?.1?()
        XCTAssertEqual(try myLines(), ["/kept.png"])
        XCTAssertEqual(changed, 2)

        let link = try XCTUnwrap(actions.groups(for: tab, link: URL(string: other), touched: nil).joined()
            .first { $0.title == L("block_link") })
        link.run()
        XCTAssertEqual(try myLines(), ["/kept.png", "|\(other)|$document,subdocument"])
    }

    // MARK: Element picker

    func testPickerNamesElementsByTheirStableParts() async throws {
        let vc = try await screen()
        let tab = try XCTUnwrap(vc.browser.active)
        vc.picker.start(tab)
        XCTAssertTrue(vc.picker.active)
        XCTAssertNotNil(vc.picker.panel.superview)
        for (query, expected) in [("#main-ad", "#main-ad"), (".promo", "div.promo.card"), ("li:nth-child(2)", "li:nth-of-type(2)")] {
            let selector = try await vc.webView.callAsyncJavaScript(
                "return __ctPicker.selector(document.querySelector(q))", arguments: ["q": query], contentWorld: ElementPicker.world) as? String
            XCTAssertEqual(selector, expected, query)
        }
        let seen = try await vc.webView.evaluateJavaScript("typeof window.__ctPicker") as? String
        XCTAssertEqual(seen, "undefined", "the page cannot reach the picker")
        vc.picker.stop()
        XCTAssertFalse(vc.picker.active)
        XCTAssertNil(vc.picker.panel.superview)
    }

    func testPickedElementIsStoredAndUndoShowsItAgain() async throws {
        let vc = try await screen()
        let tab = try XCTUnwrap(vc.browser.active)
        vc.picker.start(tab)
        // A tap on the element, from the page's own world; the page's handlers never see it.
        let reached = try await vc.webView.evaluateJavaScript("""
            (() => {
              let seen = false;
              const el = document.querySelector('.promo');
              el.addEventListener('click', () => { seen = true; });
              const r = el.getBoundingClientRect();
              el.dispatchEvent(new MouseEvent('click', {bubbles: true, cancelable: true,
                clientX: r.left + 4, clientY: r.top + 4}));
              return seen;
            })()
            """) as? Bool
        XCTAssertEqual(reached, false)
        try await waitUntil { vc.picker.selector != nil }
        XCTAssertEqual(vc.picker.selector, "div.promo.card")
        XCTAssertEqual(vc.picker.count, 1)

        vc.picker.block()
        XCTAssertFalse(vc.picker.active)
        XCTAssertEqual(try myLines(), ["localhost##div.promo.card"])
        let hidden = try await display(vc.webView, ".promo")
        XCTAssertEqual(hidden, "none")
        XCTAssertEqual(vc.snackText, L("element_blocked"))

        vc.snackButton.sendActions(for: .touchUpInside)
        XCTAssertEqual(try myLines(), [])
        try await waitUntil { (try? self.myLines()) == [] }
        let shown = try await display(vc.webView, ".promo")
        XCTAssertEqual(shown, "block")
    }

    func testPickerStopsWhenAScreenOpens() async throws {
        let vc = try await screen()
        vc.picker.start(try XCTUnwrap(vc.browser.active))
        vc.show(.myFilters)
        XCTAssertFalse(vc.picker.active)
        let top = try XCTUnwrap(vc.navigationController?.topViewController as? MyFiltersScreen)
        top.loadViewIfNeeded()
        XCTAssertTrue(top.titles.contains(L("my_filters_note")))
    }

    // MARK: Editor

    func testEditorSavesAndReportsLinesThatAreNotRules() async throws {
        let vc = try await screen()
        let editor = MyFiltersScreen(host: vc)
        editor.loadViewIfNeeded()
        editor.editor.text = "||ads.example^\n||bad.example^$nonsense-option\nnews.example##.promo\n"
        editor.save()
        XCTAssertEqual(try myLines(), ["||ads.example^", "||bad.example^$nonsense-option", "news.example##.promo"])
        XCTAssertEqual(editor.invalid.map(\.line), [2])
        XCTAssertTrue(editor.titles.contains(L("line_x_not_a_rule", Format.digits(2), "||bad.example^$nonsense-option")))
        XCTAssertEqual(editor.snackText, L("saved"))
    }
}
