package com.ctbrowser.settings

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.net.Uri
import android.os.Build
import android.text.TextUtils
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import androidx.webkit.WebViewCompat
import com.ctbrowser.BuildConfig
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.primaryButton
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import com.ctbrowser.ui.wordmark
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

/** Settings → About CTBrowser (docs/10 §5, docs/06 §18): versions, feedback, licences. */
class AboutScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.about_ctbrowser), { browser.navigator.pop() }) {
    init {
        val version = About.version()
        body.addView(wordmark(browser, p, LinearLayout.LayoutParams(WRAP_CONTENT, browser.dp(22)).apply {
            setMargins(browser.dp(16), browser.dp(12), browser.dp(16), browser.dp(16))
        }))
        tile(R.drawable.ic_info, t(R.string.version), value = version) { About.copy(browser, "CTBrowser $version") }
        divider()
        val webView = About.webView(browser) ?: "–"
        tile(R.drawable.ic_public, t(R.string.android_system_webview), value = webView) {
            About.copy(browser, "Android System WebView $webView")
        }

        section(t(R.string.feedback))
        tile(R.drawable.ic_star, t(R.string.rate_ctbrowser), t(R.string.rate_ctbrowser_explained)) { About.rate(browser) }
        divider()
        tile(R.drawable.ic_bug_report, t(R.string.share_diagnostics), t(R.string.share_diagnostics_explained)) {
            browser.openScreen("diagnostics")
        }

        section(t(R.string.open_source))
        tile(R.drawable.ic_code, t(R.string.open_source_licences), t(R.string.open_source_licences_explained)) {
            browser.openScreen("licences")
        }
        divider()
        tile(R.drawable.ic_checklist, t(R.string.filter_list_authors), t(R.string.filter_list_authors_explained)) {
            browser.openScreen("list_credits")
        }
    }
}

object About {
    /** The store listing; the dev build has none of its own. */
    private const val STORE_ID = "com.ctbrowser"

    fun version() = "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})"

    fun webView(context: Context): String? = WebViewCompat.getCurrentWebViewPackage(context)?.versionName

    fun copy(browser: BrowserActivity, text: String) {
        browser.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("", text))
        // Android 13+ shows its own copy notice.
        if (Build.VERSION.SDK_INT < 33) browser.snack(t(R.string.copied))
    }

    /** Google Play's listing; without the Play Store, its web page in a new tab (docs/06 §18). */
    fun rate(browser: BrowserActivity) {
        val market = Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=$STORE_ID"))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (market.resolveActivity(browser.packageManager) != null && runCatching { browser.startActivity(market) }.isSuccess) return
        browser.navigator.popAll()
        browser.openInNewTab("https://play.google.com/store/apps/details?id=$STORE_ID", incognito = false)
    }

    @Volatile private var cached: JSONObject? = null

    /** `assets/licenses.json` from `tool/make_licenses.py`, kept once read. Off the main thread. */
    fun licences(context: Context): JSONObject = cached
        ?: JSONObject(context.assets.open("licenses.json").bufferedReader().use { it.readText() }).also { cached = it }

    /**
     * Licence files wrap at 80 columns; on a phone they read better as paragraphs. Rules of `=`
     * or `-` under headings go.
     */
    fun reflow(text: String): String = text.trim().split(Regex("\n[ \t]*\n")).joinToString("\n\n") { para ->
        para.lines().map { it.trim() }.filter { it.isNotEmpty() && !it.all { c -> c == '=' || c == '-' } }.joinToString(" ")
    }.trim()
}

/** A row of text only: title, a line under it, a value at the end (the licence lists). */
private fun ListScreen.row(p: Palette, title: String, subtitle: String, value: String?, onTap: () -> Unit) {
    val context = body.context
    body.addView(LinearLayout(context).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(56)
        setPadding(context.dp(16), context.dp(8), context.dp(16), context.dp(8))
        background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
        addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(context, title, 16f, p.ink).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END })
            addView(text(context, subtitle, 13f, p.inkMuted).apply { setPadding(0, context.dp(2), 0, 0) })
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        if (!value.isNullOrEmpty()) addView(text(context, value, 13f, p.inkMuted).apply { setSingleLine() },
            LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = context.dp(12) })
        contentDescription = listOfNotNull(title, subtitle, value?.takeIf { it.isNotEmpty() }).joinToString(". ")
        whenTapped { onTap() }
    })
}

