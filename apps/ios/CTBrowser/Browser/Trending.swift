import Foundation

/// Trending searches of the person's country in the empty omnibox
/// (docs/decisions/2026-12-07-trending.md). Only the two-letter country goes to ctbrowser.com;
/// the list is kept on the phone and asked for again at most every three hours.
@MainActor
enum Trending {
    static let max = 6
    private nonisolated static let ttl: TimeInterval = 3 * 3600
    /// Tests use a store of their own.
    static var defaults: UserDefaults = .standard

    /// The terms of `/api/trending`'s answer: trimmed, no empty, repeated or control-character ones.
    nonisolated static func parse(_ data: Data, max: Int = 6) -> [String] {
        guard let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let terms = object["terms"] as? [Any] else { return [] }
        var out: [String] = []
        for case let term as String in terms {
            let t = term.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !t.isEmpty, t.count <= 100, !out.contains(t),
                  !t.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) }) else { continue }
            out.append(t)
            if out.count >= max { break }
        }
        return out
    }

    /// A list asked for in `cachedGeo` at `fetchedAt` needs asking again for `geo` at `now`; an
    /// `empty` one always does (the server had nothing that moment).
    nonisolated static func stale(fetchedAt: Date?, now: Date, cachedGeo: String, geo: String, empty: Bool = false) -> Bool {
        guard !empty, let fetchedAt, cachedGeo == geo else { return true }
        return now.timeIntervalSince(fetchedAt) > ttl
    }

    /// The region iOS is set to, in capitals; "" lets the server use the IP's country.
    nonisolated static func country(region: String?) -> String {
        guard let r = region, r.count == 2, r.allSatisfy(\.isLetter) else { return "" }
        return r.uppercased()
    }

    static var currentCountry: String { country(region: Locale.current.region?.identifier) }

    static func cached(geo: String) -> [String] {
        guard defaults.string(forKey: "ct.trending.geo") == geo, let data = defaults.data(forKey: "ct.trending.json") else { return [] }
        return parse(data)
    }

    static func needsFetch(geo: String, now: Date = Date()) -> Bool {
        stale(fetchedAt: defaults.object(forKey: "ct.trending.at") as? Date, now: now,
              cachedGeo: defaults.string(forKey: "ct.trending.geo") ?? "", geo: geo, empty: cached(geo: geo).isEmpty)
    }

    static func keep(geo: String, json: Data, at: Date) {
        defaults.set(geo, forKey: "ct.trending.geo")
        defaults.set(json, forKey: "ct.trending.json")
        defaults.set(at, forKey: "ct.trending.at")
    }

    /// Asks ctbrowser.com through the app's session (Secure DNS); keeps the answer, or returns the old list.
    static func fetch(geo: String) async -> [String] {
        guard let url = URL(string: "https://ctbrowser.com/api/trending" + (geo.isEmpty ? "" : "?geo=\(geo)")) else { return [] }
        var request = URLRequest(url: url, timeoutInterval: 4)
        request.httpShouldHandleCookies = false
        guard let (data, response) = try? await SecureDns.shared.appSession.data(for: request),
              (response as? HTTPURLResponse)?.statusCode == 200 else { return cached(geo: geo) }
        let terms = parse(data)
        // An empty answer is not kept: the next time the field opens asks again.
        guard !terms.isEmpty else { return cached(geo: geo) }
        keep(geo: geo, json: data, at: Date())
        return terms
    }
}
