import UIKit
import XCTest

/// The long-press menu through real touches: WebKit must hand links and images without a link to
/// our menu (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.2, risk).
@MainActor
final class LongPressUITests: XCTestCase {
    private var server: LocalServer!

    override func setUp() async throws {
        continueAfterFailure = false
        server = try LocalServer(routes: [
            "/img.html": .text("""
                <meta name=viewport content="width=device-width">
                <title>Images</title>
                <img id=i src="/pic.png" alt="Plain picture" style="width:200px;height:200px;display:block">
                <p><a id=a href="/next.html" style="font-size:32px">Next page</a></p>
                <p style="font-size:32px">Kucing</p>
                """, type: "text/html"),
            "/pic.png": LocalServer.Response(type: "image/png", body: Self.picture()),
            "/next.html": .text("<title>Next</title>next", type: "text/html"),
        ])
    }

    /// A 64×64 picture (a 1×1 one gave the same result).
    private static func picture() -> Data {
        UIGraphicsImageRenderer(size: CGSize(width: 64, height: 64)).pngData { ctx in
            UIColor.systemTeal.setFill()
            ctx.fill(CGRect(x: 0, y: 0, width: 64, height: 64))
        }
    }

    override func tearDown() async throws {
        server.stop()
    }

    private func launch() -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-open", "http://localhost:\(server.port)/img.html", "-AppleLanguages", "(en)", "-AppleLocale", "en_US",
                               "-skipWelcome", "YES"]
        app.launch()
        return app
    }

    func testImageWithoutLinkGetsOurMenu() throws {
        // Simulator iOS 27.2: WebKit calls `contextMenuConfigurationForElement` for links only, and
        // shows no menu of its own for an image without a link either (with or without the
        // delegate method). Stays here so a WebKit that starts calling it turns this test green.
        XCTExpectFailure("WebKit gives no long-press menu for an image without a link (docs/09 §11.3)", strict: false)
        let app = launch()
        let image = app.webViews.images["Plain picture"]
        XCTAssertTrue(image.waitForExistence(timeout: 30))
        image.press(forDuration: 1.5)
        XCTAssertTrue(app.buttons["Open image in new tab"].waitForExistence(timeout: 5))
    }

    /// Selected text gets Search in its menu (§3.14), which opens the search in a new tab.
    func testSelectedTextMenuHasSearch() throws {
        let app = launch()
        let word = app.webViews.staticTexts["Kucing"]
        XCTAssertTrue(word.waitForExistence(timeout: 30))
        // iOS 27's edit menu lists its items as cells.
        let items = app.descendants(matching: .any).matching(NSPredicate(
            format: "label == 'Search' AND (elementType == %d OR elementType == %d OR elementType == %d)",
            XCUIElement.ElementType.menuItem.rawValue, XCUIElement.ElementType.button.rawValue,
            XCUIElement.ElementType.cell.rawValue))
        XCTAssertEqual(items.count, 0, "no Search before the selection")
        word.press(forDuration: 1.2)
        // The simulator does not always show the menu when the long press lifts; a tap on the
        // selection shows it.
        let copy = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'Copy'")).firstMatch
        if !copy.waitForExistence(timeout: 4) { word.tap() }
        XCTAssertTrue(copy.waitForExistence(timeout: 5), app.debugDescription)
        let search = items.firstMatch
        // The menu pages its items: look on the next pages too. Its arrow beside the items is
        // "Next Page" on iOS 27 and "Forward" on iOS 26 (the runner's simulator, 30 December 2026).
        let row = copy.frame
        let arrows = app.buttons.matching(NSPredicate(format: "label == 'Next Page' OR label == 'Forward'"))
        for _ in 0..<4 where !search.exists {
            guard let next = arrows.allElementsBoundByIndex.first(where: { abs($0.frame.midY - row.midY) < row.height }) else { break }
            next.tap()
            _ = search.waitForExistence(timeout: 1)
        }
        XCTAssertTrue(search.waitForExistence(timeout: 2), app.debugDescription)
        search.tap()
        // The search opens in a new tab in front: the page with the word leaves the screen.
        let gone = expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: word)
        wait(for: [gone], timeout: 15)
    }

    func testLinkGetsOurMenu() throws {
        let app = launch()
        let link = app.webViews.links["Next page"]
        XCTAssertTrue(link.waitForExistence(timeout: 30))
        link.press(forDuration: 1.5)
        // The menu waits for the page's touch record (PageActions.touched); with the simulator
        // busy it can miss the press, as the text menu above can. A second, longer press shows it.
        let open = app.buttons["Open in new tab"]
        if !open.waitForExistence(timeout: 5) { link.press(forDuration: 3) }
        XCTAssertTrue(open.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(app.buttons["Copy link text"].exists)
    }
}