/** Every third-party part in the app with its licence (docs/07 §11). */
class LicencesScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.open_source_licences), { browser.navigator.pop() }) {
    init {
        browser.graph.core.executor.run({ About.licences(browser) }) { r ->
            val data = r.getOrNull() ?: return@run
            val groups = data.getJSONArray("groups")
            for (g in 0 until groups.length()) {
                val group = groups.getJSONObject(g)
                section(when (group.getString("id")) {
                    "android" -> t(R.string.licences_android)
                    "rust" -> t(R.string.licences_rust)
                    "web" -> t(R.string.licences_web)
                    else -> t(R.string.licences_design)
                })
                val parts = group.getJSONArray("components")
                for (i in 0 until parts.length()) {
                    val c = parts.getJSONObject(i)
                    row(p, c.getString("name"), c.getString("license"), c.optString("version")) { browser.openScreen("licence:$g:$i") }
                }
            }
        }
    }
}

/** One part: version, licence, where its source is, and the full licence texts. */
class LicenceScreen(private val browser: BrowserActivity, private val group: Int, private val index: Int) :
    ListScreen(browser, browser.palette, "", { browser.navigator.pop() }) {
    init {
        browser.graph.core.executor.run({
            val data = About.licences(browser)
            val c = data.getJSONArray("groups").getJSONObject(group).getJSONArray("components").getJSONObject(index)
            val texts = data.getJSONObject("texts")
            val ids = c.getJSONArray("texts")
            c to (0 until ids.length()).map { About.reflow(texts.getString(ids.getString(it))) }
        }) { r ->
            val (c, texts) = r.getOrNull() ?: return@run
            titleView.text = c.getString("name")
            titleView.textSize = 26f
            val version = c.optString("version")
            note(if (version.isEmpty()) t(R.string.licence_x, c.getString("license")) else t(R.string.version_x_licence_y, version, c.getString("license")))
            val url = c.getString("url")
            tile(R.drawable.ic_open_in_new, t(R.string.source), Uri.parse(url).host ?: url) {
                browser.navigator.popAll()
                browser.openInNewTab(url, incognito = false)
            }
            for (text in texts) body.addView(text(activity, text, 14f, p.ink).apply {
                setTextIsSelectable(true)
                setLineSpacing(0f, 1.3f)
                setPadding(activity.dp(16), activity.dp(16), activity.dp(16), activity.dp(8))
            })
        }
    }
}

/** The filter lists and who writes them (docs/09 §3.2): each keeps its own licence. */
class ListCreditsScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.filter_list_authors), { browser.navigator.pop() }) {
    init {
        note(t(R.string.list_credits_note))
        browser.graph.core.executor.run({ About.licences(browser).getJSONArray("lists") }) { r ->
            val lists = r.getOrNull() ?: return@run
            for (i in 0 until lists.length()) {
                val l = lists.getJSONObject(i)
                row(p, l.getString("title"), l.getString("license"), null) {
                    browser.navigator.popAll()
                    browser.openInNewTab(l.getString("url"), incognito = false)
                }
            }
            note(t(R.string.starter_list_credit))
        }
    }
}

/** "Share diagnostics": shows the whole report first, then hands it to the share sheet. */
class DiagnosticsScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.share_diagnostics), { browser.navigator.pop() }) {
    init {
        note(t(R.string.diagnostics_note))
        val head = Diagnostics.head(browser)
        browser.graph.core.executor.run({ head + "\n\n" + Diagnostics.rest(browser) }) { r ->
            val report = r.getOrNull() ?: return@run
            body.addView(text(activity, report, 12f, p.ink).apply {
                typeface = Typeface.MONOSPACE
                setTextIsSelectable(true)
                setLineSpacing(0f, 1.25f)
                background = rounded(p.field, activity.dpf(12f))
                setPadding(activity.dp(14), activity.dp(12), activity.dp(14), activity.dp(12))
            }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(activity.dp(16), activity.dp(4), activity.dp(16), activity.dp(16)) })
            body.addView(primaryButton(activity, p, t(R.string.share)) {
                DeviceInfo.share(browser, report, t(R.string.diagnostics_subject))
            }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(activity.dp(16), 0, activity.dp(16), 0) })
        }
    }
}

