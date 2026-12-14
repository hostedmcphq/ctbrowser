import UIKit

/// The menu on the app icon (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.11):
/// New tab, New incognito tab, and Scan QR code and Search by voice where the phone has them.
@MainActor
enum QuickActions {
    static let prefix = "com.ctbrowser."

    static func items(qr: Bool, voice: Bool) -> [UIApplicationShortcutItem] {
        var list: [(String, String, String)] = [
            ("new-tab", L("new_tab"), "plus.square"),
            ("incognito", L("new_incognito_tab"), "theatermasks"),
        ]
        if qr { list.append(("qr", L("scan_qr_code"), "qrcode.viewfinder")) }
        if voice { list.append(("voice", L("search_by_voice"), "mic")) }
        return list.map { type, title, symbol in
            UIApplicationShortcutItem(type: prefix + type, localizedTitle: title, localizedSubtitle: nil,
                                      icon: UIApplicationShortcutIcon(systemImageName: symbol), userInfo: nil)
        }
    }

    /// Puts the menu on the icon; the screen calls this when the mic comes or goes.
    static func install(voice: Bool) {
        UIApplication.shared.shortcutItems = items(qr: QrScanner.isAvailable, voice: voice)
    }
}

extension AppLink {
    /// A quick action's link: the same path as `ctbrowser://…` (§3.11).
    @MainActor
    static func from(shortcut: UIApplicationShortcutItem) -> AppLink? {
        guard shortcut.type.hasPrefix(QuickActions.prefix),
              let url = URL(string: "ctbrowser://" + shortcut.type.dropFirst(QuickActions.prefix.count)) else { return nil }
        return parse(url)
    }
}
