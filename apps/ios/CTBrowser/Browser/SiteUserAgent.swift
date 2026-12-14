import Foundation

/// User agent per site (docs/decisions/2026-12-07-setelan-via.md §5.2), Android `UserAgentChoice`.
/// WebKit gives the desktop string itself (`preferredContentMode`); only other strings go into
/// `customUserAgent`.
@MainActor
enum SiteUserAgent {
    struct Choice: Equatable {
        /// `customUserAgent`; nil for WebKit's own string.
        let custom: String?
        /// The desktop content mode.
        let desktop: Bool
    }

    /// The site's `choice` (`""`, `desktop`, `iphone`, `android`, `custom:<text>`) against the
    /// tab's Desktop site switch: the switch wins once flipped on the tab (`desktopChosen`); the
    /// site's choice wins over Desktop site by default. On iOS the iPhone choice is WebKit's own.
    static func choose(_ choice: String, presets: [String: String], desktopChosen: Bool, tabDesktop: Bool) -> Choice {
        let byTab = Choice(custom: nil, desktop: tabDesktop)
        if desktopChosen { return byTab }
        let text = choice.hasPrefix("custom:") ? choice.dropFirst(7).trimmingCharacters(in: .whitespaces) : ""
        switch choice {
        case "desktop": return Choice(custom: nil, desktop: true)
        case "iphone": return Choice(custom: nil, desktop: false)
        case "android": return presets["android"].map { Choice(custom: $0, desktop: false) } ?? byTab
        default: return text.isEmpty ? byTab : Choice(custom: text, desktop: false)
        }
    }

    /// The choice for `tab` at `url`, from the core's memory.
    static func choice(for tab: Tab, url: URL) -> Choice {
        let site = (try? CtCore.call("sites.getSiteSettings", ["url_or_host": url.absoluteString]) as? [String: Any])?["user_agent"] as? String
        return choose(site ?? "", presets: presets, desktopChosen: tab.desktopChosen, tabDesktop: tab.desktop)
    }

    /// The core's iPhone and Android strings (`sites.userAgentPresets`).
    static let presets: [String: String] = (try? CtCore.call("sites.userAgentPresets") as? [String: String]) ?? [:]
}