/**
 * The report behind "Share diagnostics" (docs/07 §6, ADR-27): versions, the settings that change
 * how pages load, the health of each filter list and the core's error log. No web address,
 * history, bookmark or anything typed; addresses inside error messages keep their host only.
 */
object Diagnostics {
    private val URL_REST = Regex("""([A-Za-z][A-Za-z0-9+.\-]*://[^/\s?#"'<>]+)[/?#][^\s"'<>]*""")

    fun withoutPaths(text: String) = URL_REST.replace(text) { "${it.groupValues[1]}/…" }

    /** Versions and settings, on the main thread (the tab list lives there). */
    fun head(browser: BrowserActivity): String {
        val s = browser.graph.settings
        val out = StringBuilder()
        out.appendLine("CTBrowser ${About.version()}, ${BuildConfig.FLAVOR}")
        out.appendLine("Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), ${Build.MANUFACTURER} ${Build.MODEL}, " +
            "${Build.SUPPORTED_ABIS.firstOrNull() ?: "?"}, ${DeviceInfo.totalRamMb(browser)} MB RAM")
        val webView = WebViewCompat.getCurrentWebViewPackage(browser)
        out.appendLine("WebView ${webView?.packageName ?: "?"} ${webView?.versionName ?: "?"}")
        out.appendLine("Language ${Locale.getDefault().toLanguageTag()}")
        out.appendLine()
        out.appendLine("Settings")
        val dns = s.secureDns.let { if (it.startsWith("https://")) "custom" else it }
        out.appendLine("  ad blocking ${onOff(s.adblock)}, hide empty ad spaces ${onOff(s.cosmetic)}, level ${s.filterPreset}")
        out.appendLine("  secure DNS $dns${if (dns != "off" && s.secureDnsStrict) " (only)" else ""}, https-first ${onOff(s.httpsFirst)}, do not track ${onOff(s.doNotTrack)}")
        out.appendLine("  theme ${s.theme}, address bar ${if (s.addressBarBottom) "bottom" else "top"}, text size ${s.textZoom}%, dark sites ${onOff(s.darkSites)}")
        out.appendLine("  tabs kept in memory ${if (s.maxLiveTabs == 0) "automatic" else s.maxLiveTabs}, tabs open ${browser.graph.tabs.tabs.count { !it.incognito }}")
        return out.toString().trimEnd()
    }

    /** Filter lists and the error log, off the main thread: reads the core and files. */
    fun rest(browser: BrowserActivity): String {
        val day = SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).apply { timeZone = TimeZone.getTimeZone("UTC") }
        val out = StringBuilder()
        val lists = runCatching { browser.graph.core.call("filters.listFilters") as JSONArray }.getOrNull() ?: JSONArray()
        val on = (0 until lists.length()).map { lists.getJSONObject(it) }.filter { it.optBoolean("enabled") }
        out.appendLine("Filter lists (${on.size} of ${lists.length()} on)")
        for (l in on) {
            val rules = if (l.isNull("rule_count")) "no rules yet" else "${l.getInt("rule_count")} rules"
            val updated = if (l.isNull("last_updated_at")) "never updated" else "updated ${day.format(Date(l.getLong("last_updated_at")))}"
            val error = if (l.isNull("last_error")) "" else ", error: ${withoutPaths(l.getString("last_error"))}"
            out.appendLine("  ${l.getString("id")}: $rules, $updated$error")
        }
        out.appendLine()
        out.appendLine("Error log")
        val log = panicLog(File(browser.filesDir, "logs"))
        out.append(if (log.isBlank()) "  (empty)\n" else log.lines().filter { it.isNotBlank() }.joinToString("\n") { "  ${withoutPaths(it)}" } + "\n")
        return out.toString().trimEnd()
    }

    /** The last 100 lines of `panic.log` and the file it moved aside (rust infra::panic_log). */
    fun panicLog(dir: File): String {
        val lines = listOf(File(dir, "panic.log.1"), File(dir, "panic.log"))
            .filter { it.isFile }
            .flatMap { runCatching { it.readLines() }.getOrDefault(emptyList()) }
        return lines.takeLast(100).joinToString("\n")
    }

    private fun onOff(on: Boolean) = if (on) "on" else "off"
}
