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

    /// A refresh in the background and "Update lists now" in the app never download at once.
    func testASecondRunWaitsForTheFirst() async throws {
        try TestCore.start()
        let session = NotModified.session(delay: 0.5)
        async let first = FilterUpdater(session: session).run(force: true)
        try await Task.sleep(for: .milliseconds(150))
        let second = await FilterUpdater(session: session).run(force: true)
        let done = await first
        XCTAssertGreaterThan(done.planned, 0)
        XCTAssertEqual(second.planned, 0, "a run already going: the second does nothing")
        let third = await FilterUpdater(session: NotModified.session(delay: 0)).run(force: true)
        XCTAssertGreaterThan(third.planned, 0, "free again once the first ended")
    }

    /// Lists stored but the engine not rebuilt (the refresh ran out of time): the next start rebuilds.
    @MainActor
    func testAPendingRebuildHappensAtTheNextStart() async throws {
        try TestCore.start()
        try Harness.useList("/bi-ab-ad.png\n")
        let before = try XCTUnwrap(FilterUpdater.engine(try CtCore.call("adblock.engineStatus")))
        try await Task.sleep(for: .milliseconds(5))
        FilterUpdater.rebuildPending = true
        let loaded = await FilterUpdater().loadEngine()
        let engine = try XCTUnwrap(loaded)
        XCTAssertEqual(engine.kind, "Ready")
        XCTAssertGreaterThan(engine.builtAtMs, before.builtAtMs, "rebuilt from the stored lists")
        XCTAssertFalse(FilterUpdater.rebuildPending)
    }
}

/// Every request answers 304 after `delay` seconds: nothing changes, and the run takes that long.
final class NotModified: URLProtocol, @unchecked Sendable {
    nonisolated(unsafe) static var delay: Double = 0

    static func session(delay: Double) -> URLSession {
        self.delay = delay
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [NotModified.self]
        return URLSession(configuration: config)
    }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        let me = self
        DispatchQueue.global().asyncAfter(deadline: .now() + Self.delay) {
            guard let url = me.request.url,
                  let response = HTTPURLResponse(url: url, statusCode: 304, httpVersion: "HTTP/1.1", headerFields: nil) else { return }
            me.client?.urlProtocol(me, didReceive: response, cacheStoragePolicy: .notAllowed)
            me.client?.urlProtocolDidFinishLoading(me)
        }
    }

    override func stopLoading() {}
}
