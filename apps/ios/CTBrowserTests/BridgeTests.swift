import XCTest
@testable import CTBrowser

/// The Swift side of the C ABI (docs/decisions/2026-12-04-minggu22-ios-spike.md §5).
final class BridgeTests: XCTestCase {
    override func setUpWithError() throws {
        try TestCore.start()
    }

    func testSettingsComeFromRust() throws {
        let settings = try CtCore.call("settings.getSettings") as? [String: Any]
        XCTAssertEqual(settings?["search_engine"] as? String, "duckduckgo")
    }

    func testErrKindSurfaces() {
        XCTAssertThrowsError(try CtCore.call("nope.nothing")) { error in
            XCTAssertEqual((error as? CtError)?.kind, "InvalidInput")
        }
    }
}
