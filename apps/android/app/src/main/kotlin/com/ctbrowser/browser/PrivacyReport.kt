package com.ctbrowser.browser

import android.graphics.Typeface
import android.text.TextUtils
import android.text.format.Formatter
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.webkit.CookieManager
import android.webkit.WebView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.webkit.ProfileStore
import com.ctbrowser.R
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.settings.PermissionState
import com.ctbrowser.settings.SiteDetailScreen
import com.ctbrowser.settings.SitePermission
import com.ctbrowser.settings.SitePolicy
import com.ctbrowser.tabs.Tab
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.SettingsTile
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import com.ctbrowser.ui.tp
import org.json.JSONArray
import org.json.JSONObject

/**
 * A site's cookies one by one (docs/decisions/2026-12-05-laporan-privasi.md §5.3). WebView gives
 * only `name=value` for an address, without domain or path, so one cookie is deleted by writing
 * it expired for the host, its parent domains and the address's paths.
 */
object SiteCookies {
    /** `a=1; b=x=y; c` as name and value pairs, in order, duplicates kept. */
    fun parse(header: String?): List<Pair<String, String>> =
        header.orEmpty().split(';').map { it.trim() }.filter { it.isNotEmpty() }
            .map { part -> part.substringBefore('=').trim() to (if ('=' in part) part.substringAfter('=') else "") }
            .filter { it.first.isNotEmpty() }

    /** The cookie jar of a tab: incognito tabs have their own profile (ADR-23). */
    fun manager(incognito: Boolean): CookieManager? =
        if (!incognito) CookieManager.getInstance()
        else if (!DeviceInfo.multiProfile) null
        else runCatching { ProfileStore.getInstance().getProfile(DeviceInfo.INCOGNITO_PROFILE)?.cookieManager }.getOrNull()

    fun list(url: String, manager: CookieManager?): List<Pair<String, String>> =
        parse(runCatching { manager?.getCookie(url) }.getOrNull())

    fun delete(url: String, name: String, manager: CookieManager?) {
        val cm = manager ?: return
        expire(url, name, cm)
        cm.flush()
    }

    internal fun expire(url: String, name: String, cm: CookieManager) {
        val uri = android.net.Uri.parse(url)
        val host = uri.host ?: return
        val secure = if (uri.scheme == "https") "; Secure" else ""
        val labels = host.split('.')
        val domains = (0 until maxOf(1, labels.size - 1)).map { labels.drop(it).joinToString(".") }
        val paths = (0 until maxOf(1, uri.pathSegments.size)).map { "/" + uri.pathSegments.take(it).joinToString("/") }.distinct()
        for (path in paths) {
            cm.setCookie(url, "$name=; Max-Age=0; Path=$path$secure")
            for (d in domains) cm.setCookie(url, "$name=; Max-Age=0; Path=$path; Domain=$d$secure")
        }
    }
}

/** One stored thing of a page: a storage key with its size and the start of its value, or a name. */
data class StorageItem(val key: String, val size: Long = -1, val value: String? = null)

/**
 * What the page keeps in the browser, read with JS in the tab's main frame (§5.3): local and
 * session storage items, IndexedDB databases, Cache Storage caches and service workers.
 */
object SiteStorage {
    enum class Kind(val key: String, val title: Int, val icon: Int) {
        Local("local", R.string.local_storage, R.drawable.ic_folder),
        Session("session", R.string.session_storage, R.drawable.ic_tab),
        Databases("idb", R.string.databases, R.drawable.ic_dns),
        Caches("caches", R.string.cache_storage, R.drawable.ic_memory),
        Workers("sw", R.string.service_workers, R.drawable.ic_code),
    }

    /**
     * Sets `window[name]` to `{local:[{k,n,v}], session:[{k,n,v}], idb:[name], caches:[name],
     * sw:[scope]}` as JSON once the asynchronous parts answered; `n` is the item's size in bytes,
     * `v` its first 200 characters.
     */
    fun readJs(name: String): String {
        val slot = JSONObject.quote(name)
        return "(function(){var o={local:[],session:[],idb:[],caches:[],sw:[]};" +
            "function st(s,out){for(var i=0;i<s.length;i++){var k=s.key(i),v=s.getItem(k)||'';out.push({k:k,n:new Blob([k,v]).size,v:v.slice(0,200)})}}" +
            "try{st(localStorage,o.local)}catch(e){}try{st(sessionStorage,o.session)}catch(e){}" +
            "var w=[];try{if(indexedDB.databases)w.push(indexedDB.databases().then(function(d){o.idb=d.map(function(x){return x.name})}))}catch(e){}" +
            "try{if(window.caches)w.push(caches.keys().then(function(k){o.caches=k}))}catch(e){}" +
            "try{if(navigator.serviceWorker)w.push(navigator.serviceWorker.getRegistrations().then(function(r){o.sw=r.map(function(x){return x.scope})}))}catch(e){}" +
            "window[$slot]=null;Promise.all(w.map(function(p){return p.catch(function(){})})).then(function(){window[$slot]=JSON.stringify(o)});return 1})()"
    }

