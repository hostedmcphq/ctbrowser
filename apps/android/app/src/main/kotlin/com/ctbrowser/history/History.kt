package com.ctbrowser.history

import android.graphics.Color
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.InputType
import android.text.TextUtils
import android.text.TextWatcher
import android.text.format.DateFormat
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.webkit.CookieManager
import android.webkit.WebStorage
import android.webkit.WebView
import android.widget.CheckBox
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.SiteIconView
import com.ctbrowser.browser.primaryButton
import com.ctbrowser.core.Core
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.SettingsTile
import com.ctbrowser.ui.choiceSheet
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.haptic
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.text
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import com.ctbrowser.ui.t

/** One visit (`HistoryEntry`, docs/03 §6.4): `id` is the page, shared by its visits. */
data class Visit(val id: Long, val url: String, val title: String, val visitedAt: Long)

/**
 * The history screen's state (docs/06 §4 `HistoryStore`): visits newest first, paged; search
 * by FTS; removing a page takes all its visits. A slow older answer never replaces a newer one.
 */
class HistoryStore(private val core: Core, private val pageSize: Int = 100) {
    var entries: List<Visit> = emptyList()
        private set
    var query = ""
        private set
    var loaded = false
        private set
    var hasMore = false
        private set
    var error: String? = null
        private set
    var onChange: (() -> Unit)? = null
    private var generation = 0
    private var busy = false

    private fun parse(v: Any?): List<Visit> = (v as? JSONArray)?.let { a ->
        (0 until a.length()).map { a.getJSONObject(it) }.map { Visit(it.getLong("id"), it.getString("url"), it.optString("title"), it.getLong("visited_at")) }
    } ?: emptyList()

    fun load() {
        val gen = ++generation
        query = ""
        core.executor.run({ parse(core.call("history.listHistory", JSONObject().put("before_ms", JSONObject.NULL).put("limit", pageSize))) }) { r ->
            if (gen != generation) return@run
            loaded = true
            r.onSuccess { entries = it; hasMore = it.size == pageSize; error = null }.onFailure { error = it.message }
            onChange?.invoke()
        }
    }

    /** The next page of older visits, when the list nears its end. */
    fun more() {
        if (busy || !hasMore || query.isNotEmpty() || entries.isEmpty()) return
        busy = true
        val gen = generation
        core.executor.run({ parse(core.call("history.listHistory", JSONObject().put("before_ms", entries.last().visitedAt).put("limit", pageSize))) }) { r ->
            busy = false
            if (gen != generation) return@run
            r.onSuccess { entries = entries + it; hasMore = it.size == pageSize }.onFailure { error = it.message }
            onChange?.invoke()
        }
    }

    fun search(text: String) {
        val q = text.trim()
        if (q.isEmpty()) return load()
        val gen = ++generation
        query = q
        core.executor.run({ parse(core.call("history.searchHistory", JSONObject().put("query", q).put("limit", 200))) }) { r ->
            if (gen != generation) return@run
            r.onSuccess { entries = it; hasMore = false; error = null }.onFailure { error = it.message }
            onChange?.invoke()
        }
    }

    /** Removes the page with every visit to it; its other rows leave the list too. */
    fun remove(v: Visit) {
        entries = entries.filter { it.id != v.id }
        onChange?.invoke()
        core.executor.run({ core.call("history.deleteHistory", JSONObject().put("ids", JSONArray().put(v.id))) }) { r ->
            if (r.isFailure) load()
        }
    }
}

/** History (docs/10 §4 `HistoryScreen`): visits by day, search, remove, Clear browsing data. */
class HistoryScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.history), { browser.navigator.pop() }) {
    private val g = browser.graph
    private val store = HistoryStore(g.core)
    private val main = Handler(Looper.getMainLooper())
    private val list = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
    private val search = EditText(activity)
    private var rendered = 0
    private var searchJob: Runnable? = null

