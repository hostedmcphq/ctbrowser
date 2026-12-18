package com.ctbrowser.browser

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.GridLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.core.Format
import com.ctbrowser.core.Core
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.wordmark
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.NumberFormat
import java.util.Calendar
import com.ctbrowser.ui.t
import com.ctbrowser.ui.tp

/** Muted tints dark enough for white letters (≥ 4.5:1) in both themes; the domain picks one. */
private val TINTS = intArrayOf(
    0xFF0A5F4F.toInt(), 0xFF34557A.toInt(), 0xFF6B4E71.toInt(), 0xFF8A4F2A.toInt(),
    0xFF2E6A80.toInt(), 0xFF7A4148.toInt(), 0xFF4A6633.toInt(), 0xFF545A8C.toInt(),
)

fun tintFor(domain: String): Int {
    var h = 0
    for (c in domain) h = (h * 31 + c.code) and 0x7fffffff
    return TINTS[h % TINTS.size]
}

/**
 * A site's own favicon saved when it was visited, else its first letter on its tint (docs/10 §4
 * `SiteIcon`). Same look on the new tab page, in bookmarks and in history.
 */
@SuppressLint("ViewConstructor")
class SiteIconView(context: Context, private val palette: Palette, private val compact: Boolean = false) : View(context) {
    private var domain = ""
    private var bitmap: Bitmap? = null
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val letter = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        textAlign = Paint.Align.CENTER
        typeface = com.ctbrowser.ui.Theme.font(context, bold = true)
    }
    private val bmp = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val rect = RectF()
    private val src = Rect()
    private val dst = RectF()

    fun set(domain: String, file: File?) {
        this.domain = domain
        bitmap = file?.let { decoded(it) }
        invalidate()
    }

    companion object {
        /** Lists bind the same few icons over and over: decode each file once. */
        private val cache = android.util.LruCache<String, Bitmap>(96)

        private fun decoded(f: File): Bitmap? {
            val stamp = f.lastModified()
            if (stamp == 0L) return null // missing
            val key = "${f.path}@$stamp"
            cache.get(key)?.let { return it }
            return runCatching { BitmapFactory.decodeFile(f.path) }.getOrNull()?.also { cache.put(key, it) }
        }
    }

    override fun onDraw(canvas: Canvas) {
        val size = minOf(width, height).toFloat()
        val r = size * 0.32f
        rect.set(0f, 0f, size, size)
        val b = bitmap
        if (b != null) {
            fill.color = palette.field
            canvas.drawRoundRect(rect, r, r, fill)
            val g = if (compact) size * 0.8f else size * 0.54f
            val off = (size - g) / 2
            src.set(0, 0, b.width, b.height)
            dst.set(off, off, off + g, off + g)
            canvas.drawBitmap(b, src, dst, bmp)
        } else {
            // No domain: a new tab, drawn quiet with a plus.
            fill.color = if (domain.isEmpty()) palette.inkMuted else tintFor(domain)
            canvas.drawRoundRect(rect, r, r, fill)
            letter.textSize = size * 0.4f
            val ch = domain.firstOrNull()?.uppercase() ?: "+"
            canvas.drawText(ch, size / 2, size / 2 - (letter.descent() + letter.ascent()) / 2, letter)
        }
    }
}

/**
 * The CTBrowser mark drawn in code (DESIGN.md §7, the app icon's geometry), so no image ships for
 * it: a C in the theme's `ink`, open to the right by ±34°, holding the saffron keyhole.
 */
@SuppressLint("ViewConstructor")
class BrandMark(context: Context, private val palette: Palette) : View(context) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val path = Path()
    private val outer = RectF()
    private val inner = RectF()

    init {
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO // the wordmark beside it is read out
    }

    override fun onDraw(canvas: Canvas) {
        // The icon's units: a ring of radius 27 and 15, so the mark is 54 units across.
        val u = minOf(width, height) / 54f
        val cx = width / 2f
        val cy = height / 2f
        outer.set(cx - 27 * u, cy - 27 * u, cx + 27 * u, cy + 27 * u)
        inner.set(cx - 15 * u, cy - 15 * u, cx + 15 * u, cy + 15 * u)
        path.reset()
        // From the opening's lower edge round the left to its upper edge, then back inside: radial ends.
        path.arcTo(outer, OPENING, 360 - 2 * OPENING)
        path.arcTo(inner, -OPENING, -(360 - 2 * OPENING))
        path.close()
        paint.color = palette.ink
        canvas.drawPath(path, paint)
        // The keyhole: a head of radius 6.2 above the centre and a stem widening downwards.
        paint.color = SAFFRON
        canvas.drawCircle(cx, cy - 4 * u, 6.2f * u, paint)
        path.reset()
        path.moveTo(cx - 3.2f * u, cy - 2 * u)
        path.lineTo(cx + 3.2f * u, cy - 2 * u)
        path.lineTo(cx + 5 * u, cy + 11 * u)
        path.lineTo(cx - 5 * u, cy + 11 * u)
        path.close()
        canvas.drawPath(path, paint)
    }

    companion object {
        private const val OPENING = 34f
        /** The keyhole's saffron in both themes, as on the app icon (a logo, so no contrast floor). */
        const val SAFFRON = 0xFFF5B301.toInt()
    }
}