    /** Removes one item, database, cache or service worker of [kind]. */
    fun deleteJs(kind: Kind, key: String): String {
        val k = JSONObject.quote(key)
        return when (kind) {
            Kind.Local -> "try{localStorage.removeItem($k)}catch(e){}"
            Kind.Session -> "try{sessionStorage.removeItem($k)}catch(e){}"
            Kind.Databases -> "try{indexedDB.deleteDatabase($k)}catch(e){}"
            Kind.Caches -> "try{caches.delete($k)}catch(e){}"
            Kind.Workers -> "try{navigator.serviceWorker.getRegistrations().then(function(r){r.forEach(function(x){if(x.scope===$k)x.unregister()})})}catch(e){}"
        }
    }

    fun parse(json: String): Map<Kind, List<StorageItem>> {
        val o = JSONObject(json)
        return Kind.entries.associateWith { kind ->
            val a = o.optJSONArray(kind.key) ?: JSONArray()
            (0 until a.length()).map { i ->
                when (val x = a.get(i)) {
                    is JSONObject -> StorageItem(x.optString("k"), x.optLong("n", -1), x.optString("v"))
                    else -> StorageItem(x.toString())
                }
            }
        }
    }

    /** Reads the page's storage in [web]; [done] gets null when the page did not answer in 3 s. */
    fun read(web: WebView, done: (Map<Kind, List<StorageItem>>?) -> Unit) {
        val name = "__ctStorage" + java.util.UUID.randomUUID().toString().replace("-", "")
        val slot = JSONObject.quote(name)
        val deadline = android.os.SystemClock.uptimeMillis() + 3000
        fun poll() {
            web.evaluateJavascript("(function(){var v=window[$slot];if(v)delete window[$slot];return v})()") { r ->
                val json = runCatching { org.json.JSONTokener(r).nextValue() as? String }.getOrNull()
                when {
                    json != null -> done(runCatching { parse(json) }.getOrNull())
                    android.os.SystemClock.uptimeMillis() > deadline -> done(null)
                    else -> web.postDelayed({ poll() }, 100)
                }
            }
        }
        web.evaluateJavascript(readJs(name)) { poll() }
    }
}

/**
 * The privacy report of the page in a tab (§5.3): what it blocked, which other sites it
 * contacted, its cookies and its storage. A snapshot of when it opened; it closes when the tab
 * moves to another page.
 */
