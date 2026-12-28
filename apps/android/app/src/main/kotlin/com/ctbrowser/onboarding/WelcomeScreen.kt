package com.ctbrowser.onboarding

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.GridLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.adblock.AdblockStatusStore
import com.ctbrowser.browser.BrandMark
import com.ctbrowser.browser.SiteIconView
import com.ctbrowser.browser.primaryButton
import com.ctbrowser.core.Core
import com.ctbrowser.settings.SettingsStore
import com.ctbrowser.ui.EASE_OUT
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Screen
import com.ctbrowser.ui.Theme
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import com.ctbrowser.ui.wordmark
import org.json.JSONObject

/** Search engines offered everywhere (ADR-20: DuckDuckGo first and default). */
val ENGINES = listOf(
    "duckduckgo" to "DuckDuckGo", "google" to "Google", "bing" to "Bing",
    "startpage" to "Startpage", "ecosia" to "Ecosia", "brave" to "Brave Search",
)

/** Each engine's own mark, vectors from tool/make_engine_icons.py. */
val ENGINE_MARKS = mapOf(
    "duckduckgo" to R.drawable.engine_duckduckgo, "google" to R.drawable.engine_google, "bing" to R.drawable.engine_bing,
    "startpage" to R.drawable.engine_startpage, "ecosia" to R.drawable.engine_ecosia, "brave" to R.drawable.engine_brave,
)

/**
 * First run (docs/09 §7): two choices with good defaults, then the browser. Shown once. Revised
 * 7 December 2026 (owner: "more modern, not just buttons"): the mark beside the wordmark, the
 * level as two ways in one capsule with what the chosen one blocks under it, the engines as tiles
 * like the new tab page's sites. The address bar's place joined them on 28 December 2026 (owner,
 * after a review asked for it at the bottom: the setting was there, under Settings › Appearance,
 * but nobody found it).
 */
class WelcomeScreen(
    context: Context,
    private val p: Palette,
    private val core: Core,
    private val settings: SettingsStore,
    private val adblock: AdblockStatusStore,
    private val onDone: () -> Unit,
) : Screen {
    private var preset = if (settings.filterPreset == "maksimal") "maksimal" else "standar"
    private var engine = settings.searchEngine
    private var barAtBottom = settings.addressBarBottom
    private val levels = listOf(
        Triple("standar", t(R.string.standard), t(R.string.ads_trackers_cookie_notices_and_app)),
        Triple("maksimal", t(R.string.maximum), t(R.string.also_social_widgets_pop_ups_newsletter)),
    )
    private val note = text(context, "", 14f, p.inkMuted).apply { setLineSpacing(0f, 1.25f); minLines = 2 }
    private val level = TwoWay(context, p, levels.map { it.second }, levels.map { "${it.second}. ${it.third}" }) { i ->
        preset = levels[i].first
        showLevel(animate = true)
    }
    /** Top and Bottom: each a small phone with the bar drawn where it goes. */
    private val barTiles: List<BarTile> = listOf(false, true).map { bottom ->
        BarTile(context, p, bottom, t(if (bottom) R.string.bottom else R.string.top),
            t(if (bottom) R.string.bottom_within_thumb_reach else R.string.top)) { barAtBottom = bottom; showBar() }
    }
    private val engines = GridLayout(context).apply { columnCount = 3 }
    private val tiles = ArrayList<Pair<String, EngineTile>>()
    private val start = primaryButton(context, p, t(R.string.start_browsing)) { finish() }

    // Start browsing stays on screen below the choices, which scroll on short phones (owner,
    // 7 December 2026: "buat menempel"); the same as iOS.
    override val view: View = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        setBackgroundColor(p.paper)
        fitsSystemWindows = true
        addView(ScrollView(context).apply {
            isFillViewport = true
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(24), dp(40), dp(24), dp(12))
                // The mark beside the wordmark (DESIGN.md §7).
                addView(LinearLayout(context).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                    addView(BrandMark(context, p), LinearLayout.LayoutParams(dp(40), dp(40)).apply { marginEnd = dp(12) })
                    addView(wordmark(context, p))
                })
                addView(text(context, t(R.string.pages_without_ads_from_the_first), 30f, p.ink, bold = true).apply {
                    setPadding(0, dp(32), 0, 0); setLineSpacing(0f, 1.1f)
                })
                addView(text(context, t(R.string.ads_and_trackers_are_blocked_with), 16f, p.inkMuted).apply {
                    setPadding(0, dp(12), 0, 0); setLineSpacing(0f, 1.3f)
                })
                addView(heading(context, t(R.string.blocking_level)).apply { setPadding(0, dp(36), 0, dp(12)) })
                addView(level, LinearLayout.LayoutParams(MATCH_PARENT, dp(52)))
                addView(note, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(10) })
                addView(heading(context, t(R.string.address_bar)).apply { setPadding(0, dp(28), 0, dp(12)) })
                addView(LinearLayout(context).apply {
                    orientation = LinearLayout.HORIZONTAL
                    barTiles.forEachIndexed { i, tile ->
                        addView(tile, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { if (i > 0) marginStart = dp(12) })
                    }
                }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
                addView(heading(context, t(R.string.search_engine)).apply { setPadding(0, dp(28), 0, dp(14)) })
                addView(engines, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            })
        }, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        addView(start, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(dp(24), dp(12), dp(24), dp(16)) })
    }

    init {
        for ((id, name) in ENGINES) {
            val tile = EngineTile(context, p, ENGINE_MARKS.getValue(id), name) { engine = id; showEngine() }
            tiles += id to tile
            engines.addView(tile, GridLayout.LayoutParams(GridLayout.spec(GridLayout.UNDEFINED), GridLayout.spec(GridLayout.UNDEFINED, 1f)).apply {
                width = 0
                bottomMargin = context.dp(12)
            })
        }
        showLevel(animate = false)
        showBar()
        showEngine()
    }

    override fun onBack() = true // nothing behind the first-run screen

    private fun heading(context: Context, value: String) = text(context, value, 16f, p.ink, bold = true).apply {
        if (android.os.Build.VERSION.SDK_INT >= 28) isAccessibilityHeading = true
    }

    private fun showLevel(animate: Boolean) {
        val i = levels.indexOfFirst { it.first == preset }.coerceAtLeast(0)
        level.select(i, animate)
        note.text = levels[i].third
    }

    private fun showBar() {
        barTiles.forEachIndexed { i, tile -> tile.chosen = (i == 1) == barAtBottom }
    }

    private fun showEngine() {
        for ((id, tile) in tiles) tile.chosen = id == engine
    }

    private fun finish() {
        start.isEnabled = false
        start.text = t(R.string.saving)
        settings.set("search_engine", engine) { settings.set("address_bar_bottom", barAtBottom) {
            if (preset != settings.filterPreset) {
                core.executor.run({ core.call("filters.setPreset", JSONObject().put("preset", if (preset == "maksimal") "Maksimal" else "Standar")) }) {
                    settings.reload {
                        adblock.listsChanged() // the lists for the new level download in the background
                        settings.set("onboarding_done", true) { onDone() }
                    }
                }
            } else settings.set("onboarding_done", true) { onDone() }
        } }
    }
}

