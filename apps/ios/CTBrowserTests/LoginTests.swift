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

    private var alert: UIAlertController? {
        window?.rootViewController?.presentedViewController as? UIAlertController
    }

    private func body(_ tab: Tab) async -> String? {
        try? await tab.web?.evaluateJavaScript("document.body ? document.body.textContent : ''") as? String
    }

    func testLoginSheetThenPage() async throws {
        let vc = try screen()
        vc.browser.open(base + "/secret")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { self.alert?.title == L("sign_in") && self.alert?.isBeingPresented == false }
        XCTAssertTrue(alert?.message?.contains(L("x_asks_you_to_sign_in", "localhost")) == true)
        XCTAssertTrue(alert?.message?.contains(L("sign_in_not_private")) == true)
        XCTAssertEqual(alert?.textFields?.count, 2)
        XCTAssertEqual(alert?.textFields?.last?.isSecureTextEntry, true)
        vc.answerLogin(user: "u", password: "p")
        try await waitUntil(15) { tab.web?.title == "Secret" }
    }

    func testCancelShows401() async throws {
        let vc = try screen()
        vc.browser.open(base + "/secret")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(15) { self.alert != nil && self.alert?.isBeingPresented == false }
        vc.cancelLogin()
        try await waitUntil(15) { tab.web?.isLoading == false && tab.web?.title == "Denied" }
        let text = await body(tab)
        XCTAssertEqual(text, "denied")
        try await waitUntil(5) { self.alert == nil }
    }

    /// Review focus 5: a tab behind the active one never puts up a sign-in sheet.
    func testBackgroundChallengeCancelled() async throws {
        let vc = try screen()
        let tab = vc.browser.newTab(url: base + "/secret", incognito: false, activate: false)
        try await waitUntil(15) { tab.web?.isLoading == false && tab.web?.title == "Denied" }
        XCTAssertNil(alert)
        let text = await body(tab)
        XCTAssertEqual(text, "denied")
    }
}
