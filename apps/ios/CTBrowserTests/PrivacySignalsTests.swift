import WebKit
import XCTest
@testable import CTBrowser

/// Global Privacy Control and Block WebRTC (docs/decisions/2026-12-07-setelan-via.md §5.4).
@MainActor
final class PrivacySignalsTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""
    private var saved: [String: Any] = [:]

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        saved = AppSettings.all
        server = try LocalServer(routes: [
            "/page.html": .text(#"<title>P</title><iframe id="f" src="/frame.html"></iframe>"#, type: "text/html"),
            "/frame.html": .text("<title>F</title>frame", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        for key in ["gpc", "block_webrtc"] { if let v = saved[key] { AppSettings.set(key, v) } }
        server.stop()
    }

    private func page() async throws -> WKWebView {
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, base + "/page.html")
        let web = try XCTUnwrap(tab.web)
        try await waitUntil { self.server.requested.contains("/frame.html") }
        try await Task.sleep(for: .milliseconds(300))
        return web
    }

    private func js(_ web: WKWebView, _ script: String) async throws -> Any? {
        try await web.callAsyncJavaScript(script, contentWorld: .page)
    }

    private func gpcHeader(_ path: String) -> Bool {
        server.requestHeads.first { $0.hasPrefix("GET \(path)") }?.contains("\r\nSec-GPC: 1") ?? false
    }

    func testGpcIsSentAndSeenInEveryFrame() async throws {
        AppSettings.set("gpc", true)
        let web = try await page()
        XCTAssertTrue(gpcHeader("/page.html"), "the load the browser starts carries Sec-GPC")
        let top = try await js(web, "return navigator.globalPrivacyControl") as? Bool
        let frame = try await js(web, "return document.getElementById('f').contentWindow.navigator.globalPrivacyControl") as? Bool
        XCTAssertEqual(top, true)
        XCTAssertEqual(frame, true)
    }

    func testGpcOffSendsNothing() async throws {
        AppSettings.set("gpc", false)
        let web = try await page()
        XCTAssertFalse(gpcHeader("/page.html"))
        let top = try await js(web, "return navigator.globalPrivacyControl === true")
        XCTAssertEqual(top as? Bool, false)
    }

    func testBlockWebrtcRemovesItAlsoFromFramesThePageMakes() async throws {
        AppSettings.set("block_webrtc", true)
        let web = try await page()
        let kinds = try await js(web, """
            const made = document.createElement('iframe');
            document.body.appendChild(made);
            document.body.insertAdjacentHTML('beforeend', '<iframe></iframe>');
            const html = window.frames[window.frames.length - 1];
            return [typeof RTCPeerConnection, typeof webkitRTCPeerConnection, typeof RTCDataChannel,
                    typeof document.getElementById('f').contentWindow.RTCPeerConnection,
                    typeof made.contentWindow.RTCPeerConnection, typeof html.RTCPeerConnection].join(',')
            """) as? String
        XCTAssertEqual(kinds, Array(repeating: "undefined", count: 6).joined(separator: ","))
        let media = try await js(web, "return typeof navigator.mediaDevices") as? String
        XCTAssertEqual(media, "object", "camera and microphone stay as they were")
    }

    func testWebrtcStaysWhenOff() async throws {
        AppSettings.set("block_webrtc", false)
        let web = try await page()
        let kind = try await js(web, "return typeof RTCPeerConnection") as? String
        XCTAssertEqual(kind, "function")
    }

    func testSettingsRowsFollowDoNotTrack() throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false, welcome: false)
        vc.loadViewIfNeeded()
        let screen = SettingsScreen(host: vc, group: "privacy")
        screen.loadViewIfNeeded()
        let titles = screen.titles
        let dnt = try XCTUnwrap(titles.firstIndex(of: L("send_do_not_track")))
        XCTAssertEqual(Array(titles[dnt + 1...dnt + 2]), [L("ask_sites_not_to_sell_my_data"), L("block_webrtc")])
        XCTAssertEqual(screen.tile(L("block_webrtc"))?.subtitle, L("block_webrtc_explained"))
    }
}