/**
 * New tab page (DESIGN.md §5): the mark and the wordmark over the search field in the upper middle,
 * voice in the field where the phone has a recognizer, the sites people visit as tiles, and "this
 * week" with the real block count of the last seven days and the blocking level, from the first
 * day (owner, 7 December 2026: "more modern, not just a button"). Once the field scrolls under the
 * bar, the bar shows the omnibox.
 */
@SuppressLint("ViewConstructor")
class NewTabView(
    context: Context,
    private val palette: Palette,
    private val core: Core,
    private val iconFor: (String) -> File?,
    private val onOpen: (String) -> Unit,
    private val onSearch: () -> Unit,
    private val onAddShortcut: () -> Unit,
    private val onShortcutMenu: (View, String, String) -> Unit,
    private val onSiteHistoryMenu: (View, String, String) -> Unit,
    private val onSearchVisible: (Boolean) -> Unit,
) : FrameLayout(context) {
    private data class Shortcut(val title: String, val url: String)
    private data class RefreshData(val top: JSONArray, val stats: JSONArray, val blocked: Int, val shortcuts: List<Shortcut>)

    private val scroll = ScrollView(context)
    private val column = LinearLayout(context)
    private val search = LinearLayout(context)
    private val gap = FrameLayout(context)
    private val brand = LinearLayout(context)
    private val mic = iconButton(context, palette, R.drawable.ic_mic, t(R.string.search_by_voice), color = palette.inkMuted) { onVoice?.invoke() }
    private val tiles = GridLayout(context)
    private val empty = TextView(context)
    private val week = LinearLayout(context)
    private val rateCard = LinearLayout(context)
    private var searchVisible = true

    /** Voice search from the field; null (no recognizer on the phone) hides the mic. */
    var onVoice: (() -> Unit)? = null
        set(value) {
            field = value
            mic.visibility = if (value != null) VISIBLE else GONE
        }

    /** The blocking level the week card names: the `filter_preset` setting. */
    var level: () -> String = { "standar" }

    /** The week card opens Ad blocking; null leaves it a card to read. */
    var onProtection: (() -> Unit)? = null

    /** The "Rate CTBrowser" card (docs/06 §18); null keeps it hidden. */
    var rating: Rating? = null

    /** [due]: not yet tapped or closed, and the app is a week old; [rate] opens the listing; [done] ends the card for good. */
    class Rating(val due: () -> Boolean, val rate: () -> Unit, val done: () -> Unit)

    init {
        setBackgroundColor(palette.paper)
        column.orientation = LinearLayout.VERTICAL
        column.setPadding(dp(20), 0, dp(20), 0)
        // The mark and the wordmark at the foot of the space over the field (DESIGN.md §7).
        brand.orientation = LinearLayout.HORIZONTAL
        brand.gravity = Gravity.CENTER_VERTICAL
        brand.addView(BrandMark(context, palette), LinearLayout.LayoutParams(dp(34), dp(34)).apply { marginEnd = dp(10) })
        brand.addView(wordmark(context, palette))
        gap.addView(brand, LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = dp(28) })
        column.addView(gap, LinearLayout.LayoutParams(MATCH_PARENT, dp(160)))

        search.orientation = LinearLayout.HORIZONTAL
        search.gravity = Gravity.CENTER_VERTICAL
        search.background = ripple(palette, rounded(palette.field, dpf(28f)), rounded(Color.WHITE, dpf(28f)))
        search.contentDescription = t(R.string.search_or_type_a_web_address)
        search.addView(ImageView(context).apply { setImageDrawable(icon(context, R.drawable.ic_search, palette.accent)) },
            LinearLayout.LayoutParams(dp(24), dp(24)).apply { marginStart = dp(20); marginEnd = dp(14) })
        search.addView(TextView(context).apply {
            text = t(R.string.search_or_type_a_web_address)
            style(17f, palette.inkMuted)
            setSingleLine(); ellipsize = TextUtils.TruncateAt.END
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        mic.visibility = GONE
        search.addView(mic, LinearLayout.LayoutParams(dp(48), dp(48)).apply { marginEnd = dp(4) })
        search.whenTapped { onSearch() }
        column.addView(search, LinearLayout.LayoutParams(MATCH_PARENT, dp(56)))

        tiles.columnCount = 4
        column.addView(tiles, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(36) })
        empty.text = t(R.string.sites_you_visit_often_will_show)
        empty.style(15f, palette.inkMuted)
        empty.gravity = Gravity.CENTER
        empty.visibility = GONE
        column.addView(empty, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(36) })
        week.visibility = GONE
        column.addView(week, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(32) })
        rateCard.visibility = GONE
        column.addView(rateCard, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(12) })
        // Room to scroll the field up to the bar even when the page is short.
        column.addView(View(context), LinearLayout.LayoutParams(MATCH_PARENT, context.resources.displayMetrics.heightPixels / 2))

        scroll.isVerticalScrollBarEnabled = false
        scroll.addView(column, MATCH_PARENT, WRAP_CONTENT)
        scroll.setOnScrollChangeListener { _, _, y, _, _ ->
            val visible = y < gap.height + dp(56) - dp(8)
            if (visible != searchVisible) {
                searchVisible = visible
                onSearchVisible(visible)
            }
        }
        addView(scroll, LayoutParams(MATCH_PARENT, MATCH_PARENT))
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        val g = (h * 0.24f).toInt().coerceIn(dp(24), dp(320))
        if (gap.layoutParams.height != g) post {
            gap.layoutParams = gap.layoutParams.apply { height = g }
            // A short window (landscape, split screen) keeps the field and drops the mark.
            brand.visibility = if (g >= dp(34 + 28 + 8)) VISIBLE else GONE
        }
    }

    /** Top sites and blocked requests per day, read again each time the page shows. */
    fun refresh() {
        scroll.scrollTo(0, 0)
        if (!searchVisible) {
            searchVisible = true
            onSearchVisible(true)
        }
        val rateDue = rating?.due?.invoke() == true
        core.executor.run({
            val top = core.call("history.topSites", JSONObject().put("limit", 16)) as? JSONArray ?: JSONArray()
            val stats = core.call("adblock.statsSummary", JSONObject().put("days", 7)) as? JSONArray ?: JSONArray()
            val year = if (rateDue) core.call("adblock.statsSummary", JSONObject().put("days", 365)) as? JSONArray ?: JSONArray() else JSONArray()
            val settings = core.call("settings.getSettings") as? JSONObject ?: JSONObject()
            val shortcutJson = settings.optJSONArray("home_shortcuts") ?: JSONArray()
            val shortcuts = (0 until shortcutJson.length()).mapNotNull { i ->
                shortcutJson.optJSONObject(i)?.let { Shortcut(it.optString("title"), it.optString("url")) }
                    ?.takeIf { it.title.isNotBlank() && (it.url.startsWith("https://", true) || it.url.startsWith("http://", true)) }
            }
            RefreshData(top, stats, (0 until year.length()).sumOf { year.getJSONObject(it).optInt("requests_blocked") }, shortcuts)
        }) { r ->
            val data = r.getOrNull() ?: return@run
            val seen = HashSet<String>()
            val sites = (0 until data.top.length()).map { data.top.getJSONObject(it) }
                .filter { seen.add(DisplayUrl.of(it.getString("url")).domain) }.take(8)
            showTiles(sites, data.shortcuts)
            showWeek(data.stats)
            showRate(if (rateDue && data.blocked >= RATE_AFTER_BLOCKED) data.blocked else 0)
        }
    }

    /** Once, after a week and [RATE_AFTER_BLOCKED] blocked requests; never while a page loads (it is the new tab page). */
    internal fun showRate(blocked: Int) {
        val rating = rating
        rateCard.removeAllViews()
        rateCard.visibility = if (blocked > 0 && rating != null) VISIBLE else GONE
        if (blocked <= 0 || rating == null) return
        rateCard.orientation = LinearLayout.HORIZONTAL
        rateCard.background = rounded(palette.field, dpf(22f))
        rateCard.setPadding(dp(20), dp(16), dp(4), dp(8))
        rateCard.addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(TextView(context).apply { text = t(R.string.rate_ctbrowser); style(16f, palette.ink, bold = true) })
            addView(TextView(context).apply {
                text = t(R.string.rate_card_body, NumberFormat.getIntegerInstance().format(blocked))
                style(14f, palette.inkMuted)
                setLineSpacing(0f, 1.25f)
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = dp(4) })
            addView(textButton(context, palette, t(R.string.rate_on_google_play)) {
                rateCard.visibility = GONE
                rating.done()
                rating.rate()
            }.apply { setPadding(0, 0, dp(12), 0) }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = dp(4) })
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        rateCard.addView(com.ctbrowser.ui.iconButton(context, palette, R.drawable.ic_close, t(R.string.close), color = palette.inkMuted) {
            rateCard.visibility = GONE
            rating.done()
        })
    }

    companion object {
        const val RATE_AFTER_BLOCKED = 500
        const val RATE_AFTER_DAYS = 7
    }

    private fun showTiles(sites: List<JSONObject>, shortcuts: List<Shortcut>) {
        tiles.removeAllViews()
        empty.visibility = if (sites.isEmpty() && shortcuts.isEmpty()) VISIBLE else GONE
        val cell = (width - dp(40)) / 4
        for (shortcut in shortcuts) {
            val domain = DisplayUrl.of(shortcut.url).domain
            addTile(
                shortcut.title,
                SiteIconView(context, palette).apply { set(domain, iconFor(domain)) },
                cell,
                onLongClick = { anchor -> onShortcutMenu(anchor, shortcut.title, shortcut.url); true },
            ) { onOpen(shortcut.url) }
        }
        for (s in sites) {
            val url = s.getString("url")
            val domain = DisplayUrl.of(url).domain
            val host = s.getString("host")
            addTile(
                domain.substringBefore('.'),
                SiteIconView(context, palette).apply { set(domain, iconFor(domain)) },
                cell,
                onLongClick = { anchor -> onSiteHistoryMenu(anchor, url, host); true },
            ) { onOpen(url) }
        }
        val add = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(0, dp(6), 0, dp(10))
            background = ripple(palette, null, rounded(Color.WHITE, dpf(16f)))
            contentDescription = t(R.string.add)
            addView(ImageView(context).apply {
                setImageDrawable(icon(context, R.drawable.ic_add, 0xFFFFFFFF.toInt()))
                background = oval(palette.accent)
                scaleType = ImageView.ScaleType.CENTER
            }, LinearLayout.LayoutParams(dp(56), dp(56)))
            addView(TextView(context).apply {
                text = t(R.string.add)
                style(12.5f, palette.ink)
                gravity = Gravity.CENTER
                setSingleLine(); ellipsize = TextUtils.TruncateAt.END
            }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(8) })
            whenTapped { onAddShortcut() }
        }
        tiles.addView(add, GridLayout.LayoutParams().apply { width = cell; height = WRAP_CONTENT; bottomMargin = dp(8) })
    }

    private fun addTile(title: String, iconView: View, cell: Int, onLongClick: ((View) -> Boolean)? = null, onClick: () -> Unit) {
        val tile = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(0, dp(6), 0, dp(10))
            background = ripple(palette, null, rounded(Color.WHITE, dpf(16f)))
            contentDescription = t(R.string.open_x, title)
            addView(iconView, LinearLayout.LayoutParams(dp(56), dp(56)))
            addView(TextView(context).apply {
                text = title
                style(12.5f, palette.ink)
                gravity = Gravity.CENTER
                setSingleLine(); ellipsize = TextUtils.TruncateAt.END
            }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(8) })
            whenTapped { onClick() }
            if (onLongClick != null) setOnLongClickListener { onLongClick(it) }
        }
        tiles.addView(tile, GridLayout.LayoutParams().apply { width = cell; height = WRAP_CONTENT; bottomMargin = dp(8) })
    }

    /** This week's real block count with one bar per day (stats_daily, docs/02). */
    private fun showWeek(stats: JSONArray) {
        // `day` is yyyymmdd in the device's time zone (rust domain::time::day_key).
        val byDay = HashMap<Int, Int>()
        for (i in 0 until stats.length()) stats.getJSONObject(i).let { byDay[it.getInt("day")] = it.optInt("requests_blocked") }
        val days = (6 downTo 0).map { back ->
            val c = Calendar.getInstance().apply { add(Calendar.DAY_OF_YEAR, -back) }
            byDay[c.get(Calendar.YEAR) * 10000 + (c.get(Calendar.MONTH) + 1) * 100 + c.get(Calendar.DAY_OF_MONTH)] ?: 0
        }
        val total = days.sum()
        val levelName = t(if (level() == "maksimal") R.string.maximum else R.string.standard)
        week.removeAllViews()
        // Shown from the first day, 0 included: the level is set and blocking is on before any page.
        week.visibility = VISIBLE
        week.orientation = LinearLayout.HORIZONTAL
        week.gravity = Gravity.BOTTOM
        val open = onProtection
        week.background = if (open != null) ripple(palette, rounded(palette.field, dpf(22f)), rounded(Color.WHITE, dpf(22f))) else rounded(palette.field, dpf(22f))
        week.isClickable = open != null
        if (open != null) week.whenTapped { open() } else week.setOnClickListener(null)
        week.setPadding(dp(20), dp(18), dp(20), dp(16))
        week.contentDescription = tp(R.plurals.ads_blocked_this_week, total, Format.digits(total)) + ". " + t(R.string.blocking_level) + ": " + levelName
        week.addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(LinearLayout(context).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(ImageView(context).apply { setImageDrawable(icon(context, R.drawable.ic_shield, palette.accent)) }, LinearLayout.LayoutParams(dp(18), dp(18)))
                addView(TextView(context).apply { text = t(R.string.this_week); style(13f, palette.inkMuted) },
                    LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(6) })
            })
            addView(TextView(context).apply {
                text = NumberFormat.getIntegerInstance().format(total)
                style(34f, palette.ink, bold = true)
                fontFeatureSettings = "tnum"
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = dp(10) })
            addView(TextView(context).apply { text = t(R.string.ads_and_trackers_blocked); style(14f, palette.inkMuted) },
                LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = dp(4) })
            // The level as a small capsule (`accentPill`, DESIGN.md §3), on its own line for long names.
            addView(TextView(context).apply {
                text = levelName
                style(12f, palette.ink, bold = true)
                setPadding(dp(10), dp(3), dp(10), dp(3))
                background = rounded(palette.accentPill, dpf(12f))
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = dp(12) })
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        val peak = days.max().coerceAtLeast(1)
        val labels = arrayOf("M", "T", "W", "T", "F", "S", "S")
        val weekday = (Calendar.getInstance().get(Calendar.DAY_OF_WEEK) + 5) % 7 // 0 = Monday
        for (i in 0 until 7) {
            week.addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL or Gravity.BOTTOM
                val h = if (days[i] == 0) dp(3) else (dp(48) * days[i] / peak).coerceIn(dp(3), dp(48))
                addView(View(context).apply {
                    background = rounded(if (i == 6) palette.accent else (palette.inkMuted and 0x00FFFFFF) or 0x4D000000, dpf(4f))
                }, LinearLayout.LayoutParams(dp(8), h))
                addView(TextView(context).apply {
                    text = labels[((weekday - (6 - i)) % 7 + 7) % 7]
                    style(10f, if (i == 6) palette.ink else palette.inkMuted)
                }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = dp(6) })
            }, LinearLayout.LayoutParams(WRAP_CONTENT, dp(72)).apply { marginStart = dp(6) })
        }
    }
}

