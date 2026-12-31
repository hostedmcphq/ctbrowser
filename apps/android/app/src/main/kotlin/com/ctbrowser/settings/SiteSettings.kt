package com.ctbrowser.settings

import android.widget.LinearLayout
import androidx.webkit.WebViewFeature
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.confirmSheet
import com.ctbrowser.browser.promptSheet
import com.ctbrowser.core.Core
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.SettingsTile
import com.ctbrowser.ui.choiceSheet
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import org.json.JSONArray
import org.json.JSONObject

/** What a site may do (docs/03 §6.9); the order is the number the typed JNI call takes. */
enum class SitePermission(val key: String, val icon: Int, val title: Int, val asks: Boolean = false) {
    Javascript("javascript", R.drawable.ic_code, R.string.javascript),
    Popups("popups", R.drawable.ic_open_in_new, R.string.pop_ups_and_redirects),
    ThirdPartyCookies("third_party_cookies", R.drawable.ic_cookie, R.string.third_party_cookies),
    Sound("sound", R.drawable.ic_volume_up, R.string.sound),
    Camera("camera", R.drawable.ic_photo_camera, R.string.camera, asks = true),
    Microphone("microphone", R.drawable.ic_mic, R.string.microphone, asks = true),
    Location("location", R.drawable.ic_location_on, R.string.location, asks = true),
    /** DRM playback: the licence service may identify the device. */
    ProtectedMedia("protected_media", R.drawable.ic_lock, R.string.protected_content, asks = true),
    /** Images (docs/decisions/2026-12-07-setelan-via.md §5.5). Last, as in Rust. */
    Images("images", R.drawable.ic_image, R.string.images);

    /** Sound needs WebView's mute switch; without it the setting would do nothing. */
    val available get() = this != Sound || WebViewFeature.isFeatureSupported(WebViewFeature.MUTE_AUDIO)
}

enum class PermissionState { Default, Allow, Block }

/** One site's row (`SiteSettings` in Rust). */
data class SiteSettings(
    val host: String,
    val adblock: Boolean,
    val states: Map<SitePermission, PermissionState>,
    /** `""`, `desktop`, `iphone`, `android` or `custom:<text>` (§5.2). */
    val userAgent: String = "",
) {
    companion object {
        fun of(o: JSONObject) = SiteSettings(
            o.getString("host"),
            o.optBoolean("adblock", true),
            SitePermission.entries.associateWith { p ->
                runCatching { PermissionState.valueOf(o.optString(p.key, "Default")) }.getOrDefault(PermissionState.Default)
            },
            o.optString("user_agent"),
        )
    }
}

/** The setting that applies to a page now: one typed JNI call, no I/O (docs/04 §9a). */
object SitePolicy {
    fun state(url: String?, p: SitePermission): PermissionState {
        if (url == null || !url.startsWith("http")) return PermissionState.Default
        return PermissionState.entries.getOrElse(CtCore.sitePermission(url, p.ordinal)) { PermissionState.Default }
    }

    /** What a site without a choice of its own gets. */
    fun allSites(p: SitePermission): PermissionState =
        PermissionState.entries.getOrElse(CtCore.sitePermission("", p.ordinal)) { PermissionState.Default }

    /** The site's user agent choice, `""` for the default. */
    fun userAgent(url: String?): String = own(url)?.userAgent.orEmpty()

    /** The site's own row, its defaults when it has none; read from the core's memory, no I/O. */
    fun own(url: String?): SiteSettings? {
        if (url == null || !url.startsWith("http")) return null
        return runCatching {
            SiteSettings.of(Core.unwrap(CtCore.call("sites.getSiteSettings", JSONObject().put("url_or_host", url).toString())) as JSONObject)
        }.getOrNull()
    }

    /** The core's iPhone and Android strings (`sites.userAgentPresets`). */
    val presets: Map<String, String> by lazy {
        runCatching {
            val o = Core.unwrap(CtCore.call("sites.userAgentPresets", "{}")) as JSONObject
            o.keys().asSequence().associateWith { o.getString(it) }
        }.getOrDefault(emptyMap())
    }
}

/**
 * Settings → Site settings (docs/10 §5): the defaults for every site, and the sites someone
 * changed, each opening [SiteDetailScreen].
 */
class SiteSettingsScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.site_settings), { browser.navigator.pop() }) {
    private val g = browser.graph

    init {
        build()
    }

    override fun onResume() = build()

