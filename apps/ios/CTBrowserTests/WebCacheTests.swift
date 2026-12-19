import XCTest
@testable import CTBrowser

/// The WebKit disk cache past its limit is cleared when the app goes away (Android's WebCache).
final class WebCacheTests: XCTestCase {
    private var dir: URL!

    override func setUpWithError() throws {
        dir = FileManager.default.temporaryDirectory.appending(path: "webcache-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: dir)
    }

    private func file(_ path: String, _ bytes: Int) throws {
        let url = dir.appending(path: path)
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data(count: bytes).write(to: url)
    }

    func testSizeCountsEveryFileInside() throws {
        try file("NetworkCache/Version 17/Records/a", 300)
        try file("NetworkCache/Version 17/Blobs/b", 200)
        try file("CacheStorage/c", 100)
        XCTAssertEqual(WebCache.size(of: dir), 600)
    }

    func testOverOnlyPastTheLimit() throws {
        try file("NetworkCache/a", 1_000)
        XCTAssertFalse(WebCache.over(dir, limit: 1_000))
        XCTAssertTrue(WebCache.over(dir, limit: 999))
    }

    func testAMissingFolderIsEmpty() {
        XCTAssertEqual(WebCache.size(of: dir.appending(path: "none")), 0)
        XCTAssertFalse(WebCache.over(dir.appending(path: "none")))
    }

    func testTheLimitIsAHundredMegabytes() {
        XCTAssertEqual(WebCache.limit, 100 * 1024 * 1024)
    }

    func testTheFolderIsTheAppsWebKitCache() {
        let caches = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
        XCTAssertEqual(WebCache.directory, caches.appending(path: Bundle.main.bundleIdentifier!).appending(path: "WebKit"))
    }

    func testChecksAtMostEverySixHours() {
        let start = Date(timeIntervalSince1970: 1_000_000)
        XCTAssertTrue(WebCache.due(last: nil, now: start))
        XCTAssertFalse(WebCache.due(last: start, now: start.addingTimeInterval(6 * 3600 - 1)))
        XCTAssertTrue(WebCache.due(last: start, now: start.addingTimeInterval(6 * 3600)))
    }
}
