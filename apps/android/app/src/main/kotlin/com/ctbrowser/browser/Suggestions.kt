package com.ctbrowser.browser

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Color
import android.os.Handler
import android.os.Looper
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.core.Core
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.core.cleanLink
import com.ctbrowser.core.Http
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Theme
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import org.json.JSONArray
import org.json.JSONObject
import com.ctbrowser.ui.t
import kotlin.math.abs

/** One local suggestion (`Suggestion`, docs/03 §6.6). */
data class LocalSuggestion(val title: String, val url: String, val bookmark: Boolean, val inline: String?)

/** Suggestions state: local at once, remote after 150 ms (docs/09 §4.2). */
data class OmniboxState(
    val query: String = "",
    val local: List<LocalSuggestion> = emptyList(),
    val remote: List<String> = emptyList(),
    val inline: String? = null,
    /** Trending searches of [trendingGeo] while the field is empty (docs/decisions/2026-12-07-trending.md). */
    val trending: List<String> = emptyList(),
    val trendingGeo: String = "",
)

class OmniboxStore(private val core: Core, private val http: Http, private val context: android.content.Context) {
    var state = OmniboxState()
        private set
    var onChange: ((OmniboxState) -> Unit)? = null
    private var seq = 0
    private val main = Handler(Looper.getMainLooper())
    private var remoteJob: Runnable? = null

    /** `allowInline` is false right after a deletion, so backspace removes the completion. */
    fun query(text: String, allowInline: Boolean, incognito: Boolean, suggestionsOn: Boolean, trendingOn: Boolean = false) {
        val mine = ++seq
        remoteJob?.let { main.removeCallbacks(it) }
        if (text.isBlank()) {
            blank(mine, incognito, trendingOn)
            return
        }
        core.executor.run({ core.call("omnibox.localSuggestions", JSONObject().put("text", text).put("limit", 5)) as? JSONArray }) { r ->
            if (mine != seq) return@run
            val local = r.getOrNull()?.let { a ->
                (0 until a.length()).map { i ->
                    val o = a.getJSONObject(i)
                    LocalSuggestion(
                        o.optString("title"), o.optString("url"), o.optString("source") == t(R.string.bookmark),
                        o.optString("inline_completion").takeIf { o.has("inline_completion") && !o.isNull("inline_completion") },
                    )
                }
            } ?: emptyList()
            val inline = if (allowInline) local.firstOrNull()?.inline else null
            emit(OmniboxState(text, local, if (state.query == text) state.remote else emptyList(), inline))
            if (incognito || !suggestionsOn) return@run
            val job = Runnable { fetchRemote(text, mine) }
            remoteJob = job
            main.postDelayed(job, 150)
        }
    }

    private fun fetchRemote(text: String, mine: Int) {
        core.executor.run({
            val url = core.call("omnibox.suggestRequestUrl", JSONObject().put("text", text)) as? String ?: return@run null
            val res = http.get(url, timeoutMs = 1500, maxBytes = 256 * 1024)
            if (res.status != 200) return@run null
            core.call("omnibox.parseRemoteSuggestions", JSONObject().put("body", String(res.body))) as? JSONArray
        }) { r ->
            if (mine != seq) return@run
            val a = r.getOrNull() ?: return@run
            val remote = (0 until minOf(a.length(), 4)).map { a.getString(it) }
            emit(state.copy(remote = remote))
        }
    }

    /**
     * The empty field: the kept trending list of the country at once, a fresh one when it is
     * older than three hours. Never in incognito or with the switch off.
     */
    private fun blank(mine: Int, incognito: Boolean, trendingOn: Boolean) {
        if (incognito || !trendingOn) return emit(OmniboxState())
        val geo = Trending.country(context)
        emit(OmniboxState(trending = Trending.cached(context, geo), trendingGeo = geo))
        if (!Trending.needsFetch(context, geo)) return
        core.executor.run({ Trending.fetch(context, http, geo) }) { r ->
            val terms = r.getOrNull() ?: return@run
            if (mine == seq && state.query.isBlank()) emit(state.copy(trending = terms, trendingGeo = geo))
        }
    }

    fun clear() {
        seq++
        remoteJob?.let { main.removeCallbacks(it) }
        emit(OmniboxState())
    }

    private fun emit(s: OmniboxState) {
        state = s
        onChange?.invoke(s)
    }
}

/**
 * Suggestions below the focused omnibox (docs/10 §4 `SuggestionsView`). The best match sits next
 * to the field: at the top, or at the bottom when the bar is at the bottom. A tap outside the
 * rows closes editing.
 */
