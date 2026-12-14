import Foundation

/// Looks up the addresses of a host name for the Secure DNS proxy.
protocol Resolver: AnyObject, Sendable {
    /// IP literals for `host`, IPv4 first; empty when nothing answered.
    func lookup(_ host: String, incognito: Bool) async -> [String]
    /// Forgets what incognito tabs looked up.
    func clearIncognito()
}

/// Resolvers offered in Settings (docs/09 §10, Android `DOH_RESOLVERS`); reachable by IP, so no
/// plain DNS is needed first.
let dohResolvers: [(id: String, label: String, urls: [String])] = [
    ("cloudflare", "Cloudflare", ["https://1.1.1.1/dns-query", "https://1.0.0.1/dns-query"]),
    ("quad9", "Quad9", ["https://9.9.9.9/dns-query", "https://149.112.112.112/dns-query"]),
    ("adguard", "AdGuard", ["https://94.140.14.14/dns-query", "https://94.140.15.15/dns-query"]),
    ("google", "Google", ["https://dns.google/dns-query"]),
]

/// DNS over HTTPS (RFC 8484, POST `application/dns-message`) with a TTL cache in memory, one for
/// normal tabs and one for incognito tabs (docs/07 §12). Port of Android `DohClient`.
final class DohClient: Resolver, @unchecked Sendable {
    private struct Entry {
        let addresses: [String]
        let expires: Date
    }

    /// Never through a proxy (it would be the Secure DNS proxy itself) and never cached.
    static let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.connectionProxyDictionary = [:]
        config.urlCache = nil
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        config.timeoutIntervalForRequest = 5
        config.waitsForConnectivity = false
        return URLSession(configuration: config)
    }()

    private let urls: [URL]
    private let session: URLSession
    private let lock = NSLock()
    private var caches: [[String: Entry]] = [[:], [:]]
    /// A resolver that just failed is skipped for a while, so each new site does not wait for it.
    private var downUntil: [URL: Date] = [:]

    init(urls: [URL], session: URLSession = DohClient.session) {
        self.urls = urls
        self.session = session
    }

    func clearIncognito() {
        lock.withLock { caches[1] = [:] }
    }

    func lookup(_ host: String, incognito: Bool) async -> [String] {
        let key = host.lowercased()
        let slot = incognito ? 1 : 0
        if let hit = lock.withLock({ caches[slot][key] }), hit.expires > Date() { return hit.addresses }
        for url in urls {
            if let until = lock.withLock({ downUntil[url] }), until > Date() { continue }
            let v4: (addresses: [String], ttl: Int)?
            do {
                v4 = try await query(url, key, DnsMessage.typeA)
            } catch {
                lock.withLock { downUntil[url] = Date().addingTimeInterval(30) }
                continue
            }
            lock.withLock { downUntil[url] = nil }
            // A server failure: the next resolver may answer.
            guard let v4 else { continue }
            let v6 = (try? await query(url, key, DnsMessage.typeAAAA)) ?? nil
            let all = v4.addresses + (v6?.addresses ?? [])
            let ttl = [v4.ttl, v6?.ttl ?? 0].filter { $0 > 0 }.min() ?? 60
            lock.withLock {
                if caches[slot].count >= 2000 { caches[slot] = [:] }
                caches[slot][key] = Entry(addresses: all, expires: Date().addingTimeInterval(Double(min(max(ttl, 30), 3600))))
            }
            return all
        }
        return []
    }

    /// One question; nil for a server failure, an error when the resolver could not be reached.
    private func query(_ url: URL, _ host: String, _ type: UInt16) async throws -> (addresses: [String], ttl: Int)? {
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/dns-message", forHTTPHeaderField: "Content-Type")
        request.setValue("application/dns-message", forHTTPHeaderField: "Accept")
        request.httpBody = DnsMessage.query(host: host, type: type)
        let (data, response) = try await session.data(for: request)
        guard (response as? HTTPURLResponse)?.statusCode == 200, data.count <= 65_535 else {
            throw URLError(.badServerResponse)
        }
        return DnsMessage.answers(data, type: type)
    }
}
