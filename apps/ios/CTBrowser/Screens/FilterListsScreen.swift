import UIKit

/// Settings › Ad blocking › Filter lists (Android `FilterListsScreen`, docs/09 §3.2): the catalog by
/// group, folded so the screen stays short. Changes apply once, when leaving.
@MainActor
final class FilterListsScreen: ListScreen {
    private weak var host: ScreenHost?
    private var dirty = false
    private var open: Set<String> = ["ads"]
    private var lists: [[String: Any]] = []

    private static let groups: [(id: String, icon: String, title: String, about: String)] = [
        ("ads", "rectangle.slash", L("ads"), L("banners_video_ads_and_ad_scripts")),
        ("privacy", "eye.slash", L("trackers"), L("analytics_tracking_pixels_and_link_tracking")),
        ("annoyances_light", "text.bubble", L("cookie_notices_and_app_banners"), L("consent_pop_ups_and_open_in")),
        ("annoyances", "hand.raised", L("other_annoyances"), L("social_widgets_pop_ups_newsletters_chat")),
        ("fixes", "wrench.adjustable", L("site_fixes"), L("keeps_pages_working_when_other_lists")),
        ("regional", "globe", L("regional"), L("ads_on_sites_in_one_language")),
        ("security", "exclamationmark.shield", L("malware_and_phishing"), "Large lists; Safe Browsing already covers most of this"),
        ("custom", "person", L("your_lists"), L("lists_you_added")),
    ]

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("filter_lists"))
    }

    override func viewDidLoad() {
        lists = (try? CtCore.call("filters.listFilters") as? [[String: Any]]) ?? []
        super.viewDidLoad()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        if isMovingFromParent { Task { await applyChanges() } }
    }

    /// The new selection goes to the engine and WebKit once, instead of a rebuild per switch.
    func applyChanges() async {
        guard dirty, let host else { return }
        dirty = false
        await host.adblock.listsChanged()
    }

    override func build() {
        note(L("downloaded_straight_from_their_open_source"))
        for group in Self.groups {
            let items = lists.filter { $0["group"] as? String == group.id }
            if items.isEmpty { continue }
            let on = items.filter { $0["enabled"] as? Bool == true }.count
            let expanded = open.contains(group.id)
            add(Tile(icon: group.icon, title: group.title, subtitle: group.about,
                     value: "\(on)/\(items.count)", expanded: expanded) { [weak self] in
                guard let self else { return }
                if self.open.contains(group.id) { self.open.remove(group.id) } else { self.open.insert(group.id) }
                self.reload()
            })
            guard expanded else { continue }
            let sorted = items.sorted {
                let a = $0["enabled"] as? Bool == true, b = $1["enabled"] as? Bool == true
                return a != b ? a : ($0["title"] as? String ?? "") < ($1["title"] as? String ?? "")
            }
            for list in sorted {
                guard let id = list["id"] as? String else { continue }
                // No icon: the list's name lines up under its group's title.
                add(Tile(icon: "", title: list["title"] as? String ?? id, subtitle: Self.detail(list),
                         isOn: list["enabled"] as? Bool == true, onSwitch: { [weak self] on in self?.setList(id, on) }))
            }
        }
    }

    /// One list on or off in the core; applied when leaving.
    func setList(_ id: String, _ on: Bool) {
        do {
            _ = try CtCore.call("filters.setListEnabled", ["id": id, "enabled": on])
        } catch {
            return reload()
        }
        dirty = true
        if let i = lists.firstIndex(where: { $0["id"] as? String == id }) { lists[i]["enabled"] = on }
    }

    private static func detail(_ l: [String: Any]) -> String {
        let enabled = l["enabled"] as? Bool == true
        if enabled, let error = l["last_error"] as? String { return L("last_update_failed_x", error) }
        guard let rules = l["rule_count"] as? Int else { return enabled ? L("downloads_with_the_next_update") : L("off") }
        guard let updated = (l["last_updated_at"] as? NSNumber)?.int64Value else { return L("x_rules", Format.digits(rules)) }
        return L("x_rules_updated_x", Format.digits(rules), Format.ago(updated))
    }
}
