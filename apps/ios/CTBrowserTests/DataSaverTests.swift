import SQLite3
import WebKit
import XCTest
@testable import CTBrowser

/// Data saver (docs/superpowers/specs/2026-12-19-data-saver-design.md): what a page still asks the network for.
@MainActor
final class DataSaverTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private var saved: [String: Any] = [:]

    /// Page `/x` shows `/x.png`, starts `/x.mp4` by itself and would load `/x-ahead.mp4` and the sound `/x-sound.mp4` ahead.
    private static func page(_ name: String, more: String = "") -> LocalServer.Response {
        .text("""
            <title>\(name)</title><meta name=viewport content="width=device-width"><body style="margin:0">
            <video id=v autoplay muted loop playsinline style="display:block;width:300px;height:200px" src="/\(name).mp4"></video>
            <img id=p width=100 height=100 src="/\(name).png">
            <video id=w preload=auto muted playsinline width=100 src="/\(name)-ahead.mp4"></video>
            <script>var sound = new Audio("/\(name)-sound.mp4")</script>\(more)
            """, type: "text/html")
    }

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        saved = AppSettings.all
        AppSettings.set("images", "always")
        AppSettings.set("data_saver", "off")
        var routes: [String: LocalServer.Response] = [:]
        for name in ["before", "held", "allowed", "after", "other", "wifi", "cell", "framed"] {
            routes["/\(name)"] = Self.page(name)
            routes["/\(name).png"] = .png
            routes["/\(name).mp4"] = .clip
            routes["/\(name)-ahead.mp4"] = .clip
            routes["/\(name)-sound.mp4"] = .clip
        }
        // A player that loads and starts its video from a script, as most sites do.
        routes["/player"] = .text("""
            <title>player</title><body><video id=v muted playsinline width=300 src="/player.mp4"></video><script>
            window.said = 'nothing'; v.load(); v.play().then(() => said = 'played', e => said = e.name);
            </script>
            """, type: "text/html")
        routes["/player.mp4"] = .clip
        // A big page: each piece has a video at its end, so that WebKit has it before any script runs.
        let pad = String(repeating: " ", count: 1500)
        routes["/pieces"] = LocalServer.Response(type: "text/html", body: Data("<title>pieces</title><body>\(pad)".utf8), pieces: [
            #"<video id=v autoplay muted loop playsinline width=200 src="/pieces.mp4"></video>"#,
            #"<video id=w preload=auto muted playsinline width=200 src="/pieces-ahead.mp4"></video>"#,
            #"<video id=s autoplay muted loop playsinline width=200><source src="/pieces-source.mp4" type="video/mp4"></video>"#,
            "<p>end</p>",
        ].map { Data(($0 + pad).utf8) })
        for name in ["pieces", "pieces-ahead", "pieces-source"] { routes["/\(name).mp4"] = .clip }
        // As the big sites play: `v` fetches its film itself once its source has opened, `w` starts only once it has data.
        routes["/fed"] = .text("""
            <title>fed</title><body><video id=v muted playsinline disableremoteplayback width=300></video>
            <video id=w muted playsinline width=300 src="/fed-ahead.mp4"></video><script>
            var opened = 0, said = 'nothing', source = new (window.ManagedMediaSource || MediaSource)();
            source.addEventListener('sourceopen', async () => {
              opened++;
              const film = await (await fetch('/fed.mp4')).arrayBuffer();
              source.addSourceBuffer('video/mp4; codecs="avc1.42c00a"').appendBuffer(film);
            });
            v.src = URL.createObjectURL(source);
            v.play().then(() => said = 'played', e => said = e.name);
            w.onloadedmetadata = () => { if (window.tapped) w.play(); };
            </script>
            """, type: "text/html")
        // A film the page has already, as the preview of a file to upload: it costs nothing to look at.
        routes["/preview"] = .text("""
            <title>preview</title><body><video id=v muted playsinline preload=metadata width=300></video><script>
            fetch('/chosen.mp4').then(r => r.blob()).then(film => { v.src = URL.createObjectURL(film); });
            </script>
            """, type: "text/html")
        routes["/chosen.mp4"] = .clip
        // Images of a known shape: `a` drawn at half its size, `b` in a link, `g` not there; `lost` counts the errors the page hears.
        routes["/boxes"] = .text("""
            <title>boxes</title><meta name=viewport content="width=device-width"><body style="margin:0"><script>var lost = 0;</script>
            <img id=a width=600 height=300 style="width:300px;height:auto" alt="Boats &amp; <gulls>" src="/boxes-a.png">
            <a href="/next"><img id=b width=200 height=100 src="/boxes-b.png"></a>
            <img id=g width=200 height=100 onerror="lost++" src="/gone.png">
            """, type: "text/html")
        routes["/boxes-a.png"] = .png
        routes["/boxes-b.png"] = .png
        routes["/fed.mp4"] = .clip
        routes["/fed-ahead.mp4"] = .clip
        let lines = (1...6).map { "<p>\($0). The quiet harbour wakes before the town does, and boats knock against the pier while the first gulls circle the fish market, as they have done every morning since the ferry came.</p>" }
        routes["/story"] = .text("""
            <title>Story</title><body><article><h1>Story</h1>\(lines.joined())<img src="/story.png" width=600 height=400>
            <video autoplay muted loop playsinline preload=auto width=600 src="/story.mp4"></video></article></body>
            """, type: "text/html")
        routes["/story.png"] = .png
        routes["/story.mp4"] = .clip
        routes["/outer"] = .text(#"<title>outer</title><iframe id=f width=320 height=400 src="/framed"></iframe>"#, type: "text/html")
        server = try LocalServer(routes: routes)
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        for key in ["images", "data_saver"] { if let v = saved[key] { AppSettings.set(key, v) } }
        _ = try? CtCore.call("sites.resetSiteSettings", ["url_or_host": base])
        server.stop()
    }

    private func asked(_ path: String) -> Bool { server.requested.contains(path) }

    /// A page in a web view on the screen from its start: WebKit loads no video it cannot show.
    private func open(_ path: String, in browser: Browser) async throws -> WKWebView {
        let web = try XCTUnwrap(browser.newTab(url: base + path, incognito: false).web)
        let window = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first)
        web.frame = window.bounds
        window.addSubview(web)
        addTeardownBlock { @MainActor in web.removeFromSuperview() }
        try await waitLoaded(web)
        return web
    }

    private func browser(expensive: Bool = false) async throws -> Browser {
        let browser = try await Harness.browser(rules: false)
        browser.webViews.expensive = { expensive }
        await browser.webViews.imageListReady?.value
        return browser
    }

    /// The page's own words; WebKit counts this as a tap of the person.
    private func js(_ web: WKWebView, _ source: String) async throws -> Any? {
        try await web.callAsyncJavaScript(source, contentWorld: .page)
    }

    private func waitJs(_ web: WKWebView, _ what: String, _ source: String) async throws {
        let deadline = Date().addingTimeInterval(15)
        while try await js(web, "return \(source)") as? Bool != true {
            guard Date() < deadline else { return XCTFail("timed out waiting for \(what)") }
            try await Task.sleep(for: .milliseconds(150))
        }
    }

    /// Images and videos the data saver held in the last 7 days, as Ad blocking counts them.
    private func heldThisWeek() -> Int {
        let days = (try? CtCore.call("adblock.statsSummary", ["days": 7]) as? [[String: Any]]) ?? []
        return days.reduce(0) { $0 + ($1["held"] as? Int ?? 0) }
    }

    private func assertHeld(_ name: String, _ files: [String]? = nil, line: UInt = #line) async throws {
        try await Task.sleep(for: .milliseconds(1500))
        for file in files ?? ["/\(name).png", "/\(name).mp4", "/\(name)-ahead.mp4", "/\(name)-sound.mp4"] {
            XCTAssertFalse(asked(file), "\(file) stays on the server", line: line)
        }
    }

    func testOffPagesLoadEverything() async throws {
        let web = try await open("/before", in: try await browser())
        try await waitUntil { self.asked("/before.png") && self.asked("/before.mp4") && self.asked("/before-ahead.mp4") && self.asked("/before-sound.mp4") }
        try await waitJs(web, "the video that starts by itself", "!v.paused && v.currentTime > 0")
    }

    func testImagesAndVideosWaitUntilTapped() async throws {
        AppSettings.set("data_saver", "always")
        let web = try await open("/held", in: try await browser())
        try await assertHeld("held")
        _ = try await js(web, "return v.play()")
        try await waitJs(web, "the tapped video", "!v.paused && v.currentTime > 0")
        XCTAssertTrue(asked("/held.mp4"))
        XCTAssertFalse(asked("/held-ahead.mp4"), "only the tapped one")
        XCTAssertFalse(asked("/held.png"))
        XCTAssertFalse(asked("/held-sound.mp4"))
        _ = try await js(web, "return sound.play()")
        try await waitJs(web, "the sound", "!sound.paused && sound.currentTime > 0")
    }

    func testAScriptCannotStartAVideoButAPersonCan() async throws {
        AppSettings.set("data_saver", "always")
        let web = try await open("/player", in: try await browser())
        try await assertHeld("player", ["/player.mp4"])
        let said = try await js(web, "return said") as? String
        XCTAssertEqual(said, "NotAllowedError", "the answer sites already know from browsers that hold videos")
        _ = try await js(web, "return v.play()")
        try await waitJs(web, "the tapped video", "!v.paused && v.currentTime > 0")
    }

    func testVideosOfAPageThatArrivesInPiecesWaitToo() async throws {
        AppSettings.set("data_saver", "always")
        let web = try await open("/pieces", in: try await browser())
        try await assertHeld("pieces", ["/pieces.mp4", "/pieces-ahead.mp4", "/pieces-source.mp4"])
        for id in ["v", "s"] {
            _ = try await js(web, "return \(id).play()")
            try await waitJs(web, "video \(id)", "!\(id).paused && \(id).currentTime > 0")
        }
        XCTAssertFalse(asked("/pieces-ahead.mp4"), "only the tapped ones")
    }

    func testAPlayerThatFeedsItselfWaitsForATapToo() async throws {
        AppSettings.set("data_saver", "always")
        let web = try await open("/fed", in: try await browser())
        try await assertHeld("fed", ["/fed.mp4", "/fed-ahead.mp4"])
        let before = try await js(web, "return opened + ' ' + said") as? String
        XCTAssertEqual(before, "0 NotAllowedError", "its source has not opened, as far as it knows")
        _ = try await js(web, "return v.play()")
        try await waitJs(web, "the film it feeds", "!v.paused && v.currentTime > 0 && opened === 1")
        XCTAssertFalse(asked("/fed-ahead.mp4"), "only the tapped one")
        _ = try await js(web, "window.tapped = true; w.load()")
        try await waitJs(web, "the video that waits for its data", "!w.paused && w.currentTime > 0")
    }

    func testAFilmThePageHasAlreadyShowsItsLength() async throws {
        AppSettings.set("data_saver", "always")
        let web = try await open("/preview", in: try await browser())
        // Asked from the app's own world: no tap, as far as WebKit knows.
        let deadline = Date().addingTimeInterval(10)
        while try await web.callAsyncJavaScript(
            "var v = document.querySelector('video'); return v.duration > 3 && v.paused",
            contentWorld: .defaultClient) as? Bool != true {
            guard Date() < deadline else { return XCTFail("the film has no length") }
            try await Task.sleep(for: .milliseconds(150))
        }
    }

    /// Each held image is a box in its shape with its words, and comes alone
    /// (docs/superpowers/specs/2026-12-31-image-boxes-design.md).
    func testAHeldImageIsABoxUntilItIsLetThrough() async throws {
        AppSettings.set("data_saver", "always")
        let browser = try await browser()
        let counted = heldThisWeek()
        let web = try await open("/boxes", in: browser)
        try await assertHeld("boxes", ["/boxes-a.png", "/boxes-b.png", "/gone.png"])
        try await waitUntil { self.heldThisWeek() == counted + 3 }
        let isBox = "(i => i.style.content.startsWith('url(\"data:image/svg+xml'))"
        try await waitJs(web, "the boxes", "[a, b, g].every\(isBox)")
        let shape = try await js(web, "const r = a.getBoundingClientRect(); return r.width + ' × ' + r.height") as? String
        XCTAssertEqual(shape, "300 × 150", "the shape of the image")
        try await waitJs(web, "its description", "decodeURIComponent(a.style.content).includes('Boats &amp; &lt;gulls>')")
        let before = try await js(web, "return lost") as? Int
        XCTAssertEqual(before, 0, "to the page the image is still on its way")

        // What a tap on the box sends.
        _ = try await js(web, "webkit.messageHandlers.ctImage.postMessage(a.src)")
        try await waitJs(web, "the tapped image", "a.naturalWidth > 0 && !a.style.content && a.style.height === 'auto'")
        XCTAssertTrue(asked("/boxes-a.png"))

        // The row for an image whose tap belongs to a link.
        let tab = try XCTUnwrap(browser.active)
        let actions = PageActions(browser: browser, snack: { _, _, _ in }, present: { _ in })
        func row(_ name: String, waits: Bool) -> PageActions.Item? {
            actions.groups(for: tab, link: nil, touched: TouchedElement(src: base + name, waits: waits)).joined().first { $0.title == L("load_image") }
        }
        XCTAssertNil(row("/boxes-a.png", waits: false), "it is there")
        try XCTUnwrap(row("/gone.png", waits: true)).run()
        try await waitJs(web, "an image that is not there", "lost === 1 && !g.style.content")
        try await assertHeld("boxes", ["/boxes-b.png"])
        try XCTUnwrap(row("/boxes-b.png", waits: true)).run()
        try await waitJs(web, "the image in the link", "b.naturalWidth > 0 && !b.hasAttribute('style')")

        // One the page adds afterwards waits as before.
        _ = try await js(web, "const i = new Image(); i.id = 'late'; i.src = '/held.png'; document.body.append(i)")
        try await waitJs(web, "the late box", "[late].every\(isBox)")
        XCTAssertFalse(asked("/held.png"))
        AppSettings.set("data_saver", "off")
        XCTAssertNil(row("/held.png", waits: true), "nothing is held")
    }

    func testFramesHoldTheirsToo() async throws {
        AppSettings.set("data_saver", "always")
        _ = try await open("/outer", in: try await browser())
        try await waitUntil { self.asked("/framed") }
        try await assertHeld("framed")
    }

    /// Menu › Show everything on this site: images and videos, now and on the next visit, until Undo.
    func testOneSiteCanShowEverything() async throws {
        let (vc, _) = try screen()
        await vc.browser.webViews.imageListReady?.value
        func row() -> UIAction? {
            vc.menuElements().flatMap { ($0 as? UIMenu)?.children ?? [$0] }.compactMap { $0 as? UIAction }
                .first { $0.title == L("show_everything_on_this_site") }
        }
        func tapRow() throws {
            try XCTUnwrap(row(), "the page is held").perform(NSSelectorFromString("performWithSender:target:"), with: nil, with: nil)
        }
        func visit(_ name: String) async throws -> WKWebView {
            vc.browser.open(base + "/\(name)")
            let tab = try XCTUnwrap(vc.browser.active)
            try await waitUntil(20) { tab.web?.title == name && tab.web?.isLoading == false }
            return try XCTUnwrap(tab.web)
        }
        _ = try await visit("before")
        XCTAssertNil(row(), "nothing is held")

        AppSettings.set("data_saver", "always")
        vc.browser.webViews.refreshRules()
        let web = try await visit("allowed")
        try await assertHeld("allowed")
        try tapRow()
        try await waitJs(web, "the page in full", "!v.paused && v.currentTime > 0 && p.naturalWidth > 0 && !p.style.content")
        XCTAssertTrue(asked("/allowed-ahead.mp4"))
        XCTAssertNil(row(), "nothing is held here now")
        XCTAssertEqual(vc.snackButton.configuration?.title, L("undo"))

        vc.snackButton.sendActions(for: .touchUpInside)
        try await waitJs(web, "the page held again", "document.readyState === 'complete' && v.paused && p.naturalWidth === 0")
        try tapRow()
        try await waitJs(web, "the page in full again", "!v.paused && p.naturalWidth > 0")

        let next = try await visit("after")
        try await waitJs(next, "the next visit", "!v.paused && v.currentTime > 0 && p.naturalWidth > 0")

        // A link from there to another site, which is held as before.
        _ = try await js(next, "location.href = '\(base.replacingOccurrences(of: "localhost", with: "127.0.0.1"))/other'")
        try await waitJs(next, "the other site", "location.pathname === '/other' && document.readyState === 'complete'")
        try await assertHeld("other")
        XCTAssertNotNil(row(), "the other site is held")
    }

    func testOnMobileDataItFollowsTheNetwork() async throws {
        AppSettings.set("data_saver", "mobile")
        let browser = try await browser(expensive: false)
        _ = try await open("/wifi", in: browser)
        try await waitUntil { self.asked("/wifi.png") && self.asked("/wifi.mp4") && self.asked("/wifi-ahead.mp4") }
        browser.webViews.expensive = { true }
        browser.webViews.refreshRules()
        _ = try await open("/cell", in: browser)
        try await assertHeld("cell")
        browser.webViews.expensive = { false }
        browser.webViews.refreshRules()
        _ = try await open("/after", in: browser)
        try await waitUntil { self.asked("/after.png") && self.asked("/after.mp4") }
    }

    private func screen() throws -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false, welcome: false)
        let nav = AppNavigationController(rootViewController: vc)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = nav
        window.isHidden = false
        addTeardownBlock { @MainActor in window.isHidden = true }
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    /// The article of a held page shows without its images, and a video in it waits for play.
    func testTheSimplifiedViewHoldsThemToo() async throws {
        AppSettings.set("data_saver", "always")
        let (vc, nav) = try screen()
        await vc.browser.webViews.imageListReady?.value
        vc.browser.open(base + "/story")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.title == "Story" && tab.web?.isLoading == false }
        vc.showReader()
        try await waitUntil { nav.topViewController is ReaderScreen }
        let reader = try XCTUnwrap(nav.topViewController as? ReaderScreen)
        try await waitUntil { reader.web.title == "Story" && !reader.web.isLoading }
        try await assertHeld("story", ["/story.png", "/story.mp4"])
        let shown = try await reader.web.callAsyncJavaScript(
            "var v = document.querySelector('video'); return [v.preload, v.autoplay, v.controls, document.images.length].join()",
            contentWorld: .defaultClient) as? String
        XCTAssertEqual(shown, "none,false,true,1")
    }

    /// Lists due again wait for a free network. One never fetched does not, and neither does
    /// "Update lists now".
    func testFilterListsWaitForAFreeNetwork() async throws {
        AppSettings.set("data_saver", "mobile")
        let session = NotModified.session(delay: 0)
        func planned(metered: Bool, force: Bool = false) async -> Int {
            await FilterUpdater(session: session, metered: { metered }).run(force: force).planned
        }
        _ = await planned(metered: true)
        try ageLists()
        let held = await planned(metered: true)
        XCTAssertEqual(held, 0)
        let free = await planned(metered: false)
        XCTAssertGreaterThan(free, 0)
        let forced = await planned(metered: true, force: true)
        XCTAssertGreaterThan(forced, 0)
    }

    /// A refresh in the background asks the system, not what the app knew when it went to sleep.
    func testTheCostOfTheNetworkIsAskedOfTheSystem() async {
        let now = await NetworkCost.now()
        XCTAssertEqual(now, NetworkCost.shared.expensive)
    }

    /// Every list fetched so far was last checked long ago: the core keeps no clock a test can move.
    private func ageLists() throws {
        var db: OpaquePointer?
        defer { sqlite3_close(db) }
        XCTAssertEqual(sqlite3_open(TestCore.dataDir.appendingPathComponent("ct.db").path, &db), SQLITE_OK)
        let sql = "UPDATE filter_lists SET last_checked_at = 1, backoff_until = NULL WHERE last_checked_at IS NOT NULL"
        XCTAssertEqual(sqlite3_exec(db, sql, nil, nil, nil), SQLITE_OK)
    }

    func testTheSettingSaysWhatItDoes() async throws {
        let (vc, nav) = try screen()
        let settings = SettingsScreen(host: vc)
        nav.pushViewController(settings, animated: false)
        settings.loadViewIfNeeded()
        let titles = settings.titles
        XCTAssertEqual(titles.firstIndex(of: L("data_saver")), titles.firstIndex(of: L("ad_blocking")).map { $0 + 1 })
        XCTAssertEqual(settings.tile(L("data_saver"))?.subtitle, L("off"))
        settings.tile(L("data_saver"))?.onTap?()
        try await waitUntil(5) { settings.presentedViewController is ChoiceSheet }
        let sheet = try XCTUnwrap(settings.presentedViewController as? ChoiceSheet)
        XCTAssertEqual(sheet.choices, [L("off"), L("on_mobile_data"), L("always")])
        XCTAssertTrue(labels(in: sheet.view).contains(L("data_saver_explained")))
        sheet.pick("always")
        XCTAssertEqual(AppSettings.string("data_saver"), "always")
        XCTAssertEqual(settings.tile(L("data_saver"))?.subtitle, L("always"))

        // Site settings do not claim that images show.
        let all = SiteSettingsScreen(host: vc)
        all.loadViewIfNeeded()
        XCTAssertEqual(all.tile(L("images"))?.subtitle, L("held_by_data_saver"))
        XCTAssertEqual(all.tile(L("images"))?.value, L("always"))
        let one = SiteDetailScreen(host: vc, site: base)
        one.loadViewIfNeeded()
        XCTAssertEqual(one.tile(L("images"))?.value, L("blocked_default"))
        AppSettings.set("data_saver", "off")
        all.reload()
        one.reload()
        XCTAssertNil(all.tile(L("images"))?.subtitle)
        XCTAssertEqual(one.tile(L("images"))?.value, L("allowed_default"))
    }

    private func labels(in view: UIView) -> [String] {
        ((view as? UILabel)?.text).map { [$0] } ?? view.subviews.flatMap(labels)
    }
}
