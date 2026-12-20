import UIKit
import XCTest
@testable import CTBrowser

/// Quick actions on the app icon and the search widget
/// (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.11).
@MainActor
final class QuickActionTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
    }

    func testItemsFollowSupport() {
        let all = QuickActions.items(qr: true, voice: true)
        XCTAssertEqual(all.map(\.localizedTitle), [L("new_tab"), L("new_incognito_tab"), L("scan_qr_code"), L("search_by_voice")])
        XCTAssertEqual(QuickActions.items(qr: false, voice: true).map(\.localizedTitle),
                       [L("new_tab"), L("new_incognito_tab"), L("search_by_voice")])
        XCTAssertEqual(QuickActions.items(qr: true, voice: false).map(\.localizedTitle),
                       [L("new_tab"), L("new_incognito_tab"), L("scan_qr_code")])
        XCTAssertEqual(QuickActions.items(qr: false, voice: false).count, 2)
        XCTAssertTrue(all.allSatisfy { $0.icon != nil })
    }

    func testShortcutTypesMapToLinks() {
        XCTAssertEqual(QuickActions.items(qr: true, voice: true).map(AppLink.from(shortcut:)), [.newTab, .incognito, .qr, .voice])
        XCTAssertNil(AppLink.from(shortcut: UIApplicationShortcutItem(type: "com.ctbrowser.unknown", localizedTitle: "x")))
        XCTAssertNil(AppLink.from(shortcut: UIApplicationShortcutItem(type: "other.app.new-tab", localizedTitle: "x")))

        // The screen keeps the menu in step with the mic.
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let source = FakeSpeech()
        source.isAvailable = false
        vc.voiceSource = source
        XCTAssertFalse(UIApplication.shared.shortcutItems?.contains { $0.localizedTitle == L("search_by_voice") } ?? true)
        source.isAvailable = true
        vc.voiceSource = source
        XCTAssertTrue(UIApplication.shared.shortcutItems?.contains { $0.localizedTitle == L("search_by_voice") } ?? false)
    }

    func testVoiceLinkWithoutMicOpensSearch() {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        let source = FakeSpeech()
        source.isAvailable = false
        vc.voiceSource = source
        let count = vc.browser.store.tabs.count
        let page = vc.browser.newTab(url: "https://a.example/", incognito: false)
        page.showsNewTabPage = false
        vc.handle(.voice)
        XCTAssertEqual(vc.browser.store.tabs.count, count + 2)
        XCTAssertTrue(vc.topBar.isEditing, "a new tab with the keyboard, not a snack")
        XCTAssertNil(vc.snackText)
    }

    func testWidgetIsEmbedded() throws {
        let plugins = try XCTUnwrap(Bundle.main.builtInPlugInsURL)
        let widget = plugins.appending(path: "CTBrowserWidget.appex")
        let bundle = try XCTUnwrap(Bundle(url: widget), "\(widget.path) missing")
        let ext = try XCTUnwrap(bundle.object(forInfoDictionaryKey: "NSExtension") as? [String: Any])
        XCTAssertEqual(ext["NSExtensionPointIdentifier"] as? String, "com.apple.widgetkit-extension")
        XCTAssertEqual(bundle.bundleIdentifier, (Bundle.main.bundleIdentifier ?? "") + ".widget")
        // Its own words, in both languages.
        let id = try XCTUnwrap(bundle.path(forResource: "id", ofType: "lproj").flatMap(Bundle.init(path:)))
        XCTAssertEqual(id.localizedString(forKey: "search", value: nil, table: nil), Words.table("id")["search"])
        XCTAssertNotEqual(id.localizedString(forKey: "search", value: nil, table: nil), "search")
        XCTAssertEqual(bundle.localizedString(forKey: "search_widget", value: nil, table: nil), "CTBrowser search")
        // Its font has each letter of them that the app's font has.
        func letters(_ url: URL?) throws -> CharacterSet {
            let provider = try XCTUnwrap(url.flatMap { CGDataProvider(url: $0 as CFURL) })
            return CTFontCopyCharacterSet(CTFontCreateWithGraphicsFont(try XCTUnwrap(CGFont(provider)), 16, nil, nil)) as CharacterSet
        }
        let app = try letters(Bundle.main.url(forResource: "atkinson_regular", withExtension: "ttf"))
        let own = try letters(bundle.url(forResource: "atkinson_widget", withExtension: "ttf"))
        for language in ["en", "id", "es-419", "pt-BR", "de", "fr", "tr", "vi"] {
            let words = Words.table(language)
            for key in ["search", "search_or_type_a_web_address"] {
                for c in try XCTUnwrap(words[key]).unicodeScalars where app.contains(c) {
                    XCTAssertTrue(own.contains(c), "\(language) \(key): \(c)")
                }
            }
        }
    }
}
