package com.ctbrowser.bookmarks

import android.graphics.Color
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.PopupMenu
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.SiteIconView
import com.ctbrowser.core.Core
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import org.json.JSONObject

/**
 * The Reading list's state (docs/06 §4 `ReadingListStore`): pages saved for later, unread first.
 * The folder itself is made by the core on first use and never shows in the bookmark tree.
 */
class ReadingListStore(private val core: Core) {
    var items: List<Node> = emptyList()
        private set
    var loaded = false
        private set
    var onChange: (() -> Unit)? = null

    fun load() {
        core.executor.run({ Node.list(core.call("bookmarks.listReadingList")) }) { r ->
            loaded = true
            r.onSuccess { items = it }
            onChange?.invoke()
        }
    }

    fun markRead(node: Node, read: Boolean) = guard { core.call("bookmarks.setRead", JSONObject().put("id", node.id).put("read", read)) }

    fun delete(node: Node) = guard { core.call("bookmarks.deleteBookmark", JSONObject().put("id", node.id)) }

    /** Undo for a deleted item: back at the top, with its read mark. */
    fun restore(node: Node) = guard {
        val url = node.url ?: return@guard
        val back = Node.of(core.call("bookmarks.addToReadingList", JSONObject().put("url", url).put("title", node.title)) as JSONObject)
        if (!node.unread) core.call("bookmarks.setRead", JSONObject().put("id", back.id).put("read", true))
    }

    private fun guard(work: () -> Unit) {
        core.executor.run(work) { load() }
    }
}

/** Reading list (docs/09 §11.4): a list under Bookmarks; an unread page carries a dot. */
class ReadingListScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.reading_list), { browser.navigator.pop() }) {
    private val g = browser.graph
    private val store = ReadingListStore(g.core)

    init {
        store.onChange = { render() }
        store.load()
    }

    private fun render() {
        body.removeViews(1, body.childCount - 1)
        if (store.loaded && store.items.isEmpty()) {
            empty(R.drawable.ic_eyeglasses, t(R.string.pages_you_save_for_later_show_up_here))
            return
        }
        val unread = store.items.count { it.unread }
        if (unread > 0) section(t(R.string.unread))
        store.items.forEachIndexed { i, n ->
            if (i == unread && i > 0) section(t(R.string.read))
            else if (i > 0) divider(72)
            body.addView(row(n))
        }
    }

    private fun row(n: Node): View {
        val url = n.url ?: ""
        val domain = DisplayUrl.of(url).domain
        val title = n.title.ifEmpty { domain }
        return LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = activity.dp(64)
            setPadding(activity.dp(16), activity.dp(8), activity.dp(4), activity.dp(8))
            background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
            contentDescription = if (n.unread) t(R.string.x_unread_item, title) else title
            addView(FrameLayout(activity).apply {
                addView(SiteIconView(activity, p).apply { set(domain, g.tabs.faviconFile(domain)) }, FrameLayout.LayoutParams(activity.dp(40), activity.dp(40)))
                // Unread: an accent dot on the icon's corner, ringed in paper so it reads on any icon.
                if (n.unread) addView(View(activity).apply {
                    background = oval(p.accent).apply { setStroke(activity.dp(2), p.paper) }
                }, FrameLayout.LayoutParams(activity.dp(14), activity.dp(14), Gravity.TOP or Gravity.END))
            }, LinearLayout.LayoutParams(activity.dp(44), activity.dp(44)))
            addView(LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                addView(text(activity, title, 16f, if (n.unread) p.ink else p.inkMuted, bold = n.unread).apply { maxLines = 2; ellipsize = TextUtils.TruncateAt.END })
                addView(text(activity, domain, 13f, p.inkMuted).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END; setPadding(0, activity.dp(2), 0, 0) })
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(12) })
            val more = iconButton(activity, p, R.drawable.ic_more_vert, t(R.string.more_for_x, title), color = p.inkMuted) {}
            more.whenTapped { menu(more, n) }
            addView(more)
            whenTapped {
                if (n.unread) store.markRead(n, true)
                browser.navigator.popAll()
                browser.navigate(url, typed = false)
            }
            setOnLongClickListener { menu(more, n); true }
        }
    }

    private fun menu(anchor: View, n: Node) {
        val url = n.url ?: return
        val m = PopupMenu(activity, anchor)
        m.menu.add(0, 1, 0, t(R.string.open_in_new_tab))
        m.menu.add(0, 2, 1, t(R.string.open_in_incognito_tab))
        m.menu.add(0, 3, 2, t(if (n.unread) R.string.mark_as_read else R.string.mark_as_unread))
        m.menu.add(0, 4, 3, t(R.string.delete))
        m.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                1 -> { if (n.unread) store.markRead(n, true); browser.navigator.popAll(); browser.openInNewTab(url, incognito = false) }
                2 -> { browser.navigator.popAll(); browser.openInNewTab(url, incognito = true) }
                3 -> store.markRead(n, n.unread)
                4 -> {
                    store.delete(n)
                    browser.snack(t(R.string.deleted_x, n.title.ifEmpty { url }), t(R.string.undo)) { store.restore(n) }
                }
            }
            true
        }
        m.show()
    }
}

/**
 * "Read later" / "Add to reading list" (docs/09 §11.4). A page already bookmarked stays where it
 * is: one URL is one bookmark (docs/03 §6.5).
 */
fun addToReadingList(browser: BrowserActivity, url: String, title: String) {
    val core = browser.graph.core
    core.executor.run({
        if (core.call("bookmarks.isBookmarked", JSONObject().put("url", url)) == true) return@run false
        core.call("bookmarks.addToReadingList", JSONObject().put("url", url).put("title", title))
        true
    }) { r ->
        when (r.getOrNull()) {
            true -> browser.snack(t(R.string.added_to_reading_list), t(R.string.view)) { browser.openScreen("reading_list") }
            false -> browser.snack(t(R.string.already_bookmarked))
            null -> browser.snack(t(R.string.could_not_add_to_reading_list))
        }
    }
}
