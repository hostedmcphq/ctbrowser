import XCTest

/// The data saver through real touches (docs/superpowers/specs/2026-12-19-data-saver-design.md): the
/// person picks it in its sheet; then no page fetches its film, and one tap plays it, whoever takes
/// that tap.
@MainActor
final class DataSaverUITests: XCTestCase {
    private var server: LocalServer!

    /// The film lies at 0, 40 and is 320 × 240, as what covers it; the page's button is 160 × 60 at
    /// 0, 300. "Here" marks the page's corner for the finger. A film `<name>.mp4` that runs, and still
    /// runs a second later, asks for `/stays-<name>`.
    private static func page(_ name: String, _ body: String) -> LocalServer.Response {
        .text("""
            <title>\(name)</title><meta name=viewport content="width=device-width"><style>
            body { margin: 0; height: 600px } #here { position: absolute; margin: 0; font-size: 20px }
            video, #over { position: absolute; top: 40px; width: 320px; height: 240px }
            button { position: absolute; top: 300px; width: 160px; height: 60px }
            iframe { position: absolute; top: 380px; width: 320px; height: 290px; border: 0 }</style><p id=here>Here</p><script>
            addEventListener('playing', (e) => setTimeout(() => e.target.paused || fetch('/stays-' + e.target.currentSrc.match(/(\\w+)\\.mp4/)[1]), 1000), true);
            </script>\(body)
            """, type: "text/html")
    }