/**
 * Two ways in a `field` capsule; an `accent` thumb under the chosen one slides 180 ms (DESIGN.md
 * §5, like the switcher's normal and incognito pill). Screen readers hear each way as a button
 * with [descriptions], the chosen one selected.
 */
@SuppressLint("ViewConstructor")
private class TwoWay(context: Context, private val p: Palette, labels: List<String>, descriptions: List<String>, onPick: (Int) -> Unit) : FrameLayout(context) {
    private val thumb = View(context).apply { background = rounded(p.accent, context.dpf(22f)) }
    private val ways = labels.mapIndexed { i, label ->
        TextView(context).apply {
            text = label
            gravity = Gravity.CENTER
            style(15f, p.ink, bold = true)
            contentDescription = descriptions[i]
            background = ripple(p, null, rounded(Color.WHITE, context.dpf(22f)))
            whenTapped(Haptic.SELECT) { onPick(i) }
        }
    }
    private var chosen = 0

    init {
        background = rounded(p.field, context.dpf(26f))
        val pad = context.dp(4)
        setPadding(pad, pad, pad, pad)
        addView(thumb, LayoutParams(0, MATCH_PARENT))
        addView(LinearLayout(context).apply {
            for (way in ways) addView(way, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f))
        }, LayoutParams(MATCH_PARENT, MATCH_PARENT))
    }

    /** Where the thumb sits for way [i]: mirrored right to left. */
    private fun offset(i: Int): Float {
        val w = thumb.layoutParams.width
        return i * w * if (layoutDirection == LAYOUT_DIRECTION_RTL) -1f else 1f
    }

    fun select(i: Int, animate: Boolean) {
        chosen = i
        ways.forEachIndexed { k, way ->
            way.isSelected = k == i
            way.setTextColor(if (k == i) p.onAccent else p.ink)
        }
        if (animate && isLaidOut) thumb.animate().translationX(offset(i)).setDuration(Theme.ms(180)).setInterpolator(EASE_OUT).start()
        else thumb.translationX = offset(i)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        val half = (w - paddingLeft - paddingRight) / ways.size
        if (thumb.layoutParams.width != half) post {
            thumb.layoutParams = thumb.layoutParams.apply { width = half }
            thumb.translationX = offset(chosen)
        }
    }
}

/**
 * One engine: its mark on a tile as a site's icon on the new tab page (`SiteIconView`), its name under it.
 * The chosen one has a 2 dp `accent` ring 3 dp out from the icon and its name in `ink`.
 */
