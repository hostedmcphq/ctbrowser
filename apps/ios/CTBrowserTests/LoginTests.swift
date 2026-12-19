import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// HTTP login (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.8).
@MainActor
final class LoginTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private var window: UIWindow?

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/secret": .basicAuth(user: "u", password: "p", body: "<title>Secret</title>secret"),
            "/page.html": .text("<title>Page</title>page", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
        URLCredentialStorage.shared.allCredentials.forEach { space, creds in
            creds.values.forEach { URLCredentialStorage.shared.remove($0, for: space) }
        }
    }

    override func tearDown() async throws {
        window?.isHidden = true
        window = nil
        server.stop()
    }

    private func screen() throws -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        self.window = window
        return vc
    }

    private var sheet: Sheet? {
        window?.rootViewController?.presentedViewController as? Sheet
    }

    private func body(_ tab: Tab) async -> String? {
        try? await tab.web?.evaluateJavaScript("document.body ? document.body.textContent : ''") as? String
    }

    func testLoginSheetThenPage() async throws {
        let vc = try screen()
        vc.browser.open(base + "/secret")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { self.sheet?.title == L("sign_in") && self.sheet?.isBeingPresented == false }
        XCTAssertEqual(sheet?.messages, [L("x_asks_you_to_sign_in", "localhost"), L("sign_in_not_private")])
        XCTAssertEqual(sheet?.fields.count, 2)
        XCTAssertEqual(sheet?.fields.last?.isSecureTextEntry, true)
        sheet?.fields.first?.text = "u"
        sheet?.fields.last?.text = "p"
        sheet?.press(L("sign_in"))
        try await waitUntil(15) { tab.web?.title == "Secret" }
    }

    func testCancelShows401() async throws {
        let vc = try screen()
        vc.browser.open(base + "/secret")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { self.sheet?.isBeingPresented == false }
        sheet?.press(L("cancel"))
        try await waitUntil(15) { tab.web?.isLoading == false && tab.web?.title == "Denied" }
        let text = await body(tab)
        XCTAssertEqual(text, "denied")
        try await waitUntil(5) { self.sheet == nil }
    }

    /// Review focus 5: a tab behind the active one never puts up a sign-in sheet.
    func testBackgroundChallengeCancelled() async throws {
        let vc = try screen()
        let tab = vc.browser.newTab(url: base + "/secret", incognito: false, activate: false)
        try await waitUntil(15) { tab.web?.isLoading == false && tab.web?.title == "Denied" }
        XCTAssertNil(sheet)
        let text = await body(tab)
        XCTAssertEqual(text, "denied")
    }
}
