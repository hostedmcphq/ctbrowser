package com.ctbrowser.settings

import android.net.Uri
import com.ctbrowser.R
import com.ctbrowser.browser.promptSheet
import com.ctbrowser.net.DOH_RESOLVERS
import com.ctbrowser.ui.Snack
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.core.Core
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.onboarding.ENGINES
import com.ctbrowser.onboarding.ENGINE_MARKS
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.SettingsTile
import com.ctbrowser.ui.choiceSheet
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.t
import androidx.webkit.WebViewFeature

/**
 * Settings (docs/10 §5): a short list of groups, each on a screen of its own
 * (docs/decisions/2026-12-07-settings-kategori.md); only what works today (ADR-19). [group] null
 * is the list, else `search`, `privacy`, `appearance`, `tabs`, `downloads` or `accessibility`.
 */
class SettingsScreen(private val browser: BrowserActivity, private val group: String? = null) :
    ListScreen(browser, browser.palette, title(group), { browser.navigator.pop() }) {
    private val s = browser.graph.settings
    private var defaultRow: SettingsTile? = null

    init {
        build()
    }

    // Back from the system dialog or settings screen: the answer may have changed.
    override fun onResume() = build()

    private fun build() {
        body.removeViews(1, body.childCount - 1)
        when (group) {
            null -> groups()
            "search" -> search()
            "privacy" -> privacy()
            "appearance" -> appearance()
            "tabs" -> tabs()
            "downloads" -> downloads()
            "accessibility" -> accessibility()
        }
    }

    private fun groups() {
        if (!DeviceInfo.isDefaultBrowser(activity)) {
            tile(R.drawable.ic_open_in_browser, t(R.string.make_ctbrowser_your_default), t(R.string.links_from_other_apps_open_here), accent = true) {
                browser.makeDefault()
            }
            divider()
        }
        tile(R.drawable.ic_shield, t(R.string.ad_blocking), if (s.adblock) t(R.string.on_blocking_ads_and_trackers) else t(R.string.off), accent = true) {
            browser.openScreen("adblock")
        }
        divider()
        dataSaver()
        divider()
        val profiles = browser.graph.profiles
        if (profiles.supported) {
            tile(R.drawable.ic_person, t(R.string.profiles), profiles.active.label(t(R.string.profile_main))) { browser.openScreen("profiles") }
            divider()
        }
        tile(R.drawable.ic_search, t(R.string.search), engineName()) {
            browser.openScreen("settings:search")
        }
        for ((name, icon, summary) in listOf(
            Triple("privacy", R.drawable.ic_lock, R.string.settings_privacy_summary),
            Triple("appearance", R.drawable.ic_contrast, R.string.settings_appearance_summary),
            Triple("tabs", R.drawable.ic_tab, R.string.settings_tabs_summary),
            Triple("downloads", R.drawable.ic_download, R.string.settings_downloads_summary),
            Triple("accessibility", R.drawable.ic_eyeglasses, R.string.settings_accessibility_summary),
        )) {
            divider()
            tile(icon, title(name), t(summary)) { browser.openScreen("settings:$name") }
        }
        divider()
        tile(R.drawable.ic_folder_zip, t(R.string.backup_and_restore), t(R.string.backup_summary)) { BackupRestore(browser) { build() }.show() }
        divider()
        tile(R.drawable.ic_info, t(R.string.about_ctbrowser), t(R.string.version_x, About.version())) { browser.openScreen("about") }
    }

    /** Data saver (docs/superpowers/specs/2026-12-19-data-saver-design.md): the core holds images, video and list updates. */
    private fun dataSaver() {
        val options = listOf("off" to t(R.string.off), "mobile" to t(R.string.on_mobile_data), "always" to t(R.string.always))
        tile(R.drawable.ic_wifi_off, t(R.string.data_saver), options.firstOrNull { it.first == s.dataSaver }?.second ?: t(R.string.off)) {
            choiceSheet(activity, p, t(R.string.data_saver), options, s.dataSaver, message = t(R.string.data_saver_explained)) { id ->
                s.set("data_saver", id) { build() }
            }
        }
    }

    private fun search() {
        val engine = tile(R.drawable.ic_search, t(R.string.search_engine), value = engineName()) {}
        engine.whenTapped {
            val own = s.searchEngine.takeIf { ownEngineHost(it) != null }
            choiceSheet(activity, p, t(R.string.search_engine), ENGINES + (OWN_ENGINE to t(R.string.custom_address)), if (own == null) s.searchEngine else OWN_ENGINE,
                repick = setOf(OWN_ENGINE), lead = { id ->
                    com.ctbrowser.browser.SiteIconView(activity, p).apply {
                        ENGINE_MARKS[id]?.let { setMark(it) } ?: set(own?.let { ownEngineHost(it) } ?: "+", null)
                    }
                }) { id -> if (id == OWN_ENGINE) ownEngine(own.orEmpty()) else s.set("search_engine", id) { build() } }
        }
        divider()
        tile(R.drawable.ic_lightbulb, t(R.string.search_suggestions), t(R.string.sends_what_you_type_to_your), checked = s.suggestions,
            onSwitch = { on -> s.set("suggestions", on) })
        divider()
        tile(R.drawable.ic_travel_explore, t(R.string.trending_searches), t(R.string.trending_searches_explained), checked = s.trending,
            onSwitch = { on -> s.set("trending", on) })
        note(t(R.string.search_keywords_note))
    }

    private fun engineName() = ENGINES.firstOrNull { it.first == s.searchEngine }?.second ?: ownEngineHost(s.searchEngine) ?: "DuckDuckGo"

    /** A search engine of the person's own (docs/09 §11.2): its address, `%s` where the words go. */
    private fun ownEngine(current: String) {
        val rule = t(R.string.search_engine_address_rule, "%s")
        promptSheet(activity, p, t(R.string.search_engine), "https://example.com/search?q=%s", t(R.string.use_address), initial = current, url = true, message = rule) { text ->
            val address = runCatching { Core.unwrap(CtCore.call("omnibox.engineAddress", org.json.JSONObject().put("text", text).toString())) as? String }.getOrNull()
            if (address == null) Snack.show(activity.findViewById(android.R.id.content), p, rule)
            else s.set("search_engine", address) { build() }
        }
    }

    private fun privacy() {
        tile(R.drawable.ic_delete_sweep, t(R.string.clear_browsing_data), t(R.string.history_cookies_and_cached_files)) { browser.openScreen("clear") }
        divider()
        clearOnExit()
        divider()
        tile(R.drawable.ic_tune, t(R.string.site_settings), t(R.string.site_settings_explained)) { browser.openScreen("site_settings") }
        divider()
        tile(R.drawable.ic_lock, t(R.string.always_use_secure_connections), t(R.string.always_use_secure_connections_explained),
            checked = s.httpsFirst, onSwitch = { on -> s.set("https_first", on) })
        if (browser.graph.secureDns.supported) secureDns()
        divider()
        tile(R.drawable.ic_visibility_off, t(R.string.send_do_not_track), t(R.string.send_do_not_track_explained),
            checked = s.doNotTrack, onSwitch = { on -> s.set("do_not_track", on) })
        divider()
        // docs/decisions/2026-12-07-setelan-via.md §5.4.
        tile(R.drawable.ic_visibility_off, t(R.string.ask_sites_not_to_sell_my_data), t(R.string.global_privacy_control),
            checked = s.gpc, onSwitch = { on -> s.set("gpc", on) })
        divider()
        tile(R.drawable.ic_wifi_off, t(R.string.block_webrtc), t(R.string.block_webrtc_explained),
            checked = s.blockWebrtc, onSwitch = { on -> s.set("block_webrtc", on) })
        if (android.os.Build.VERSION.SDK_INT >= 28 && com.ctbrowser.core.DeviceInfo.multiProfile) {
            divider()
            tile(R.drawable.ic_fingerprint, t(R.string.lock_incognito_tabs), t(R.string.lock_incognito_tabs_explained),
                checked = s.incognitoLock && browser.canLockIncognito(), onSwitch = { on ->
                    if (on && !browser.canLockIncognito()) {
                        Snack.show(activity.findViewById(android.R.id.content), p, t(R.string.lock_incognito_needs_a_screen_lock))
                        build()
                    } else s.set("incognito_lock", on)
                })
        }
    }

    private fun downloads() {
        tile(R.drawable.ic_download, t(R.string.downloads), t(R.string.files_you_downloaded)) { browser.openScreen("downloads") }
        divider()
        tile(R.drawable.ic_edit, t(R.string.ask_before_downloading), t(R.string.ask_before_downloading_explained), checked = s.downloadAsk,
            onSwitch = { on -> s.set("download_ask", on) })
        divider()
        val wifi = s.downloadWifiOnlyMb
        tile(R.drawable.ic_schedule, t(R.string.large_files_wait_for_wi_fi), t(R.string.large_files_wait_explained),
            value = if (wifi == 0) t(R.string.off) else t(R.string.over_x_mb, wifi)) {
            val options = listOf("0" to t(R.string.off)) + listOf(20, 100, 500).map { "$it" to t(R.string.files_over_x_mb, it) }
            choiceSheet(activity, p, t(R.string.large_files_wait_for_wi_fi), options, wifi.toString()) { id ->
                s.set("download_wifi_only_mb", id.toInt()) { build() }
            }
        }
    }

    private fun appearance() {
        tile(R.drawable.ic_contrast, t(R.string.theme), value = when (s.theme) { "light" -> t(R.string.light); "dark" -> t(R.string.dark); else -> t(R.string.device) }) {
            choiceSheet(activity, p, t(R.string.theme), listOf("system" to t(R.string.same_as_device), "light" to t(R.string.light), "dark" to t(R.string.dark)), s.theme) { id ->
                s.set("theme", id) // the browser recreates itself with the new palette
            }
        }
        divider()
        val language = Language.current(activity)
        tile(R.drawable.ic_language, t(R.string.language), value = Language.SUPPORTED.firstOrNull { it.first == language }?.second ?: t(R.string.device_language)) {
            choiceSheet(activity, p, t(R.string.language), listOf("" to t(R.string.device_language)) + Language.SUPPORTED, language) { id ->
                Language.set(browser, id)
            }
        }
        divider()
        tile(if (s.addressBarBottom) R.drawable.ic_vertical_align_bottom else R.drawable.ic_vertical_align_top, t(R.string.address_bar),
            value = if (s.addressBarBottom) t(R.string.bottom) else t(R.string.top)) {
            choiceSheet(activity, p, t(R.string.address_bar), listOf("top" to t(R.string.top), "bottom" to t(R.string.bottom_within_thumb_reach)),
                if (s.addressBarBottom) "bottom" else "top") { id -> s.set("address_bar_bottom", id == "bottom") { build() } }
        }
        divider()
        tile(R.drawable.ic_expand_more, t(R.string.hide_toolbar_when_scrolling), t(R.string.hide_toolbar_when_scrolling_explained),
            checked = s.hideToolbarOnScroll, onSwitch = { on -> s.set("hide_toolbar_on_scroll", on) })
        if (WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING)) {
            divider()
            tile(R.drawable.ic_dark_mode, t(R.string.dark_mode_for_sites), t(R.string.dark_mode_for_sites_explained),
                checked = s.darkSites, onSwitch = { on -> s.set("dark_sites", on) })
        }
        divider()
        val buttons = listOf("new_tab" to t(R.string.new_tab), "share" to t(R.string.share), "bookmark" to t(R.string.bookmark_this_page)) +
            (if (browser.omniboxVoice) listOf("voice" to t(R.string.search_by_voice)) else emptyList()) + ("none" to t(R.string.none))
        tile(R.drawable.ic_smart_button, t(R.string.toolbar_button), value = buttons.firstOrNull { it.first == s.toolbarShortcut }?.second ?: t(R.string.new_tab)) {
            choiceSheet(activity, p, t(R.string.toolbar_button), buttons, s.toolbarShortcut) { id -> s.set("toolbar_shortcut", id) { build() } }
        }
    }

    private fun accessibility() {
        tile(R.drawable.ic_format_size, t(R.string.text_size), t(R.string.text_size_explained), value = t(R.string.x_percent, s.textZoom)) {
            val sizes = listOf(50, 75, 90, 100, 115, 130, 150, 175, 200, 250, 300).map { "$it" to t(R.string.x_percent, it) }
            choiceSheet(activity, p, t(R.string.text_size), sizes, s.textZoom.toString()) { id -> s.set("text_zoom", id.toInt()) { build() } }
        }
        divider()
        tile(R.drawable.ic_zoom_in, t(R.string.force_enable_zoom), t(R.string.force_enable_zoom_explained),
            checked = s.forceZoom, onSwitch = { on -> s.set("force_zoom", on) })
        divider()
        tile(R.drawable.ic_smart_button, t(R.string.haptic_feedback), t(R.string.haptic_feedback_explained),
            checked = s.haptics, onSwitch = { on -> com.ctbrowser.ui.HapticSwitch.on = on; s.set("haptics", on) })
    }

    private fun tabs() {
        homepage()
        divider()
        tile(R.drawable.ic_restart_alt, t(R.string.reopen_tabs_on_start), t(R.string.incognito_tabs_never_reopen), checked = s.restoreTabs,
            onSwitch = { on -> s.set("restore_tabs", on) })
        divider()
        tile(R.drawable.ic_memory, t(R.string.tabs_kept_in_memory), t(R.string.others_reload_when_you_open_them),
            value = if (s.maxLiveTabs == 0) t(R.string.automatic) else s.maxLiveTabs.toString()) {
            choiceSheet(activity, p, t(R.string.tabs_kept_in_memory),
                listOf("0" to t(R.string.automatic_from_this_device_s_memory), "3" to "3", "5" to "5", "8" to "8"), s.maxLiveTabs.toString()) { id ->
                s.set("max_live_tabs", id.toInt()) { build() }
            }
        }
        divider()
        tile(R.drawable.ic_desktop_windows, t(R.string.desktop_site_by_default), t(R.string.new_tabs_ask_sites_for_their),
            checked = s.desktopModeDefault, onSwitch = { on -> s.set("desktop_mode_default", on) })
    }

    companion object {
        private const val OWN_ENGINE = "custom"

        /** The host an own engine's address is shown by; null for the engines the app names. */
        fun ownEngineHost(engine: String): String? = if ("://" in engine) Uri.parse(engine).host?.removePrefix("www.") else null

        /** The screen's title: Settings, or the group's name. */
        fun title(group: String?): String = t(when (group) {
            "search" -> R.string.search
            "privacy" -> R.string.privacy_and_security
            "appearance" -> R.string.appearance
            "tabs" -> R.string.tabs_and_browsing
            "downloads" -> R.string.downloads
            "accessibility" -> R.string.accessibility
            else -> R.string.settings
        })
    }

    /** Homepage (docs/09 §11.5): the new tab page, or an address of the person's own. */
    private fun homepage() {
        val home = s.homepage
        tile(R.drawable.ic_home, t(R.string.homepage), value = if (home.isEmpty()) t(R.string.new_tab_page) else Uri.parse(home).host ?: home) {
            val options = listOf("" to t(R.string.new_tab_page), "custom" to t(R.string.custom_address))
            choiceSheet(activity, p, t(R.string.homepage), options, if (home.isEmpty()) "" else "custom", repick = setOf("custom")) { id ->
                if (id.isEmpty()) return@choiceSheet s.set("homepage", "") { build() }
                promptSheet(activity, p, t(R.string.homepage), "https://", t(R.string.use_address), initial = home.ifEmpty { "https://" }, url = true) { text ->
                    // The address bar's rules: "kompas.com" becomes https://kompas.com/.
                    val url = runCatching { org.json.JSONObject(com.ctbrowser.core.CtCore.classifyInput(text)).optJSONObject("Url")?.optString("url") }.getOrNull()?.substringBefore('#')
                    if (url == null || !url.startsWith("http")) Snack.show(activity.findViewById(android.R.id.content), p, t(R.string.homepage_must_be_a_web_address))
                    else s.set("homepage", url) { build() }
                }
            }
        }
    }

    /** Secure DNS (docs/09 §10): off, a known resolver, or an address of the person's own. */
    /** Clear data on exit and its kinds (docs/decisions/2026-12-07-setelan-via.md §5.3). */
    private fun clearOnExit() {
        val s = browser.graph.settings
        tile(R.drawable.ic_delete_sweep, t(R.string.clear_data_on_exit), t(R.string.clear_data_on_exit_explained),
            checked = s.clearOnExit, onSwitch = { on -> s.set("clear_on_exit", on) { build() } })
        if (!s.clearOnExit) return
        val kinds = ClearOnExit.types(s.clearOnExitTypes)
        for ((kind, icon, title) in listOf(
            Triple("tabs", R.drawable.ic_tab, R.string.open_tabs),
            Triple("history", R.drawable.ic_history, R.string.history),
            Triple("cookies", R.drawable.ic_cookie, R.string.cookies_and_site_data),
            Triple("cache", R.drawable.ic_image, R.string.cached_images_and_files),
        )) {
            tile(icon, t(title), checked = kind in kinds, onSwitch = { on ->
                s.set("clear_on_exit_types", ClearOnExit.with(browser.graph.settings.clearOnExitTypes, kind, on))
            }).tag = "clear_on_exit_$kind"
        }
    }

    private fun secureDns() {
        val choice = s.secureDns
        val custom = choice.startsWith("https://")
        val value = when {
            choice == "off" -> t(R.string.off)
            custom -> Uri.parse(choice).host ?: t(R.string.custom_resolver)
            else -> DOH_RESOLVERS.firstOrNull { it.id == choice }?.label ?: t(R.string.off)
        }
        divider()
        tile(R.drawable.ic_dns, t(R.string.secure_dns), t(R.string.secure_dns_explained), value = value) {
            val options = listOf("off" to t(R.string.off)) + DOH_RESOLVERS.map { it.id to it.label } + ("custom" to t(R.string.custom_resolver))
            choiceSheet(activity, p, t(R.string.secure_dns), options, if (custom) "custom" else choice, repick = setOf("custom")) { id ->
                if (id != "custom") return@choiceSheet s.set("secure_dns", id) { build() }
                promptSheet(activity, p, t(R.string.custom_resolver_title), t(R.string.custom_resolver_hint), t(R.string.use_address),
                    initial = if (custom) choice else "https://", url = true) { url ->
                    if (!url.startsWith("https://") || Uri.parse(url).host.isNullOrEmpty()) {
                        Snack.show(activity.findViewById(android.R.id.content), p, t(R.string.secure_dns_address_must_start))
                    } else s.set("secure_dns", url) { build() }
                }
            }
        }
        if (choice != "off") {
            divider()
            tile(R.drawable.ic_lock, t(R.string.only_secure_dns), t(R.string.only_secure_dns_explained), checked = s.secureDnsStrict,
                onSwitch = { on -> s.set("secure_dns_strict", on) })
        }
    }
}
