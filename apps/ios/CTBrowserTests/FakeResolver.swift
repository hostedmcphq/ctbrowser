import Foundation
@testable import CTBrowser

/// A `Resolver` from a fixed table, so pages reach the local test server through the Secure DNS
/// proxy without the internet. Records every lookup.
final class FakeResolver: Resolver, @unchecked Sendable {
    private let lock = NSLock()
    private let map: [String: [String]]
    private var log: [(host: String, incognito: Bool)] = []
    private(set) var cleared = 0

    init(_ map: [String: [String]]) {
        self.map = map
    }

    var calls: [(host: String, incognito: Bool)] {
        lock.withLock { log }
    }

    func lookup(_ host: String, incognito: Bool) async -> [String] {
        lock.withLock {
            log.append((host, incognito))
            return map[host] ?? []
        }
    }

    func clearIncognito() {
        lock.withLock { cleared += 1 }
    }
}