class PrivacyReportScreen(
    private val browser: BrowserActivity,
    private val tab: Tab,
    private val toCookies: Boolean,
    private val onDataDeleted: () -> Unit,
) : ListScreen(browser, browser.palette, t(R.string.privacy_report), { browser.navigator.pop() }) {
    private val g = browser.graph
    private val url = tab.url.orEmpty()
    private val jar = SiteCookies.manager(tab.incognito)
    private val cookieBox = box()
    private val storageBox = box()
    private var otherSites: List<String> = emptyList()
    private var closed = false
    private val pageListener: (Tab) -> Unit = { t -> if (t.id == tab.id && page(t.url) != page(url)) close() }

    init {
        view.tag = "report"
        g.tabs.addPageListener(pageListener)
        load()
    }

    /** Back from a storage list or Site settings: both may have changed what is shown. */
    override fun onResume() {
        if (closed) return
        showCookies()
        readStorage()
    }

    override fun onClosed() {
        closed = true
        g.tabs.removePageListener(pageListener)
    }

    /** Closes the report and what it opened over itself. */
    private fun close() {
        if (closed) return
        val nav = browser.navigator
        while (nav.top != null && nav.top !== this) nav.pop()
        if (nav.top === this) nav.pop()
    }

    private fun page(u: String?) = u?.substringBefore('#')

    private fun load() {
        body.addView(TextView(activity).apply {
            text = domainText(activity, url, p, showRest = false)
            style(18f, p.ink)
            setPadding(activity.dp(16), 0, activity.dp(16), 0)
        })
        val summary = text(activity, "", 14f, p.inkMuted).apply { setPadding(activity.dp(16), activity.dp(4), activity.dp(16), activity.dp(8)) }
        body.addView(summary)
        val requests = box()
        body.addView(requests)
        body.addView(cookieBox)
        body.addView(storageBox)
        g.core.executor.run({ g.core.call("adblock.tabRequests", JSONObject().put("tab_id", tab.runtimeId).put("page_url", url)) as JSONObject }) { r ->
            if (closed) return@run
            val o = r.getOrNull() ?: JSONObject()
            val sites = o.optJSONArray("sites") ?: JSONArray()
            val all = (0 until sites.length()).map { sites.getJSONObject(it) }
            val blocked = all.filter { it.optInt("blocked") > 0 }
            val others = all.filter { it.optBoolean("third_party") && it.optInt("allowed") > 0 }
                .sortedWith(compareByDescending<JSONObject> { it.optInt("allowed") }.thenBy { it.optString("site") })
            otherSites = others.map { it.optString("site") }
            val blockedCount = (CtCore.tabStats(tab.runtimeId) ushr 32).toInt()
            summary.text = t(R.string.blocked_x_other_sites_x, blockedCount.toString(), others.size.toString())

            heading(requests, t(R.string.blocked_section))
            if (blocked.isEmpty()) line(requests, t(R.string.nothing_was_blocked_on_this_page))
            for (s in blocked) {
                val n = tp(R.plurals.requests_count, s.optInt("blocked"))
                val trackers = s.optInt("tracker_like")
                siteRow(requests, "blocked:" + s.optString("site"), s.optString("site"),
                    if (trackers > 0) t(R.string.x_requests_x_tracking, n, trackers.toString()) else n)
            }
            heading(requests, t(R.string.other_sites_contacted))
            if (others.isEmpty()) line(requests, t(R.string.this_page_didn_t_contact_other_sites))
            for (s in others) siteRow(requests, "other:" + s.optString("site"), s.optString("site"), tp(R.plurals.requests_count, s.optInt("allowed")))
            val overflow = o.optInt("overflow")
            if (overflow > 0) line(requests, t(R.string.requests_not_listed_x, overflow.toString()))

            showCookies()
            readStorage()
            if (toCookies) scroll.viewTreeObserver.addOnGlobalLayoutListener(object : android.view.ViewTreeObserver.OnGlobalLayoutListener {
                override fun onGlobalLayout() {
                    scroll.viewTreeObserver.removeOnGlobalLayoutListener(this)
                    scroll.scrollTo(0, cookieBox.top)
                }
            })
        }
    }

    private fun showCookies() {
        cookieBox.removeAllViews()
        heading(cookieBox, t(R.string.cookies))
        line(cookieBox, t(R.string.deleting_a_cookie_can_sign_you_out))
        val own = SiteCookies.list(url, jar)
        sub(cookieBox, t(R.string.this_site))
        if (own.isEmpty()) line(cookieBox, t(R.string.no_cookies))
        for ((name, value) in own) cookieRow(cookieBox, "cookie:$name", name, value) { SiteCookies.delete(url, name, jar) }
        if (SitePolicy.state(url, SitePermission.ThirdPartyCookies) == PermissionState.Allow) {
            for (site in otherSites) {
                val siteUrl = "https://$site/"
                val theirs = SiteCookies.list(siteUrl, jar)
                if (theirs.isEmpty()) continue
                sub(cookieBox, site)
                for ((name, value) in theirs) cookieRow(cookieBox, "cookie:$site/$name", name, value) { SiteCookies.delete(siteUrl, name, jar) }
            }
        } else {
            line(cookieBox, t(R.string.third_party_cookies_are_blocked_here))
            cookieBox.addView(SettingsTile(activity, p, R.drawable.ic_tune, t(R.string.site_settings), null, null, false, null, true, null) {
                browser.openScreen("site:" + SiteDetailScreen.hostOf(url))
            })
        }
        if (own.isNotEmpty()) button(cookieBox, t(R.string.delete_all_cookies)) {
            confirmSheet(activity, p, t(R.string.delete_all_cookies), t(R.string.deleting_a_cookie_can_sign_you_out), t(R.string.delete)) {
                for ((name, _) in own) SiteCookies.delete(url, name, jar)
                showCookies()
            }
        }
    }

    private fun readStorage() {
        if (closed) return
        val web = tab.web ?: return showStorage(null)
        SiteStorage.read(web) { items -> if (!closed) showStorage(items) }
    }

    private fun showStorage(items: Map<SiteStorage.Kind, List<StorageItem>>?) {
        storageBox.removeAllViews()
        heading(storageBox, t(R.string.site_storage))
        val kinds = SiteStorage.Kind.entries.filter { items?.get(it).orEmpty().isNotEmpty() }
        if (kinds.isEmpty()) line(storageBox, t(R.string.nothing_stored))
        for (kind in kinds) {
            val list = items!![kind]!!
            val value = if (kind == SiteStorage.Kind.Local || kind == SiteStorage.Kind.Session) tp(R.plurals.items_count, list.size) else list.size.toString()
            storageBox.addView(SettingsTile(activity, p, kind.icon, t(kind.title), null, value, false, null, true, null) {
                tab.web?.let { web -> browser.navigator.push(StorageItemsScreen(browser, kind, list, web)) }
            }.apply { tag = "storage:" + kind.key })
        }
        button(storageBox, t(R.string.delete_all_site_data)) {
            confirmSheet(activity, p, t(R.string.delete_data_for_x, SiteData.label(url)), t(R.string.delete_site_data_explained), t(R.string.delete)) {
                SiteData.delete(url, tab.web, tab.incognito) {
                    close()
                    onDataDeleted()
                }
            }
        }
    }

    private fun box() = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }

    private fun heading(box: LinearLayout, title: String) = box.addView(text(activity, title, 13f, p.accent, bold = true).apply {
        setPadding(activity.dp(16), activity.dp(20), activity.dp(16), activity.dp(4))
    })

    private fun sub(box: LinearLayout, title: String) = box.addView(text(activity, title, 14f, p.ink, bold = true).apply {
        setPadding(activity.dp(16), activity.dp(12), activity.dp(16), activity.dp(2))
    })

    private fun line(box: LinearLayout, value: String) = box.addView(text(activity, value, 13f, p.inkMuted).apply {
        setPadding(activity.dp(16), activity.dp(6), activity.dp(16), activity.dp(6))
        setLineSpacing(0f, 1.25f)
    })

    private fun siteRow(box: LinearLayout, tag: String, site: String, detail: String) =
        box.addView(SettingsTile(activity, p, R.drawable.ic_public, site, detail, null, false, null, true, null, null).apply {
            this.tag = tag
            isClickable = false
            minimumHeight = activity.dp(56)
        })

    private fun button(box: LinearLayout, label: String, onTap: () -> Unit) =
        box.addView(LinearLayout(activity).apply {
            setPadding(activity.dp(8), activity.dp(8), activity.dp(16), 0)
            addView(textButton(activity, p, label, p.alert) { onTap() })
        })

    /** Name, the value on one line (tap shows it whole), and a delete button that acts at once. */
    private fun cookieRow(box: LinearLayout, tag: String, name: String, value: String, delete: () -> Unit) {
        box.addView(item(activity, p, tag, name, value) {
            delete()
            showCookies()
        })
    }
}

