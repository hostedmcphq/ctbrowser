import StoreKit
import UIKit

/// The App Store's own rating dialog on the new tab page (docs/06 §18, Android's `ReviewPrompt`):
/// asked when the app is `afterDays` days old, has blocked `afterBlocked` requests in a year, has
/// been in front `afterForeground` seconds this time (not at launch), and at most every
/// `everyDays` days. Apple shows it at most three times a year and may show nothing.
enum ReviewPrompt {
    static let afterDays: TimeInterval = 3
    static let afterBlocked = 100
    static let everyDays: TimeInterval = 30
    static let afterForeground: TimeInterval = 120
    private static let day: TimeInterval = 86_400
    private static let askedKey = "review_asked_at"

    static func due(installedAt: Date?, now: Date, askedAt: Date?, foreground: TimeInterval, blocked: Int) -> Bool {
        guard let installedAt else { return false }
        return now.timeIntervalSince(installedAt) >= afterDays * day && blocked >= afterBlocked
            && foreground >= afterForeground && (askedAt.map { now.timeIntervalSince($0) >= everyDays * day } ?? true)
    }

    /// When the app's Documents folder was made: the install, as near as iOS tells.
    static var installedAt: Date? {
        let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        return (try? FileManager.default.attributesOfItem(atPath: docs.path(percentEncoded: false)))?[.creationDate] as? Date
    }

    /// The new tab page is showing (never incognito): asks when due. The year's blocked count is read
    /// only once everything else holds.
    @MainActor
    static func askIfDue(in scene: UIWindowScene?, foreground: TimeInterval, now: Date = Date()) {
        guard let scene else { return }
        let asked = UserDefaults.standard.object(forKey: askedKey) as? Date
        guard due(installedAt: installedAt, now: now, askedAt: asked, foreground: foreground, blocked: .max) else { return }
        let days = (try? CtCore.call("adblock.statsSummary", ["days": 365]) as? [[String: Any]]) ?? []
        let blocked = days.reduce(0) { $0 + (($1["requests_blocked"] as? NSNumber)?.intValue ?? 0) }
        guard due(installedAt: installedAt, now: now, askedAt: asked, foreground: foreground, blocked: blocked) else { return }
        UserDefaults.standard.set(now, forKey: askedKey)
        AppStore.requestReview(in: scene)
    }
}
