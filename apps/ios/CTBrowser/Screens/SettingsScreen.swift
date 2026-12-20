import UIKit

/// The search engines of the first run and Settings (Android `ENGINES`); DuckDuckGo is the default (ADR-20).
let searchEngines: [(String, String)] = [
    ("duckduckgo", "DuckDuckGo"), ("google", "Google"), ("bing", "Bing"),
    ("startpage", "Startpage"), ("ecosia", "Ecosia"), ("brave", "Brave Search"),
]

/// An engine's name: the app's own, or the host of an address of the person's own.
func searchEngineName(_ engine: String) -> String {
    searchEngines.first { $0.0 == engine }?.1 ?? ownEngineHost(engine) ?? "DuckDuckGo"
}

/// The host of an own engine's address; nil for the engines the app names.
func ownEngineHost(_ engine: String) -> String? {
    guard engine.contains("://"), let host = URL(string: engine.replacingOccurrences(of: "%s", with: "x"))?.host() else { return nil }
    return host.hasPrefix("www.") ? String(host.dropFirst(4)) : host
}

/// A language's name in that language, as Settings › Language shows it (Android `Language.SUPPORTED`).
func appLanguageName(_ code: String) -> String {
    let names = [
        "en": "English", "id": "Bahasa Indonesia", "es-419": "Español (Latinoamérica)", "pt-BR": "Português (Brasil)", "de": "Deutsch",
        "fr": "Français", "ru": "Русский", "tr": "Türkçe", "ja": "日本語", "ko": "한국어", "hi": "हिन्दी",
        "vi": "Tiếng Việt", "ar": "العربية",
    ]
    if let name = names[code] { return name }
    let locale = Locale(identifier: code)
    return locale.localizedString(forIdentifier: code)?.capitalized(with: locale) ?? code
}

/// The app's version for About and Settings.
var appVersion: String {
    Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "1.0"
}

/// Settings (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.1, Android `SettingsScreen.kt`):
/// a short list of groups, each on a screen of its own (docs/decisions/2026-12-07-settings-kategori.md);
/// only rows that work on iOS today, in Android's order. `group` nil is the list.
@MainActor
final class SettingsScreen: ListScreen {
    private weak var host: ScreenHost?
    private let group: String?
    private lazy var backup = BackupRestore(on: self, host: host)

    init(host: ScreenHost, group: String? = nil) {
        self.host = host
        self.group = group
        super.init(title: Self.title(group))
        if group != nil { navigationItem.largeTitleDisplayMode = .never }
    }

    /// Settings, or the group's name.
    static func title(_ group: String?) -> String {
        switch group {
        case "search": L("search")
        case "privacy": L("privacy_and_security")
        case "appearance": L("appearance")
        case "tabs": L("tabs_and_browsing")
        case "downloads": L("downloads")
        case "accessibility": L("accessibility")
        default: L("settings")
        }
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        // Back from a screen that changed a value (Ad blocking, Downloads).
        if isViewLoaded { reload() }
    }

    override func build() {
        let s = AppSettings.all
        func on(_ key: String) -> Bool { s[key] as? Bool ?? false }
        switch group {
        case "search": search(s, on)
        case "privacy": privacy(s, on)
        case "appearance": appearance(s, on)
        case "tabs": tabs(s, on)
        case "downloads": downloads(s, on)
        case "accessibility": accessibility(s, on)
        default: groups(s, on)
        }
    }