    init {
        action(R.drawable.ic_delete_sweep, t(R.string.clear_browsing_data)) { browser.openScreen("clear") }
        search.apply {
            hint = t(R.string.search_history)
            setSingleLine()
            style(16f, p.ink)
            setHintTextColor(p.inkMuted)
            inputType = InputType.TYPE_CLASS_TEXT
            background = rounded(p.field, activity.dpf(24f))
            setPadding(activity.dp(16), activity.dp(14), activity.dp(16), activity.dp(14))
            setCompoundDrawablesRelativeWithIntrinsicBounds(icon(activity, R.drawable.ic_search, p.inkMuted), null, null, null)
            compoundDrawablePadding = activity.dp(12)
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    searchJob?.let { main.removeCallbacks(it) }
                    val job = Runnable { store.search(s.toString()) }
                    searchJob = job
                    main.postDelayed(job, 120)
                }
            })
        }
        body.addView(search, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(activity.dp(16), activity.dp(4), activity.dp(16), activity.dp(4)) })
        body.addView(list)
        store.onChange = { render() }
        // Older visits load as the list nears its end.
        scroll.setOnScrollChangeListener { v, _, y, _, _ ->
            val child = (v as android.widget.ScrollView).getChildAt(0)
            if (y + v.height > child.height - activity.dp(800)) store.more()
        }
        store.load()
    }

    override fun onResume() {
        search.setText("")
        store.load()
    }

    private fun dayLabel(day: Calendar): String {
        val today = Calendar.getInstance()
        val diff = ((startOf(today).timeInMillis - startOf(day).timeInMillis) / 86_400_000L).toInt()
        return when (diff) {
            0 -> t(R.string.today)
            1 -> t(R.string.yesterday)
            else -> SimpleDateFormat(DateFormat.getBestDateTimePattern(Locale.getDefault(), "EEEEMMMMdyyyy"), Locale.getDefault()).format(day.time)
        }
    }

    private fun startOf(c: Calendar) = (c.clone() as Calendar).apply {
        set(Calendar.HOUR_OF_DAY, 0); set(Calendar.MINUTE, 0); set(Calendar.SECOND, 0); set(Calendar.MILLISECOND, 0)
    }

    private fun render() {
        list.removeAllViews()
        rendered = 0
        if (store.entries.isEmpty()) {
            if (!store.loaded) return
            list.addView(LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                setPadding(activity.dp(32), activity.dp(64), activity.dp(32), 0)
                addView(ImageView(activity).apply { setImageDrawable(icon(activity, R.drawable.ic_history, p.inkMuted)) }, LinearLayout.LayoutParams(activity.dp(48), activity.dp(48)))
                addView(text(activity, when {
                    store.error != null -> t(R.string.history_could_not_be_read_x, store.error)
                    store.query.isNotEmpty() -> t(R.string.no_pages_match)
                    else -> t(R.string.pages_you_visit_show_up_here)
                }, 15f, if (store.error != null) p.alert else p.inkMuted).apply { gravity = Gravity.CENTER; setPadding(0, activity.dp(12), 0, 0) })
            })
            return
        }
        var lastDay = -1L
        val time = DateFormat.getTimeFormat(activity)
        for (v in store.entries) {
            val c = Calendar.getInstance().apply { timeInMillis = v.visitedAt }
            val day = startOf(c).timeInMillis
            if (day != lastDay) {
                lastDay = day
                list.addView(text(activity, dayLabel(c), 13f, p.accent, bold = true).apply { setPadding(activity.dp(16), activity.dp(20), activity.dp(16), activity.dp(4)) })
            }
            list.addView(row(v, time.format(Date(v.visitedAt))))
        }
    }

    private fun row(v: Visit, time: String): View {
        val domain = DisplayUrl.of(v.url).domain
        return LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = activity.dp(64)
            setPadding(activity.dp(16), activity.dp(8), activity.dp(4), activity.dp(8))
            background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
            addView(SiteIconView(activity, p).apply { set(domain, g.tabs.faviconFile(domain)) }, LinearLayout.LayoutParams(activity.dp(40), activity.dp(40)))
            addView(LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                addView(text(activity, v.title.ifEmpty { domain }, 16f, p.ink).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END })
                addView(text(activity, domain, 13f, p.inkMuted).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END; setPadding(0, activity.dp(2), 0, 0) })
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(16) })
            addView(text(activity, time, 13f, p.inkMuted).apply { fontFeatureSettings = "tnum" }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(8) })
            addView(iconButton(activity, p, R.drawable.ic_close, t(R.string.remove_from_history), iconDp = 20, color = p.inkMuted) { store.remove(v) })
            contentDescription = "${v.title.ifEmpty { domain }}, $domain, $time"
            whenTapped { browser.navigator.popAll(); browser.navigate(v.url, typed = false) }
            setOnLongClickListener { browser.navigator.popAll(); browser.openInNewTab(v.url, incognito = false); true }
        }
    }
}

/**
 * Clear browsing data (docs/10 §4 `ClearDataScreen`, docs/07 §3). WebView keeps cookies, storage
 * and cache without dates, so those go whole whatever the range; the screen says so.
 */
class ClearDataScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.clear_browsing_data), { browser.navigator.pop() }) {
    private val g = browser.graph
    private val ranges = listOf("LastHour" to t(R.string.last_hour), "LastDay" to t(R.string.last_24_hours), "LastWeek" to t(R.string.last_7_days), "All" to t(R.string.all_time))
    private var range = "LastHour"
    private var history = true
    private var cookies = true
    private var cache = true
    private val checks = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
    private lateinit var rangeRow: SettingsTile
    private val button = primaryButton(activity, p, t(R.string.clear_data)) { clear() }

