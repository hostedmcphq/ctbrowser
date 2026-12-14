import UIKit

extension Notification.Name {
    /// A setting changed; `userInfo["key"]` names it.
    static let ctSettingsChanged = Notification.Name("ct.settingsChanged")
}

/// The core's settings (`settings.getSettings`, `settings.saveSettings`, docs/03): read whole,
/// change one value, write whole, because the core fills missing fields with defaults.
@MainActor
enum AppSettings {
    static var all: [String: Any] {
        (try? CtCore.call("settings.getSettings") as? [String: Any]) ?? [:]
    }

    static func bool(_ key: String) -> Bool { all[key] as? Bool ?? false }
    static func int(_ key: String) -> Int { all[key] as? Int ?? 0 }
    static func string(_ key: String) -> String { all[key] as? String ?? "" }

    /// Stores `value` under `key`; false when the core refused.
    @discardableResult
    static func set(_ key: String, _ value: Any) -> Bool {
        var values = all
        guard !values.isEmpty else { return false }
        values[key] = value
        do {
            _ = try CtCore.call("settings.saveSettings", ["settings": values])
        } catch {
            return false
        }
        NotificationCenter.default.post(name: .ctSettingsChanged, object: nil, userInfo: ["key": key])
        return true
    }

    /// Theme: Same as device, Light or Dark for the whole app.
    static func applyTheme(to window: UIWindow) {
        switch string("theme") {
        case "light": window.overrideUserInterfaceStyle = .light
        case "dark": window.overrideUserInterfaceStyle = .dark
        default: window.overrideUserInterfaceStyle = .unspecified
        }
    }
}
