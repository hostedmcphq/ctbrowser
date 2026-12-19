import BackgroundTasks
import XCTest
@testable import CTBrowser

/// The filter lists stay fresh while the app is closed (docs/superpowers/specs/2026-12-19-five-features-design.md §2).
final class BackgroundRefreshTests: XCTestCase {
    /// `fetch` only: App Review rejected `audio` under 2.5.4 (19 December 2026).
    func testOnlyFetchBackgroundMode() {
        XCTAssertEqual(Bundle.main.object(forInfoDictionaryKey: "UIBackgroundModes") as? [String], ["fetch"])
    }

    func testFiltersTaskIsPermitted() {
        let ids = Bundle.main.object(forInfoDictionaryKey: "BGTaskSchedulerPermittedIdentifiers") as? [String] ?? []
        XCTAssertEqual(ids, [FilterRefresh.identifier])
        XCTAssertEqual(FilterRefresh.identifier, "com.ctbrowser.filters")
    }

    func testTheNextRunIsHalfADayAway() throws {
        let request = FilterRefresh.request(now: Date(timeIntervalSince1970: 1_000_000))
        XCTAssertEqual(request.identifier, "com.ctbrowser.filters")
        XCTAssertEqual(try XCTUnwrap(request.earliestBeginDate).timeIntervalSince1970, 1_000_000 + 12 * 3600)
    }
}
