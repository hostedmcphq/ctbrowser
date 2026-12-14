import UIKit
import XCTest
@testable import CTBrowser

/// Paste and go, and QR codes (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.6, §3.8).
@MainActor
final class PasteQrTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: ["/p.html": .text("<title>P</title>p", type: "text/html")])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        QrScanner.override = nil
        UIPasteboard.general.items = []
        server.stop()
    }

    private func screen() -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        vc.browser.newTab(url: "", incognito: false)
        return vc
    }

    private func isPaste(_ row: SuggestionsView.Row?) -> Bool {
        if case .paste = row { true } else { false }
    }

    func testPasteRowOnlyWithUrl() {
        let view = SuggestionsView()
        UIPasteboard.general.url = URL(string: "https://copied.example/")
        view.update(text: "", page: nil, incognito: false)
        XCTAssertTrue(isPaste(view.rows.first))
        XCTAssertNotNil(view.pasteControl, "the system paste button reads the clipboard without asking")
        view.update(text: "kom", page: nil, incognito: false)
        XCTAssertFalse(view.rows.contains(where: isPaste), "only while the field is empty")
        UIPasteboard.general.string = "just words"
        view.update(text: "", page: nil, incognito: false)
        XCTAssertFalse(view.rows.contains(where: isPaste))
    }

    func testPasteSubmits() async throws {
        let vc = screen()
        let tab = try XCTUnwrap(vc.browser.active)
        vc.suggestions.paste(itemProviders: [NSItemProvider(object: URL(string: base + "/p.html")! as NSURL)])
        try await waitUntil(15) { tab.web?.url?.absoluteString == self.base + "/p.html" && tab.web?.isLoading == false }
        XCTAssertFalse(vc.topBar.isEditing)
    }

    func testQrButtonHiddenWhenUnsupported() {
        let vc = screen()
        QrScanner.override = false
        vc.topBar.beginEditing(text: "")
        XCTAssertTrue(vc.topBar.qrButton.isHidden)
        vc.topBar.endEditing()
        QrScanner.override = true
        vc.topBar.beginEditing(text: "")
        XCTAssertFalse(vc.topBar.qrButton.isHidden)
        XCTAssertEqual(vc.topBar.qrButton.accessibilityLabel, L("scan_qr_code"))
        vc.topBar.field.text = "a"
        vc.topBar.field.sendActions(for: .editingChanged)
        XCTAssertTrue(vc.topBar.qrButton.isHidden, "only while the field is empty")
        vc.topBar.endEditing()
        XCTAssertTrue(vc.topBar.qrButton.isHidden)
    }

    func testHandleScan() async throws {
        let vc = screen()
        let tab = try XCTUnwrap(vc.browser.active)
        vc.handleScan("  " + base + "/p.html\n")
        try await waitUntil(15) { tab.web?.url?.absoluteString == self.base + "/p.html" }
        let search = try XCTUnwrap(Browser.classify("ctbrowser qr"))
        vc.handleScan("ctbrowser qr")
        try await waitUntil(15) { tab.web?.url?.host() == search.host() }
        XCTAssertTrue(tab.url.contains("ctbrowser%20qr") || tab.url.contains("ctbrowser+qr"), tab.url)
        vc.handleScan("javascript:alert(1)")
        try await waitUntil(15) { tab.url.hasPrefix(search.scheme! + "://" + search.host()!) && tab.url.contains("alert") }
        XCTAssertFalse(tab.url.lowercased().hasPrefix("javascript:"), "never run, only searched")
    }
}
