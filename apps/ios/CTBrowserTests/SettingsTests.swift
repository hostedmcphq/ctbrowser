import UIKit
import XCTest
@testable import CTBrowser

/// Settings (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.1): stored by the core, applied by the app.
@MainActor
final class SettingsTests: XCTestCase {
    private var saved: [String: Any] = [:]

    override func setUp() async throws {
        try TestCore.start()
        saved = AppSettings.all
        DefaultBrowser.override = true
    }

    override func tearDown() async throws {
        DefaultBrowser.override = nil
        for key in ["suggestions", "theme", "desktop_mode_default", "homepage", "restore_tabs", "search_engine", "secure_dns"] {
            if let value = saved[key] { AppSettings.set(key, value) }
        }
    }

    private func screen() -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    func testValueRoundTripThroughCore() {
        let before = AppSettings.bool("suggestions")
        XCTAssertTrue(AppSettings.set("suggestions", !before))
        XCTAssertEqual(AppSettings.bool("suggestions"), !before)
        XCTAssertEqual(AppSettings.string("search_engine"), saved["search_engine"] as? String, "other values kept")
    }

    /// The first screen lists the groups only (docs/decisions/2026-12-07-settings-kategori.md).
    func testGroupsFirst() {
        let (vc, _) = screen()
        let settings = SettingsScreen(host: vc)
        settings.loadViewIfNeeded()
        XCTAssertEqual(settings.titles, [
            L("ad_blocking"), L("data_saver"), L("profiles"), L("search"), L("privacy_and_security"), L("appearance"),
            L("tabs_and_browsing"), L("downloads"), L("accessibility"), L("backup_and_restore"), L("about_ctbrowser"),
        ])
        XCTAssertEqual(settings.tile(L("privacy_and_security"))?.subtitle, L("settings_privacy_summary"))
    }

    /// Each group on its own screen, rows in Android's order.
    func testEachGroupsRows() {
        AppSettings.set("secure_dns", "off")  // on by default, with a row more
        let (vc, _) = screen()
        func rows(_ group: String) -> [String] {
            let s = SettingsScreen(host: vc, group: group)
            s.loadViewIfNeeded()
            return s.titles
        }
        XCTAssertEqual(rows("search"), [L("search_engine"), L("search_suggestions"), L("trending_searches"), L("search_keywords_note")])
        XCTAssertEqual(rows("privacy"), [
            L("clear_browsing_data"), L("clear_data_on_exit"), L("site_settings"), L("always_use_secure_connections"), L("secure_dns"),
            L("send_do_not_track"), L("ask_sites_not_to_sell_my_data"), L("block_webrtc"), L("lock_incognito_tabs"),
        ])
        XCTAssertEqual(rows("appearance"), [L("theme"), L("language"), L("address_bar"), L("hide_toolbar_when_scrolling"), L("toolbar_button")])
        XCTAssertEqual(rows("tabs"), [L("homepage"), L("reopen_tabs_on_start"), L("tabs_kept_in_memory"), L("desktop_site_by_default")])
        XCTAssertEqual(rows("downloads"), [L("downloads"), L("ask_before_downloading"), L("large_files_wait_for_wi_fi")])
        XCTAssertEqual(rows("accessibility"), [L("text_size"), L("force_enable_zoom"), L("haptic_feedback")])
    }

    func testAGroupRowOpensItsScreen() throws {
        let (vc, nav) = screen()
        vc.show(.settings)
        let settings = try XCTUnwrap(nav.topViewController as? SettingsScreen)
        settings.loadViewIfNeeded()
        settings.tile(L("privacy_and_security"))?.onTap?()
        let group = try XCTUnwrap(nav.topViewController as? SettingsScreen)
        XCTAssertEqual(group.title, L("privacy_and_security"))
        group.loadViewIfNeeded()
        XCTAssertNotNil(group.tile(L("send_do_not_track")))
    }

    func testMenuOpensSettings() throws {
        let (vc, nav) = screen()
        let menus = vc.menuElements()
        // Settings beside Share in the icon row, in reach without scrolling (owner, 28 December 2026).
        let row = try XCTUnwrap(menus.first as? UIMenu)
        XCTAssertEqual(row.children.suffix(2).map(\.title), [L("share"), L("settings")])
        let titles = menus.flatMap { ($0 as? UIMenu)?.children ?? [$0] }.map(\.title)
        XCTAssertEqual(titles.filter { $0 == L("settings") }.count, 1, "once")
        vc.show(.settings)
        XCTAssertTrue(nav.topViewController is SettingsScreen)
    }

    func testThemeOnWindow() {
        let window = UIWindow()
        AppSettings.set("theme", "dark")
        AppSettings.applyTheme(to: window)
        XCTAssertEqual(window.overrideUserInterfaceStyle, .dark)
        AppSettings.set("theme", "system")
        AppSettings.applyTheme(to: window)
        XCTAssertEqual(window.overrideUserInterfaceStyle, .unspecified)
    }

    func testDesktopSiteByDefault() {
        AppSettings.set("desktop_mode_default", true)
        let browser = Browser(liveLimit: 3)
        XCTAssertTrue(browser.newTab(incognito: false).desktop)
        AppSettings.set("desktop_mode_default", false)
        XCTAssertFalse(browser.newTab(incognito: false).desktop)
    }

    func testHomeOpensHomepage() {
        AppSettings.set("homepage", "https://home.example/")
        let (vc, _) = screen()
        let tab = vc.browser.newTab(url: "https://other.example/", incognito: false)
        vc.goHome()
        XCTAssertEqual(tab.url, "https://home.example/")
        AppSettings.set("homepage", "")
        vc.goHome()
        XCTAssertTrue(tab.showsNewTabPage)
    }

    func testReopenTabsOffStartsFresh() {
        let (first, _) = screen()
        first.browser.newTab(url: "https://kept.example/", incognito: false)
        first.saveSession()
        AppSettings.set("restore_tabs", false)
        let second = BrowserViewController(autoUpdate: false, restoreSession: true)
        second.loadViewIfNeeded()
        XCTAssertFalse(second.browser.store.tabs.contains { $0.url == "https://kept.example/" })
    }

    func testChoiceSheetPicks() {
        var picked: String?
        let sheet = ChoiceSheet(title: L("theme"), options: [("system", L("same_as_device")), ("dark", L("dark"))],
                                selected: "system") { picked = $0 }
        sheet.loadViewIfNeeded()
        sheet.pick("dark")
        XCTAssertEqual(picked, "dark")
    }
}
