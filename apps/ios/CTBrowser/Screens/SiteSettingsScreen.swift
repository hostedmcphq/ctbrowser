import UIKit

/// What a site may do on iOS today (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.3,
/// camera and microphone from ...-fitur-halaman.md §3.9): the core's `SitePermission` names, the
/// setting holding the default (the site's field), the title, the icon, and whether the default
/// asks instead of following a switch in All sites.
let sitePermissions: [(name: String, setting: String, title: String, icon: String, asks: Bool)] = [
    ("Javascript", "javascript", L("javascript"), "chevron.left.forwardslash.chevron.right", false),
    ("Popups", "popups", L("pop_ups_and_redirects"), "arrow.up.forward.square", false),
    ("Camera", "camera", L("camera"), "camera", true),
    ("Microphone", "microphone", L("microphone"), "mic", true),
    ("Images", "images", L("images"), "photo", false),
]

/// Images for every site (docs/decisions/2026-12-07-setelan-via.md §5.5): the setting's values and their names.
let imageChoices = [("always", L("always")), ("wifi", L("only_on_wi_fi")), ("never", L("never"))]

/// Settings › Site settings (Android `SiteSettingsScreen`): the defaults for every site, and the
/// sites someone changed, each opening `SiteDetailScreen`.
@MainActor
final class SiteSettingsScreen: ListScreen {
    private weak var host: ScreenHost?

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("site_settings"))
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        if isViewLoaded { reload() }
    }

    override func build() {
        let s = AppSettings.all
        section(L("all_sites"))
        add(Tile(icon: "chevron.left.forwardslash.chevron.right", title: L("javascript"), subtitle: L("javascript_explained"),
                 isOn: s["javascript"] as? Bool ?? true, onSwitch: { [weak self] on in
                     AppSettings.set("javascript", on)
                     self?.host?.browser.siteSettingsChanged(nil)
                 }))
        add(Tile(icon: "arrow.up.forward.square", title: L("pop_ups_and_redirects"), subtitle: L("pop_ups_explained"),
                 isOn: s["popups"] as? Bool ?? false, onSwitch: { [weak self] on in
                     AppSettings.set("popups", on)
                     self?.host?.browser.siteSettingsChanged(nil)
                 }))
        let images = s["images"] as? String ?? "always"
        // The data saver goes before this choice: said here, or "Always" would look broken.
        let held = images != "never" && host?.browser.webViews.savesData() == true
        add(Tile(icon: "photo", title: L("images"), subtitle: held ? L("held_by_data_saver") : nil,
                 value: imageChoices.first { $0.0 == images }?.1) { [weak self] in
            guard let self else { return }
            let sheet = ChoiceSheet(title: L("images"), options: imageChoices, selected: images) { [weak self] picked in
                AppSettings.set("images", picked)
                // The next images follow; open pages do not load again.
                self?.host?.browser.webViews.refreshRules()
                self?.reload()
            }
            self.present(sheet, animated: true)
        })
        note(L("camera_microphone_location_ask"))
        section(L("changed_sites"))
        let sites = (try? CtCore.call("sites.listSiteSettings") as? [[String: Any]]) ?? []
        guard !sites.isEmpty else { return note(L("sites_you_change_show_here_ios")) }
        for site in sites {
            guard let name = site["host"] as? String else { continue }
            add(Tile(icon: "globe", title: name, subtitle: Self.summary(site)) { [weak self] in
                self?.host?.show(.site(name))
            })
        }
        add(Tile(icon: "arrow.counterclockwise", title: L("reset_all_sites")) { [weak self] in
            guard let self else { return }
            confirmSheet(on: self, title: L("reset_all_sites_question"), message: L("reset_all_sites_explained"),
                         action: L("reset"), symbol: "arrow.counterclockwise") { [weak self] in self?.resetAll() }
        })
    }

    /// Every site back to the defaults above, ads blocked everywhere again.
    func resetAll() {
        do {
            _ = try CtCore.call("sites.resetAllSiteSettings")
        } catch {
            return
        }
        host?.browser.siteSettingsChanged(nil)
        reload()
    }

    /// "Ads allowed, JavaScript blocked": what differs from the defaults.
    static func summary(_ site: [String: Any]) -> String {
        var parts: [String] = []
        if site["adblock"] as? Bool == false { parts.append(L("ads_allowed")) }
        for p in sitePermissions {
            switch site[p.setting] as? String {
            case "Allow": parts.append(L("x_allowed", p.title))
            case "Block": parts.append(L("x_blocked", p.title))
            default: break
            }
        }
        return parts.joined(separator: ", ")
    }
}

/// One site's settings (Android `SiteDetailScreen`): ads, each permission, and Reset. Its open
/// pages reload when the screen closes.
@MainActor
final class SiteDetailScreen: ListScreen {
    private weak var host: ScreenHost?
    private let site: String
    private var changed = false

