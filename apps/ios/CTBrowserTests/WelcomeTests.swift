import UIKit
import XCTest
@testable import CTBrowser

/// The first-run screen and Settings › Language
/// (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.13, §3.14).
@MainActor
final class WelcomeTests: XCTestCase {
    private var window: UIWindow?
    private var saved: [String: Any] = [:]

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        saved = AppSettings.all
        AppSettings.set("search_engine", "duckduckgo")
        AppSettings.set("address_bar_bottom", false)
        DefaultBrowser.override = true  // the default browser prompt only where a test asks for it
        // Other suites may leave Maximum on: start from the default level.
        _ = try CtCore.call("filters.setPreset", ["preset": "Standar"])
    }

    override func tearDown() async throws {
        window?.rootViewController?.dismiss(animated: false)
        window?.isHidden = true
        window = nil
        ExternalApps.opener = nil
        DefaultBrowser.override = nil
        for key in ["onboarding_done", "search_engine"] {
            if let value = saved[key] { AppSettings.set(key, value) }
        }
        AppSettings.set("address_bar_bottom", saved["address_bar_bottom"] as? Bool ?? false)
        _ = try? CtCore.call("filters.setPreset", ["preset": "Standar"])
    }

    /// Each search engine has its own mark, inside its grid, and its tile is drawn.
    func testEverySearchEngineHasItsMark() throws {
        XCTAssertEqual(Set(EngineMark.layers.keys), Set(searchEngines.map(\.0)))
        for (engine, layers) in EngineMark.layers {
            let all = CGMutablePath()
            for (_, d) in layers { all.addPath(EngineMark.path(d)) }
            let box = all.boundingBoxOfPath
            XCTAssertTrue(CGRect(x: -1, y: -1, width: 514, height: 514).contains(box), "\(engine) \(box)")
            XCTAssertGreaterThan(max(box.width, box.height), 480, engine)
            XCTAssertEqual(EngineMark.tile(engine, side: 40).size, CGSize(width: 40, height: 40))
        }
        // A relative path: each step from the point before it, z back to the start.
        XCTAssertEqual(EngineMark.path("m10 20l5-5-5-5zm1 1c1 2 3 4 5 6").boundingBoxOfPath, CGRect(x: 10, y: 10, width: 6, height: 17))
    }

    private func screen(welcome: Bool) throws -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false, welcome: welcome)
        let nav = AppNavigationController(rootViewController: vc)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = nav
        window.makeKeyAndVisible()
        self.window = window
        return (vc, nav)
    }

    func testShownOnlyBeforeOnboardingDone() async throws {
        AppSettings.set("onboarding_done", false)
        XCTAssertFalse(BrowserViewController(autoUpdate: false, restoreSession: false).showsWelcome, "never in tests unless asked")
        let (vc, nav) = try screen(welcome: true)
        try await waitUntil(5) { nav.presentedViewController is WelcomeScreen }
        let welcome = try XCTUnwrap(nav.presentedViewController as? WelcomeScreen)
        XCTAssertTrue(welcome.isModalInPresentation, "a tap outside does not close it")
        XCTAssertEqual(welcome.modalPresentationStyle, .fullScreen)
        XCTAssertTrue(vc.holdsLinks)
        nav.dismiss(animated: false)
        window?.isHidden = true

        AppSettings.set("onboarding_done", true)
        let (again, againNav) = try screen(welcome: true)
        try await Task.sleep(for: .milliseconds(400))
        XCTAssertNil(againNav.presentedViewController)
        XCTAssertFalse(again.holdsLinks)
    }

    func testDefaultsPreselected() throws {
        let welcome = WelcomeScreen(adblock: nil) {}
        welcome.loadViewIfNeeded()
        XCTAssertEqual(welcome.titleLabel.text, L("pages_without_ads_from_the_first"))
        XCTAssertEqual(welcome.preset, "standar")
        XCTAssertEqual(welcome.engine, "duckduckgo")
        XCTAssertEqual(welcome.presetCards.map(\.isSelected), [true, false])
        XCTAssertEqual(welcome.presetCards.map(\.accessibilityLabel), [
            L("standard") + ". " + L("ads_trackers_cookie_notices_and_app"),
            L("maximum") + ". " + L("also_social_widgets_pop_ups_newsletter"),
        ])
        XCTAssertEqual(welcome.engineChips.map { $0.configuration?.title }, searchEngines.map(\.1))
        XCTAssertEqual(welcome.engineChips.map(\.isSelected), [true, false, false, false, false, false])
        XCTAssertTrue(welcome.startButton.isEnabled)
        XCTAssertEqual(welcome.startButton.configuration?.title, L("start_browsing"))

        // The intro's look (owner, 7 December 2026: "more modern, not just buttons"): the mark
        // beside the wordmark, what the chosen level blocks under the two ways, engines as tiles.
        XCTAssertNotNil(firstView(in: welcome.view) { $0 is BrandMarkView })
        XCTAssertEqual(welcome.levelNote.text, L("ads_trackers_cookie_notices_and_app"))
        XCTAssertTrue(welcome.engineChips.allSatisfy { $0.configuration?.image != nil }, "each engine shows its tile")
        XCTAssertTrue((welcome.presetCards + welcome.engineChips).allSatisfy { Haptics.kind(for: $0) == .select }, "a choice ticks")
        XCTAssertEqual(Haptics.kind(for: welcome.startButton), .confirm, "Start browsing is the main action")
        XCTAssertIdentical(welcome.startButton.superview, welcome.view, "Start browsing stays on screen, outside the scrolling choices")

        welcome.presetCards[1].sendActions(for: .touchUpInside)
        welcome.engineChips[2].sendActions(for: .touchUpInside)
        XCTAssertEqual(welcome.preset, "maksimal")
        XCTAssertEqual(welcome.engine, "bing")
        XCTAssertEqual(welcome.presetCards.map(\.isSelected), [false, true])
        XCTAssertEqual(welcome.engineChips.map(\.isSelected), [false, false, true, false, false, false])
        XCTAssertEqual(welcome.levelNote.text, L("also_social_widgets_pop_ups_newsletter"))
    }

    /// The intro asks where the address bar goes (owner, 28 December 2026, after a review asked
    /// for it at the bottom: the setting was there, under Settings › Appearance, but nobody found it).
    func testAsksWhereTheAddressBarGoes() throws {
        let welcome = WelcomeScreen(adblock: nil) {}
        welcome.loadViewIfNeeded()
        XCTAssertNotNil(firstView(in: welcome.view) { ($0 as? UILabel)?.text == L("address_bar") }, "the heading")
        XCTAssertFalse(welcome.barAtBottom, "top is the default")
        XCTAssertEqual(welcome.barCards.map(\.accessibilityLabel), [L("top"), L("bottom_within_thumb_reach")])
        XCTAssertEqual(welcome.barCards.map(\.isSelected), [true, false])
        XCTAssertTrue(welcome.barCards.allSatisfy { Haptics.kind(for: $0) == .select }, "a choice ticks")
        // Each way is a small phone with the bar drawn where it goes (owner, 28 December 2026:
        // "so people know what it is").
        XCTAssertEqual(welcome.barCards.map { (firstView(in: $0) { $0 is UILabel } as? UILabel)?.text }, [L("top"), L("bottom")])
        for (card, onTop) in zip(welcome.barCards, [true, false]) {
            let picture = try XCTUnwrap((firstView(in: card) { $0 is UIImageView } as? UIImageView)?.image)
            XCTAssertEqual(picture.size, WelcomeScreen.phoneSize)
            let accent = Theme.color(.accent).resolvedColor(with: welcome.traitCollection)
            XCTAssertEqual(color(in: picture, x: 9, y: 13) == accent.rgb, onTop, "\(onTop ? "Top" : "Bottom"): the bar at the top")
            XCTAssertEqual(color(in: picture, x: 9, y: picture.size.height - 13) == accent.rgb, !onTop, "\(onTop ? "Top" : "Bottom"): the bar at the bottom")
        }
        welcome.barCards[1].sendActions(for: .touchUpInside)
        XCTAssertTrue(welcome.barAtBottom)
        XCTAssertEqual(welcome.barCards.map(\.isSelected), [false, true])
        XCTAssertEqual(welcome.presetCards.map(\.isSelected), [true, false], "the level is a choice of its own")
    }

    /// The colour at a point of `image`, in points, as 0–255 red, green, blue.
    private func color(in image: UIImage, x: CGFloat, y: CGFloat) -> [Int] {
        let scale = image.scale
        var pixel = [UInt8](repeating: 0, count: 4)
        let context = CGContext(data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.translateBy(x: -x * scale, y: -(image.size.height - y) * scale)
        context.draw(image.cgImage!, in: CGRect(x: 0, y: 0, width: image.size.width * scale, height: image.size.height * scale))
        return [Int(pixel[0]), Int(pixel[1]), Int(pixel[2])]
    }

    private func firstView(in view: UIView, where match: (UIView) -> Bool) -> UIView? {
        if match(view) { return view }
        for sub in view.subviews { if let hit = firstView(in: sub, where: match) { return hit } }
        return nil
    }

    /// iOS has no dialog for the default browser: after Start browsing a prompt opens CTBrowser's
    /// page in Settings, where Default Browser App is chosen (owner, 19 December 2026).
    func testStartBrowsingOffersDefaultBrowser() async throws {
        DefaultBrowser.override = false
        AppSettings.set("onboarding_done", false)
        let (vc, nav) = try screen(welcome: true)
        try await waitUntil(5) { nav.presentedViewController is WelcomeScreen }
        let welcome = try XCTUnwrap(nav.presentedViewController as? WelcomeScreen)
        welcome.startButton.sendActions(for: .touchUpInside)
        try await waitUntil(10) { (nav.presentedViewController as? Sheet)?.isBeingPresented == false }
        let sheet = try XCTUnwrap(nav.presentedViewController as? Sheet)
        XCTAssertEqual(sheet.title, L("make_ctbrowser_your_default"))
        XCTAssertEqual(sheet.messages, [L("links_from_other_apps_open_here")])
        XCTAssertEqual(sheet.choices, [L("not_now"), L("open_settings")])

        var opened: [URL] = []
        ExternalApps.opener = { opened.append($0); return true }
        sheet.press(L("open_settings"))
        try await waitUntil(5) { !opened.isEmpty }
        XCTAssertEqual(opened, [URL(string: UIApplication.openSettingsURLString)!])
    }

    func testStartBrowsingSavesChoices() async throws {
        AppSettings.set("onboarding_done", false)
        let (vc, nav) = try screen(welcome: true)
        try await waitUntil(5) { nav.presentedViewController is WelcomeScreen }
        let welcome = try XCTUnwrap(nav.presentedViewController as? WelcomeScreen)
        // A link that came with the first start waits for the screen.
        let url = try XCTUnwrap(URL(string: "http://localhost:1/first"))
        vc.handle(.open(url))
        XCTAssertEqual(vc.heldLinks, [.open(url)])

        welcome.presetCards[1].sendActions(for: .touchUpInside)
        welcome.engineChips[3].sendActions(for: .touchUpInside)
        welcome.barCards[1].sendActions(for: .touchUpInside)
        welcome.startButton.sendActions(for: .touchUpInside)
        XCTAssertFalse(welcome.startButton.isEnabled)
        XCTAssertEqual(welcome.startButton.configuration?.title, L("saving"))
        try await waitUntil(10) { nav.presentedViewController == nil }
        XCTAssertTrue(AppSettings.bool("onboarding_done"))
        XCTAssertEqual(AppSettings.string("search_engine"), "startpage")
        XCTAssertEqual(AppSettings.string("filter_preset"), "maksimal")
        XCTAssertTrue(AppSettings.bool("address_bar_bottom"))
        XCTAssertFalse(vc.holdsLinks)
        XCTAssertTrue(vc.heldLinks.isEmpty)
        XCTAssertEqual(vc.browser.active?.url, url.absoluteString)
    }

    func testLanguageRowShowsAppLanguage() throws {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        let settings = SettingsScreen(host: vc, group: "appearance")
        settings.loadViewIfNeeded()
        let row = try XCTUnwrap(settings.tile(L("language")))
        XCTAssertEqual(row.value, "English")
        XCTAssertEqual(appLanguageName("id"), "Bahasa Indonesia")
        XCTAssertEqual(appLanguageName("en"), "English")
        var opened: [URL] = []
        ExternalApps.opener = { opened.append($0); return true }
        row.onTap?()
        let deadline = Date().addingTimeInterval(5)
        while opened.isEmpty, Date() < deadline { RunLoop.main.run(until: Date().addingTimeInterval(0.05)) }
        XCTAssertEqual(opened, [URL(string: UIApplication.openSettingsURLString)!])
    }
}

private extension UIColor {
    /// 0–255 red, green, blue.
    var rgb: [Int] {
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        getRed(&r, green: &g, blue: &b, alpha: &a)
        return [r, g, b].map { Int(($0 * 255).rounded()) }
    }
}