    private func groups(_ s: [String: Any], _ on: (String) -> Bool) {
        // Until iOS says CTBrowser is the default: its page in iOS Settings, where Default
        // Browser App is chosen (§3.10).
        if !DefaultBrowser.isDefault {
            add(Tile(icon: "globe", title: L("make_ctbrowser_your_default"), subtitle: L("links_from_other_apps_open_here"),
                     accent: true) {
                guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
                Task { _ = await ExternalApps.open(url) }
            })
        }
        add(Tile(icon: "shield", title: L("ad_blocking"),
                 subtitle: on("adblock") ? L("on_blocking_ads_and_trackers") : L("off"), accent: true) { [weak self] in
            self?.host?.show(.adblock)
        })
        // The core holds images, videos and list updates back (docs/superpowers/specs/2026-12-19-data-saver-design.md).
        let saver = s["data_saver"] as? String ?? "off"
        let saverChoices = [("off", L("off")), ("mobile", L("on_mobile_data")), ("always", L("always"))]
        add(Tile(icon: "wifi.slash", title: L("data_saver"), subtitle: saverChoices.first { $0.0 == saver }?.1) { [weak self] in
            self?.choose(L("data_saver"), message: L("data_saver_explained"), saverChoices, saver) { [weak self] picked in
                AppSettings.set("data_saver", picked)
                // The next images follow; open pages do not load again.
                self?.host?.browser.webViews.refreshRules()
            }
        })
        add(Tile(icon: "person.crop.circle", title: L("profiles"), subtitle: Profiles.shared.active.label) { [weak self] in
            self?.host?.show(.profiles)
        })
        let engine = s["search_engine"] as? String ?? "duckduckgo"
        add(Tile(icon: "magnifyingglass", title: L("search"), subtitle: searchEngineName(engine)) { [weak self] in
            self?.host?.show(.settingsGroup("search"))
        })
        for (name, icon, summary) in [("privacy", "lock", "settings_privacy_summary"), ("appearance", "circle.lefthalf.filled", "settings_appearance_summary"),
                                      ("tabs", "square.on.square", "settings_tabs_summary"), ("downloads", "arrow.down.circle", "settings_downloads_summary"),
                                      ("accessibility", "accessibility", "settings_accessibility_summary")] {
            add(Tile(icon: icon, title: Self.title(name), subtitle: L(summary)) { [weak self] in
                self?.host?.show(.settingsGroup(name))
            })
        }
        add(Tile(icon: "archivebox", title: L("backup_and_restore"), subtitle: L("backup_summary")) { [weak self] in
            self?.backup.show()
        })
        add(Tile(icon: "info.circle", title: L("about_ctbrowser"), subtitle: L("version_x", appVersion)) { [weak self] in
            self?.host?.show(.about)
        })
    }

    private func search(_ s: [String: Any], _ on: (String) -> Bool) {
        let engine = s["search_engine"] as? String ?? "duckduckgo"
        add(Tile(icon: "magnifyingglass", title: L("search_engine"),
                 value: searchEngineName(engine)) { [weak self] in self?.pickEngine(engine) })
        add(Tile(icon: "lightbulb", title: L("search_suggestions"), subtitle: L("sends_what_you_type_to_your"),
                 isOn: on("suggestions"), onSwitch: { AppSettings.set("suggestions", $0) }))
        add(Tile(icon: "chart.line.uptrend.xyaxis", title: L("trending_searches"), subtitle: L("trending_searches_explained"),
                 isOn: s["trending"] as? Bool ?? true, onSwitch: { AppSettings.set("trending", $0) }))
        note(L("search_keywords_note"))
    }