@SuppressLint("ViewConstructor")
private class EngineTile(context: Context, private val p: Palette, mark: Int, private val name: String, onPick: () -> Unit) : LinearLayout(context) {
    private val ring = FrameLayout(context)
    private val label = text(context, name, 13f, p.inkMuted)

    var chosen = false
        set(value) {
            field = value
            isSelected = value
            ring.background = if (value) rounded(Color.TRANSPARENT, context.dpf(21f), context.dp(2), p.accent) else null
            label.style(13f, if (value) p.ink else p.inkMuted, bold = value)
        }

    init {
        orientation = VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(0, context.dp(6), 0, context.dp(6))
        background = ripple(p, null, rounded(Color.WHITE, context.dpf(16f)))
        contentDescription = name
        ring.setPadding(context.dp(5), context.dp(5), context.dp(5), context.dp(5))
        ring.addView(SiteIconView(context, p).apply { setMark(mark) }, FrameLayout.LayoutParams(context.dp(48), context.dp(48)))
        addView(ring, LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
        label.gravity = Gravity.CENTER
        label.maxLines = 1
        label.ellipsize = android.text.TextUtils.TruncateAt.END
        addView(label, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(6) })
        whenTapped(Haptic.SELECT) { onPick() }
    }
}

/**
 * One place for the address bar: a [PhoneSketch] in a ring that marks the chosen one (2 dp
 * `accent`, as the engines' tiles), its name under it. Screen readers hear [description].
 */
@SuppressLint("ViewConstructor")
private class BarTile(context: Context, private val p: Palette, bottom: Boolean, name: String, description: String, onPick: () -> Unit) : LinearLayout(context) {
    private val ring = FrameLayout(context)
    private val label = text(context, name, 14f, p.inkMuted)

    var chosen = false
        set(value) {
            field = value
            isSelected = value
            ring.background = if (value) rounded(Color.TRANSPARENT, context.dpf(17f), context.dp(2), p.accent) else null
            label.style(14f, if (value) p.ink else p.inkMuted, bold = value)
        }

    init {
        orientation = VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(0, context.dp(4), 0, context.dp(4))
        background = ripple(p, null, rounded(Color.WHITE, context.dpf(16f)))
        contentDescription = description
        ring.setPadding(context.dp(5), context.dp(5), context.dp(5), context.dp(5))
        ring.addView(PhoneSketch(context, p, bottom), FrameLayout.LayoutParams(context.dp(60), context.dp(100)))
        addView(ring, LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
        label.gravity = Gravity.CENTER
        addView(label, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(6) })
        whenTapped(Haptic.SELECT) { onPick() }
    }
}

/**
 * A phone in outline with its address bar, in `accent`, at the top or the bottom, and lines of a
 * page between (the same drawing as iOS `WelcomeScreen.phoneImage`). Drawn, not an asset.
 */
@SuppressLint("ViewConstructor")
private class PhoneSketch(context: Context, private val p: Palette, private val bottom: Boolean) : View(context) {
    private val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
    private val box = android.graphics.RectF()

    init {
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    override fun onDraw(canvas: android.graphics.Canvas) {
        val d = resources.displayMetrics.density
        val w = width.toFloat()
        val h = height.toFloat()
        val stroke = 1.5f * d
        box.set(stroke / 2, stroke / 2, w - stroke / 2, h - stroke / 2)
        paint.style = android.graphics.Paint.Style.FILL
        paint.color = p.paper
        canvas.drawRoundRect(box, 12 * d, 12 * d, paint)
        paint.style = android.graphics.Paint.Style.STROKE
        paint.strokeWidth = stroke
        paint.color = p.inkMuted
        canvas.drawRoundRect(box, 12 * d, 12 * d, paint)
        paint.style = android.graphics.Paint.Style.FILL
        val inset = 6 * d
        val barHeight = 14 * d
        val top = if (bottom) h - inset - barHeight else inset
        paint.color = p.accent
        box.set(inset, top, w - inset, top + barHeight)
        canvas.drawRoundRect(box, barHeight / 2, barHeight / 2, paint)
        paint.color = p.onAccent
        box.set(inset + 6 * d, top + 5 * d, w - inset - 6 * d, top + 9 * d)
        canvas.drawRoundRect(box, 2 * d, 2 * d, paint)
        paint.color = p.line
        var y = if (bottom) inset + 6 * d else inset + barHeight + 9 * d
        for (share in floatArrayOf(1f, 0.8f, 1f, 0.6f, 0.9f)) {
            box.set(inset + 3 * d, y, inset + 3 * d + (w - 2 * inset - 6 * d) * share, y + 4 * d)
            canvas.drawRoundRect(box, 2 * d, 2 * d, paint)
            y += 10 * d
        }
    }
}
