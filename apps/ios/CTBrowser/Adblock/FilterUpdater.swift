import Foundation
import os

/// Loads the engine, downloads due filter lists and rebuilds once (docs/04 §4.5). Rust decides
/// what is due and validates; this class only moves bytes (ADR-26). Same flow as
/// `FilterUpdateCoordinator.kt` on Android.
final class FilterUpdater: Sendable {
    /// `EngineStatus` of the core, reduced to what the app shows.
    struct Engine: Sendable, Equatable {
        let kind: String
        let rules: Int
        var lists = 0
        var builtAtMs: Int64 = 0
        var message: String?
    }

    /// One update: lists planned, changed and failed, and the engine after a rebuild.
    struct Outcome: Sendable {
        var planned = 0
        var updated = 0
        var failed = 0
        var engine: Engine?
    }

    private struct Plan: Sendable {
        let id: String
        let url: URL
        let ifNoneMatch: String?
        let ifModifiedSince: String?
    }

    /// Nil: the app's session, through Secure DNS while it is on (docs/09 §10.4).
    private let session: URLSession?
    private let metered: @Sendable () async -> Bool
    private static let log = Logger(subsystem: "com.ctbrowser", category: "filters")
    /// One run at a time across the app: a background refresh and "Update lists now" never overlap.
    private static let busy = OSAllocatedUnfairLock(initialState: false)

    /// Lists changed but the engine was not rebuilt yet (a background refresh ran out of time).
    static var rebuildPending: Bool {
        get { UserDefaults.standard.bool(forKey: "filters_rebuild_pending") }
        set { UserDefaults.standard.set(newValue, forKey: "filters_rebuild_pending") }
    }

    /// `metered`: the network costs money now, so the data saver may hold the lists back.
    init(session: URLSession? = nil, metered: @escaping @Sendable () async -> Bool = { await NetworkCost.now() }) {
        self.session = session
        self.metered = metered
    }

    private func currentSession() async -> URLSession {
        if let session { return session }
        return await MainActor.run { SecureDns.shared.appSession }
    }

    /// engine.dat, else a rebuild from stored lists, else the starter list. A rebuild a refresh left
    /// pending comes first: engine.dat is older than the stored lists then.
    func loadEngine() async -> Engine? {
        if Self.rebuildPending {
            Self.rebuildPending = false
            if let engine = Self.engine(try? CtCore.call("filters.rebuildEngine")), engine.kind == "Ready" { return engine }
        }
        return Self.engine(try? CtCore.call("adblock.loadEngine"))
    }

    /// Downloads the lists that are due, at most 3 at a time, and rebuilds the engine when one changed.
    /// Does nothing while another run is going. Cancelled (out of time), it leaves the rebuild to the
    /// next start.
    func run(force: Bool) async -> Outcome {
        guard Self.busy.withLock({ busy in
            defer { busy = true }
            return !busy
        }) else { return Outcome() }
        defer { Self.busy.withLock { $0 = false } }
        let metered = await metered()
        let raw = (try? CtCore.call("filters.planUpdate", ["force": force, "metered": metered])) as? [[String: Any]] ?? []
        let plans = raw.compactMap { p -> Plan? in
            guard let id = p["id"] as? String, let url = (p["url"] as? String).flatMap(URL.init(string:)) else { return nil }
            return Plan(id: id, url: url, ifNoneMatch: p["if_none_match"] as? String,
                        ifModifiedSince: p["if_modified_since"] as? String)
        }
        var outcome = Outcome(planned: plans.count)
        await withTaskGroup(of: Bool?.self) { group in
            var next = plans.makeIterator()
            for _ in 0..<3 {
                guard let plan = next.next() else { break }
                group.addTask { await self.fetchQuietly(plan) }
            }
            while let changed = await group.next() {
                if changed == true { outcome.updated += 1 }
                if changed == nil { outcome.failed += 1 }
                if let plan = next.next() { group.addTask { await self.fetchQuietly(plan) } }
            }
        }
        if outcome.updated > 0 {
            Self.rebuildPending = true
            guard !Task.isCancelled else { return outcome }
            outcome.engine = Self.engine(try? CtCore.call("filters.rebuildEngine"))
            Self.rebuildPending = false
        }
        Self.log.notice("lists=\(plans.count, privacy: .public) updated=\(outcome.updated, privacy: .public)")
        return outcome
    }

    /// True when the list changed, false when not, nil when it could not be fetched.
    private func fetchQuietly(_ plan: Plan) async -> Bool? {
        do {
            return try await fetch(id: plan.id, url: plan.url, etag: plan.ifNoneMatch, lastModified: plan.ifModifiedSince)
        } catch {
            Self.log.error("\(plan.id, privacy: .public): \(error.localizedDescription, privacy: .public)")
            return nil
        }
    }

    /// One list and its `!#include` files. True when the list changed.
    func fetch(id: String, url: URL, etag: String?, lastModified: String?) async throws -> Bool {
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 20)
        if let etag { request.setValue(etag, forHTTPHeaderField: "If-None-Match") }
        if let lastModified { request.setValue(lastModified, forHTTPHeaderField: "If-Modified-Since") }
        let session = await currentSession()
        let (data, response) = try await session.data(for: request)
        let http = response as? HTTPURLResponse
        var outcome = try CtCore.applyList(
            id: id, status: http?.statusCode ?? 0, body: data,
            etag: http?.value(forHTTPHeaderField: "ETag"),
            lastModified: http?.value(forHTTPHeaderField: "Last-Modified"))
        while let urls = ((outcome as? [String: Any])?["NeedsIncludes"] as? [String: Any])?["urls"] as? [String] {
            for include in urls {
                guard let includeURL = URL(string: include) else { continue }
                let (body, _) = try await session.data(for: URLRequest(url: includeURL, timeoutInterval: 20))
                outcome = try CtCore.applyInclude(id: id, url: include, body: body)
            }
        }
        return (outcome as? [String: Any])?["Updated"] != nil
    }

    static func engine(_ status: Any?) -> Engine? {
        // EngineStatus is an externally tagged enum: "Loading" or {"Ready": {"rules": …}}.
        if let kind = status as? String { return Engine(kind: kind, rules: 0) }
        guard let tagged = status as? [String: Any], let (kind, body) = tagged.first else { return nil }
        let b = body as? [String: Any] ?? [:]
        return Engine(kind: kind, rules: b["rules"] as? Int ?? 0, lists: b["lists"] as? Int ?? 0,
                      builtAtMs: (b["built_at_ms"] as? NSNumber)?.int64Value ?? 0, message: b["message"] as? String)
    }
}
