import XCTest
@testable import CTBrowser

/// Settings › Backup and restore: the file goes out and comes back, and the app hears of the changes.
@MainActor
final class BackupTests: XCTestCase {
    func testABackupPutsTheSettingsBack() async throws {
        try TestCore.start()
        let zoom = AppSettings.int("text_zoom")
        defer { AppSettings.set("text_zoom", zoom) }
        AppSettings.set("text_zoom", 130)
        let made = await BackupRestore.create(password: "kopi susu")
        let file = try XCTUnwrap(made)
        XCTAssertFalse(file.contains("text_zoom"))
        AppSettings.set("text_zoom", 90)

        let wrong = await BackupRestore.restore(file, password: "kopi", adblock: nil)
        XCTAssertFalse(wrong)
        XCTAssertEqual(AppSettings.int("text_zoom"), 90)

        var heard: [String] = []
        let watch = NotificationCenter.default.addObserver(forName: .ctSettingsChanged, object: nil, queue: nil) { note in
            let key = note.userInfo?["key"] as? String
            MainActor.assumeIsolated { heard.append(key ?? "") }
        }
        defer { NotificationCenter.default.removeObserver(watch) }
        let right = await BackupRestore.restore(file, password: "kopi susu", adblock: nil)
        XCTAssertTrue(right)
        XCTAssertEqual(AppSettings.int("text_zoom"), 130)
        XCTAssertEqual(heard, ["text_zoom"])
    }
}
