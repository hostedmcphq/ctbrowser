import Foundation
import WebKit

/// WebKit's disk cache of every profile (`Library/Caches/<bundle>/WebKit`: the HTTP cache, service
/// worker caches; profiles other than Main below `WebsiteDataStore`). WebKit sizes it from the free space and has no setting for it, so past
/// `limit` the browser clears it when the app goes away, at most every six hours (Android's
/// `WebCache`, docs/09 §2.3 rule 6). Cookies and site data stay.
enum WebCache {
    static let limit: Int64 = 100 * 1024 * 1024
    private static let every: TimeInterval = 6 * 3600
    private static let lastKey = "web_cache_checked_at"

    static var directory: URL {
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
            .appending(path: Bundle.main.bundleIdentifier ?? "com.ctbrowser").appending(path: "WebKit")
    }

    static func size(of dir: URL) -> Int64 {
        guard let files = FileManager.default.enumerator(at: dir, includingPropertiesForKeys: [.fileSizeKey, .isRegularFileKey])
        else { return 0 }
        var total: Int64 = 0
        for case let url as URL in files {
            guard let v = try? url.resourceValues(forKeys: [.fileSizeKey, .isRegularFileKey]), v.isRegularFile == true else { continue }
            total += Int64(v.fileSize ?? 0)
        }
        return total
    }

    static func over(_ dir: URL, limit: Int64 = limit) -> Bool { size(of: dir) > limit }

    static func due(last: Date?, now: Date) -> Bool {
        guard let last else { return true }
        return now.timeIntervalSince(last) >= every
    }

    /// When the app goes away: counts the folder off the main thread and clears the cache types
    /// only when it is over the limit.
    @MainActor
    static func trimIfNeeded(now: Date = Date()) {
        let defaults = UserDefaults.standard
        guard due(last: defaults.object(forKey: lastKey) as? Date, now: now) else { return }
        defaults.set(now, forKey: lastKey)
        let dir = directory
        Task.detached(priority: .background) {
            guard over(dir) else { return }
            await clear()
        }
    }

    @MainActor
    private static func clear() async {
        for profile in Profiles.shared.all {
            await Profiles.shared.store(profile.id).removeData(
                ofTypes: [WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeMemoryCache, WKWebsiteDataTypeFetchCache],
                modifiedSince: .distantPast)
        }
    }
}