@SuppressLint("ViewConstructor")
class SuggestionsView(context: Context, private var palette: Palette) : FrameLayout(context) {
    interface Listener {
        fun openUrl(url: String)
        fun submitText(text: String)
        fun fill(text: String)
        fun dismiss()
        fun share(url: String, title: String)
        fun copied()
        fun pasteAndGo()
        /** An address key above the keyboard: [text] goes in at the cursor. */
        fun insert(text: String)
        fun removeHistory(url: String)
    }

    var listener: Listener? = null

    /**
     * A link on the clipboard (docs/09 §4.2): its address when it could be read without a system
     * notice, else "" (Android 12+ only says that the clip is a link until it is pasted); null
     * when there is none.
     */
    var copiedLink: String? = null
    var fromBottom = false
    private val scroll = ScrollView(context)
    private val list = LinearLayout(context)

    /**
     * Address pieces docked above the keyboard (docs/10 §4): many keyboards show no ".com" key
     * in another app's address field, so the panel brings its own.
     */
    var addressKeys: List<String> = emptyList()
        set(value) { if (value != field) { field = value; buildKeys() } }
    private val keys = LinearLayout(context)
    private val keyBar = android.widget.HorizontalScrollView(context)

    init {
        setBackgroundColor(palette.paper)
        list.orientation = LinearLayout.VERTICAL
        list.setPadding(dp(4), dp(4), dp(4), dp(4))
        scroll.addView(list, MATCH_PARENT, WRAP_CONTENT)
        scroll.isVerticalScrollBarEnabled = false
        // The list always fills the panel, so a tap on the empty space below the rows reaches it.
        scroll.isFillViewport = true
        addView(scroll, LayoutParams(MATCH_PARENT, MATCH_PARENT).apply { bottomMargin = dp(KEY_BAR_DP) })
        keys.orientation = LinearLayout.HORIZONTAL
        keys.gravity = Gravity.CENTER_VERTICAL
        keys.setPadding(dp(10), 0, dp(10), 0)
        keyBar.isHorizontalScrollBarEnabled = false
        keyBar.addView(keys, WRAP_CONTENT, MATCH_PARENT)
        addView(keyBar, LayoutParams(MATCH_PARENT, dp(KEY_BAR_DP), Gravity.BOTTOM))
        whenTapped(null) { listener?.dismiss() }
        list.whenTapped(null) { listener?.dismiss() }
        // Dragging the list puts the keyboard away to show more rows; the field keeps its text.
        val slop = android.view.ViewConfiguration.get(context).scaledTouchSlop
        var downY = 0f
        scroll.setOnTouchListener { v, e ->
            when (e.actionMasked) {
                android.view.MotionEvent.ACTION_DOWN -> downY = e.rawY
                android.view.MotionEvent.ACTION_MOVE -> if (kotlin.math.abs(e.rawY - downY) > slop) {
                    v.context.getSystemService(android.view.inputmethod.InputMethodManager::class.java)
                        ?.hideSoftInputFromWindow(v.windowToken, 0)
                }
            }
            false
        }
    }

    fun apply(p: Palette) {
        palette = p
        setBackgroundColor(p.paper)
        buildKeys()
    }

    private fun buildKeys() {
        keys.removeAllViews()
        keyBar.background = android.graphics.drawable.LayerDrawable(arrayOf(
            android.graphics.drawable.ColorDrawable(palette.paper),
            android.graphics.drawable.ColorDrawable(palette.line),
        )).apply { setLayerHeight(1, dp(1).coerceAtLeast(1) / 2 + 1) }
        for (k in addressKeys) {
            keys.addView(TextView(context).apply {
                text = k
                style(15f, palette.ink, bold = true)
                gravity = Gravity.CENTER
                minWidth = dp(52)
                setPadding(dp(14), 0, dp(14), 0)
                val shape = rounded(palette.field, dpf(18f))
                background = ripple(palette, shape, rounded(Color.WHITE, dpf(18f)))
                whenTapped { listener?.insert(k) }
            }, LinearLayout.LayoutParams(WRAP_CONTENT, dp(36)).apply { marginEnd = dp(8) })
        }
        keyBar.visibility = if (addressKeys.isEmpty()) GONE else VISIBLE
        (scroll.layoutParams as LayoutParams).bottomMargin = if (addressKeys.isEmpty()) 0 else dp(KEY_BAR_DP)
    }