/** A row of the report's lists: [title], [detail] on one line until tapped, and a delete button. */
internal fun item(activity: android.app.Activity, p: com.ctbrowser.ui.Palette, tag: String, title: String, detail: String?, onDelete: () -> Unit): View =
    LinearLayout(activity).apply {
        this.tag = tag
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = activity.dp(56)
        setPadding(activity.dp(16), activity.dp(8), activity.dp(4), activity.dp(8))
        val detailView = detail?.let {
            text(activity, it, 13f, p.inkMuted).apply {
                typeface = Typeface.MONOSPACE
                setSingleLine()
                ellipsize = TextUtils.TruncateAt.END
            }
        }
        addView(LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(activity, title, 15f, p.ink, bold = true).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.MIDDLE })
            if (detailView != null) addView(detailView)
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        addView(iconButton(activity, p, R.drawable.ic_delete, t(R.string.delete_item_x, title), iconDp = 20, color = p.inkMuted) { onDelete() })
        if (detailView != null) {
            background = com.ctbrowser.ui.ripple(p, null, android.graphics.drawable.ColorDrawable(android.graphics.Color.WHITE))
            whenTapped {
                val whole = detailView.maxLines == 1
                detailView.setSingleLine(!whole)
                detailView.ellipsize = if (whole) null else TextUtils.TruncateAt.END
            }
        }
    }

/** One kind of the page's storage, item by item, each with its own delete (§5.3). */
class StorageItemsScreen(
    browser: BrowserActivity,
    private val kind: SiteStorage.Kind,
    items: List<StorageItem>,
    private val web: WebView,
) : ListScreen(browser, browser.palette, t(kind.title), { browser.navigator.pop() }) {
    init {
        for (entry in items) {
            val size = if (entry.size >= 0) Formatter.formatShortFileSize(activity, entry.size) else null
            val detail = listOfNotNull(size, entry.value?.takeIf { it.isNotEmpty() }).joinToString("  ").ifEmpty { null }
            lateinit var row: View
            row = item(activity, p, "item:" + entry.key, entry.key, detail) {
                web.evaluateJavascript(SiteStorage.deleteJs(kind, entry.key), null)
                body.removeView(row)
                if (body.childCount == 1) note(t(R.string.nothing_stored))
            }
            body.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
    }
}