    private fun build() {
        body.removeViews(1, body.childCount - 1)
        val s = g.settings
        section(t(R.string.all_sites))
        tile(R.drawable.ic_code, t(R.string.javascript), t(R.string.javascript_explained), checked = s.javascript,
            onSwitch = { on -> s.set("javascript", on) })
        divider()
        tile(R.drawable.ic_open_in_new, t(R.string.pop_ups_and_redirects), t(R.string.pop_ups_explained), checked = s.json.optBoolean("popups", false),
            onSwitch = { on -> s.set("popups", on) })
        divider()
        tile(R.drawable.ic_cookie, t(R.string.third_party_cookies), t(R.string.third_party_cookies_explained),
            checked = s.json.optBoolean("third_party_cookies", false), onSwitch = { on -> s.set("third_party_cookies", on) })
        if (SitePermission.Sound.available) {
            divider()
            tile(R.drawable.ic_volume_up, t(R.string.sound), t(R.string.sound_explained), checked = s.json.optBoolean("sound", true),
                onSwitch = { on -> s.set("sound", on) })
        }
        divider()
        imagesRow()
        note(t(R.string.camera_microphone_location_ask))

        section(t(R.string.changed_sites))
        val list = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
        body.addView(list)
        g.core.executor.run({ (g.core.call("sites.listSiteSettings") as JSONArray).let { a -> (0 until a.length()).map { SiteSettings.of(a.getJSONObject(it)) } } }) { r ->
            val sites = r.getOrNull().orEmpty()
            list.removeAllViews()
            if (sites.isEmpty()) {
                list.addView(text(activity, t(R.string.sites_you_change_show_here), 14f, p.inkMuted).apply {
                    setPadding(activity.dp(16), activity.dp(4), activity.dp(16), activity.dp(8))
                })
                return@run
            }
            for (site in sites) {
                list.addView(SettingsTile(activity, p, R.drawable.ic_public, site.host, summary(site), null, false, null, true, null) {
                    browser.openScreen("site:${site.host}")
                })
            }
            list.addView(SettingsTile(activity, p, R.drawable.ic_restart_alt, t(R.string.reset_all_sites), null, null, false, null, true, null) {
                confirmSheet(activity, p, t(R.string.reset_all_sites_question), t(R.string.reset_all_sites_explained), t(R.string.reset), res = R.drawable.ic_restart_alt) {
                    g.core.executor.run({ g.core.call("sites.resetAllSiteSettings") }) {
                        browser.siteSettingsChanged(null)
                        build()
                    }
                }
            })
        }
    }

    /** Images for every site (docs/decisions/2026-12-07-setelan-via.md §5.5): Always / Only on Wi-Fi / Never. */
    private fun imagesRow() {
        val current = g.settings.images
        val options = listOf(
            "always" to t(R.string.always),
            "wifi" to t(R.string.only_on_wi_fi),
            "never" to t(R.string.never),
        )
        // The data saver goes before this choice: say so, or "Always" would look broken.
        val held = current != "never" && browser.webviews.savesData()
        tile(R.drawable.ic_image, t(R.string.images), if (held) t(R.string.held_by_data_saver) else null,
            value = options.firstOrNull { it.first == current }?.second) {
            choiceSheet(activity, p, t(R.string.images), options, current) { picked ->
                g.settings.set("images", picked) { build() }
            }
        }
    }

    /** "Ads allowed, JavaScript blocked": what differs from the defaults. */
    private fun summary(site: SiteSettings): String {
        val parts = mutableListOf<String>()
        if (!site.adblock) parts += t(R.string.ads_allowed)
        for ((p, state) in site.states) {
            if (state == PermissionState.Default || !p.available) continue
            parts += t(if (state == PermissionState.Allow) R.string.x_allowed else R.string.x_blocked, t(p.title))
        }
        return parts.joinToString(", ")
    }
}

