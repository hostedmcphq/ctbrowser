import Foundation
@testable import CTBrowser

/// Opens the core once per test process on a fresh data folder. The app does not open it while
/// XCTest runs (`Core.isTesting`), so tests never touch the app's own data.
enum TestCore {
    static let dataDir = FileManager.default.temporaryDirectory
        .appendingPathComponent("ct-tests-\(ProcessInfo.processInfo.processIdentifier)", isDirectory: true)

    static func start() throws {
        try Core.start(dataDir: dataDir)
    }
}
