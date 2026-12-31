import UIKit
import WebKit
import XCTest
@testable import CTBrowser

/// Settings › Ad blocking and Filter lists (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.2).
@MainActor
final class AdblockScreenTests: XCTestCase {
    private var server: LocalServer!
    private var base = ""

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("/bi-ab-ad.png\n")
        server = try LocalServer(routes: [
            "/ad.html": .text(#"<script>document.write('<img src="/bi-ab-ad.png?'+Math.random()+'">')</script>"#,
                              type: "text/html"),
            "/plain.html": .text("<title>Plain</title>plain", type: "text/html"),
            "/bi-ab-ad.png": .png,
        ])
        base = "http://localhost:\(server.port)"
    }

    override func tearDown() async throws {
        server.stop()
        AppSettings.set("adblock", true)
        AppSettings.set("cosmetic", true)
        if AppSettings.string("filter_preset") != "standar" {
            _ = try? CtCore.call("filters.setPreset", ["preset": "Standar"])
        }
        _ = try? CtCore.call("filters.setListEnabled", ["id": "easylist", "enabled": true])
    }

    private func screen() -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    private func adRequests() -> Int {
        server.requested.filter { $0.hasPrefix("/bi-ab-ad.png") }.count
    }

    /// Review focus 1: off for the whole app releases the lists and stops the count in open tabs.
    func testGlobalOffReleasesListsInOpenTabs() async throws {
        let browser = try await Harness.browser()
        let tab = try await Harness.load(browser, base + "/ad.html")
        try await waitUntil { tab.blocked >= 1 }
        XCTAssertEqual(adRequests(), 0)
        AppSettings.set("adblock", false)
        browser.reload(tab)
        try await waitUntil(15) { self.adRequests() >= 1 }
        try await waitLoaded(try XCTUnwrap(tab.web))
        XCTAssertEqual(tab.blocked, 0, "no count while ad blocking is off")
        AppSettings.set("adblock", true)
        browser.reload(tab)
        try await waitUntil { tab.blocked >= 1 }
        XCTAssertEqual(adRequests(), 1, "blocked again once on")
    }

    /// Ad block test pages ask with `no-cors`, where any answer counts as "not blocked": a blocked
    /// request must fail. It is asked long after the page loaded, and the badge still counts it.
    func testABlockedRequestFailsAndCountsAfterThePageLoaded() async throws {
        let browser = try await Harness.browser()
        let tab = try await Harness.load(browser, base + "/plain.html")
        let web = try XCTUnwrap(tab.web)
        try await waitLoaded(web)
        try await Task.sleep(for: .seconds(1))
        let before = tab.blocked
        let answer = try await web.callAsyncJavaScript("""
            const ask = (u) => fetch(u, { mode: 'no-cors' }).then(() => 'answered', () => 'failed');
            return await ask('/bi-ab-ad.png?late') + ' ' + await ask('/plain.html?late');
            """, contentWorld: .page) as? String
        XCTAssertEqual(answer, "failed answered")
        XCTAssertEqual(adRequests(), 0)
        try await waitUntil { tab.blocked == before + 1 }
    }

    func testRowsFollowAndroid() {
        let (vc, _) = screen()
        let ad = AdblockScreen(host: vc)
        ad.loadViewIfNeeded()
        let wanted = [L("block_ads_and_trackers"), L("hide_empty_ad_spaces"), L("blocking_level"), L("filter_lists")]
        XCTAssertEqual(ad.titles.filter(wanted.contains), wanted)
        XCTAssertEqual(ad.tile(L("hide_empty_ad_spaces"))?.enabled, true)
        AppSettings.set("adblock", false)
        ad.reload()
        XCTAssertEqual(ad.tile(L("hide_empty_ad_spaces"))?.enabled, false, "depends on ad blocking")
    }

    func testOpensFromSettingsAndMenu() {
        let (vc, nav) = screen()
        let titles = vc.menuElements().flatMap { ($0 as? UIMenu)?.children ?? [$0] }.map(\.title)
        XCTAssertTrue(titles.contains(L("ad_blocking")))
        vc.show(.adblock)
        XCTAssertTrue(nav.topViewController is AdblockScreen)
        vc.show(.filterLists)
        XCTAssertTrue(nav.topViewController is FilterListsScreen)
    }

    func testMaximumRebuildsWebKitLists() async throws {
        let (vc, _) = screen()
        try await waitUntil(15) { vc.browser.webViews.rulesVersion >= 1 }
        let before = vc.browser.webViews.rulesVersion
        let ad = AdblockScreen(host: vc)
        ad.loadViewIfNeeded()
        await ad.pickLevel("maksimal")
        XCTAssertEqual(AppSettings.string("filter_preset"), "maksimal")
        XCTAssertGreaterThan(vc.browser.webViews.rulesVersion, before, "new lists in WebKit")
        XCTAssertTrue(ad.titles.contains(L("also_hides_social_widgets_pop_ups")))
    }

    /// Review finding 4: lists a background refresh brought reach WebKit when the app comes back.
    func testBackgroundUpdateReachesWebKitOnReturn() async throws {
        let (vc, _) = screen()
        try await waitUntil(15) { vc.browser.webViews.rulesVersion >= 1 }
        // The image list also counts once it is compiled; wait for it so only returns count.
        await vc.browser.webViews.imageListReady?.value
        try await waitUntil(15) { vc.browser.webViews.rulesVersion >= 2 }
        let before = vc.browser.webViews.rulesVersion
        await vc.adblock.returnedToForeground()
        XCTAssertEqual(vc.browser.webViews.rulesVersion, before, "nothing new, nothing compiled")
        FilterRefresh.markUpdated()
        await vc.adblock.returnedToForeground()
        XCTAssertGreaterThan(vc.browser.webViews.rulesVersion, before)
        await vc.adblock.returnedToForeground()
        XCTAssertEqual(vc.browser.webViews.rulesVersion, before + 1, "once per refresh")
    }

    /// The count of rules on Ad blocking follows an engine a background refresh rebuilt.
    func testTheEngineShownFollowsABackgroundRebuild() async throws {
        let (vc, _) = screen()
        try await waitUntil(15) { vc.adblock.engine?.kind == "Ready" }
        try await Task.sleep(for: .milliseconds(5))
        _ = try CtCore.call("filters.rebuildEngine")
        let rebuilt = FilterUpdater.engine(try CtCore.call("adblock.engineStatus"))
        XCTAssertNotEqual(vc.adblock.engine, rebuilt)
        FilterRefresh.markUpdated()
        await vc.adblock.returnedToForeground()
        XCTAssertEqual(vc.adblock.engine, rebuilt)
    }

    /// A refresh that ends while the app is on the screen compiles at once, not at the next return.
    func testARefreshEndingWhileOnScreenCompilesAtOnce() async throws {
        let (vc, _) = screen()
        try await waitUntil(15) { vc.browser.webViews.rulesVersion >= 1 }
        await vc.browser.webViews.imageListReady?.value
        try await waitUntil(15) { vc.browser.webViews.rulesVersion >= 2 }
        let before = vc.browser.webViews.rulesVersion
        XCTAssertEqual(UIApplication.shared.applicationState, .active)
        FilterRefresh.markUpdated()
        try await waitUntil(15) { vc.browser.webViews.rulesVersion > before }
    }

    func testListSwitchAppliesWhenLeaving() async throws {
        let (vc, _) = screen()
        try await waitUntil(15) { vc.browser.webViews.rulesVersion >= 1 }
        let lists = FilterListsScreen(host: vc)
        lists.loadViewIfNeeded()
        XCTAssertNotNil(lists.tile("EasyList"), "Ads is open at first")
        let before = vc.browser.webViews.rulesVersion
        lists.setList("easylist", false)
        XCTAssertEqual(vc.browser.webViews.rulesVersion, before, "not per switch")
        let stored = try CtCore.call("filters.listFilters") as? [[String: Any]] ?? []
        XCTAssertEqual(stored.first { $0["id"] as? String == "easylist" }?["enabled"] as? Bool, false)
        await lists.applyChanges()
        XCTAssertGreaterThan(vc.browser.webViews.rulesVersion, before)
    }
}