    /// `site`: an address or a host; the core keys it by its registrable domain.
    init(host: ScreenHost, site: String) {
        self.host = host
        let key = (try? CtCore.call("sites.getSiteSettings", ["url_or_host": site]) as? [String: Any])?["host"] as? String
        self.site = key ?? site
        super.init(title: self.site)
        navigationItem.largeTitleDisplayMode = .never
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        if isMovingFromParent, changed { host?.browser.siteSettingsChanged(site) }
    }

    override func build() {
        let values = (try? CtCore.call("sites.getSiteSettings", ["url_or_host": site]) as? [String: Any]) ?? [:]
        add(Tile(icon: "shield", title: L("block_ads_on_this_site"), subtitle: L("turn_off_if_the_page_looks_2"),
                 accent: true, isOn: values["adblock"] as? Bool ?? true, onSwitch: { [weak self] on in self?.setAds(on) }))
        addUserAgent(values["user_agent"] as? String ?? "")
        section(L("permissions"))
        let defaults = AppSettings.all
        for p in sitePermissions {
            let state = values[p.setting] as? String ?? "Default"
            let byDefault = L(p.asks ? "ask_default" : Self.defaultKey(p.setting, defaults))
            let value = state == "Allow" ? L("allowed") : state == "Block" ? L("blocked") : byDefault
            add(Tile(icon: p.icon, title: p.title, value: value) { [weak self] in
                guard let self else { return }
                let sheet = ChoiceSheet(title: p.title, options: [("Default", byDefault), ("Allow", L("allow")), ("Block", L("block"))],
                                        selected: state) { [weak self] picked in self?.setPermission(p.name, picked) }
                self.present(sheet, animated: true)
            })
        }
        note(L("site_changes_apply_on_reload"))
        add(Tile(icon: "arrow.counterclockwise", title: L("reset_site")) { [weak self] in
            guard let self else { return }
            confirmSheet(on: self, title: L("reset_x_question", self.site), message: L("reset_site_explained"),
                         action: L("reset"), symbol: "arrow.counterclockwise") { [weak self] in self?.reset() }
        })
    }

    /// What every site gets now: a switch's state, or the core's answer for images, which follow
    /// the images setting and the data saver.
    private static func defaultKey(_ setting: String, _ defaults: [String: Any]) -> String {
        guard setting == "images" else { return defaults[setting] as? Bool == true ? "allowed_default" : "blocked_default" }
        switch (try? CtCore.call("sites.sitePermission", ["url": "", "permission": "Images"])) as? String {
        case "Block": return "blocked_default"
        case "Default": return "only_on_wi_fi_default"
        default: return "allowed_default"
        }
    }

    /// User agent for the site (docs/decisions/2026-12-07-setelan-via.md §5.2); its pages reload on leaving.
    private func addUserAgent(_ current: String) {
        let options = [("", L("ua_default")), ("desktop", L("desktop_site")), ("iphone", "iPhone"), ("android", "Android"),
                       ("custom", L("ua_custom"))]
        let picked = current.hasPrefix("custom:") ? "custom" : current
        let value = picked == "custom" ? String(current.dropFirst(7)) : options.first { $0.0 == picked }?.1
        add(Tile(icon: "desktopcomputer", title: L("user_agent"), value: value) { [weak self] in
            guard let self else { return }
            let sheet = ChoiceSheet(title: L("user_agent"), options: options, selected: picked, repick: ["custom"]) { [weak self] choice in
                guard let self else { return }
                guard choice == "custom" else { return self.setUserAgent(choice) }
                promptSheet(on: self, title: L("custom_user_agent"), placeholder: "Mozilla/5.0 (…)", action: L("save"),
                            initial: current.hasPrefix("custom:") ? String(current.dropFirst(7)) : "") { [weak self] text in
                    self?.setUserAgent("custom:" + text)
                }
            }
            self.present(sheet, animated: true)
        })
    }

    func setUserAgent(_ value: String) {
        do {
            _ = try CtCore.call("sites.setSiteUserAgent", ["url_or_host": site, "value": value])
            changed = true
        } catch {
            showSnack(L("user_agent_not_valid"))
        }
        reload()
    }

    /// `permission`: the core's name ("Javascript", "Popups"); `state`: Default, Allow or Block.
    func setPermission(_ permission: String, _ state: String) {
        do {
            _ = try CtCore.call("sites.setSitePermission", ["url_or_host": site, "permission": permission, "state": state])
            changed = true
        } catch {}
        reload()
    }

    func setAds(_ on: Bool) {
        do {
            _ = try CtCore.call("adblock.setSiteEnabled", ["url_or_host": site, "enabled": on])
            changed = true
        } catch {}
        reload()
    }

    private func reset() {
        do {
            _ = try CtCore.call("sites.resetSiteSettings", ["url_or_host": site])
            changed = true
        } catch {}
        navigationController?.popViewController(animated: true)
    }
}