    override func setUp() async throws {
        continueAfterFailure = false
        let film = { (name: String) in #"<video id=v autoplay muted loop playsinline src="/\#(name).mp4"></video>"# }
        // The usual remedy for a film that may not start by itself: at the first touch, wherever it is.
        let remedy = { (name: String) in Self.page(name, """
            <div style="height:3000px"></div><video id=v muted loop playsinline style="position:fixed" src="/\(name).mp4"></video>
            <script>document.addEventListener('touchstart', () => v.play().catch(() => {}));</script>
            """) }
        var slow = LocalServer.Response.clip
        slow.delay = 1
        server = try LocalServer(routes: [
            // The page starts and stops its film by itself.
            "/own": Self.page("own", film("own") + "<script>v.onclick = () => { if (v.paused) v.play(); else v.pause(); };</script>"),
            // Something of the page lies over the film and does nothing with a tap.
            "/cover": Self.page("cover", film("cover") + "<div id=over></div>"),
            // The page's button plays the film of a player from another site.
            "/frame": Self.page("frame", """
                <button onclick="f.contentWindow.postMessage('play', '*')">Play</button><iframe id=f allow=autoplay></iframe>
                <script>f.src = '//127.0.0.1:' + location.port + '/framed'</script>
                """),
            "/framed": Self.page("framed", """
                <video id=v muted loop playsinline src="/framed.mp4"></video><script>onmessage = (e) => { if (e.data === 'play') v.play(); };</script>
                """),
            // "Loading" lies where the film comes once it has data.
            "/hidden": Self.page("hidden", """
                <div id=over>Loading</div><video id=v autoplay muted loop playsinline style="display:none" src="/hidden.mp4"></video>
                <script>v.onloadeddata = () => { over.remove(); v.style.display = 'block'; };</script>
                """),
            // Films on top of each other, one of them in sight.
            "/stack": Self.page("stack", film("stack") + #"<video autoplay muted loop playsinline style="opacity:0" src="/unseen.mp4"></video>"#),
            "/touch": remedy("touch"), "/swipe": remedy("swipe"),
            // A carousel: its next slide lies beside it, cut off.
            "/slides": Self.page("slides", """
                <div style="position:absolute;top:40px;width:200px;height:200px;overflow:hidden"><div style="display:flex;width:400px">
                <video autoplay muted loop playsinline style="position:static;width:200px;height:200px" src="/slides.mp4"></video>
                <video autoplay muted loop playsinline style="position:static;width:200px;height:200px" src="/next.mp4"></video></div></div>
                """),
            // A film on no page that nobody but its own handler knows, while the browser sweeps up.
            "/measured": Self.page("measured", """
                <script>(() => {
                const film = document.createElement('video');
                film.preload = 'metadata';
                film.onloadedmetadata = () => fetch('/stays-measured');
                film.src = '/measured.mp4';
                })();
                setInterval(() => { for (let i = 0; i < 40; i++) new Uint8Array(1 << 20).fill(i); }, 25);</script>
                """),
            "/measured.mp4": slow,
            // Held images: one lies free where the films lie, one is a link where the button lies.
            "/images": Self.page("images", """
                <img style="position:absolute;top:40px;left:0" width=320 height=240 alt="A quiet harbour" src="/free.png">
                <a href="/linked"><img style="position:absolute;top:300px;left:0" width=160 height=60 src="/inlink.png"></a>
                """),
            "/linked": Self.page("linked", ""),
            "/free.png": .png, "/inlink.png": .png,
            "/own.mp4": .clip, "/cover.mp4": .clip, "/framed.mp4": .clip, "/hidden.mp4": .clip, "/stack.mp4": .clip,
            "/unseen.mp4": .clip, "/touch.mp4": .clip, "/swipe.mp4": .clip, "/slides.mp4": .clip, "/next.mp4": .clip,
        ])
    }

    override func tearDown() async throws {
        server.stop()
    }

    private func launch(_ arguments: [String]) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-AppleLanguages", "(en)", "-AppleLocale", "en_US", "-skipWelcome", "YES"] + arguments
        app.launch()
        return app
    }

    /// Settings › Data saver, as a person picks it.
    private func choose(_ choice: String) {
        let app = launch(["-screen", "settings"])
        let labelled = { (label: String) in
            app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH %@", label)).firstMatch
        }
        let row = labelled("Data saver")
        XCTAssertTrue(row.waitForExistence(timeout: 30))
        row.tap()
        let pick = labelled(choice)
        XCTAssertTrue(pick.waitForExistence(timeout: 5), app.debugDescription)
        pick.tap()
        XCTAssertTrue(labelled("Data saver").waitForExistence(timeout: 5))
        sleep(1)
    }

    private func asked(_ path: String, within seconds: Double) -> Bool {
        let end = Date().addingTimeInterval(seconds)
        repeat {
            if server.requested.contains(path) { return true }
            usleep(100_000)
        } while Date() < end
        return false
    }

    /// Page `page`, which leaves the film `name` on the server; its corner.
    private func open(_ page: String, film name: String) -> XCUIElement {
        let app = launch(["-open", "http://localhost:\(server.port)/\(page)"])
        let here = app.webViews.staticTexts["Here"].firstMatch
        XCTAssertTrue(here.waitForExistence(timeout: 30))
        XCTAssertFalse(asked("/\(name).mp4", within: 2), "\(name) waits")
        return here
    }

    private func tap(_ place: CGVector, from here: XCUIElement) {
        here.coordinate(withNormalizedOffset: .zero).withOffset(place).tap()
    }

    func testOneTapPlaysAFilmWhoeverTakesIt() {
        choose("Always")
        // The setting stays in the app's database, also when a check below fails.
        addTeardownBlock { @MainActor in self.choose("Off") }
        let film = CGVector(dx: 160, dy: 160), button = CGVector(dx: 80, dy: 330), nothing = CGVector(dx: 280, dy: 330)
        for (page, name, place) in [
            ("own", "own", film), ("cover", "cover", film), ("hidden", "hidden", film), ("stack", "stack", film),
            ("frame", "framed", button), ("touch", "touch", nothing), ("measured", "measured", nothing),
        ] {
            tap(place, from: open(page, film: name))
            XCTAssertTrue(asked("/stays-\(name)", within: 10), "\(name) plays")
        }
        XCTAssertFalse(server.requested.contains("/stays-unseen"), "only the film in sight")
        // A held image comes with a tap on its box, alone; in a link the tap stays the link's.
        let images = open("images", film: "free")
        XCTAssertFalse(asked("/free.png", within: 1), "the image waits")
        tap(film, from: images)
        XCTAssertTrue(asked("/free.png", within: 10), "the tapped image")
        tap(button, from: images)
        XCTAssertTrue(asked("/linked", within: 10), "the link")
        XCTAssertFalse(server.requested.contains("/inlink.png"), "the image in the link")
        // What is no tap on a film: a place beside the carousel, and a finger that scrolls.
        tap(CGVector(dx: 260, dy: 120), from: open("slides", film: "slides"))
        XCTAssertFalse(asked("/next.mp4", within: 2), "the next slide")
        let corner = open("swipe", film: "swipe").coordinate(withNormalizedOffset: .zero)
        corner.withOffset(CGVector(dx: 280, dy: 560)).press(forDuration: 0.05, thenDragTo: corner.withOffset(CGVector(dx: 280, dy: 360)))
        XCTAssertFalse(asked("/swipe.mp4", within: 2), "a swipe")
    }
}
