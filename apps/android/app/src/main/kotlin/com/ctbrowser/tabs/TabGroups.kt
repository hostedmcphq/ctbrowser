package com.ctbrowser.tabs

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.browser.SiteIconView
import com.ctbrowser.browser.promptSheet
import com.ctbrowser.browser.tintFor
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.Theme
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import com.ctbrowser.ui.tp

/**
 * The six group colours: DESIGN.md's site tints without the first, deep green one. On dark
 * chrome they are lifted so a dot keeps ≥ 3:1 against the bar.
 */
private val GROUP_COLORS = intArrayOf(
    0xFF34557A.toInt(), 0xFF6B4E71.toInt(), 0xFF8A4F2A.toInt(),
    0xFF2E6A80.toInt(), 0xFF7A4148.toInt(), 0xFF4A6633.toInt(),
)
private val GROUP_COLOR_NAMES = intArrayOf(
    R.string.color_blue, R.string.color_purple, R.string.color_brown,
    R.string.color_teal, R.string.color_rose, R.string.color_green,
)

/** The tint itself, dark enough for a white letter in both themes (a profile's avatar). */
fun groupTint(index: Int): Int = GROUP_COLORS[index.coerceIn(0, GROUP_COLORS.size - 1)]

fun groupColor(index: Int, p: Palette): Int {
    val c = GROUP_COLORS[index.coerceIn(0, GROUP_COLORS.size - 1)]
    if (!p.dark) return c
    fun lift(v: Int) = (v + (255 - v) * 0.3f).toInt()
    return Color.rgb(lift(Color.red(c)), lift(Color.green(c)), lift(Color.blue(c)))
}

/** The group's name, or "3 tabs" while it has none. */
fun groupName(g: TabGroup, count: Int): String = g.title.ifEmpty { tp(R.plurals.tabs_count, count) }

/**
 * The strip under the toolbar while the tab in view is in a group (docs/06 §8.7): the group's
 * name, one icon per tab (the one in view marked), and "+" for a new tab in the group.
 */
@SuppressLint("ViewConstructor")
class GroupStrip(
    context: Context,
    private val icons: (String) -> java.io.File?,
    private val onTab: (Tab) -> Unit,
    private val onTabMenu: (Tab) -> Unit,
    private val onGroup: () -> Unit,
    private val onAdd: () -> Unit,
) : LinearLayout(context) {
    private var p: Palette = Theme.palette(context)
    private val name = TextView(context)
    private val row = LinearLayout(context)
    private val scroll = HorizontalScrollView(context)
    private var add = iconButton(context, p, R.drawable.ic_add, t(R.string.new_tab_in_group), iconDp = 22) { onAdd() }
    private var key = ""

    init {
        orientation = HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(8), 0, 0, 0)
        name.setSingleLine()
        name.ellipsize = TextUtils.TruncateAt.END
        name.maxWidth = dp(140)
        name.gravity = Gravity.CENTER_VERTICAL
        name.compoundDrawablePadding = dp(8)
        name.setPadding(dp(10), 0, dp(10), 0)
        name.minHeight = dp(40)
        name.whenTapped { onGroup() }
        addView(name, LayoutParams(WRAP_CONTENT, dp(40)))
        row.orientation = HORIZONTAL
        row.gravity = Gravity.CENTER_VERTICAL
        scroll.isHorizontalScrollBarEnabled = false
        scroll.addView(row, FrameLayout.LayoutParams(WRAP_CONTENT, MATCH_PARENT))
        addView(scroll, LayoutParams(0, MATCH_PARENT, 1f))
        addView(add, LayoutParams(dp(44), dp(44)))
    }

    /** Shows [group] with [tabs]; null hides the strip. */
    fun show(group: TabGroup?, tabs: List<Tab>, activeId: String?, palette: Palette) {
        if (group == null) {
            visibility = GONE
            key = ""
            return
        }
        visibility = VISIBLE
        val k = buildString {
            append(group.id).append(group.title).append(group.color).append(palette.dark).append(activeId)
            tabs.forEach { append('|').append(it.id).append(it.url).append(it.title) }
        }
        if (k == key) return
        key = k
        p = palette
        setBackgroundColor(p.paper)
        val color = groupColor(group.color, p)
        name.style(14f, p.ink, bold = true)
        name.text = groupName(group, tabs.size)
        name.contentDescription = t(R.string.tab_group_x, name.text)
        name.background = ripple(p, null, rounded(Color.WHITE, dpf(20f)))
        name.setCompoundDrawablesRelativeWithIntrinsicBounds(oval(color).apply { setSize(dp(10), dp(10)) }, null, null, null)
        (add.drawable)?.setTint(p.ink)
        add.background = ripple(p, null, oval(Color.WHITE))
        row.removeAllViews()
        var activeChip: View? = null
        for (tab in tabs) {
            val domain = tab.url?.let { DisplayUrl.of(it).domain } ?: ""
            val chip = FrameLayout(context).apply {
                val on = tab.id == activeId
                background = if (on) rounded(p.field, dpf(12f), dp(2), color) else ripple(p, null, rounded(Color.WHITE, dpf(12f)))
                contentDescription = (tab.title.ifEmpty { domain.ifEmpty { t(R.string.new_tab) } }) + if (on) t(R.string.current_tab) else ""
                addView(SiteIconView(context, p, compact = true).apply { set(domain, icons(domain)) },
                    FrameLayout.LayoutParams(dp(22), dp(22), Gravity.CENTER))
                whenTapped { onTab(tab) }
                setOnLongClickListener { onTabMenu(tab); true }
                if (on) activeChip = this
            }
            row.addView(chip, LayoutParams(dp(40), dp(36)).apply { marginEnd = dp(4) })
        }
        activeChip?.let { c -> scroll.post { scroll.smoothScrollTo((c.left - dp(48)).coerceAtLeast(0), 0) } }
    }
}