/**
 * The new tab page of an incognito tab: what incognito keeps and what it does not (docs/10 §9
 * `incognito_intro`), on the incognito paper. No tiles or counts from normal browsing; the
 * omnibox stays in the bar.
 */
class IncognitoIntroView(context: Context) : FrameLayout(context) {
    init {
        val p = Palette.INCOGNITO
        setBackgroundColor(p.paper)
        isClickable = true
        addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(context.dp(28), 0, context.dp(28), 0)
            addView(ImageView(context).apply {
                setImageDrawable(com.ctbrowser.ui.icon(context, R.drawable.ic_visibility_off, p.inkMuted))
            }, LinearLayout.LayoutParams(context.dp(40), context.dp(40)))
            addView(com.ctbrowser.ui.text(context, t(R.string.you_re_incognito), 24f, p.ink, bold = true).apply {
                setPadding(0, context.dp(16), 0, context.dp(8))
                accessibilityHeading()
            })
            addView(com.ctbrowser.ui.text(context,
                t(R.string.pages_you_view_here_won_t),
                16f, p.inkMuted).apply { setLineSpacing(0f, 1.25f) })
            addView(com.ctbrowser.ui.text(context,
                t(R.string.cookies_and_site_data_are_deleted),
                16f, p.inkMuted).apply { setLineSpacing(0f, 1.25f); setPadding(0, context.dp(12), 0, 0) })
        }, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT).apply {
            topMargin = (context.resources.displayMetrics.heightPixels * 0.14f).toInt()
        })
    }

    private fun TextView.accessibilityHeading() {
        if (android.os.Build.VERSION.SDK_INT >= 28) isAccessibilityHeading = true
    }
}
