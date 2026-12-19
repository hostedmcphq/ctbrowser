package com.ctbrowser.tabs

import android.annotation.SuppressLint
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Outline
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.ViewOutlineProvider
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.recyclerview.widget.GridLayoutManager
import androidx.recyclerview.widget.ItemTouchHelper
import androidx.recyclerview.widget.RecyclerView
import com.ctbrowser.R
import com.ctbrowser.bookmarks.bookmarkPages
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.confirmSheet
import com.ctbrowser.browser.SiteIconView
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.PopupMenu
import com.ctbrowser.ui.Screen
import com.ctbrowser.ui.Theme
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.haptic
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.text
import com.ctbrowser.ui.t
import com.ctbrowser.ui.tp

/**
 * Tab switcher (docs/10 §4 `TabSwitcherView`, DESIGN.md §5): page-sized cards with the site's
 * initial, title and ×, the current tab in an accent ring; swipe a card sideways to close it
 * (with Undo); normal and incognito tabs apart; "Search your tabs" always under the header; "New
 * tab" at the bottom within thumb reach. The ⋮ menu opens over its button; "Select tabs" puts a
 * check on every card and a bar of actions where "New tab" was (docs/09 §11.1).
 */
class TabSwitcherScreen(private val activity: BrowserActivity, private val p: Palette) : Screen {
    private val tabs = activity.graph.tabs
    private var incognito = tabs.active?.incognito == true
    private val title = text(activity, "", 22f, p.ink, bold = true).apply { gravity = Gravity.CENTER; setSingleLine() }
    private val mode = LinearLayout(activity)
    private val grid = RecyclerView(activity)
    private val adapter = Cards()
    private val fab = TextView(activity)
    private val onTabs = { refresh() }
    /** Tab search (docs/09 §11.1): title and site, as typed. */
    private var query = ""
    private val clearSearch: ImageButton = iconButton(activity, p, R.drawable.ic_close, t(R.string.clear_search), iconDp = 20, color = p.inkMuted) { clearQuery() }
    private val search = com.ctbrowser.browser.inputField(activity, p, "", t(R.string.search_your_tabs)).apply {
        background = rounded(p.field, activity.dpf(24f))
        setPaddingRelative(activity.dp(16), 0, activity.dp(48), 0)
        setCompoundDrawablesRelative(icon(activity, R.drawable.ic_search, p.inkMuted).apply {
            setBounds(0, 0, activity.dp(20), activity.dp(20))
        }, null, null, null)
        compoundDrawablePadding = activity.dp(12)
        imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH
        addTextChangedListener(object : android.text.TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun afterTextChanged(s: android.text.Editable?) {
                query = s?.toString()?.trim().orEmpty()
                clearSearch.visibility = if (s.isNullOrEmpty()) View.GONE else View.VISIBLE
                refresh()
            }
        })
        setOnEditorActionListener { v, _, _ -> hideKeyboard(v); true }
    }
    private val searchRow = FrameLayout(activity).apply {
        addView(search, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        addView(clearSearch, FrameLayout.LayoutParams(activity.dp(48), activity.dp(48), Gravity.END or Gravity.CENTER_VERTICAL))
        clearSearch.visibility = View.GONE
    }
    private val back: ImageButton = iconButton(activity, p, R.drawable.ic_arrow_back, t(R.string.back_to_the_page)) {
        if (selecting) stopSelecting() else activity.navigator.pop()
    }
    private val menuButton: ImageButton = iconButton(activity, p, R.drawable.ic_more_vert, t(R.string.more)) { more() }
    private val empty = text(activity, t(R.string.no_tabs_match), 16f, p.inkMuted).apply {
        gravity = Gravity.CENTER
        visibility = View.GONE
    }
    /** Locked incognito tabs show neither titles nor pictures (docs/09 §11.4). */
    private val lock = com.ctbrowser.browser.IncognitoLockView(activity, p, onUnlock = { activity.unlockIncognito { refresh() } }, onOtherTabs = null)

    /** Select mode: a check on every tab, actions for the checked ones in [bar]. */
    private var selecting = false
    private val selected = LinkedHashSet<String>()
    private val count = text(activity, "", 16f, p.paper, bold = true).apply { fontFeatureSettings = "tnum" }
    private val toGroup = barButton(R.drawable.ic_tab_group, t(R.string.add_to_group)) { groupSelected() }
    private val toBookmarks = barButton(R.drawable.ic_bookmark, t(R.string.bookmark)) { bookmarkSelected() }
    private val closeChosen = barButton(R.drawable.ic_tab_close, t(R.string.close)) { closeSelected() }
    private val bar = LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = activity.dp(56)
        setPaddingRelative(activity.dp(24), 0, activity.dp(4), 0)
        background = rounded(p.ink, activity.dpf(28f))
        elevation = activity.dpf(3f)
        isClickable = true
        visibility = View.GONE
        addView(count, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        addView(toGroup)
        addView(toBookmarks)
        addView(closeChosen)
    }

    override val view: View = FrameLayout(activity).apply {
        setBackgroundColor(p.paper)
        val column = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
        val head = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(back)
            // A button each side: the middle stays the screen's middle.
            val middle = FrameLayout(activity).apply {
                addView(title, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER))
                addView(mode, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER))
            }
            addView(middle, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f))
            addView(menuButton)
        }
        column.addView(head, LinearLayout.LayoutParams(MATCH_PARENT, dp(56)))
        column.addView(searchRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)).apply { setMargins(dp(16), 0, dp(16), dp(8)) })
        val wide = resources.displayMetrics.widthPixels >= dp(600)
        grid.layoutManager = GridLayoutManager(activity, if (wide) 3 else 2)
        grid.adapter = adapter
        grid.clipToPadding = false
        grid.setPadding(dp(8), dp(0), dp(8), dp(96))
        grid.itemAnimator?.changeDuration = 0
        ItemTouchHelper(Swipe()).attachToRecyclerView(grid)
        // Scrolling the results puts the search keyboard away; the search stays.
        grid.addOnScrollListener(object : RecyclerView.OnScrollListener() {
            override fun onScrollStateChanged(rv: RecyclerView, state: Int) {
                if (state == RecyclerView.SCROLL_STATE_DRAGGING && search.hasFocus()) hideKeyboard(search)
            }
        })
        column.addView(grid, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        column.addView(lock, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        addView(column, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        addView(empty, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER).apply { setMargins(dp(24), 0, dp(24), 0) })

        fab.style(16f, p.paper, bold = true)
        fab.gravity = Gravity.CENTER
        fab.minHeight = dp(52)
        fab.compoundDrawablePadding = dp(8)
        fab.setPadding(dp(20), 0, dp(24), 0)
        fab.background = ripple(p, rounded(p.ink, dpf(26f)), rounded(Color.WHITE, dpf(26f)))
        fab.elevation = dpf(3f)
        fab.whenTapped { leaveForNewTab(incognito) }
        addView(fab, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = dp(20) })
        addView(bar, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM).apply { setMargins(dp(16), 0, dp(16), dp(20)) })
    }

    init {
        tabs.addTabsListener(onTabs)
        refresh()
        // Show the current tab (before the first layout, so the zoom in finds its card).
        positionOf(tabs.activeId)?.let { grid.scrollToPosition(it) }
    }

    /**
     * The page as it looked when the switcher was asked for, and where it was (in the zoom
     * layer): opening shrinks it into the current tab's card (docs/10 §7).
     */
    var snapshot: android.graphics.Bitmap? = null
    private val openedOn = tabs.activeId
    /** The card a tap left from, measured before the tap changes the grid. */
    private var zoomFrom: android.graphics.Rect? = null
    /** The group card whose sheet is open: a tab opened from it grows from there. */
    private var groupFrom: android.graphics.Rect? = null
    /** Leaving for a new tab: no card to grow from, so the plain slide. */
    private var plainExit = false
    private val layer get() = activity.zoomLayer

    private fun positionOf(id: String?): Int? = id?.let { a ->
        adapter.items.indexOfFirst { it.tab?.id == a || it.members.any { m -> m.id == a } }.takeIf { it >= 0 }
    }

    /** The picture part of the card at [pos], laid out now; null when it is not on screen. */
    private fun cardPicture(pos: Int): View? =
        (grid.findViewHolderForAdapterPosition(pos) as? Cards.Holder)?.thumb?.parent as? View

    override fun enter(done: () -> Unit): Boolean {
        val bmp = snapshot ?: return false
        val pos = positionOf(tabs.activeId) ?: return false
        view.alpha = 0f
        view.animate().alpha(1f).setDuration(TabZoom.MS - 50).start()
        activity.hidePage(true)
        val end = { activity.hidePage(false); done() }
        grid.viewTreeObserver.addOnPreDrawListener(object : android.view.ViewTreeObserver.OnPreDrawListener {
            override fun onPreDraw(): Boolean {
                grid.viewTreeObserver.removeOnPreDrawListener(this)
                val frame = cardPicture(pos) ?: run { end(); return true }
                frame.alpha = 0f
                TabZoom.run(layer, bmp, activity.pageRect(), TabZoom.rectIn(layer, frame), activity.dpf(12f), shrink = true) {
                    frame.alpha = 1f
                    end()
                }
                return true
            }
        })
        return true
    }

    override fun exit(done: () -> Unit): Boolean {
        if (plainExit) return false
        val id = tabs.activeId ?: return false
        val tab = tabs.get(id) ?: return false
        val bmp = (if (id == openedOn) snapshot else null) ?: tab.thumbnail ?: return false
        val from = zoomFrom ?: positionOf(id)?.let { cardPicture(it) }?.let { TabZoom.rectIn(layer, it) } ?: return false
        snapshot = null
        view.animate().alpha(0f).setDuration(TabZoom.MS).start()
        activity.hidePage(true)
        TabZoom.run(layer, bmp, activity.pageRect(), from, activity.dpf(12f), shrink = false) {
            activity.hidePage(false)
            done()
        }
        return true
    }

    /** Before a tap activates a tab: where its card is, for the zoom out. */
    private fun leaveFrom(card: View) {
        zoomFrom = TabZoom.rectIn(layer, card)
    }

    override fun onClosed() {
        tabs.removeTabsListener(onTabs)
        hideKeyboard(search)
    }

    /** Back leaves select mode first, then empties the search. */
    override fun onBack(): Boolean {
        if (selecting) stopSelecting()
        else if (search.length() > 0) clearQuery()
        else return false
        return true
    }

    private fun clearQuery() {
        search.setText("")
        search.clearFocus()
        hideKeyboard(search)
    }

    private fun hideKeyboard(v: View) {
        activity.getSystemService(android.view.inputmethod.InputMethodManager::class.java)?.hideSoftInputFromWindow(v.windowToken, 0)
    }

    private fun shown(): List<Tab> {
        val private = tabs.tabs.count { it.incognito }
        if (incognito && private == 0) incognito = false // the incognito page closes with its last tab
        val side = tabs.tabs.filter { it.incognito == incognito }
        if (query.isEmpty()) return side
        return side.filter { t ->
            t.title.contains(query, ignoreCase = true) ||
                t.url?.let { DisplayUrl.of(it).let { d -> (d.sub + d.domain).contains(query, ignoreCase = true) } } == true
        }
    }

    /** One card per tab outside a group, one per group (docs/09 §11.1); a search or a selection lists tabs. */
    private class Entry(val tab: Tab?, val group: TabGroup?, val members: List<Tab>)

    private fun entries(list: List<Tab>): List<Entry> {
        if (query.isNotEmpty() || selecting) return list.map { Entry(it, null, emptyList()) }
        val out = ArrayList<Entry>(list.size)
        val seen = HashSet<String>()
        for (t in list) {
            val g = tabs.group(t.groupId)
            if (g == null) out.add(Entry(t, null, emptyList()))
            else if (seen.add(g.id)) out.add(Entry(null, g, list.filter { it.groupId == g.id }))
        }
        return out
    }

    @SuppressLint("NotifyDataSetChanged")
    private fun refresh() {
        val private = tabs.tabs.count { it.incognito }
        val normal = tabs.tabs.size - private
        val list = shown()
        val locked = incognito && activity.incognitoLocked
        // Tabs closed elsewhere (a page's window.close) leave the selection; nothing left to pick ends it.
        selected.retainAll(tabs.tabs.filter { it.incognito == incognito }.map { it.id }.toSet())
        if (selecting && (locked || tabs.tabs.none { it.incognito == incognito })) {
            selecting = false
            selected.clear()
        }
        title.visibility = if (private == 0 || selecting) View.VISIBLE else View.GONE
        title.text = if (selecting) t(R.string.select_tabs) else tp(R.plurals.tabs_count, normal)
        mode.visibility = if (private == 0 || selecting) View.GONE else View.VISIBLE
        renderMode(normal, private)
        back.setImageDrawable(icon(activity, if (selecting) R.drawable.ic_close else R.drawable.ic_arrow_back, p.ink))
        back.contentDescription = if (selecting) t(R.string.stop_selecting) else t(R.string.back_to_the_page)
        if (android.os.Build.VERSION.SDK_INT >= 26) back.tooltipText = back.contentDescription
        menuButton.visibility = if (selecting) View.INVISIBLE else View.VISIBLE
        grid.visibility = if (locked) View.GONE else View.VISIBLE
        lock.visibility = if (locked) View.VISIBLE else View.GONE
        searchRow.visibility = if (locked) View.GONE else View.VISIBLE
        fab.visibility = if (locked || selecting) View.GONE else View.VISIBLE
        bar.visibility = if (selecting) View.VISIBLE else View.GONE
        adapter.items = if (locked) emptyList() else entries(list)
        adapter.notifyDataSetChanged()
        empty.visibility = if (!locked && query.isNotEmpty() && list.isEmpty()) View.VISIBLE else View.GONE
        fab.text = if (incognito) t(R.string.new_incognito_tab) else t(R.string.new_tab)
        fab.setCompoundDrawablesRelativeWithIntrinsicBounds(icon(activity, if (incognito) R.drawable.ic_visibility_off else R.drawable.ic_add, p.paper), null, null, null)
        renderBar()
    }

    /** Tabs | incognito, one pill with the current side highlighted. */
    private fun renderMode(normal: Int, private: Int) {
        mode.removeAllViews()
        mode.orientation = LinearLayout.HORIZONTAL
        mode.setPadding(activity.dp(3), activity.dp(3), activity.dp(3), activity.dp(3))
        mode.background = rounded(p.field, activity.dpf(21f))
        fun option(value: Boolean, res: Int, count: Int, label: String) = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            isSelected = incognito == value
            background = if (incognito == value) rounded(p.paper, activity.dpf(18f)) else ripple(p, null, rounded(Color.WHITE, activity.dpf(18f)))
            contentDescription = label
            addView(ImageView(activity).apply { setImageDrawable(icon(activity, res, p.ink)) }, LinearLayout.LayoutParams(activity.dp(18), activity.dp(18)))
            addView(text(activity, count.toString(), 15f, p.ink, bold = true).apply { fontFeatureSettings = "tnum" },
                LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(6) })
            whenTapped(Haptic.SELECT) {
                if (incognito != value) {
                    incognito = value
                    refresh()
                }
            }
        }
        mode.addView(option(false, R.drawable.ic_tab, normal, tp(R.plurals.tabs_count, normal)), LinearLayout.LayoutParams(activity.dp(76), activity.dp(36)))
        mode.addView(option(true, R.drawable.ic_visibility_off, private, tp(R.plurals.incognito_tabs_count, private)), LinearLayout.LayoutParams(activity.dp(76), activity.dp(36)))
    }

    /** The ⋮ menu (docs/09 §11.1), over its button; the incognito side keeps to its own tabs. */
    private fun more() {
        hideKeyboard(search)
        val menu = PopupMenu(activity, p, menuButton)
        val locked = incognito && activity.incognitoLocked
        if (incognito) {
            menu.item(R.drawable.ic_visibility_off, t(R.string.new_incognito_tab)) { leaveForNewTab(true) }
        } else {
            menu.item(R.drawable.ic_add, t(R.string.new_tab)) { leaveForNewTab(false) }
            if (DeviceInfo.multiProfile) menu.item(R.drawable.ic_visibility_off, t(R.string.new_incognito_tab)) { leaveForNewTab(true) }
            menu.item(R.drawable.ic_tab_group, t(R.string.new_tab_group)) { newTabGroup() }
        }
        menu.item(R.drawable.ic_checklist, t(R.string.select_tabs), enabled = !locked && shown().isNotEmpty()) { startSelecting() }
        menu.divider()
        if (!incognito) menu.item(R.drawable.ic_history, t(R.string.recent_tabs), enabled = tabs.closed.isNotEmpty()) { activity.openScreen("recent") }
        menu.item(R.drawable.ic_tab_close, if (incognito) t(R.string.close_all_incognito_tabs) else t(R.string.close_all_tabs)) { closeAll() }
        if (!incognito) menu.item(R.drawable.ic_delete_sweep, t(R.string.clear_browsing_data)) { activity.openScreen("clear") }
        menu.item(R.drawable.ic_settings, t(R.string.settings)) { activity.openScreen("settings") }
        menu.show()
    }

    private fun leaveForNewTab(incognito: Boolean) {
        plainExit = true
        activity.navigator.pop()
        activity.newTab(incognito)
    }

    /** "New tab group": a new tab in a group of its own, then its name and colour. */
    private fun newTabGroup() {
        val g = tabs.newGroup(tabs.open())
        plainExit = true
        activity.navigator.pop()
        nameGroupSheet(activity, p, tabs, g.id)
    }

    private fun closeAll() {
        val n = shown().size
        val question = tp(if (incognito) R.plurals.close_incognito_tabs_question else R.plurals.close_tabs_question, n)
        confirmSheet(activity, p, question, null, if (n == 1) t(R.string.close) else t(R.string.close_all), res = R.drawable.ic_tab_close) {
            plainExit = true
            tabs.closeAll(incognito)
            activity.navigator.pop()
        }
    }

    /**
     * In the New tab button's place, within thumb reach; it leaves with the switcher. An answer
     * that comes after the switcher closed (Bookmark) shows over the page as usual.
     */
    private fun snack(message: String, action: String? = null, onAction: (() -> Unit)? = null) =
        if (fab.isAttachedToWindow) activity.snack(message, action, bottomDp = 20, replaces = fab, onAction = onAction)
        else activity.snack(message, action, onAction = onAction)

    private fun close(tab: Tab, from: View) {
        from.haptic(Haptic.THRESHOLD)
        tabs.close(tab.id)
        if (tab.url != null) snack(t(R.string.tab_closed), t(R.string.undo)) { tabs.undoClose(tab.id) }
    }

    /** A group closes from its × with a question; a swipe would take too many tabs at once. */
    private fun closeGroup(g: TabGroup, n: Int) {
        confirmSheet(activity, p, tp(R.plurals.close_tabs_question, n), null, if (n == 1) t(R.string.close) else t(R.string.close_all), res = R.drawable.ic_tab_close) {
            tabs.closeGroup(g.id)
            snack(t(R.string.group_closed))
        }
    }

    private fun openGroup(g: TabGroup) {
        groupSheet(activity, p, tabs, g.id, onOpen = { t ->
            zoomFrom = groupFrom
            tabs.activate(t.id)
            activity.navigator.pop()
        }) { group ->
            val from = tabs.groupTabs(group.id).lastOrNull() ?: return@groupSheet
            plainExit = true
            activity.navigator.pop()
            tabs.openInGroup(null, from, background = false)
        }
    }

    // ---------- select mode ----------

    private fun barButton(res: Int, label: String, onClick: () -> Unit): ImageButton =
        iconButton(activity, p, res, label, color = p.paper) { onClick() }.apply {
            background = ripple(p, null, oval(Color.WHITE))
        }

    private fun startSelecting() {
        hideKeyboard(search)
        selecting = true
        selected.clear()
        refresh()
        bar.alpha = 0f
        bar.translationY = activity.dpf(16f)
        bar.animate().alpha(1f).translationY(0f).setDuration(Theme.ms(150)).start()
    }

    private fun stopSelecting() {
        selecting = false
        selected.clear()
        refresh()
    }

    private fun toggle(tab: Tab, pos: Int) {
        if (!selected.remove(tab.id)) selected.add(tab.id)
        if (pos != RecyclerView.NO_POSITION) adapter.notifyItemChanged(pos)
        renderBar()
    }

    private fun chosen(): List<Tab> = tabs.tabs.filter { it.id in selected }

    private fun pages(list: List<Tab>) = list.mapNotNull { t -> t.url?.takeIf { it.startsWith("http", true) }?.let { it to t.title } }

    private fun renderBar() {
        val list = chosen()
        count.text = tp(R.plurals.x_selected, list.size)
        fun enable(b: View, on: Boolean) { b.isEnabled = on; b.alpha = if (on) 1f else 0.38f }
        enable(toGroup, list.isNotEmpty())
        enable(toBookmarks, pages(list).isNotEmpty())
        enable(closeChosen, list.isNotEmpty())
    }

    private fun closeSelected() {
        val ids = chosen().map { it.id }
        if (ids.isEmpty()) return
        stopSelecting()
        tabs.closeTabs(ids)
        snack(tp(R.plurals.tabs_closed, ids.size), t(R.string.undo)) { tabs.undoClose(ids.first()) }
    }

    private fun groupSelected() {
        val list = chosen()
        if (list.isNotEmpty()) addToGroupSheet(activity, p, tabs, list) { stopSelecting() }
    }

    private fun bookmarkSelected() {
        val list = pages(chosen())
        if (list.isEmpty()) return
        stopSelecting()
        bookmarkPages(activity, list) { n ->
            snack(when {
                n < 0 -> t(R.string.could_not_save_the_bookmark)
                n == 0 -> t(R.string.already_bookmarked)
                else -> tp(R.plurals.tabs_bookmarked, n)
            })
        }
    }

    private inner class Swipe : ItemTouchHelper.SimpleCallback(0, ItemTouchHelper.LEFT or ItemTouchHelper.RIGHT) {
        override fun onMove(rv: RecyclerView, vh: RecyclerView.ViewHolder, target: RecyclerView.ViewHolder) = false
        override fun getSwipeDirs(rv: RecyclerView, vh: RecyclerView.ViewHolder): Int =
            if (selecting || adapter.items.getOrNull(vh.bindingAdapterPosition)?.tab == null) 0 else super.getSwipeDirs(rv, vh)
        override fun onSwiped(vh: RecyclerView.ViewHolder, direction: Int) {
            val tab = adapter.items.getOrNull(vh.bindingAdapterPosition)?.tab ?: return
            close(tab, vh.itemView)
        }

        override fun onChildDraw(c: Canvas, rv: RecyclerView, vh: RecyclerView.ViewHolder, dX: Float, dY: Float, state: Int, active: Boolean) {
            vh.itemView.alpha = 1f - kotlin.math.abs(dX) / rv.width
            super.onChildDraw(c, rv, vh, dX, dY, state, active)
        }
    }

    private inner class Cards : RecyclerView.Adapter<Cards.Holder>() {
        var items: List<Entry> = emptyList()

        inner class Holder(val card: FrameLayout, val icon: SiteIconView, val dot: View, val name: TextView, val close: View,
                           val check: ImageView, val thumb: ImageView, val preview: GroupPreview) : RecyclerView.ViewHolder(card)

        override fun getItemCount() = items.size

        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
            val ctx = parent.context
            val outer = ctx.dpf(20f)
            val ringGap = ctx.dp(3)
            val inner = LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                background = rounded(p.field, outer - ringGap)
                clipToOutline = true
                outlineProvider = object : ViewOutlineProvider() {
                    override fun getOutline(v: View, o: Outline) = o.setRoundRect(0, 0, v.width, v.height, outer - ringGap)
                }
            }
            val icon = SiteIconView(ctx, p, compact = true)
            val dot = View(ctx)
            val name = TextView(ctx).apply { style(13f, p.ink, bold = true); setSingleLine(); ellipsize = TextUtils.TruncateAt.END }
            val close = iconButton(ctx, p, R.drawable.ic_close, t(R.string.close_tab), iconDp = 18) {}
            // The check of select mode, where the × is: an empty ring, or filled with a tick.
            val check = ImageView(ctx).apply {
                scaleType = ImageView.ScaleType.FIT_CENTER
                setPadding(ctx.dp(3), ctx.dp(3), ctx.dp(3), ctx.dp(3))
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
            val head = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(ctx.dp(10), 0, 0, 0)
                addView(icon, LinearLayout.LayoutParams(ctx.dp(22), ctx.dp(22)))
                addView(dot, LinearLayout.LayoutParams(ctx.dp(12), ctx.dp(12)).apply { marginStart = ctx.dp(5); marginEnd = ctx.dp(5) })
                addView(name, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = ctx.dp(8) })
                addView(close, LinearLayout.LayoutParams(ctx.dp(40), ctx.dp(40)))
                addView(check, LinearLayout.LayoutParams(ctx.dp(22), ctx.dp(22)).apply { marginStart = ctx.dp(9); marginEnd = ctx.dp(9) })
            }
            inner.addView(head, LinearLayout.LayoutParams(MATCH_PARENT, ctx.dp(40)))
            val thumb = ImageView(ctx).apply { scaleType = ImageView.ScaleType.MATRIX; setBackgroundColor(p.paper) }
            val preview = GroupPreview(ctx)
            inner.addView(FrameLayout(ctx).apply {
                addView(thumb, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
                addView(preview, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            }, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f).apply { setMargins(ctx.dp(4), 0, ctx.dp(4), ctx.dp(4)) })
            val card = FrameLayout(ctx).apply {
                setPadding(ringGap, ringGap, ringGap, ringGap)
                addView(inner, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
                foreground = ripple(p, null, rounded(Color.WHITE, outer))
                // In select mode a card is a checkbox to TalkBack.
                accessibilityDelegate = object : View.AccessibilityDelegate() {
                    override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
                        super.onInitializeAccessibilityNodeInfo(host, info)
                        if (!selecting) return
                        info.isCheckable = true
                        info.isChecked = host.tag in selected
                    }
                }
            }
            val w = (parent.width - parent.paddingLeft - parent.paddingRight) / (grid.layoutManager as GridLayoutManager).spanCount
            // 10 % shorter than a page's shape (owner, 19 December 2026): more cards on a screen.
            card.layoutParams = RecyclerView.LayoutParams(MATCH_PARENT, (w / 0.66f * 0.9f).toInt()).apply {
                setMargins(ctx.dp(4), ctx.dp(7), ctx.dp(4), ctx.dp(7))
            }
            return Holder(card, icon, dot, name, close, check, thumb, preview)
        }

        private fun ring(h: Holder, on: Boolean) {
            h.card.background = if (on) rounded(Color.TRANSPARENT, h.card.context.dpf(20f), h.card.context.dp(2), p.accent) else null
        }

        override fun onBindViewHolder(h: Holder, position: Int) {
            val e = items[position]
            val g = e.group
            h.icon.visibility = if (g == null) View.VISIBLE else View.GONE
            h.dot.visibility = if (g == null) View.GONE else View.VISIBLE
            h.thumb.visibility = if (g == null) View.VISIBLE else View.GONE
            h.preview.visibility = if (g == null) View.GONE else View.VISIBLE
            h.close.visibility = if (selecting) View.GONE else View.VISIBLE
            h.check.visibility = if (selecting) View.VISIBLE else View.GONE
            if (g != null) return bindGroup(h, g, e.members)
            val t = e.tab!!
            h.card.tag = t.id
            val url = t.url
            val domain = url?.let { DisplayUrl.of(it).domain }
            val label = when {
                url == null -> t(R.string.new_tab)
                t.title.isEmpty() -> domain!!
                else -> t.title
            }
            val active = t.id == tabs.activeId
            h.icon.set(domain ?: "", domain?.let { tabs.faviconFile(it) })
            h.close.contentDescription = t(R.string.close_x, label)
            h.name.text = label
            val bmp = t.thumbnail
            h.thumb.setImageBitmap(bmp)
            if (bmp != null) h.thumb.post {
                val scale = h.thumb.width.toFloat() / bmp.width
                h.thumb.imageMatrix = android.graphics.Matrix().apply { setScale(scale, scale) }
            }
            if (selecting) {
                val on = t.id in selected
                ring(h, on)
                h.check.background = if (on) oval(p.accent) else oval(Color.TRANSPARENT).apply { setStroke(h.card.context.dp(2), p.inkMuted) }
                h.check.setImageDrawable(if (on) icon(h.card.context, R.drawable.ic_check, p.onAccent) else null)
                h.card.contentDescription = label
                h.card.whenTapped(Haptic.SELECT) { toggle(t, h.bindingAdapterPosition) }
                h.card.setOnLongClickListener(null)
                h.card.isLongClickable = false
                return
            }
            ring(h, active)
            h.card.contentDescription = label + if (active) t(R.string.current_tab) else ""
            h.card.whenTapped {
                leaveFrom(h.thumb.parent as View)
                tabs.activate(t.id)
                activity.navigator.pop()
            }
            h.close.whenTapped { close(t, h.card) }
            h.card.setOnLongClickListener {
                addToGroupSheet(activity, p, tabs, t)
                true
            }
        }

        private fun bindGroup(h: Holder, g: TabGroup, members: List<Tab>) {
            val label = groupName(g, members.size)
            val active = members.any { it.id == tabs.activeId }
            h.card.tag = null
            ring(h, active)
            // An unnamed group is already called by its tab count.
        val size = if (g.title.isEmpty()) "" else ", " + tp(R.plurals.tabs_count, members.size)
        h.card.contentDescription = t(R.string.tab_group_x, label) + size + if (active) t(R.string.current_tab) else ""
            h.dot.background = oval(groupColor(g.color, p))
            h.name.text = label
            h.preview.set(members, p)
            h.thumb.setImageBitmap(null)
            h.close.contentDescription = t(R.string.close_x, label)
            h.close.whenTapped { closeGroup(g, members.size) }
            h.card.whenTapped {
                groupFrom = TabZoom.rectIn(layer, h.thumb.parent as View)
                openGroup(g)
            }
            h.card.setOnLongClickListener(null)
            h.card.isLongClickable = false
        }
    }
}
