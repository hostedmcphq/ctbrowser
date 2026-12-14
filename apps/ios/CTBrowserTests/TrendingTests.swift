import XCTest
@testable import CTBrowser

/// Trending searches in the empty omnibox (docs/decisions/2026-12-07-trending.md).
@MainActor
final class TrendingTests: XCTestCase {
    private var saved: Any?
    private let store = UserDefaults(suiteName: "ct-trending-tests")!

    override func setUp() async throws {
        try TestCore.start()
        saved = AppSettings.all["trending"]
        store.removePersistentDomain(forName: "ct-trending-tests")
        Trending.defaults = store
    }

    override func tearDown() async throws {
        if let saved { AppSettings.set("trending", saved) }
        Trending.defaults = .standard
    }

    func testTheServersTermsAtMostSixWithoutJunk() {
        let json = #"{"geo":"ID","terms":["timnas indonesia","  harga emas  ","","timnas indonesia","a\u0007b","x1","x2","x3","x4"]}"#
        XCTAssertEqual(Trending.parse(Data(json.utf8)), ["timnas indonesia", "harga emas", "x1", "x2", "x3", "x4"])
        XCTAssertEqual(Trending.parse(Data("<html>".utf8)), [])
        XCTAssertEqual(Trending.parse(Data(#"{"terms":"nope"}"#.utf8)), [])
    }

    func testAListIsGoodForThreeHoursInItsCountry() {
        let at = Date(timeIntervalSince1970: 36_000)
        XCTAssertFalse(Trending.stale(fetchedAt: at, now: at.addingTimeInterval(7_200), cachedGeo: "ID", geo: "ID"))
        XCTAssertTrue(Trending.stale(fetchedAt: at, now: at.addingTimeInterval(10_801), cachedGeo: "ID", geo: "ID"))
        XCTAssertTrue(Trending.stale(fetchedAt: at, now: at, cachedGeo: "ID", geo: "SG"), "another country")
        XCTAssertTrue(Trending.stale(fetchedAt: nil, now: at, cachedGeo: "", geo: "ID"), "never fetched")
        XCTAssertTrue(Trending.stale(fetchedAt: at, now: at, cachedGeo: "ID", geo: "ID", empty: true), "an empty list is asked for again")
    }

    func testTheCountryIsTheRegionInCapitals() {
        XCTAssertEqual(Trending.country(region: "id"), "ID")
        XCTAssertEqual(Trending.country(region: "IDN"), "")
        XCTAssertEqual(Trending.country(region: nil), "")
    }

    private func rows(incognito: Bool) -> [String] {
        Trending.keep(geo: Trending.country(region: Locale.current.region?.identifier),
                      json: Data(#"{"terms":["timnas indonesia","harga emas"]}"#.utf8), at: Date())
        let view = SuggestionsView()
        view.update(text: "", page: nil, incognito: incognito)
        return view.rows.compactMap { if case .trending(let term) = $0 { term } else { nil } }
    }

    func testTheEmptyFieldShowsThem() {
        AppSettings.set("trending", true)
        XCTAssertEqual(rows(incognito: false), ["timnas indonesia", "harga emas"])
    }

    func testNotInIncognito() {
        AppSettings.set("trending", true)
        XCTAssertEqual(rows(incognito: true), [])
    }

    func testNotWithTheSwitchOff() {
        AppSettings.set("trending", false)
        XCTAssertEqual(rows(incognito: false), [])
    }

    func testTheSwitchSitsUnderSearchSuggestions() {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false, welcome: false)
        vc.loadViewIfNeeded()
        let screen = SettingsScreen(host: vc, group: "search")
        screen.loadViewIfNeeded()
        XCTAssertEqual(screen.titles, [L("search_engine"), L("search_suggestions"), L("trending_searches"), L("search_keywords_note")])
    }
}
