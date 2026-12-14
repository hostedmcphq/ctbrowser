import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Find in page and Print (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.3, §3.4).
@MainActor
final class FindPrintTests: XCTestCase {
    private var server: LocalServer!
    private var window: UIWindow?

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: ["/page.html": .text("<title>Page</title>one two one", type: "text/html")])
    }

    override func tearDown() async throws {
        window?.isHidden = true
        window = nil
        server.stop()
    }

    private func shownPage() async throws -> (BrowserViewController, Tab) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        // In the app's scene: the find bar needs a window that can take the keyboard focus.
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        self.window = window
        vc.browser.open("http://localhost:\(server.port)/page.html")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.title == "Page" }
        return (vc, tab)
    }

    func testFindEnabledAndShown() async throws {
        let (vc, tab) = try await shownPage()
        let web = try XCTUnwrap(tab.web)
        XCTAssertTrue(web.isFindInteractionEnabled)
        vc.findInPage()
        try await waitUntil(5) { web.findInteraction?.isFindNavigatorVisible == true }
    }

    func testPrintController() async throws {
        let (vc, tab) = try await shownPage()
        let print = try XCTUnwrap(vc.printController(for: tab))
        XCTAssertEqual(print.printInfo?.jobName, "Page")
        XCTAssertEqual(print.printInfo?.outputType, .general)
        XCTAssertTrue(print.printFormatter is UIViewPrintFormatter)
    }

    func testMenuDisablesFindAndPrintWithoutPage() {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let items = vc.menuElements().compactMap { $0 as? UIMenu }.flatMap(\.children).compactMap { $0 as? UIAction }
        for title in [L("find_in_page"), L("print")] {
            XCTAssertEqual(items.first { $0.title == title }?.attributes.contains(.disabled), true, title)
        }
    }
}