    private func privacy(_ s: [String: Any], _ on: (String) -> Bool) {
        add(Tile(icon: "trash", title: L("clear_browsing_data"), subtitle: L("history_cookies_and_cached_files")) { [weak self] in
            self?.host?.show(.clearData)
        })
        // Clear data on exit (docs/decisions/2026-12-07-setelan-via.md §5.3): at the next start on iOS.
        add(Tile(icon: "arrow.uturn.backward.circle", title: L("clear_data_on_exit"), subtitle: L("clear_data_on_exit_ios"),
                 isOn: on("clear_on_exit"), onSwitch: { AppSettings.set("clear_on_exit", $0) }))
        if on("clear_on_exit") {
            let kinds = ClearOnExit.types(s["clear_on_exit_types"] as? String ?? "tabs,history,cookies,cache")
            for (kind, icon, title) in [("tabs", "square.on.square", "open_tabs"), ("history", "clock.arrow.circlepath", "history"),
                                        ("cookies", "lock.doc", "cookies_and_site_data"), ("cache", "photo", "cached_images_and_files")] {
                add(Tile(icon: icon, title: L(title), isOn: kinds.contains(kind), onSwitch: { on in
                    AppSettings.set("clear_on_exit_types", ClearOnExit.with(AppSettings.string("clear_on_exit_types"), kind, on))
                }))
            }
        }
        add(Tile(icon: "slider.horizontal.3", title: L("site_settings"), subtitle: L("site_settings_explained_ios")) { [weak self] in
            self?.host?.show(.siteSettings)
        })
        add(Tile(icon: "lock", title: L("always_use_secure_connections"), subtitle: L("always_use_secure_connections_explained"),
                 isOn: on("https_first"), onSwitch: { AppSettings.set("https_first", $0) }))
        let dns = s["secure_dns"] as? String ?? "off"
        add(Tile(icon: "lock.shield", title: L("secure_dns"), subtitle: L("secure_dns_explained"),
                 value: Self.dnsLabel(dns)) { [weak self] in self?.pickSecureDns(dns) })
        if dns != "off" {
            add(Tile(icon: "exclamationmark.shield", title: L("only_secure_dns"), subtitle: L("only_secure_dns_explained"),
                     isOn: on("secure_dns_strict"), onSwitch: { AppSettings.set("secure_dns_strict", $0) }))
        }
        add(Tile(icon: "eye.slash", title: L("send_do_not_track"), subtitle: L("send_do_not_track_explained"),
                 isOn: on("do_not_track"), onSwitch: { AppSettings.set("do_not_track", $0) }))
        // docs/decisions/2026-12-07-setelan-via.md §5.4.
        add(Tile(icon: "hand.raised", title: L("ask_sites_not_to_sell_my_data"), subtitle: L("global_privacy_control"),
                 isOn: on("gpc"), onSwitch: { AppSettings.set("gpc", $0) }))
        add(Tile(icon: "video.slash", title: L("block_webrtc"), subtitle: L("block_webrtc_explained"),
                 isOn: on("block_webrtc"), onSwitch: { AppSettings.set("block_webrtc", $0) }))
        let canLock = host?.canLockIncognito ?? false
        add(Tile(icon: "faceid", title: L("lock_incognito_tabs"), subtitle: L("lock_incognito_tabs_explained"),
                 isOn: on("incognito_lock") && canLock, onSwitch: { [weak self] isOn in
            guard let self else { return }
            if isOn, !(self.host?.canLockIncognito ?? false) {
                self.showSnack(L("lock_incognito_needs_a_screen_lock"))
            } else {
                AppSettings.set("incognito_lock", isOn)
            }
            self.reload()
        }))
    }

    private func downloads(_ s: [String: Any], _ on: (String) -> Bool) {
        add(Tile(icon: "arrow.down.circle", title: L("downloads"), subtitle: L("files_you_downloaded_ios")) { [weak self] in
            self?.host?.show(.downloads)
        })
        add(Tile(icon: "pencil", title: L("ask_before_downloading"), subtitle: L("ask_before_downloading_explained"),
                 isOn: on("download_ask"), onSwitch: { AppSettings.set("download_ask", $0) }))
        let wifi = s["download_wifi_only_mb"] as? Int ?? 0
        add(Tile(icon: "clock", title: L("large_files_wait_for_wi_fi"), subtitle: L("large_files_wait_explained"),
                 value: wifi == 0 ? L("off") : L("over_x_mb", wifi)) { [weak self] in
            let options = [("0", L("off"))] + [20, 100, 500].map { ("\($0)", L("files_over_x_mb", $0)) }
            self?.choose(L("large_files_wait_for_wi_fi"), options, "\(wifi)") { AppSettings.set("download_wifi_only_mb", Int($0) ?? 0) }
        })
    }

