import WebKit
import XCTest
@testable import CTBrowser

/// Filter lists → WKContentRuleList → blocked requests (docs/decisions/2026-12-04-minggu22-ios-spike.md §5).
@MainActor
final class ContentRulesTests: XCTestCase {
    private var tmp: URL!

    override func setUp() async throws {
        try TestCore.start()
        tmp = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: tmp, withIntermediateDirectories: true)
    }

    override func tearDown() async throws {
        try? FileManager.default.removeItem(at: tmp)
    }

    /// A rule store and defaults of its own, so every test compiles from nothing.
    private func rules() -> ContentRules {
        ContentRules(
            store: WKContentRuleListStore(url: tmp.appendingPathComponent("store", isDirectory: true))!,
            defaults: UserDefaults(suiteName: tmp.lastPathComponent)!,
            dir: TestCore.dataDir.appendingPathComponent("content_rules", isDirectory: true)
        )
    }

    /// The app's rules (a test that makes a BrowserViewController starts them) and the tests' own
    /// write and delete `rules-<n>.json`: in one folder, one deletes what the other still reads.
    func testAppRulesUnderTestsKeepAFolderOfTheirOwn() {
        XCTAssertNotEqual(ContentRules.forApp().dir.standardizedFileURL,
                          TestCore.dataDir.appendingPathComponent("content_rules", isDirectory: true).standardizedFileURL)
    }

    func testRulesCompile() async throws {
        let r = rules()
        let lists = try await r.prepare()
        XCTAssertGreaterThanOrEqual(lists.count, 1)
        XCTAssertEqual(r.last?.fromCache, false)
        XCTAssertGreaterThan(r.last?.rules ?? 0, 0)
    }

    func testSecondPrepareUsesCache() async throws {
        let r = rules()
        let first = try await r.prepare()
        let second = try await r.prepare()
        XCTAssertEqual(r.last?.fromCache, true)
        XCTAssertEqual(first.count, second.count)
    }

    func testBlocksListedImage() async throws {
        let server = try LocalServer(routes: [
            "/list.txt": .text("[Adblock Plus 2.0]\n! test\n/bi-test-ad.png\n"),
            "/page.html": .text(#"<img src="/ok.png"><img src="/bi-test-ad.png">"#, type: "text/html"),
            "/ok.png": .png,
            "/bi-test-ad.png": .png,
        ])
        defer { server.stop() }
        let base = "http://localhost:\(server.port)"
        let updated = try await FilterUpdater().fetch(
            id: "easylist", url: URL(string: base + "/list.txt")!, etag: nil, lastModified: nil)
        XCTAssertTrue(updated)
        _ = try CtCore.call("filters.rebuildEngine")

        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        for list in try await rules().prepare() {
            config.userContentController.add(list)
        }
        let web = WKWebView(frame: CGRect(x: 0, y: 0, width: 320, height: 480), configuration: config)
        web.load(URLRequest(url: URL(string: base + "/page.html")!))
        try await waitLoaded(web)
        try await Task.sleep(for: .seconds(1))
        XCTAssertTrue(server.requested.contains("/ok.png"), "\(server.requested)")
        XCTAssertFalse(server.requested.contains("/bi-test-ad.png"), "\(server.requested)")
    }
}

/// Spike follow-up (docs/decisions/2026-12-04-minggu22-ios-spike.md §6.4 item 2).
@MainActor
final class ContentRulesFilesTests: XCTestCase {
    private var tmp: URL!
    private let dir = TestCore.dataDir.appendingPathComponent("content_rules", isDirectory: true)

    override func setUp() async throws {
        try TestCore.start()
        tmp = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
    }

    override func tearDown() async throws {
        try? FileManager.default.removeItem(at: tmp)
    }

    func testJsonDeletedAfterCompile() async throws {
        let r = ContentRules(store: WKContentRuleListStore(url: tmp)!, defaults: UserDefaults(suiteName: tmp.lastPathComponent)!, dir: dir)
        _ = try await r.prepare()
        XCTAssertEqual(r.last?.fromCache, false)
        let left = try FileManager.default.contentsOfDirectory(atPath: dir.path(percentEncoded: false))
        XCTAssertEqual(left.filter { $0.hasPrefix("rules-") }, [])
    }

    func testLostListRecompiles() async throws {
        let store = WKContentRuleListStore(url: tmp)!
        let r = ContentRules(store: store, defaults: UserDefaults(suiteName: tmp.lastPathComponent)!, dir: dir)
        _ = try await r.prepare()
        try await store.removeContentRuleList(forIdentifier: "ct-0")
        let lists = try await r.prepare()
        XCTAssertEqual(r.last?.fromCache, false)
        XCTAssertFalse(lists.isEmpty)
    }
}