/**
 * A group's sheet (docs/09 §11.1): its name (tap to rename), its colour, its tabs, and New tab
 * in group, Ungroup, Close group.
 */
fun groupSheet(activity: Activity, p: Palette, store: TabStore, groupId: String, onOpen: (Tab) -> Unit, onNewTab: (TabGroup) -> Unit) {
    val g = store.group(groupId) ?: return
    val members = store.groupTabs(g.id)
    val sheet = Sheet(activity, p)
    val head = LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(activity.dp(20), activity.dp(4), activity.dp(8), activity.dp(4))
        addView(text(activity, groupName(g, members.size), 22f, p.ink, bold = true).apply {
            setSingleLine(); ellipsize = TextUtils.TruncateAt.END
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        addView(iconButton(activity, p, R.drawable.ic_edit, t(R.string.name_this_group)) {
            sheet.dismiss()
            promptSheet(activity, p, t(R.string.name_this_group), t(R.string.group_name), t(R.string.save), initial = g.title) { name ->
                store.updateGroup(g.id, title = name)
            }
        })
    }
    sheet.content.addView(head)
    sheet.content.addView(colorRow(activity, p, g.color) { store.updateGroup(g.id, color = it) })
    sheet.divider()
    for (tab in members) {
        val domain = tab.url?.let { DisplayUrl.of(it).domain } ?: ""
        val label = tab.title.ifEmpty { domain.ifEmpty { t(R.string.new_tab) } }
        sheet.content.addView(LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = activity.dp(52)
            setPadding(activity.dp(20), 0, activity.dp(4), 0)
            background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
            addView(SiteIconView(activity, p, compact = true).apply { set(domain, store.faviconFile(domain)) },
                LinearLayout.LayoutParams(activity.dp(24), activity.dp(24)).apply { marginEnd = activity.dp(20) })
            addView(text(activity, label, 16f, p.ink).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END },
                LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            val row = this
            addView(iconButton(activity, p, R.drawable.ic_close, t(R.string.close_x, label), iconDp = 20) {
                store.close(tab.id)
                row.visibility = View.GONE
                if (store.group(g.id) == null) sheet.dismiss()
            })
            whenTapped { sheet.dismiss(); onOpen(tab) }
            setOnLongClickListener {
                sheet.dismiss()
                store.removeFromGroup(tab)
                true
            }
        }, MATCH_PARENT, WRAP_CONTENT)
    }
    sheet.divider()
    sheet.row(R.drawable.ic_add, t(R.string.new_tab_in_group)) { onNewTab(g) }
    sheet.row(R.drawable.ic_tab, t(R.string.ungroup)) { store.ungroup(g.id) }
    sheet.row(R.drawable.ic_close, t(R.string.close_group)) { store.closeGroup(g.id) }
    sheet.show()
}

/** The six group colours in a row; one tap picks, the chosen one carries a ring. */
fun colorRow(activity: Activity, p: Palette, initial: Int, onPick: (Int) -> Unit): LinearLayout {
    var chosen = initial
    val colors = LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        setPadding(activity.dp(16), 0, activity.dp(16), activity.dp(8))
    }
    fun paint() {
        colors.removeAllViews()
        for (i in 0 until GROUP_COLOR_COUNT) {
            val c = groupColor(i, p)
            colors.addView(FrameLayout(activity).apply {
                contentDescription = t(GROUP_COLOR_NAMES[i])
                isSelected = chosen == i
                background = ripple(p, null, oval(Color.WHITE))
                addView(View(activity).apply {
                    background = if (chosen == i) oval(c).apply { setStroke(activity.dp(3), p.paper) } else oval(c)
                }, FrameLayout.LayoutParams(activity.dp(28), activity.dp(28), Gravity.CENTER))
                if (chosen == i) addView(View(activity).apply {
                    background = oval(Color.TRANSPARENT).apply { setStroke(activity.dp(2), c) }
                }, FrameLayout.LayoutParams(activity.dp(36), activity.dp(36), Gravity.CENTER))
                whenTapped(Haptic.SELECT) { chosen = i; onPick(i); paint() }
            }, LinearLayout.LayoutParams(activity.dp(48), activity.dp(48)))
        }
    }
    paint()
    return colors
}