    /** [classify] answers what Enter would open for the typed text: a URL, or null for a search. */
    fun show(s: OmniboxState, currentUrl: String?, currentTitle: String, classify: (String) -> String?) {
        list.removeAllViews()
        val typing = s.query.isNotBlank() && s.query != currentUrl
        val rows = mutableListOf<View>()
        if (!typing && currentUrl != null && currentUrl.startsWith("http")) rows += currentPage(currentUrl, currentTitle)
        copiedLink?.takeIf { !typing && it != currentUrl }?.let { link ->
            rows += row(R.drawable.ic_content_paste, t(R.string.link_you_copied),
                if (link.isEmpty()) t(R.string.tap_to_open_it) else domainText(context, link, palette), onTap = { listener?.pasteAndGo() })
        }
        if (typing) {
            val text = s.query + (s.inline ?: "")
            val url = classify(text)
            rows += if (url != null) row(R.drawable.ic_public, DisplayUrl.of(url).domain, domainText(context, url, palette), strong = true, onTap = { listener?.openUrl(url) })
            else row(R.drawable.ic_search, text, t(R.string.search_the_web), strong = true, onTap = { listener?.submitText(text) })
        }
        for (l in s.local) {
            rows += row(
                if (l.bookmark) R.drawable.ic_bookmark else R.drawable.ic_history,
                l.title.ifEmpty { DisplayUrl.of(l.url).domain },
                domainText(context, l.url, palette),
                onTap = { listener?.openUrl(l.url) },
                fill = { listener?.fill(l.url) },
                onSwipeDelete = if (l.bookmark) null else ({ listener?.removeHistory(l.url) }),
            )
        }
        for (q in s.remote.filter { it != s.query }) {
            rows += row(R.drawable.ic_search, q, null, onTap = { listener?.submitText(q) }, fill = { listener?.fill(q) })
        }
        if (!typing && s.trending.isNotEmpty()) {
            val place = if (s.trendingGeo.isEmpty()) "" else java.util.Locale("", s.trendingGeo).getDisplayCountry(java.util.Locale.getDefault())
            val header = TextView(context).apply {
                text = if (place.isEmpty()) t(R.string.trending_searches) else t(R.string.trending_in_x, place)
                style(13f, palette.inkMuted)
                setPadding(dp(16), dp(12), dp(16), dp(4))
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
                isFocusable = false
            }
            val trend = s.trending.map { q -> row(R.drawable.ic_travel_explore, q, null, onTap = { listener?.submitText(q) }, fill = { listener?.fill(q) }) }
            // The heading stays above its rows when the list grows up from a bottom bar.
            rows += if (fromBottom) trend + header else listOf(header) + trend
        }
        (if (fromBottom) rows.reversed() else rows).forEach { list.addView(it, MATCH_PARENT, WRAP_CONTENT) }
        list.gravity = if (fromBottom) Gravity.BOTTOM else Gravity.TOP
        if (fromBottom) scroll.post { scroll.fullScroll(View.FOCUS_DOWN) }
    }

    private fun badge(res: Int, color: Int) = ImageView(context).apply {
        setImageDrawable(icon(context, res, color))
        scaleType = ImageView.ScaleType.CENTER_INSIDE
        val p = dp(6)
        setPadding(p, p, p, p)
        background = oval(palette.field)
    }

