import UIKit
import XCTest
@testable import CTBrowser

/// Android's versionCode since 19 December 2026 (BrandTests pins it).
private var appBuild: String { Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? "" }

/// About, licences, filter list authors, diagnostics (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.7).
@MainActor
final class AboutTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
    }

    private func screen() -> (BrowserViewController, AppNavigationController) {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let nav = AppNavigationController(rootViewController: vc)
        nav.loadViewIfNeeded()
        vc.loadViewIfNeeded()
        return (vc, nav)
    }

    func testAboutRowsWithoutRate() throws {
        let (vc, nav) = screen()
        vc.show(.about)
        let about = try XCTUnwrap(nav.topViewController as? AboutScreen)
        about.loadViewIfNeeded()
        XCTAssertEqual(about.titles, ["CTBrowser", L("version"), L("feedback"), L("share_diagnostics"),
                                      L("open_source"), L("open_source_licences"), L("filter_list_authors")])
        XCTAssertEqual(about.tile(L("version"))?.value, "\(appVersion) (\(appBuild))")
        about.tile(L("version"))?.onTap?()
        XCTAssertEqual(UIPasteboard.general.string, "CTBrowser \(appVersion) (\(appBuild))")
    }

    func testLicencesOfWhatTheAppCarries() throws {
        let (vc, nav) = screen()
        vc.show(.licences)
        let list = try XCTUnwrap(nav.topViewController as? LicencesScreen)
        list.loadViewIfNeeded()
        let titles = list.titles
        for expected in [L("licences_rust"), "adblock", L("licences_web"), L("licences_design"), "Atkinson Hyperlegible Next",
                         "Mozilla Readability"] {
            XCTAssertTrue(titles.contains(expected), expected)
        }
        XCTAssertFalse(titles.contains("SQLite"), "iOS uses the system's SQLite")
        XCTAssertFalse(titles.contains { $0.hasPrefix("androidx") })
        XCTAssertEqual(list.tile("adblock")?.subtitle, "MPL-2.0")
        list.tile("adblock")?.onTap?()
        let one = try XCTUnwrap(nav.topViewController as? LicenceScreen)
        one.loadViewIfNeeded()
        XCTAssertEqual(one.title, "adblock")
        XCTAssertTrue(one.texts.contains { $0.contains("Mozilla Public License") })
    }

    func testFilterListAuthors() throws {
        let (vc, nav) = screen()
        vc.show(.listAuthors)
        let list = try XCTUnwrap(nav.topViewController as? ListCreditsScreen)
        list.loadViewIfNeeded()
        XCTAssertEqual(list.titles.first, L("list_credits_note"))
        XCTAssertTrue(list.titles.contains("EasyList"))
        XCTAssertEqual(list.titles.last, L("starter_list_credit"))
    }

    /// ⋯ › Report a broken site: the site alone until the switch is on.
    func testASiteReportHasTheWholeAddressOnlyWhenAsked() throws {
        let (vc, nav) = screen()
        vc.browser.open("https://news.example/private/story?id=7")
        vc.show(.siteReport)
        let screen = try XCTUnwrap(nav.topViewController as? DiagnosticsScreen)
        screen.loadViewIfNeeded()
        XCTAssertEqual(screen.title, L("report_a_broken_site"))
        XCTAssertEqual(screen.titles.first, L("report_note"))
        let site = screen.report
        XCTAssertTrue(site.hasPrefix("Page https://news.example/…\n  blocked 0, ad blocking here on, data saver here off\n\nCTBrowser "), site)
        XCTAssertFalse(site.contains("private"))
        screen.tile(L("include_the_full_address"))?.onSwitch?(true)
        XCTAssertTrue(screen.report.hasPrefix("Page https://news.example/private/story?id=7\n"), screen.report)
        XCTAssertEqual(screen.tile(L("include_the_full_address"))?.isOn, true)
        screen.tile(L("include_the_full_address"))?.onSwitch?(false)
        XCTAssertEqual(screen.report, site)

        let page = Diagnostics.Page(url: "https://me:secret@news.example:8443?q=it's", blocked: 3, adblock: false, dataSaver: true)
        XCTAssertEqual(page.lines(full: false), "Page https://news.example:8443/…\n  blocked 3, ad blocking here off, data saver here on")
        XCTAssertTrue(page.lines(full: true).hasPrefix("Page https://news.example:8443?q=it's\n"))
    }

    /// The report has versions, settings, lists and errors, never history or open pages.
    func testDiagnosticsKeepPagesOut() throws {
        let saved = AppSettings.all
        defer { for key in ["secure_dns", "https_first", "do_not_track", "text_zoom"] { AppSettings.set(key, saved[key] as Any) } }
        AppSettings.set("secure_dns", "off")
        AppSettings.set("https_first", true)
        AppSettings.set("do_not_track", false)
        AppSettings.set("text_zoom", 100)
        _ = try CtCore.call("history.recordVisit", ["url": "https://secret.example/private", "title": "Secret",
                                                    "transition": "Link", "incognito": false])
        let (vc, nav) = screen()
        vc.browser.open("https://open-tab.example/page")
        vc.show(.diagnostics)
        let screen = try XCTUnwrap(nav.topViewController as? DiagnosticsScreen)
        screen.loadViewIfNeeded()
        let report = screen.report
        XCTAssertTrue(report.hasPrefix("CTBrowser \(appVersion) (\(appBuild))"))
        for part in ["iOS ", "Settings", "ad blocking", "Filter lists", "Error log",
                     "secure DNS off, https-first on, do not track off", "text size 100%"] {
            XCTAssertTrue(report.contains(part), part)
        }
        XCTAssertFalse(report.contains("secret.example"))
        XCTAssertFalse(report.contains("open-tab.example"))
        XCTAssertEqual(Diagnostics.withoutPaths("failed https://a.example/x/y?q=1 here"), "failed https://a.example/… here")
        _ = try? CtCore.call("history.clearHistory", ["range": "All"])
    }
}
