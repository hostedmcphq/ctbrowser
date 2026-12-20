package com.ctbrowser.settings

import com.ctbrowser.core.Core
import com.ctbrowser.ui.Theme
import org.json.JSONObject

/**
 * App settings mirrored from the core (docs/03 §6.8). The whole object is kept as JSON so fields
 * added in Rust survive a save from an older screen; writes go to Rust first, then listeners.
 */
class SettingsStore(private val core: Core, initial: JSONObject) {
    var json: JSONObject = initial
        private set
    private val listeners = mutableListOf<(JSONObject) -> Unit>()

    init {
        Theme.mode = theme
    }

    val searchEngine get() = json.optString("search_engine", "duckduckgo")
    val suggestions get() = json.optBoolean("suggestions", true)
    val adblock get() = json.optBoolean("adblock", true)
    val cosmetic get() = json.optBoolean("cosmetic", true)
    val filterPreset get() = json.optString("filter_preset", "standar")
    val maxLiveTabs get() = json.optInt("max_live_tabs", 0)
    val theme get() = json.optString("theme", "system")
    val desktopModeDefault get() = json.optBoolean("desktop_mode_default", false)
    val javascript get() = json.optBoolean("javascript", true)
    /** Settings › Appearance (docs/decisions/2026-12-07-setelan-via.md §5.6). */
    val hideToolbarOnScroll get() = json.optBoolean("hide_toolbar_on_scroll", true)
    /** Settings › Accessibility › Haptic feedback (docs/decisions/2026-12-07-settings-kategori.md). */
    val haptics get() = json.optBoolean("haptics", true)
    /** Settings › Search › Trending searches (docs/decisions/2026-12-07-trending.md). */
    val trending get() = json.optBoolean("trending", true)
    /** Images: `always`, `wifi` or `never` (docs/decisions/2026-12-07-setelan-via.md §5.5). */
    val images: String get() = json.optString("images", "always")
    /** Data saver: `off`, `mobile` or `always` (docs/superpowers/specs/2026-12-19-data-saver-design.md). */
    val dataSaver: String get() = json.optString("data_saver", "off")
    val onboardingDone get() = json.optBoolean("onboarding_done", false)
    val addressBarBottom get() = json.optBoolean("address_bar_bottom", false)
    val restoreTabs get() = json.optBoolean("restore_tabs", true)
    /** Clear data on exit (docs/decisions/2026-12-07-setelan-via.md §5.3). */
    val clearOnExit get() = json.optBoolean("clear_on_exit", false)
    val clearOnExitTypes get() = json.optString("clear_on_exit_types", "tabs,history,cookies,cache")
    /** "off", a resolver id (net/SecureDns.kt) or an https:// URL (docs/09 §10). */
    val secureDns get() = json.optString("secure_dns", "cloudflare")
    val secureDnsStrict get() = json.optBoolean("secure_dns_strict", false)
    val downloadAsk get() = json.optBoolean("download_ask", true)
    /** Downloads of at least this many MB wait for an unmetered network; 0 = off. */
    val downloadWifiOnlyMb get() = json.optInt("download_wifi_only_mb", 0)
    /** Week 16 (docs/03 §6.8). */
    val httpsFirst get() = json.optBoolean("https_first", true)
    val doNotTrack get() = json.optBoolean("do_not_track", false)
    /** Global Privacy Control and Block WebRTC (docs/decisions/2026-12-07-setelan-via.md §5.4). */
    val gpc get() = json.optBoolean("gpc", true)
    val blockWebrtc get() = json.optBoolean("block_webrtc", false)
    /** Page text size in percent, 50..300. */
    val textZoom get() = json.optInt("text_zoom", 100)
    val forceZoom get() = json.optBoolean("force_zoom", false)
    val darkSites get() = json.optBoolean("dark_sites", false)
    val incognitoLock get() = json.optBoolean("incognito_lock", false)
    /** "" = the new tab page. */
    val homepage get() = json.optString("homepage", "")
    /** new_tab | share | bookmark | voice | none */
    val toolbarShortcut get() = json.optString("toolbar_shortcut", "new_tab")

    fun addListener(l: (JSONObject) -> Unit) = listeners.add(l)
    fun removeListener(l: (JSONObject) -> Unit) = listeners.remove(l)

    /** Changes one field; [done] runs on the main thread after Rust stored it. */
    fun set(key: String, value: Any, done: (() -> Unit)? = null) {
        val next = JSONObject(json.toString()).put(key, value)
        core.executor.run({ core.call("settings.saveSettings", JSONObject().put("settings", next)) }) { r ->
            if (r.isSuccess) {
                json = next
                Theme.mode = theme
                listeners.toList().forEach { it(next) }
            }
            done?.invoke()
        }
    }

    /** After the core changed settings itself (filter preset). */
    fun reload(done: (() -> Unit)? = null) {
        core.executor.run({ core.call("settings.getSettings") as JSONObject }) { r ->
            r.getOrNull()?.let { json = it; Theme.mode = theme; listeners.toList().forEach { l -> l(it) } }
            done?.invoke()
        }
    }
}
