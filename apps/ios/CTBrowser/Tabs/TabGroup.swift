import UIKit

/// Tabs kept together (docs/09 §11.1, Android `TabGroup`): one card in the switcher, a strip by
/// the bar. `color` indexes `colors`; "" as `title` shows "N tabs".
@MainActor
final class TabGroup {
    let id: String
    var title: String
    var color: Int
    var collapsed: Bool

    init(id: String = UUID().uuidString.lowercased(), title: String = "", color: Int, collapsed: Bool = false) {
        self.id = id
        self.title = title
        self.color = color
        self.collapsed = collapsed
    }

    /// Android `GROUP_COLORS`: DESIGN.md's site tints without the first, deep green one.
    nonisolated static let colors: [UInt32] = [0x34557A, 0x6B4E71, 0x8A4F2A, 0x2E6A80, 0x7A4148, 0x4A6633]
    /// Names of `colors` for VoiceOver and the colour row.
    nonisolated static let colorNames = ["color_blue", "color_purple", "color_brown", "color_teal", "color_rose", "color_green"]

    /// The group colour; on dark chrome lifted 30% toward white so a dot keeps 3:1 against the bar.
    nonisolated static func color(_ index: Int, dark: Bool) -> UIColor {
        let rgb = colors[min(max(index, 0), colors.count - 1)]
        func channel(_ shift: UInt32) -> CGFloat {
            let v = CGFloat((rgb >> shift) & 0xFF) / 255
            return dark ? v + (1 - v) * 0.3 : v
        }
        return UIColor(red: channel(16), green: channel(8), blue: channel(0), alpha: 1)
    }

    /// The group colour for chrome that follows the system look, or incognito chrome (always dark).
    nonisolated static func color(_ index: Int, incognito: Bool) -> UIColor {
        incognito ? color(index, dark: true) : UIColor { color(index, dark: $0.userInterfaceStyle == .dark) }
    }
}

/// A group's name: its title, or "N tabs" while it has none (Android `groupName`).
@MainActor
func groupName(_ group: TabGroup, count: Int) -> String {
    group.title.isEmpty ? LP("tabs_count", count) : group.title
}

/// A normal tab closed in this run or an earlier one (docs/09 §11.1).
struct RecentTab {
    let id: String
    let url: String
    let title: String
    /// Unix ms.
    let closedAt: Int64
    /// `WKWebView.interactionState`: the back list; nil for tabs from an earlier run.
    let state: Any?
}