    private func appearance(_ s: [String: Any], _ on: (String) -> Bool) {
        let theme = s["theme"] as? String ?? "system"
        add(Tile(icon: "circle.lefthalf.filled", title: L("theme"),
                 value: theme == "light" ? L("light") : theme == "dark" ? L("dark") : L("device")) { [weak self] in
            self?.choose(L("theme"), [("system", L("same_as_device")), ("light", L("light")), ("dark", L("dark"))], theme) {
                AppSettings.set("theme", $0)
            }
        })
        // iOS keeps the app's language in its own Settings page for the app (§3.13).
        add(Tile(icon: "character.bubble", title: L("language"),
                 value: appLanguageName(Bundle.main.preferredLocalizations.first ?? "en")) {
            guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
            Task { _ = await ExternalApps.open(url) }
        })
        let bottom = AppSettings.bool("address_bar_bottom")
        add(Tile(icon: bottom ? "rectangle.bottomthird.inset.filled" : "rectangle.topthird.inset.filled", title: L("address_bar"),
                 value: bottom ? L("bottom") : L("top")) { [weak self] in
            self?.choose(L("address_bar"), [("top", L("top")), ("bottom", L("bottom_within_thumb_reach"))], bottom ? "bottom" : "top") {
                AppSettings.set("address_bar_bottom", $0 == "bottom")
            }
        })
        add(Tile(icon: "rectangle.compress.vertical", title: L("hide_toolbar_when_scrolling"),
                 subtitle: L("hide_toolbar_when_scrolling_explained"),
                 isOn: on("hide_toolbar_on_scroll"), onSwitch: { AppSettings.set("hide_toolbar_on_scroll", $0) }))
        let voice = host?.voiceAvailable ?? false
        let shortcut = (s["toolbar_shortcut"] as? String).flatMap { $0.isEmpty || ($0 == "voice" && !voice) ? nil : $0 } ?? "new_tab"
        let buttons = [("new_tab", L("new_tab")), ("share", L("share")), ("bookmark", L("bookmark_this_page"))]
            + (voice ? [("voice", L("search_by_voice"))] : []) + [("none", L("none"))]
        add(Tile(icon: "button.horizontal.top.press", title: L("toolbar_button"),
                 value: buttons.first { $0.0 == shortcut }?.1 ?? L("new_tab")) { [weak self] in
            self?.choose(L("toolbar_button"), buttons, shortcut) { AppSettings.set("toolbar_shortcut", $0) }
        })
    }

    private func accessibility(_ s: [String: Any], _ on: (String) -> Bool) {
        let zoom = s["text_zoom"] as? Int ?? 100
        add(Tile(icon: "textformat.size", title: L("text_size"), subtitle: L("text_size_explained"),
                 value: L("x_percent", zoom)) { [weak self] in
            let sizes = [50, 75, 90, 100, 115, 130, 150, 175, 200, 250, 300].map { ("\($0)", L("x_percent", $0)) }
            self?.choose(L("text_size"), sizes, "\(zoom)") { AppSettings.set("text_zoom", Int($0) ?? 100) }
        })
        add(Tile(icon: "plus.magnifyingglass", title: L("force_enable_zoom"), subtitle: L("force_enable_zoom_explained"),
                 isOn: on("force_zoom"), onSwitch: { AppSettings.set("force_zoom", $0) }))
        add(Tile(icon: "hand.tap", title: L("haptic_feedback"), subtitle: L("haptic_feedback_explained"),
                 isOn: s["haptics"] as? Bool ?? true, onSwitch: { isOn in
            Haptics.enabled = isOn
            AppSettings.set("haptics", isOn)
        }))
    }

    private func tabs(_ s: [String: Any], _ on: (String) -> Bool) {
        let home = s["homepage"] as? String ?? ""
        add(Tile(icon: "house", title: L("homepage"),
                 value: home.isEmpty ? L("new_tab_page") : URL(string: home)?.host() ?? home) { [weak self] in
            self?.pickHomepage(home)
        })
        add(Tile(icon: "arrow.counterclockwise", title: L("reopen_tabs_on_start"), subtitle: L("incognito_tabs_never_reopen"),
                 isOn: on("restore_tabs"), onSwitch: { AppSettings.set("restore_tabs", $0) }))
        let live = s["max_live_tabs"] as? Int ?? 0
        add(Tile(icon: "memorychip", title: L("tabs_kept_in_memory"), subtitle: L("others_reload_when_you_open_them"),
                 value: live == 0 ? L("automatic") : "\(live)") { [weak self] in
            let options = [("0", L("automatic_from_this_device_s_memory")), ("3", "3"), ("5", "5"), ("8", "8")]
            self?.choose(L("tabs_kept_in_memory"), options, "\(live)") { AppSettings.set("max_live_tabs", Int($0) ?? 0) }
        })
        add(Tile(icon: "desktopcomputer", title: L("desktop_site_by_default"), subtitle: L("new_tabs_ask_sites_for_their"),
                 isOn: on("desktop_mode_default"), onSwitch: { AppSettings.set("desktop_mode_default", $0) }))
    }