/**
 * A group just made (New tab group, docs/09 §11.1): its name and colour, with the keyboard up.
 * Closed another way, the group keeps its first free colour and no name (its tab count shows).
 */
fun nameGroupSheet(activity: Activity, p: Palette, store: TabStore, groupId: String) {
    val g = store.group(groupId) ?: return
    val sheet = Sheet(activity, p)
    sheet.title(t(R.string.name_this_group))
    val field = com.ctbrowser.browser.inputField(activity, p, g.title, t(R.string.group_name))
    sheet.content.addView(field, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
        setMargins(activity.dp(20), 0, activity.dp(20), activity.dp(8))
    })
    var color = g.color
    sheet.content.addView(colorRow(activity, p, color) { color = it })
    fun save() = store.updateGroup(g.id, title = field.text.toString(), color = color)
    field.imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_DONE
    field.setOnEditorActionListener { _, _, _ -> sheet.dismiss(); save(); true }
    sheet.content.addView(com.ctbrowser.browser.sheetActions(activity, p, sheet, t(R.string.save)) { save() })
    sheet.show()
    sheet.focus(field)
}

/** Long press on a tab outside a group: join a new group or an existing one of its kind. */
fun addToGroupSheet(activity: Activity, p: Palette, store: TabStore, tab: Tab) = addToGroupSheet(activity, p, store, listOf(tab))

/**
 * [tabs] (one kind, normal or incognito) join a new group or an existing one; [done] runs after
 * the choice. One tab already in a group can also leave it.
 */
fun addToGroupSheet(activity: Activity, p: Palette, store: TabStore, tabs: List<Tab>, done: () -> Unit = {}) {
    val first = tabs.firstOrNull() ?: return
    val sheet = Sheet(activity, p)
    sheet.row(R.drawable.ic_add, t(if (tabs.size > 1) R.string.add_tabs_to_new_group else R.string.add_to_new_group)) {
        val g = store.newGroup(first)
        tabs.drop(1).forEach { store.addToGroup(it, g.id) }
        done()
    }
    for (g in store.groups) {
        val members = store.groupTabs(g.id)
        if (members.isEmpty() || members.first().incognito != first.incognito || tabs.all { it.groupId == g.id }) continue
        sheet.row(null, t(R.string.add_to_x, groupName(g, members.size))) {
            tabs.forEach { store.addToGroup(it, g.id) }
            done()
        }
    }
    if (tabs.size == 1 && first.groupId != null) sheet.row(R.drawable.ic_tab, t(R.string.remove_from_group)) { store.removeFromGroup(first); done() }
    sheet.show()
}

/** A group's card picture in the switcher: up to four of its tabs, two by two. */
class GroupPreview(context: Context) : View(context) {
    private var tabs: List<Tab> = emptyList()
    private var p: Palette = Theme.palette(context)
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val letter = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE; textAlign = Paint.Align.CENTER; isFakeBoldText = true }
    private val clip = Path()
    private val rect = RectF()

    fun set(tabs: List<Tab>, palette: Palette) {
        this.tabs = tabs.take(4)
        p = palette
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val gap = dpf(4f)
        val cw = (width - gap) / 2f
        val ch = (height - gap) / 2f
        val r = dpf(10f)
        tabs.forEachIndexed { i, tab ->
            val x = (i % 2) * (cw + gap)
            val y = (i / 2) * (ch + gap)
            rect.set(x, y, x + cw, y + ch)
            clip.reset()
            clip.addRoundRect(rect, r, r, Path.Direction.CW)
            canvas.save()
            canvas.clipPath(clip)
            fill.color = p.paper
            canvas.drawRect(rect, fill)
            val bmp = tab.thumbnail
            if (bmp != null && !bmp.isRecycled) {
                val s = cw / bmp.width
                canvas.translate(x, y)
                canvas.scale(s, s)
                canvas.drawBitmap(bmp, 0f, 0f, null)
            } else {
                val domain = tab.url?.let { DisplayUrl.of(it).domain } ?: ""
                val d = minOf(cw, ch) * 0.42f
                fill.color = if (domain.isEmpty()) p.line else tintFor(domain)
                canvas.drawCircle(rect.centerX(), rect.centerY(), d / 2, fill)
                letter.textSize = d * 0.5f
                val ch0 = domain.firstOrNull()?.uppercaseChar()?.toString() ?: "+"
                canvas.drawText(ch0, rect.centerX(), rect.centerY() - (letter.descent() + letter.ascent()) / 2, letter)
            }
            canvas.restore()
        }
    }
}