/** One site's settings (docs/10 §5): ads, each permission, and Reset. */
class SiteDetailScreen(private val browser: BrowserActivity, private val host: String) :
    ListScreen(browser, browser.palette, host, { browser.navigator.pop() }) {
    private val g = browser.graph
    private var changed = false

    init {
        build()
    }

    override fun onClosed() {
        if (changed) browser.siteSettingsChanged(host)
    }

    private fun build() {
        body.removeViews(1, body.childCount - 1)
        g.core.executor.run({ SiteSettings.of(g.core.call("sites.getSiteSettings", JSONObject().put("url_or_host", host)) as JSONObject) }) { r ->
            val site = r.getOrNull() ?: return@run
            body.removeViews(1, body.childCount - 1)
            show(site)
        }
    }

    private fun show(site: SiteSettings) {
        tile(R.drawable.ic_shield, t(R.string.block_ads_on_this_site), t(R.string.turn_off_if_the_page_looks_2), checked = site.adblock,
            onSwitch = { on ->
                g.core.executor.run({ g.core.call("adblock.setSiteEnabled", JSONObject().put("url_or_host", host).put("enabled", on)) }) {
                    changed = true
                }
            })
        userAgentRow(site.userAgent)
        section(t(R.string.permissions))
        for (perm in SitePermission.entries.filter { it.available }) {
            val state = site.states[perm] ?: PermissionState.Default
            tile(perm.icon, t(perm.title), value = label(perm, state)) {
                val options = listOf(
                    PermissionState.Default.name to defaultLabel(perm),
                    PermissionState.Allow.name to t(R.string.allow),
                    PermissionState.Block.name to t(R.string.block),
                )
                choiceSheet(activity, p, t(perm.title), options, state.name) { picked ->
                    val args = JSONObject().put("url_or_host", host).put("permission", perm.name).put("state", picked)
                    g.core.executor.run({ g.core.call("sites.setSitePermission", args) }) { res ->
                        if (res.isSuccess) changed = true
                        build()
                    }
                }
            }
        }
        note(t(R.string.site_changes_apply_on_reload))
        tile(R.drawable.ic_restart_alt, t(R.string.reset_site)) {
            confirmSheet(activity, p, t(R.string.reset_x_question, host), t(R.string.reset_site_explained), t(R.string.reset), res = R.drawable.ic_restart_alt) {
                g.core.executor.run({ g.core.call("sites.resetSiteSettings", JSONObject().put("url_or_host", host)) }) {
                    changed = true
                    browser.navigator.pop()
                }
            }
        }
    }

    /** User agent for the site (docs/decisions/2026-12-07-setelan-via.md §5.2); its pages reload on leaving. */
    private fun userAgentRow(current: String) {
        val options = listOf(
            "" to t(R.string.ua_default),
            "desktop" to t(R.string.desktop_site),
            "iphone" to "iPhone",
            "android" to "Android",
            "custom" to t(R.string.ua_custom),
        )
        val picked = if (current.startsWith("custom:")) "custom" else current
        val value = if (picked == "custom") current.removePrefix("custom:") else options.firstOrNull { it.first == picked }?.second
        tile(R.drawable.ic_desktop_windows, t(R.string.user_agent), value = value) {
            choiceSheet(activity, p, t(R.string.user_agent), options, picked, repick = setOf("custom")) { choice ->
                if (choice != "custom") return@choiceSheet setUserAgent(choice)
                promptSheet(activity, p, t(R.string.custom_user_agent), "Mozilla/5.0 (…)", t(R.string.save),
                    initial = current.removePrefix("custom:").takeIf { current.startsWith("custom:") }.orEmpty()) { text ->
                    setUserAgent("custom:" + text.trim())
                }
            }
        }
    }

    private fun setUserAgent(value: String) {
        val args = JSONObject().put("url_or_host", host).put("value", value)
        g.core.executor.run({ g.core.call("sites.setSiteUserAgent", args) }) { res ->
            if (res.isSuccess) changed = true else browser.snack(t(R.string.user_agent_not_valid))
            build()
        }
    }

    private fun label(perm: SitePermission, state: PermissionState) = when (state) {
        PermissionState.Allow -> t(R.string.allowed)
        PermissionState.Block -> t(R.string.blocked)
        PermissionState.Default -> defaultLabel(perm)
    }

    /** "Ask (default)" for camera, microphone, location; else the default for all sites now. */
    private fun defaultLabel(perm: SitePermission): String {
        if (perm.asks) return t(R.string.ask_default)
        if (perm == SitePermission.Images) {
            // The core's answer for a site without a choice: the images setting and the data saver.
            return t(when (SitePolicy.allSites(SitePermission.Images)) {
                PermissionState.Block -> R.string.blocked_default
                PermissionState.Default -> R.string.only_on_wi_fi_default
                PermissionState.Allow -> R.string.allowed_default
            })
        }
        val on = when (perm) {
            SitePermission.Javascript -> g.settings.javascript
            SitePermission.Popups -> g.settings.json.optBoolean("popups", false)
            SitePermission.ThirdPartyCookies -> g.settings.json.optBoolean("third_party_cookies", false)
            else -> g.settings.json.optBoolean("sound", true)
        }
        return t(if (on) R.string.allowed_default else R.string.blocked_default)
    }

    companion object {
        /** Registered name of [url]'s site, as Rust keys the row. */
        fun hostOf(url: String): String = DisplayUrl.of(url).domain
    }
}