    private fun row(
        res: Int,
        title: String,
        subtitle: CharSequence?,
        strong: Boolean = false,
        onTap: () -> Unit,
        fill: (() -> Unit)? = null,
        onSwipeDelete: (() -> Unit)? = null,
    ): View =
        LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(52)
            setPadding(dp(8), 0, 0, 0)
            background = ripple(palette, null, rounded(Color.WHITE, dpf(14f)))
            whenTapped { onTap() }
            addView(badge(res, if (strong) palette.accent else palette.inkMuted), LinearLayout.LayoutParams(dp(32), dp(32)))
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                addView(TextView(context).apply {
                    text = title
                    style(16f, palette.ink)
                    setSingleLine(); ellipsize = TextUtils.TruncateAt.END
                })
                if (subtitle != null) addView(TextView(context).apply {
                    text = subtitle
                    style(13f, palette.inkMuted)
                    setSingleLine(); ellipsize = TextUtils.TruncateAt.END
                })
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(14); topMargin = dp(6); bottomMargin = dp(6) })
            if (fill != null) addView(iconButton(context, palette, R.drawable.ic_north_west, t(R.string.edit_before_opening), iconDp = 20, color = palette.inkMuted) { fill() })
            else addView(View(context), LinearLayout.LayoutParams(dp(12), 1))
            if (onSwipeDelete != null) enableSwipeDelete(this, onSwipeDelete)
        }

    private fun enableSwipeDelete(view: View, onDelete: () -> Unit) {
        val slop = ViewConfiguration.get(context).scaledTouchSlop
        var downX = 0f
        var downY = 0f
        var swiping = false
        view.setOnTouchListener { v, event ->
            when (event.actionMasked) {
                android.view.MotionEvent.ACTION_DOWN -> {
                    downX = event.rawX
                    downY = event.rawY
                    swiping = false
                    false
                }
                android.view.MotionEvent.ACTION_MOVE -> {
                    val dx = event.rawX - downX
                    val dy = event.rawY - downY
                    if (swiping || (abs(dx) > slop && abs(dx) > abs(dy))) {
                        swiping = true
                        v.parent?.requestDisallowInterceptTouchEvent(true)
                        v.translationX = dx.coerceIn(-dp(160).toFloat(), dp(160).toFloat())
                    }
                    swiping
                }
                android.view.MotionEvent.ACTION_UP -> {
                    if (!swiping) return@setOnTouchListener false
                    v.parent?.requestDisallowInterceptTouchEvent(false)
                    if (abs(v.translationX) >= dp(88)) {
                        v.animate()
                            .translationX(if (v.translationX < 0) -v.width.toFloat() else v.width.toFloat())
                            .alpha(0f)
                            .setDuration(150)
                            .withEndAction { onDelete() }
                            .start()
                    } else {
                        v.animate().translationX(0f).setDuration(120).start()
                    }
                    true
                }
                android.view.MotionEvent.ACTION_CANCEL -> {
                    if (!swiping) return@setOnTouchListener false
                    v.parent?.requestDisallowInterceptTouchEvent(false)
                    v.animate().translationX(0f).setDuration(120).start()
                    true
                }
                else -> swiping
            }
        }
    }

    /** The page in the tab, with the actions people reach for from the address bar. */
    private fun currentPage(url: String, title: String): View = LinearLayout(context).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(10), dp(6), 0, dp(6))
        background = rounded(Color.TRANSPARENT, dpf(16f), 1, palette.line)
        addView(badge(R.drawable.ic_language, palette.ink), LinearLayout.LayoutParams(dp(32), dp(32)))
        addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(TextView(context).apply {
                text = title.ifEmpty { t(R.string.this_page) }
                style(16f, palette.ink, bold = true)
                setSingleLine(); ellipsize = TextUtils.TruncateAt.END
            })
            addView(TextView(context).apply {
                text = domainText(context, url, palette)
                style(13f, palette.inkMuted)
                setSingleLine(); ellipsize = TextUtils.TruncateAt.END
            })
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(12) })
        addView(iconButton(context, palette, R.drawable.ic_content_copy, t(R.string.copy_link), iconDp = 20) {
            context.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("URL", cleanLink(url)))
            listener?.copied()
        })
        addView(iconButton(context, palette, R.drawable.ic_share, t(R.string.share), iconDp = 20) { listener?.share(url, title) })
        addView(iconButton(context, palette, R.drawable.ic_edit, t(R.string.edit_address), iconDp = 20) { listener?.fill(url) })
        layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(4) }
    }
}

/** Height of the address keys above the keyboard. */
private const val KEY_BAR_DP = 52

/** Countries whose sites mostly end in `.co.xx`, and those that use `.com.xx`; elsewhere `.xx` itself is the custom. */
private const val CO = "ao bw cr id il in jp ke kr ls ma mz nz th tz ug uk uz za zm zw"
private const val COM = "ar au bd bh bn bo br cn co cu cy do ec eg et fj gh gt hk jo kh kw lb lk ly mm mt mx my na ng ni np om pa pe pg ph " +
    "pk pl pr py qa sa sg sv tr tw ua uy ve vn"

/**
 * Address keys for [country] (ISO code, any case; docs/10 §4): the endings the sites there use.
 * Without a country, and in the United States, the general ones.
 */
fun addressKeysFor(country: String): List<String> {
    val cc = country.lowercase().let { if (it == "gb") "uk" else it }
    val endings = when {
        cc.length != 2 || cc == "us" -> listOf(".org", ".net")
        cc in CO.split(' ') -> listOf(".co.$cc", ".$cc")
        cc in COM.split(' ') -> listOf(".com.$cc", ".$cc")
        else -> listOf(".$cc", ".org")
    }
    return listOf("www.", ".com") + endings + "/"
}
