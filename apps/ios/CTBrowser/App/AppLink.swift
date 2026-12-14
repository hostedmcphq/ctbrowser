import UIKit

/// What a link from another app, a quick action or the widget asks for
/// (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.10, §3.11).
enum AppLink: Equatable {
    /// An `http(s)` address: a new normal tab.
    case open(URL)
    case newTab, incognito, search, voice, qr

    /// `http(s)` with a host, or `ctbrowser://new-tab|incognito|search|voice|qr`; nil for anything else.
    static func parse(_ url: URL) -> AppLink? {
        switch url.scheme?.lowercased() {
        case "http", "https":
            guard let host = url.host(), !host.isEmpty else { return nil }
            return .open(url)
        case "ctbrowser":
            switch url.host()?.lowercased() {
            case "new-tab": return .newTab
            case "incognito": return .incognito
            case "search": return .search
            case "voice": return .voice
            case "qr": return .qr
            default: return nil
            }
        default:
            return nil
        }
    }
}

/// Opening a link in another app (09 §11.5): `UIApplication.open` unless a test sets `opener`.
@MainActor
enum ExternalApps {
    /// Tests set this; nil asks the system.
    static var opener: ((URL) async -> Bool)?

    /// Schemes a scanned QR code may hand to another app (calls, mail, messages, maps).
    static let scanSchemes: Set<String> = ["tel", "mailto", "sms", "facetime", "facetime-audio", "maps"]

    /// True when an app took the link.
    static func open(_ url: URL) async -> Bool {
        if let opener { return await opener(url) }
        return await UIApplication.shared.open(url)
    }
}

/// Whether CTBrowser is the default browser (§3.10). Unknown (before iOS 18.2, or the
/// system's limit on asking) counts as no, so the Settings card shows.
@MainActor
enum DefaultBrowser {
    /// Tests set this; nil asks the system.
    static var override: Bool?

    static var isDefault: Bool {
        if let override { return override }
        if #available(iOS 18.2, *) {
            return (try? UIApplication.shared.isDefault(.webBrowser)) ?? false
        }
        return false
    }
}
