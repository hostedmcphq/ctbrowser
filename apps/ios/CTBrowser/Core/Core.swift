import Foundation

/// Opens the Rust core once per process (docs/01 §5.1).
enum Core {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var started = false
    /// The data folder the core was opened with (tests use their own).
    nonisolated(unsafe) private(set) static var current: URL?

    /// XCTest hosts the app; the app then leaves the core to the tests (their own data folder).
    static var isTesting: Bool {
        ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil
    }

    /// Application Support/bi: database, filter lists, engine, content rules.
    static var dataDir: URL {
        URL.applicationSupportDirectory.appendingPathComponent("bi", isDirectory: true)
    }

    /// Where `adblock.contentRules` writes `rules-<n>.json`.
    static var contentRulesDir: URL {
        (current ?? dataDir).appendingPathComponent("content_rules", isDirectory: true)
    }

    static func start(dataDir: URL) throws {
        lock.lock()
        defer { lock.unlock() }
        if started { return }
        try FileManager.default.createDirectory(at: dataDir, withIntermediateDirectories: true)
        // Browsing data stays on the device, like allowBackup="false" on Android (docs/07 §6).
        var dir = dataDir
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? dir.setResourceValues(values)
        let config: [String: Any] = [
            "data_dir": dataDir.path(percentEncoded: false),
            "flavor": "Dev",
            "locale": Locale.preferredLanguages.first ?? "en",
            // No SIM country on iOS 16 and later (ADR-30): the device region instead.
            "country": Locale.current.region?.identifier.lowercased() ?? "",
            "total_ram_mb": Int(ProcessInfo.processInfo.physicalMemory / 1_048_576),
            "utc_offset_minutes": TimeZone.current.secondsFromGMT() / 60,
        ]
        let json = String(decoding: try JSONSerialization.data(withJSONObject: config), as: UTF8.self)
        _ = try CtCore.initCore(json)
        current = dataDir
        started = true
    }
}