    private func choose(_ title: String, message: String? = nil, _ options: [(String, String)], _ current: String,
                        repick: Set<String> = [], lead: ((String) -> UIView)? = nil, _ done: @escaping (String) -> Void) {
        let sheet = ChoiceSheet(title: title, message: message, options: options, selected: current, repick: repick, lead: lead) { [weak self] id in
            done(id)
            self?.reload()
        }
        present(sheet, animated: true)
    }

    /// The engines, and one of the person's own (docs/09 §11.2): its address, `%s` where the words go.
    private func pickEngine(_ engine: String) {
        let own = ownEngineHost(engine)
        choose(L("search_engine"), searchEngines + [("custom", L("custom_address"))], own == nil ? engine : "custom", repick: ["custom"],
               lead: { $0 == "custom" ? Sheet.siteIcon(own ?? "+", title: "") : Sheet.engineIcon($0) }) { [weak self] id in
            guard let self else { return }
            if id != "custom" { AppSettings.set("search_engine", id); return }
            let rule = L("search_engine_address_rule", "%s")
            promptSheet(on: self, title: L("search_engine"), placeholder: "https://example.com/search?q=%s", action: L("use_address"),
                        initial: own == nil ? "" : engine, url: true, message: rule) { [weak self] text in
                if let address = try? CtCore.call("omnibox.engineAddress", ["text": text]) as? String {
                    AppSettings.set("search_engine", address)
                    self?.reload()
                } else {
                    self?.showSnack(rule)
                }
            }
        }
    }

    /// Homepage (docs/09 §11.5): the new tab page, or an address of the person's own, read by the
    /// address bar's rules ("kompas.com" becomes https://kompas.com/).
    private func pickHomepage(_ home: String) {
        choose(L("homepage"), [("", L("new_tab_page")), ("custom", L("custom_address"))], home.isEmpty ? "" : "custom",
               repick: ["custom"]) { [weak self] id in
            guard let self else { return }
            if id.isEmpty { AppSettings.set("homepage", ""); return }
            promptSheet(on: self, title: L("homepage"), placeholder: "https://", action: L("use_address"),
                        initial: home.isEmpty ? "https://" : home, url: true) { [weak self] text in
                if let url = Self.homepageAddress(text) {
                    AppSettings.set("homepage", url)
                    self?.reload()
                } else {
                    self?.showSnack(L("homepage_must_be_a_web_address"))
                }
            }
        }
    }

    /// Off, a resolver's name, or the host of an address of the person's own.
    static func dnsLabel(_ choice: String) -> String {
        if choice == "off" || choice.isEmpty { return L("off") }
        if let known = dohResolvers.first(where: { $0.id == choice }) { return known.label }
        return URL(string: choice)?.host() ?? choice
    }

    /// Secure DNS (docs/09 §10.4): off, one of the resolvers, or an https:// address.
    private func pickSecureDns(_ current: String) {
        let options = [("off", L("off"))] + dohResolvers.map { ($0.id, $0.label) } + [("custom", L("custom_address"))]
        let selected = current.hasPrefix("https://") ? "custom" : current
        choose(L("secure_dns"), options, selected, repick: ["custom"]) { [weak self] id in
            guard let self else { return }
            if id != "custom" { AppSettings.set("secure_dns", id); return }
            promptSheet(on: self, title: L("secure_dns"), placeholder: "https://", action: L("save"),
                        initial: current.hasPrefix("https://") ? current : "https://", url: true) { [weak self] text in
                self?.setCustomDns(text)
            }
        }
    }

    /// An address of the person's own; the core refuses anything but https://.
    @discardableResult
    func setCustomDns(_ text: String) -> Bool {
        guard AppSettings.set("secure_dns", text) else {
            showSnack(L("secure_dns_address_must_start"))
            return false
        }
        reload()
        return true
    }

    /// Typed text as a homepage: an http(s) address without its fragment, else nil.
    static func homepageAddress(_ text: String) -> String? {
        guard let kind = try? CtCore.call("omnibox.classifyInput", ["text": text]) as? [String: Any],
              let url = (kind["Url"] as? [String: Any])?["url"] as? String, url.hasPrefix("http") else { return nil }
        return url.components(separatedBy: "#")[0]
    }
}
