import Foundation

/// Numbers and times as Android's `Format` shows them.
enum Format {
    /// 352536 → 352,536 (the locale's grouping).
    static func digits(_ n: Int) -> String {
        NumberFormatter.localizedString(from: NSNumber(value: n), number: .decimal)
    }

    /// Unix milliseconds → "just now", "5 min ago", "3 h ago", "yesterday", "4 days ago".
    static func ago(_ ms: Int64, now: Date = Date()) -> String {
        let min = max(0, (Int64(now.timeIntervalSince1970 * 1000) - ms) / 60_000)
        switch min {
        case ..<1: return L("just_now")
        case ..<60: return L("x_min_ago", "\(min)")
        case ..<1440: return L("x_h_ago", "\(min / 60)")
        case ..<2880: return L("yesterday_lower")
        default: return L("x_days_ago", "\(min / 1440)")
        }
    }
}
