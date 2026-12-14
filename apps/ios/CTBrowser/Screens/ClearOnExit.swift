import WebKit

/// Clear data on exit (docs/decisions/2026-12-07-setelan-via.md §5.3). iOS has no Exit (an app may
/// not close itself), so the data goes when the app starts again after being closed: history and
/// the saved session at once, before tabs come back; site data and cache before any page loads.
@MainActor
enum ClearOnExit {
    /// The kinds, in the core's order (`CLEAR_ON_EXIT_TYPES`).
    static let all = ["tabs", "history", "cookies", "cache"]

    /// `clear_on_exit_types` as a set; unknown kinds are dropped.
    static func types(_ csv: String) -> Set<String> {
        Set(csv.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter(all.contains))
    }

    /// `csv` with `kind` added or taken out, in the core's order.
    static func with(_ csv: String, _ kind: String, _ on: Bool) -> String {
        var now = types(csv)
        if on { now.insert(kind) } else { now.remove(kind) }
        return all.filter(now.contains).joined(separator: ",")
    }

    /// History and the saved session ("tabs" also empties the closed list); synchronous, so the
    /// session read after it is empty.
    static func clearStored(_ types: Set<String>) {
        if types.contains("history") { _ = try? CtCore.call("history.clearHistory", ["range": "All"]) }
        if types.contains("tabs") { _ = try? CtCore.call("settings.saveSession", ["session": [:] as [String: Any]]) }
    }

    /// Cookies and site data, and the cache, of the normal tabs ("All time").
    static func clearSiteData(_ types: Set<String>) async {
        await ClearData.clearSiteData(since: .distantPast, cookies: types.contains("cookies"), cache: types.contains("cache"),
                                      store: .default())
    }
}