    init {
        rangeRow = tile(R.drawable.ic_schedule, t(R.string.time_range), value = t(R.string.last_hour)) {
            choiceSheet(activity, p, t(R.string.time_range), ranges, range) { id -> range = id; render() }
        }
        divider(0)
        body.addView(checks)
        body.addView(button, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(activity.dp(16), activity.dp(24), activity.dp(16), 0) })
        note(t(R.string.bookmarks_open_tabs_and_settings_stay))
        render()
    }

    private fun render() {
        rangeRow.setValue(ranges.first { it.first == range }.second)
        val partial = range != "All"
        checks.removeAllViews()
        fun check(res: Int, title: String, sub: String, value: Boolean, set: (Boolean) -> Unit) {
            val box = CheckBox(activity).apply { isChecked = value; isClickable = false; buttonTintList = android.content.res.ColorStateList.valueOf(p.accent) }
            checks.addView(LinearLayout(activity).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                minimumHeight = activity.dp(64)
                setPadding(activity.dp(16), activity.dp(8), activity.dp(12), activity.dp(8))
                background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
                addView(ImageView(activity).apply { setImageDrawable(icon(activity, res, p.inkMuted)) }, LinearLayout.LayoutParams(activity.dp(24), activity.dp(24)))
                addView(LinearLayout(activity).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(text(activity, title, 16f, p.ink, bold = true))
                    addView(text(activity, sub, 13f, p.inkMuted).apply { setPadding(0, activity.dp(2), 0, 0) })
                }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(16) })
                addView(box)
                whenTapped(null) { box.isChecked = !box.isChecked; haptic(Haptic.toggle(box.isChecked)); set(box.isChecked); button.isEnabled = history || cookies || cache; button.alpha = if (button.isEnabled) 1f else 0.38f }
            })
            checks.addView(View(activity).apply { setBackgroundColor(p.line) }, LinearLayout.LayoutParams(MATCH_PARENT, 1).apply { marginStart = activity.dp(56) })
        }
        check(R.drawable.ic_history, "History", if (range == "All") "Pages you visited, and the site icons on the new tab page" else "Pages you visited in this time range", history) { history = it }
        check(R.drawable.ic_cookie, "Cookies and site data", if (partial) "Signs you out of most sites. Clears all of them, not only this time range" else "Signs you out of most sites", cookies) { cookies = it }
        check(R.drawable.ic_image, "Cached images and files", if (partial) "Pages load from the network again. Clears all of it, not only this time range" else "Pages load from the network again", cache) { cache = it }
    }

    private fun clear() {
        button.isEnabled = false
        button.text = t(R.string.clearing)
        val all = range == "All"
        val icons = g.tabs.iconDir
        g.core.executor.run({
            if (history) {
                g.core.call("history.clearHistory", JSONObject().put("range", range))
                if (all) File(icons.path).deleteRecursively()
            }
        }) { r ->
            if (cookies) {
                CookieManager.getInstance().removeAllCookies(null)
                WebStorage.getInstance().deleteAllData()
            }
            if (cache) WebView(activity).apply { clearCache(true); destroy() }
            if (r.isSuccess) {
                browser.navigator.pop()
                browser.snack(t(R.string.browsing_data_cleared))
            } else {
                button.isEnabled = true
                button.text = t(R.string.clear_data)
                browser.snack(t(R.string.could_not_clear_x, r.exceptionOrNull()?.message))
            }
        }
    }
}

/** Recently closed tabs (docs/09 §11.1), newest first; tap reopens in a new tab. */
class RecentTabsScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.recent_tabs), { browser.navigator.pop() }) {
    init {
        val closed = browser.graph.tabs.closed.toList()
        if (closed.isEmpty()) empty(R.drawable.ic_tab, t(R.string.tabs_you_close_show_up_here))
        closed.forEachIndexed { i, c ->
            val url = c.url
            val title = c.title
            if (i > 0) divider(72)
            val domain = DisplayUrl.of(url).domain
            body.addView(LinearLayout(activity).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                minimumHeight = activity.dp(64)
                setPadding(activity.dp(16), activity.dp(8), activity.dp(16), activity.dp(8))
                background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
                addView(SiteIconView(activity, p).apply { set(domain, browser.graph.tabs.faviconFile(domain)) }, LinearLayout.LayoutParams(activity.dp(40), activity.dp(40)))
                addView(LinearLayout(activity).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(text(activity, title.ifEmpty { domain }, 16f, p.ink).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END })
                    addView(text(activity, domain, 13f, p.inkMuted))
                }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(16) })
                whenTapped {
                    browser.navigator.popAll()
                    browser.reopenClosed(url)
                }
            })
        }
    }
}
