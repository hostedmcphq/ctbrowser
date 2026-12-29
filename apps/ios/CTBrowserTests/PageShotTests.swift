import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Menu › Full-page screenshot (docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md): one
/// picture of the whole page, what stands still on it once, and the page as it was afterwards (Android
/// `PageShotTest`).
@MainActor
final class PageShotTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private var window: UIWindow?

    /// 4,000 CSS px: a bar that stays at the top (red), one at the bottom (magenta), a sticky one at
    /// 600 (blue), one that says `fixed` in a box it scrolls along with at 1,200 (yellow), a part made
    /// once it is scrolled to at 2,000 (green), a band at 3,900 (orange), and down the left side a grey
    /// that tells how far down the page it is.
    private static let page = """
    <!doctype html><meta name=viewport content="width=device-width,initial-scale=1"><title>Shot page</title>
    <style>html{scroll-behavior:smooth}body{margin:0;background:#fff;position:relative}div{box-sizing:border-box}
    #ruler{position:absolute;left:0;top:0;width:40px;height:4000px;background:linear-gradient(#000,#fff)}
    #head,#foot{position:fixed;left:60px;right:0;height:40px;background:#f00;transition:opacity 2s}#head{top:0}#foot{bottom:0;height:30px;background:#f0f}
    #bar{position:sticky;top:40px;height:30px;margin-left:60px;background:#00f}
    #box{position:absolute;top:1200px;left:60px;right:0;height:50px;transform:translateZ(0)}#held{position:fixed;inset:0;background:#ff0}
    .late{height:100px;margin-left:60px}.late.in{background:#0c0}#band{height:50px;margin-left:60px;background:#f80}</style>
    <div id=ruler></div><div id=head></div><div style="height:600px"></div><div id=bar style="top: 40px;"></div><div style="height:1370px"></div>
    <div class=late></div><div style="height:1800px"></div><div id=band></div><div style="height:50px"></div><div id=foot></div>
    <div id=box><div id=held></div></div>
    <script>new IntersectionObserver(function(l){l.forEach(function(e){if(e.isIntersecting)e.target.classList.add('in')})}).observe(document.querySelector('.late'))
    if(location.search=='?header'){var h=document.createElement('div');h.id='lead';h.style.height='40px';document.body.prepend(h);document.getElementById('ruler').style.top='40px';document.getElementById('box').style.top='1240px'}
    if(location.search=='?swap')document.querySelector('.late').style.pointerEvents='none';
    if(location.search=='?pair')for(var n=0;n<27;n++){var c=document.createElement('div');c.style.height='50px';document.querySelector('.late').previousElementSibling.append(c)}
    var tops=0,deep=false,once=false;onscroll=function(){
      if(location.search=='?header'){var up=scrollY>0;document.getElementById('lead').style.display=up?'none':'';document.getElementById('ruler').style.top=up?'0px':'40px';document.getElementById('box').style.top=up?'1200px':'1240px'}
      if(scrollY<1&&deep)tops++;deep=deep||scrollY>1500;
      if(location.search=='?shift'&&tops&&scrollY>1500&&!once){once=true;document.getElementById('ruler').style.top='100px';document.getElementById('box').style.top='1300px';var d=document.createElement('div');d.style.height='100px';document.body.prepend(d)}
      if((location.search=='?swap'||location.search=='?pair')&&tops&&scrollY>1500&&!once){once=true;var r=document.getElementById('ruler');r.style.top='100px';r.style.height='3900px';if(location.search=='?pair')r.style.backgroundSize='100% 4000px';document.getElementById('box').style.top='1300px';document.querySelector('.late').nextElementSibling.style.height='1700px';var w=document.createElement('div');w.style.height='100px';document.body.prepend(w)}
      if(location.search=='?grow'&&tops&&scrollY>1500&&!once){once=true;var g=document.createElement('div');g.style.height='100px';document.body.insertBefore(g,document.getElementById('band'))}
      if(location.search=='?more'&&!once&&scrollY+innerHeight>3990){once=true;fetch('/part').then(function(){var g=document.createElement('div');g.style.height='1000px';document.body.insertBefore(g,document.getElementById('band'))})}
      if(location.search=='?slow'&&!once){once=true;var i=new Image(100,100);i.style.cssText='position:absolute;left:60px;top:3000px';i.src='/slow.svg';var k=document.createElement('div');k.style.cssText='position:absolute;left:60px;top:3100px;width:100px;height:100px;background-image:url(/back.svg)';document.body.append(i,k)}
    }</script>
    """

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        let image = "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'><rect width='100' height='100' fill='#0cc'/></svg>"
        var slow = LocalServer.Response.text(image, type: "image/svg+xml")
        slow.delay = 2
        var back = slow
        back.delay = 3
        var part = LocalServer.Response.text("", type: "text/plain")
        part.delay = 0.7
        let page = LocalServer.Response.text(Self.page, type: "text/html; charset=utf-8")
        server = try LocalServer(routes: ["/": page, "/?shift": page, "/?swap": page, "/?pair": page, "/?grow": page, "/?header": page, "/?slow": page, "/?more": page, "/slow.svg": slow, "/back.svg": back, "/part": part])
        base = "http://localhost:\(server.port)/"
        clear()
    }

    override func tearDown() async throws {
        server.stop()
        clear()
        window?.isHidden = true
        window = nil
    }

    private func files() -> [DownloadItem] { DownloadItem.list(try? CtCore.call("downloads.listDownloads")) }

    private func clear() {
        for item in files() {
            if let name = item.localName { try? FileManager.default.removeItem(at: DownloadManager.directory.appending(path: name)) }
            _ = try? CtCore.call("downloads.deleteDownload", ["id": item.id])
        }
    }

    private func screen() throws -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let window = UIWindow(windowScene: try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene))
        window.rootViewController = AppNavigationController(rootViewController: vc)
        window.makeKeyAndVisible()
        self.window = window
        vc.view.layoutIfNeeded()
        return vc
    }

    private func open(_ vc: BrowserViewController, _ query: String = "", incognito: Bool = false) async throws -> Tab {
        let tab = vc.browser.newTab(url: base + query, incognito: incognito)
        try await waitUntil(20) { tab.web?.isLoading == false && tab.web?.title == "Shot page" }
        try await Task.sleep(for: .milliseconds(300))
        return tab
    }

    private func taken(_ vc: BrowserViewController, notice: String = "downloaded_x") async throws -> CGImage {
        try await waitUntil(30) { vc.snackText == L(notice, "Shot page.jpg") }
        try await waitUntil(5) { !vc.pageShot.running }
        XCTAssertEqual(files().count, 1)
        let item = try XCTUnwrap(files().first)
        XCTAssertEqual(item.fileName, "Shot page.jpg")
        return try XCTUnwrap(UIImage(contentsOfFile: DownloadManager.directory.appending(path: item.fileName).path)?.cgImage)
    }

    /// Place, zoom and styles of the page.
    private func state(_ tab: Tab) async throws -> String {
        let js = """
        return JSON.stringify([Math.round(scrollX), Math.round(scrollY), Math.round(visualViewport.scale * 100),
          ['head', 'foot', 'bar', 'held'].map((i) => document.getElementById(i).getAttribute('style')),
          Object.getOwnPropertySymbols(window).filter((k) => /^ct\\.(shot|capture)/.test(k.description)).length])
        """
        return try await XCTUnwrap(tab.web).callAsyncJavaScript(js, contentWorld: .page) as? String ?? ""
    }

    // MARK: Reading the picture

    private func colours(_ image: CGImage, _ x: Int) -> [(r: Int, g: Int, b: Int)] {
        var data = [UInt8](repeating: 0, count: image.height * 4)
        data.withUnsafeMutableBytes { p in
            let c = CGContext(data: p.baseAddress, width: 1, height: image.height, bitsPerComponent: 8, bytesPerRow: 4,
                              space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
            c.draw(image, in: CGRect(x: -x, y: 0, width: image.width, height: image.height))
        }
        // Typed closure: Xcode 26.6 gave up type-checking the one-line tuple map (CI, 29 December 2026).
        return (0..<image.height).map { (i: Int) -> (r: Int, g: Int, b: Int) in
            let o = i * 4
            return (r: Int(data[o]), g: Int(data[o + 1]), b: Int(data[o + 2]))
        }
    }

    private func near(_ a: (r: Int, g: Int, b: Int), _ b: (r: Int, g: Int, b: Int)) -> Bool {
        abs(a.r - b.r) < 14 && abs(a.g - b.g) < 14 && abs(a.b - b.b) < 14
    }

    /// Every part once and in its place. An edge may be 5 CSS px off: JPEG keeps colours in blocks of 16 px.
    private func check(_ image: CGImage, css: CGFloat, file: StaticString = #filePath, line: UInt = #line) {
        let px = CGFloat(image.width) / css
        XCTAssertEqual(CGFloat(image.height) / px, 4000, accuracy: 2, "the height", file: file, line: line)
        let rows = colours(image, Int(200 * px))
        func band(_ name: String, _ colour: (r: Int, g: Int, b: Int), _ from: CGFloat, _ to: CGFloat) {
            let at = rows.indices.filter { near(rows[$0], colour) }
            guard let first = at.first, let last = at.last else { return XCTFail("\(name) is missing", file: file, line: line) }
            XCTAssertEqual(CGFloat(first) / px, from, accuracy: 5, "\(name) starts", file: file, line: line)
            XCTAssertEqual(CGFloat(last + 1) / px, to, accuracy: 5, "\(name) ends", file: file, line: line)
            XCTAssertEqual(CGFloat(at.count) / px, to - from, accuracy: 8, "\(name) once", file: file, line: line)
        }
        band("the top bar", (255, 0, 0), 0, 40)
        band("the sticky bar", (0, 0, 255), 600, 630)
        band("the bar in a box", (255, 255, 0), 1200, 1250)
        band("the late part", (0, 204, 0), 2000, 2100)
        band("the band", (255, 136, 0), 3900, 3950)
        band("the bottom bar", (255, 0, 255), 3970, 4000)
        let grey = colours(image, Int(20 * px))
        let off = grey.indices.filter { abs(255 * CGFloat($0) / CGFloat(grey.count) - CGFloat(grey[$0].g)) > 3 }
        XCTAssertTrue(off.isEmpty, "\(off.count) rows from elsewhere, the first \(off.first ?? 0)", file: file, line: line)
    }

    // MARK: Tests

    func testTheWholePageIsOnePictureAndThePageStaysAsItWas() async throws {
        let vc = try screen()
        let tab = try await open(vc)
        let web = try XCTUnwrap(tab.web)
        _ = try await web.callAsyncJavaScript("scrollTo({top: 900, behavior: 'instant'})", contentWorld: .page)
        try await waitUntil(5) { web.scrollView.contentOffset.y > 800 }
        let before = try await state(tab)
        vc.saveShot(tab)
        XCTAssertEqual(vc.snackText, L("taking_full_page_screenshot"))
        let picture = try await taken(vc)
        XCTAssertEqual(CGFloat(picture.width), web.bounds.width * web.traitCollection.displayScale, "as sharp as the screen")
        check(picture, css: web.bounds.width)
        let after = try await state(tab)
        XCTAssertEqual(after, before, "the page as it was")
        XCTAssertTrue(vc.content.isUserInteractionEnabled)
        XCTAssertEqual(web.superview?.subviews.count, 1, "its cover is gone")
    }

    func testAZoomedPageIsTakenWhole() async throws {
        let vc = try screen()
        let tab = try await open(vc)
        let scroll = try XCTUnwrap(tab.web).scrollView
        scroll.setZoomScale(2, animated: false)
        scroll.setContentOffset(CGPoint(x: 120, y: 1500), animated: false)
        try await Task.sleep(for: .milliseconds(400))
        vc.saveShot(tab)
        let picture = try await taken(vc)
        check(picture, css: scroll.bounds.width)
        XCTAssertEqual(scroll.zoomScale, 2, accuracy: 0.01)
        XCTAssertEqual(scroll.contentOffset.x, 120, accuracy: 2)
        XCTAssertEqual(scroll.contentOffset.y, 1500, accuracy: 2)
    }

    /// The picture goes on as the page was: what came in is above what was drawn already.
    func testAPageThatShiftsMeanwhileHasNoSeam() async throws { try await shifted("?shift", from: 0, high: 4000) }

    /// Two things side by side or one below the other moved as far: so did the page.
    func testAPageThatShiftsInItselfHasNoSeam() async throws { try await shifted("?pair", from: 0, high: 3900) }

    /// One thing moved and the page is not longer, which may be anything: from the top again.
    func testAPageWhereOneThingMovedIsTakenAgain() async throws { try await shifted("?swap", from: 100, high: 4000) }

    private func shifted(_ query: String, from: CGFloat, high: CGFloat) async throws {
        let vc = try screen()
        let tab = try await open(vc, query)
        vc.saveShot(tab)
        let picture = try await taken(vc)
        let px = CGFloat(picture.width) / (tab.web?.bounds.width ?? 1)
        XCTAssertEqual(CGFloat(picture.height) / px, high, accuracy: 2)
        let ruler = colours(picture, Int(20 * px))
        let start = ruler.firstIndex { $0.g < 128 } ?? 0
        XCTAssertEqual(CGFloat(start) / px, from, accuracy: 1, "where the page begins")
        let grey = ruler.dropFirst(start).map(\.g)
        let off = grey.indices.filter { abs(255 * CGFloat($0) / px / (4000 - from) - CGFloat(grey[$0])) > 3 }
        XCTAssertTrue(off.isEmpty, "\(off.count) rows from elsewhere")
        let rows = colours(picture, Int(200 * px))
        XCTAssertEqual(CGFloat(rows.filter { near($0, (255, 0, 0)) }.count) / px, 40, accuracy: 2, "the top bar, once")
        XCTAssertEqual(CGFloat(rows.filter { near($0, (255, 0, 255)) }.count) / px, 30, accuracy: 2, "the bottom bar, once")
    }

    func testAPageThatGrowsFurtherDownMeanwhileIsTakenToItsEnd() async throws {
        let vc = try screen()
        let tab = try await open(vc, "?grow")
        vc.saveShot(tab)
        let picture = try await taken(vc)
        let px = CGFloat(picture.width) / (tab.web?.bounds.width ?? 1)
        XCTAssertEqual(CGFloat(picture.height) / px, 4100, accuracy: 2)
        let rows = colours(picture, Int(200 * px))
        let band = rows.indices.filter { near(rows[$0], (255, 136, 0)) }
        XCTAssertEqual(CGFloat(band.first ?? 0) / px, 4000, accuracy: 5, "the band further down")
        XCTAssertEqual(CGFloat(band.count) / px, 50, accuracy: 5, "the band, once")
        XCTAssertEqual(CGFloat(rows.filter { near($0, (255, 0, 255)) }.count) / px, 30, accuracy: 2, "the bottom bar, once")
    }

    /// The page asks for its next part only once its end is in view.
    func testThePartThatComesAtTheEndIsWaitedFor() async throws {
        let vc = try screen()
        let tab = try await open(vc, "?more")
        _ = try await XCTUnwrap(tab.web).callAsyncJavaScript("window.own = [fetch, XMLHttpRequest.prototype.send]", contentWorld: .page)
        vc.saveShot(tab)
        let picture = try await taken(vc)
        let px = CGFloat(picture.width) / (tab.web?.bounds.width ?? 1)
        XCTAssertEqual(CGFloat(picture.height) / px, 5000, accuracy: 2)
        let fetch = try await XCTUnwrap(tab.web).callAsyncJavaScript("return own[0] === fetch && own[1] === XMLHttpRequest.prototype.send", contentWorld: .page) as? Bool
        XCTAssertEqual(fetch, true, "the page's own again")
    }

    /// A part of 40 px at the top that is there only while the page is at its top: what is below shifts on every scroll.
    func testAPageWhoseHeaderGetsSmallerHasNoSeam() async throws {
        let vc = try screen()
        let tab = try await open(vc, "?header")
        vc.saveShot(tab)
        let picture = try await taken(vc)
        let px = CGFloat(picture.width) / (tab.web?.bounds.width ?? 1)
        XCTAssertEqual(CGFloat(picture.height) / px, 4040, accuracy: 2)
        let ruler = colours(picture, Int(20 * px))
        let start = ruler.firstIndex { $0.g < 128 } ?? 0
        XCTAssertEqual(CGFloat(start) / px, 40, accuracy: 1)
        let grey = ruler.dropFirst(start).map(\.g)
        let off = grey.indices.filter { abs(255 * CGFloat($0) / CGFloat(grey.count) - CGFloat(grey[$0])) > 3 }
        XCTAssertTrue(off.isEmpty, "\(off.count) rows from elsewhere")
        let rows = colours(picture, Int(200 * px))
        for (name, colour, at) in [("sticky", (0, 0, 255), 640), ("box", (255, 255, 0), 1240), ("late", (0, 204, 0), 2040), ("band", (255, 136, 0), 3940), ("bottom", (255, 0, 255), 4010)] as [(String, (r: Int, g: Int, b: Int), CGFloat)] {
            XCTAssertEqual(CGFloat(rows.firstIndex { near($0, colour) } ?? 0) / px, at, accuracy: 5, name)
        }
        let after = try await state(tab)
        XCTAssertTrue(after.hasSuffix(",0]"), after)
        let style = try await XCTUnwrap(tab.web).callAsyncJavaScript("return document.documentElement.getAttribute('style')", contentWorld: .page)
        XCTAssertTrue(style is NSNull || style == nil, "the page's own edge")
    }

    func testAnImageStillOnItsWayIsWaitedFor() async throws {
        let vc = try screen()
        let tab = try await open(vc, "?slow")
        vc.saveShot(tab)
        let picture = try await taken(vc)
        let px = CGFloat(picture.width) / (tab.web?.bounds.width ?? 1)
        XCTAssertTrue(near(colours(picture, Int(110 * px))[Int(3050 * px)], (0, 204, 204)), "the image")
        XCTAssertTrue(near(colours(picture, Int(110 * px))[Int(3150 * px)], (0, 204, 204)), "the background")
    }

    func testAPageTooLongIsCutAndTheNoticeSaysSo() async throws {
        let vc = try screen()
        let tab = try await open(vc)
        let web = try XCTUnwrap(tab.web)
        vc.pageShot.maxPixels = 1_500_000
        vc.saveShot(tab)
        let picture = try await taken(vc, notice: "downloaded_x_without_its_end")
        XCTAssertEqual(picture.width, Int(web.bounds.width * web.traitCollection.displayScale / 2), "half as sharp")
        XCTAssertTrue((1_490_000...1_500_000).contains(picture.width * picture.height), "\(picture.width) × \(picture.height)")
        let px = CGFloat(picture.width) / web.bounds.width
        let rows = colours(picture, Int(200 * px))
        XCTAssertEqual(CGFloat(rows.filter { near($0, (255, 0, 0)) }.count) / px, 40, accuracy: 2, "the top bar, once")
        XCTAssertFalse(rows.contains { near($0, (255, 0, 255)) }, "no bottom bar")
    }

    /// The other tests see that it is in no picture.
    func testTheStillPictureFlashesOnceAsItStarts() async throws {
        let vc = try screen()
        let tab = try await open(vc, "?slow")
        vc.saveShot(tab)
        let over = { tab.web?.superview?.subviews.last { $0 is UIImageView } }
        try await waitUntil(2) { over()?.subviews.first?.backgroundColor == .white }
        try await waitUntil(1) { over()?.subviews.isEmpty == true }
        XCTAssertTrue(vc.pageShot.running, "still at work")
        vc.pageShot.cancel()
        try await waitUntil(5) { !vc.pageShot.running }
    }

    func testCancelLeavesNoFileAndThePageAsItWas() async throws {
        let vc = try screen()
        for ms in [50, 300, 900, 1400] {
            let tab = try await open(vc, "?slow") // at work for 2 s at least, most of them at a screenful further down
            let before = try await state(tab)
            vc.saveShot(tab)
            try await Task.sleep(for: .milliseconds(ms))
            XCTAssertTrue(vc.pageShot.running, "\(ms) ms: still at work")
            vc.snackButton.sendActions(for: .touchUpInside)
            try await waitUntil(5) { !vc.pageShot.running }
            let after = try await state(tab)
            XCTAssertEqual(after, before, "\(ms) ms: the page as it was")
            XCTAssertNil(vc.snackText, "no notice")
            XCTAssertTrue(vc.content.isUserInteractionEnabled)
        }
        try await Task.sleep(for: .milliseconds(500))
        XCTAssertTrue(files().isEmpty)
    }

    /// Closed, left or covered by another screen while the page is scrolled through and while its screenfuls are taken.
    func testAPageThatGoesHalfwayLeavesNoFileAndSaysSo() async throws {
        let vc = try screen()
        for ms in [50, 300, 900, 1400] {
            for way in ["close", "leave", "screen"] {
                let tab = try await open(vc, "?slow")
                vc.saveShot(tab)
                try await Task.sleep(for: .milliseconds(ms))
                XCTAssertTrue(vc.pageShot.running, "\(way), \(ms) ms: still at work")
                switch way {
                case "close": vc.browser.close(tab)
                case "leave": tab.web?.load(URLRequest(url: URL(string: base + "?grow")!))
                default: vc.show(.settings)
                }
                try await waitUntil(5) { vc.snackText == L("x_could_not_be_saved", "Shot page.jpg") }
                try await waitUntil(5) { !vc.pageShot.running }
                XCTAssertTrue(vc.content.isUserInteractionEnabled)
                if way == "screen" {
                    vc.navigationController?.popToRootViewController(animated: false)
                    try await Task.sleep(for: .milliseconds(300))
                }
            }
        }
        XCTAssertTrue(files().isEmpty)
    }

    func testTheRowIsOffOnTheNewTabPageAndInIncognito() async throws {
        let vc = try screen()
        func rowIsOn() -> Bool? {
            func all(_ e: [UIMenuElement]) -> [UIAction] { e.flatMap { ($0 as? UIMenu).map { all($0.children) } ?? [$0 as? UIAction].compactMap { $0 } } }
            return all(vc.menuElements()).first { $0.title == L("full_page_screenshot") }.map { !$0.attributes.contains(.disabled) }
        }
        XCTAssertEqual(rowIsOn(), false, "the new tab page")
        _ = try await open(vc)
        XCTAssertEqual(rowIsOn(), true, "a page")
        _ = try await open(vc, incognito: true)
        XCTAssertEqual(rowIsOn(), false, "an incognito page")
        vc.browser.closeAll(incognito: true)
    }
}
