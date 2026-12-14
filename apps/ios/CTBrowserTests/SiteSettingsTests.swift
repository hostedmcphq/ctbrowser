import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Settings › Site settings (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.3).
@MainActor
final class SiteSettingsTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        server = try LocalServer(routes: [
            "/script.html": .text("<title>static</title><script>document.title='ran'</script>", type: "text/html"),
            // window.open without a tap, once the page has loaded.
            "/opens.html": .text("<title>opener</title><script>setTimeout(()=>window.open('/child.html'),50)</script>",
                                 type: "text/html"),
            "/child.html": .text("<title>child</title>child", type: "text/html"),
        ])
        base = "http://localhost:\(server.port)"
        _ = try? CtCore.call("sites.resetAllSiteSettings")
    }

    override func tearDown() async throws {
        server.stop()
        _ = try? CtCore.call("sites.resetAllSiteSettings")
        AppSettings.set("javascript", true)
        AppSettings.set("popups", false)
    }

    private func set(_ permission: String, _ state: String) throws {
        _ = try CtCore.call("sites.setSitePermission", ["url_or_host": base, "permission": permission, "state": state])
    }

    private func screen() -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    /// Review focus 2: the site's setting holds from the first navigation into it.
    func testJavaScriptOffForSiteFromFirstLoad() async throws {
        try set("Javascript", "Block")
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, base + "/script.html")
        XCTAssertEqual(tab.web?.title, "static")
        try set("Javascript", "Default")
        browser.reload(tab)
        try await waitUntil { tab.web?.title == "ran" }
    }

    func testJavaScriptOffForAllSites() async throws {
        AppSettings.set("javascript", false)
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, base + "/script.html")
        XCTAssertEqual(tab.web?.title, "static")
    }

    func testPopupsWithoutTapOnlyWhenAllowed() async throws {
        let browser = try await Harness.browser(rules: false)
        let tab = try await Harness.load(browser, base + "/opens.html")
        try await Task.sleep(for: .seconds(1))
        XCTAssertEqual(browser.store.tabs.count, 1, "blocked by default")
        try set("Popups", "Allow")
        browser.reload(tab)
        try await waitUntil { browser.store.tabs.count == 2 }
        XCTAssertEqual(browser.store.tabs.last?.parentId, tab.id)
    }

    func testScreensListChangedSites() throws {
        let (vc, nav) = screen()
        vc.show(.siteSettings)
        let list = try XCTUnwrap(nav.topViewController as? SiteSettingsScreen)
        list.loadViewIfNeeded()
        XCTAssertEqual(list.titles, [L("all_sites"), L("javascript"), L("pop_ups_and_redirects"), L("images"),
                                     L("camera_microphone_location_ask"), L("changed_sites"),
                                     L("sites_you_change_show_here_ios")])
        let site = SiteDetailScreen(host: vc, site: base)
        site.loadViewIfNeeded()
        site.setPermission("Javascript", "Block")
        XCTAssertEqual(site.tile(L("javascript"))?.value, L("blocked"))
        list.reload()
        let host = try XCTUnwrap(list.tile(site.title ?? ""), "\(list.titles)")
        XCTAssertEqual(host.subtitle, L("x_blocked", L("javascript")))
        XCTAssertTrue(list.titles.contains(L("reset_all_sites")))
        list.resetAll()
        XCTAssertEqual((try CtCore.call("sites.listSiteSettings") as? [Any])?.count, 0)
    }

    func testSiteAdsSwitch() throws {
        let (vc, _) = screen()
        let site = SiteDetailScreen(host: vc, site: base)
        site.loadViewIfNeeded()
        XCTAssertEqual(site.tile(L("block_ads_on_this_site"))?.isOn, true)
        site.setAds(false)
        XCTAssertEqual(try CtCore.call("adblock.isSiteEnabled", ["url_or_host": base]) as? Bool, false)
        site.setAds(true)
        XCTAssertEqual(try CtCore.call("adblock.isSiteEnabled", ["url_or_host": base]) as? Bool, true)
    }
}
