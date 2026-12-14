import UIKit
import XCTest
@testable import CTBrowser

/// A recognizer that says what the test tells it to.
@MainActor
final class FakeSpeech: SpeechSource {
    var isAvailable = true
    var allowed = true
    var failStart = false
    private(set) var started = 0
    private(set) var stopped = 0
    private(set) var partial: (@MainActor @Sendable (String, Bool) -> Void)?

    func authorize() async -> Bool {
        isAvailable = allowed
        return allowed
    }

    func start(_ partial: @escaping @MainActor @Sendable (String, Bool) -> Void) throws {
        if failStart { throw CocoaError(.featureUnsupported) }
        started += 1
        self.partial = partial
    }

    func stop() { stopped += 1 }
}

/// Search by voice (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.7).
@MainActor
final class VoiceSearchTests: XCTestCase {
    private var window: UIWindow?

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
    }

    override func tearDown() async throws {
        window?.rootViewController?.dismiss(animated: false)
        window?.isHidden = true
        window = nil
    }

    private func screen(_ source: FakeSpeech) throws -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        self.window = window
        vc.loadViewIfNeeded()
        vc.voiceSource = source
        vc.browser.newTab(url: "", incognito: false)
        return vc
    }

    func testUnavailableHidesMic() async throws {
        let source = FakeSpeech()
        source.isAvailable = false
        let vc = try screen(source)
        XCTAssertFalse(vc.voiceAvailable)
        vc.topBar.beginEditing(text: "")
        XCTAssertTrue(vc.topBar.micButton.isHidden)
        vc.topBar.endEditing()
        await vc.voiceSearch()
        XCTAssertEqual(vc.snackText, L("voice_search_is_not_available"))

        source.isAvailable = true
        vc.voiceSource = source
        XCTAssertTrue(vc.voiceAvailable)
        vc.topBar.beginEditing(text: "")
        XCTAssertFalse(vc.topBar.micButton.isHidden)
        XCTAssertEqual(vc.topBar.micButton.accessibilityLabel, L("search_by_voice"))
        vc.topBar.endEditing()

        // Permission refused: the mic goes and a snack says where to allow it.
        source.allowed = false
        await vc.voiceSearch()
        XCTAssertEqual(vc.snackText, L("allow_voice_search_ios"))
        XCTAssertFalse(vc.voiceAvailable)
        XCTAssertNil(window?.rootViewController?.presentedViewController)
    }

    func testFinalResultSubmits() throws {
        let source = FakeSpeech()
        let voice = VoiceSearch(source: source)
        var said: String?
        voice.onResult = { said = $0 }
        try voice.start()
        source.partial?("hello", false)
        XCTAssertNil(said)
        source.partial?(" hello world ", true)
        XCTAssertEqual(said, "hello world")
        XCTAssertEqual(source.stopped, 1)
        source.partial?("late", true)
        XCTAssertEqual(said, "hello world", "nothing after the end")
    }

    func testSilenceSubmitsAfterTwoSeconds() async throws {
        XCTAssertEqual(VoiceSearch(source: FakeSpeech()).silence, .seconds(2))
        let source = FakeSpeech()
        let voice = VoiceSearch(source: source)
        voice.silence = .milliseconds(150)
        var said: String?
        voice.onResult = { said = $0 }
        try voice.start()
        source.partial?("kopi", false)
        try await Task.sleep(for: .milliseconds(60))
        source.partial?("kopi susu", false)
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertNil(said, "a new word starts the wait again")
        try await waitUntil(2) { said != nil }
        XCTAssertEqual(said, "kopi susu")
    }

    func testCancelSendsNothing() async throws {
        let source = FakeSpeech()
        let voice = VoiceSearch(source: source)
        voice.silence = .milliseconds(100)
        var said: String?
        var ended = false
        voice.onResult = { said = $0 }
        voice.onEnd = { ended = true }
        try voice.start()
        source.partial?("abc", false)
        voice.cancel()
        try await Task.sleep(for: .milliseconds(300))
        XCTAssertNil(said)
        XCTAssertTrue(ended)
        XCTAssertEqual(source.stopped, 1)
    }

    func testSheetTexts() async throws {
        let source = FakeSpeech()
        let vc = try screen(source)
        let tab = try XCTUnwrap(vc.browser.active)
        await vc.voiceSearch()
        try await waitUntil(5) { source.started == 1 }
        let sheet = try XCTUnwrap(window?.rootViewController?.presentedViewController as? VoiceSheet)
        XCTAssertEqual(sheet.statusLabel.text, L("listening"))
        source.partial?("ctbrowser", false)
        XCTAssertEqual(sheet.heardLabel.text, "ctbrowser")
        source.partial?("ctbrowser voice", true)
        try await waitUntil(5) { self.window?.rootViewController?.presentedViewController == nil }
        XCTAssertTrue(tab.url.contains("voice"), tab.url)

        // Cancel closes and searches nothing.
        let before = tab.url
        await vc.voiceSearch()
        try await waitUntil(5) { source.started == 2 }
        let again = try XCTUnwrap(window?.rootViewController?.presentedViewController as? VoiceSheet)
        again.cancelButton.sendActions(for: .touchUpInside)
        try await waitUntil(5) { self.window?.rootViewController?.presentedViewController == nil }
        XCTAssertEqual(tab.url, before)
        XCTAssertEqual(source.stopped, 2)
    }

    func testUsageDescription() throws {
        let key = "NSSpeechRecognitionUsageDescription"
        let text = "Turns what you say into a search when you search by voice."
        XCTAssertNotNil(Bundle.main.object(forInfoDictionaryKey: key))
        let en = try XCTUnwrap(Bundle.main.path(forResource: "en", ofType: "lproj").flatMap(Bundle.init(path:)))
        XCTAssertEqual(en.localizedString(forKey: key, value: nil, table: "InfoPlist"), text)
        let id = try XCTUnwrap(Bundle.main.path(forResource: "id", ofType: "lproj").flatMap(Bundle.init(path:)))
        XCTAssertNotEqual(id.localizedString(forKey: key, value: nil, table: "InfoPlist"), text)
    }
}
