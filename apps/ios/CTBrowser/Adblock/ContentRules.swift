import Foundation
import os
import WebKit

/// The filter lists as WKContentRuleList (docs/09 §3.8). Rust converts and writes
/// `rules-<n>.json` (`adblock.contentRules`); WebKit compiles each into the list `bi-<n>`, once per
/// key. An unchanged key reuses the compiled lists. The JSON (21 MB for the Maximum preset) is
/// deleted once WebKit compiled it; Rust writes it again (`force`) only when WebKit lost a list.
@MainActor
final class ContentRules {
    struct Report: Sendable, Equatable {
        let rules: Int
        let networkFilters: Int
        let convertedFilters: Int
        let convertMs: Int
        let compileMs: Int
        let fromCache: Bool
    }

    private struct Info: Decodable, Sendable {
        let key: String
        let files: [String]
        let networkFilters: Int
        let convertedFilters: Int
        let rules: Int
        let cached: Bool
        let ms: Int
        /// My filters' own list, `rules-user.json` (docs/decisions/2026-12-07-setelan-via.md §5.1).
        let userFile: String?
        let userKey: String
    }

    private let store: WKContentRuleListStore
    private let defaults: UserDefaults
    /// Where the core writes `rules-<n>.json` for this instance.
    let dir: URL
    private(set) var last: Report?
    private static let keyName = "ct.contentRules.key"
    private static let userKeyName = "ct.contentRules.userKey"
    /// My filters' compiled list; its key changes with My filters only, so a new rule compiles
    /// this small list and nothing else.
    static let userId = "ct-user"
    private static let log = Logger(subsystem: "com.ctbrowser", category: "bench")

    /// The app's rules. Under XCTest a store, defaults and a folder of their own: test lists written
    /// into the app's store make the app compile its lists again at the next start, and the tests'
    /// own rules delete their `rules-<n>.json` from their folder while the app may still read it.
    static func forApp() -> ContentRules {
        guard Core.isTesting else { return ContentRules(dir: Core.contentRulesDir) }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("ct-test-rules", isDirectory: true)
        let dir = Core.contentRulesDir.appendingPathComponent("app", isDirectory: true)
        guard let store = WKContentRuleListStore(url: url), let defaults = UserDefaults(suiteName: "ct-test-rules")
        else { return ContentRules(dir: dir) }
        return ContentRules(store: store, defaults: defaults, dir: dir)
    }

    init(store: WKContentRuleListStore = .default(), defaults: UserDefaults = .standard, dir: URL) {
        self.store = store
        self.defaults = defaults
        self.dir = dir
    }

    func prepare() async throws -> [WKContentRuleList] {
        var info = try await convert(force: false)
        let ids = info.files.indices.map { "ct-\($0)" }
        let clock = ContinuousClock()
        let started = clock.now

        var lists: [WKContentRuleList] = []
        var fromCache = false
        if defaults.string(forKey: Self.keyName) == info.key {
            for id in ids {
                guard let list = try? await store.contentRuleList(forIdentifier: id) else { break }
                lists.append(list)
            }
            fromCache = lists.count == ids.count
        }
        if !fromCache {
            lists = []
            let dir = self.dir
            if !info.files.allSatisfy({ FileManager.default.fileExists(atPath: dir.appendingPathComponent($0).path(percentEncoded: false)) }) {
                info = try await convert(force: true)
            }
            let files = info.files
            let texts = try await Task.detached(priority: .utility) {
                try files.map { try String(contentsOf: dir.appendingPathComponent($0), encoding: .utf8) }
            }.value
            for (id, text) in zip(ids, texts) {
                guard let list = try await store.compileContentRuleList(forIdentifier: id, encodedContentRuleList: text) else {
                    throw CtError(kind: "Engine", message: "WebKit compiled nothing for \(id)")
                }
                lists.append(list)
            }
            for old in await store.availableIdentifiers() ?? [] where old.hasPrefix("ct-") && !ids.contains(old) && old != Self.userId {
                try? await store.removeContentRuleList(forIdentifier: old)
            }
            defaults.set(info.key, forKey: Self.keyName)
            for file in files {
                try? FileManager.default.removeItem(at: dir.appendingPathComponent(file))
            }
        }
        if let user = try await userList(info) { lists.append(user) }
        let ms = started.duration(to: clock.now)
        let compileMs = Int(ms.components.seconds * 1000 + ms.components.attoseconds / 1_000_000_000_000_000)
        let report = Report(rules: info.rules, networkFilters: info.networkFilters,
                            convertedFilters: info.convertedFilters, convertMs: info.ms,
                            compileMs: compileMs, fromCache: fromCache)
        last = report
        Self.log.notice("""
            content_rules convert_ms=\(report.convertMs, privacy: .public) compile_ms=\(report.compileMs, privacy: .public) \
            rules=\(report.rules, privacy: .public) network=\(report.networkFilters, privacy: .public) \
            converted=\(report.convertedFilters, privacy: .public) cache=\(fromCache ? 1 : 0, privacy: .public)
            """)
        return lists
    }

    /// My filters' list: the compiled one while its key holds, else compiled from the file Rust
    /// just wrote; none (and removed from the store) without rules.
    private func userList(_ info: Info) async throws -> WKContentRuleList? {
        guard let file = info.userFile else {
            defaults.removeObject(forKey: Self.userKeyName)
            try? await store.removeContentRuleList(forIdentifier: Self.userId)
            return nil
        }
        let url = dir.appendingPathComponent(file)
        defer { try? FileManager.default.removeItem(at: url) }
        if defaults.string(forKey: Self.userKeyName) == info.userKey,
           let list = try? await store.contentRuleList(forIdentifier: Self.userId) {
            return list
        }
        let text = try String(contentsOf: url, encoding: .utf8)
        guard let list = try await store.compileContentRuleList(forIdentifier: Self.userId, encodedContentRuleList: text) else {
            return nil
        }
        defaults.set(info.userKey, forKey: Self.userKeyName)
        return list
    }

    private func convert(force: Bool) async throws -> Info {
        let path = dir.path(percentEncoded: false)
        return try await Task.detached(priority: .utility) {
            try CtCore.call("adblock.contentRules", ["dir": path, "force": force], as: Info.self)
        }.value
    }
}
