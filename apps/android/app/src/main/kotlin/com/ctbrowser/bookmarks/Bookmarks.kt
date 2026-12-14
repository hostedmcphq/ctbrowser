package com.ctbrowser.bookmarks

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupMenu
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.SiteIconView
import com.ctbrowser.browser.confirmSheet
import com.ctbrowser.browser.inputField
import com.ctbrowser.browser.promptSheet
import com.ctbrowser.browser.primaryButton
import com.ctbrowser.browser.textButton
import com.ctbrowser.core.Core
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.text
import org.json.JSONArray
import org.json.JSONObject
import com.ctbrowser.ui.t
import com.ctbrowser.ui.tp

/** `BookmarkNode` (docs/03 §6.5). The root folder has id 1 and no parent. */
data class Node(val id: Long, val parentId: Long?, val isFolder: Boolean, val url: String?, val title: String, val position: Long, val unread: Boolean = false) {
    companion object {
        fun of(o: JSONObject) = Node(
            o.getLong("id"), if (o.isNull("parent_id")) null else o.getLong("parent_id"), o.optBoolean("is_folder"),
            if (o.isNull("url")) null else o.getString("url"), o.optString("title"), o.optLong("position"), o.optBoolean("unread"),
        )

        fun list(v: Any?): List<Node> = (v as? JSONArray)?.let { a -> (0 until a.length()).map { of(a.getJSONObject(it)) } } ?: emptyList()
    }
}

/** The root folder's name on screen, whatever title it has in the database. */
const val ROOT_NAME = "Bookmarks"

/**
 * The bookmarks screen's state (docs/06 §4 `BookmarksStore`): one folder at a time, folders
 * first, edit, move, delete with undo.
 */
class BookmarksStore(private val core: Core) {
    var path: List<Node> = emptyList()
        private set
    var items: List<Node> = emptyList()
        private set
    var loaded = false
        private set
    var error: String? = null
        private set
    var onChange: (() -> Unit)? = null

    val folderId: Long? get() = path.lastOrNull()?.id

    fun load() {
        core.executor.run({ Node.list(core.call("bookmarks.listChildren", JSONObject().put("parent_id", folderId ?: JSONObject.NULL))) }) { r ->
            loaded = true
            r.onSuccess { all ->
                items = all.filter { it.isFolder } + all.filter { !it.isFolder } // folders first, each in saved order
                error = null
            }.onFailure { error = it.message }
            onChange?.invoke()
        }
    }

    fun openFolder(folder: Node) {
        path = path + folder
        items = emptyList()
        load()
    }

    /** One folder up; false at the root, where back leaves the screen. */
    fun up(): Boolean {
        if (path.isEmpty()) return false
        path = path.dropLast(1)
        load()
        return true
    }

    fun addFolder(title: String) {
        val name = title.trim()
        if (name.isEmpty()) return
        guard { core.call("bookmarks.addFolder", JSONObject().put("parent_id", folderId ?: JSONObject.NULL).put("title", name)) }
    }

    fun edit(node: Node, title: String, url: String?, parentId: Long) = guard { applyEdit(core, node, title, url, parentId) }

    fun delete(node: Node) = guard { core.call("bookmarks.deleteBookmark", JSONObject().put("id", node.id)) }

    /** Undo for a deleted bookmark: the same title and URL back at its saved place (a new id). */
    fun restore(node: Node) = guard {
        val url = node.url ?: return@guard
        val back = Node.of(core.call("bookmarks.addBookmark", JSONObject().put("parent_id", node.parentId ?: JSONObject.NULL).put("url", url).put("title", node.title)) as JSONObject)
        core.call("bookmarks.moveBookmark", JSONObject().put("id", back.id).put("new_parent", node.parentId ?: JSONObject.NULL).put("new_index", node.position))
    }

    private fun guard(work: () -> Unit) {
        core.executor.run(work) { r ->
            r.onFailure { error = it.message; onChange?.invoke() }
            if (r.isSuccess) load()
        }
    }

    companion object {
        /** Writes an edit; a node moved to another folder goes to its end. Blocking (core pool). */
        fun applyEdit(core: Core, node: Node, title: String, url: String?, parentId: Long) {
            val name = title.trim().ifEmpty { node.title }
            core.call("bookmarks.updateBookmark", JSONObject().put("id", node.id).put("title", name)
                .put("url", if (node.isFolder) JSONObject.NULL else (url?.trim()?.ifEmpty { null } ?: node.url)))
            if (parentId != node.parentId) {
                core.call("bookmarks.moveBookmark", JSONObject().put("id", node.id).put("new_parent", parentId).put("new_index", 1 shl 30))
            }
        }
    }
}

/** Bookmarks (docs/10 §4 `BookmarksScreen`) in the plain list style of Settings. */
class BookmarksScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, ROOT_NAME, { browser.navigator.pop() }) {
    private val g = browser.graph
    private val store = BookmarksStore(g.core)
    private val crumbs = text(activity, "", 13f, p.inkMuted).apply { setPadding(activity.dp(16), 0, activity.dp(16), activity.dp(8)); setSingleLine(); ellipsize = TextUtils.TruncateAt.START }

    init {
        action(R.drawable.ic_create_new_folder, t(R.string.new_folder)) { newFolder() }
        val more = iconButton(activity, p, R.drawable.ic_more_vert, t(R.string.more_options)) {}
        more.whenTapped { fileMenu(more) }
        bar.addView(more)
        body.addView(crumbs)
        store.onChange = { render() }
        store.load()
    }

    override fun onBack(): Boolean = store.up()

    private fun render() {
        body.removeViews(2, body.childCount - 2)
        titleView.text = store.path.lastOrNull()?.title ?: ROOT_NAME
        crumbs.visibility = if (store.path.isEmpty()) View.GONE else View.VISIBLE
        crumbs.text = (listOf(ROOT_NAME) + store.path.map { it.title }).dropLast(1).joinToString(" / ")
        store.error?.let { body.addView(text(activity, it, 14f, p.alert).apply { setPadding(activity.dp(16), activity.dp(4), activity.dp(16), activity.dp(8)) }) }
        // The Reading list sits above the tree at the root (docs/09 §11.4); it is not a folder of it.
        if (store.path.isEmpty()) {
            tile(R.drawable.ic_eyeglasses, t(R.string.reading_list), t(R.string.pages_saved_for_later)) { browser.openScreen("reading_list") }
            if (store.items.isNotEmpty()) divider(0)
        }
        if (store.loaded && store.items.isEmpty()) {
            empty(R.drawable.ic_star, if (store.path.isEmpty()) t(R.string.pages_you_bookmark_show_up_here) else t(R.string.this_folder_is_empty))
            return
        }
        store.items.forEachIndexed { i, n ->
            if (i > 0) divider(72)
            body.addView(row(n))
        }
    }

    private fun row(n: Node): View {
        val domain = n.url?.let { DisplayUrl.of(it).domain }
        return LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = activity.dp(64)
            setPadding(activity.dp(16), activity.dp(8), activity.dp(4), activity.dp(8))
            background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
            if (n.isFolder) addView(ImageView(activity).apply {
                setImageDrawable(icon(activity, R.drawable.ic_folder, p.accent))
                scaleType = ImageView.ScaleType.CENTER
                background = rounded(p.field, activity.dpf(13f))
            }, LinearLayout.LayoutParams(activity.dp(40), activity.dp(40)))
            else addView(SiteIconView(activity, p).apply { set(domain!!, g.tabs.faviconFile(domain)) }, LinearLayout.LayoutParams(activity.dp(40), activity.dp(40)))
            addView(LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                addView(text(activity, n.title.ifEmpty { domain ?: t(R.string.folder) }, 16f, p.ink, bold = n.isFolder).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END })
                if (domain != null) addView(text(activity, domain, 13f, p.inkMuted).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END; setPadding(0, activity.dp(2), 0, 0) })
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(16) })
            val more = iconButton(activity, p, R.drawable.ic_more_vert, t(R.string.more_for_x, n.title), color = p.inkMuted) {}
            more.whenTapped { menu(more, n) }
            addView(more)
            whenTapped {
                if (n.isFolder) store.openFolder(n) else {
                    browser.navigator.popAll()
                    browser.navigate(n.url!!, typed = false)
                }
            }
            setOnLongClickListener { menu(more, n); true }
        }
    }

    private fun menu(anchor: View, n: Node) {
        val m = PopupMenu(activity, anchor)
        if (!n.isFolder) {
            m.menu.add(0, 1, 0, t(R.string.open_in_new_tab))
            m.menu.add(0, 2, 1, t(R.string.open_in_incognito_tab))
        }
        m.menu.add(0, 3, 2, t(R.string.edit))
        m.menu.add(0, 4, 3, t(R.string.delete))
        m.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                1 -> { browser.navigator.popAll(); browser.openInNewTab(n.url!!, incognito = false) }
                2 -> { browser.navigator.popAll(); browser.openInNewTab(n.url!!, incognito = true) }
                3 -> editBookmark(browser, p, g.core, n) { title, url, parent -> store.edit(n, title, url, parent) }
                4 -> delete(n)
            }
            true
        }
        m.show()
    }

    /** A bookmark goes at once with an undo; a folder, which may hold many, asks first. */
    private fun delete(n: Node) {
        if (n.isFolder) {
            confirmSheet(activity, p, t(R.string.delete_x, n.title), t(R.string.bookmarks_and_folders_inside_it_are), t(R.string.delete)) { store.delete(n) }
            return
        }
        store.delete(n)
        browser.snack(t(R.string.deleted_x, n.title), t(R.string.undo)) { store.restore(n) }
    }

    private fun newFolder() {
        promptSheet(activity, p, t(R.string.new_folder), t(R.string.name), t(R.string.create)) { name -> store.addFolder(name) }
    }

    /** Bookmarks as the HTML file every browser reads and writes (docs/09 §11). */
    private fun fileMenu(anchor: View) {
        val m = PopupMenu(activity, anchor)
        m.menu.add(0, 1, 0, t(R.string.import_bookmarks))
        m.menu.add(0, 2, 1, t(R.string.export_bookmarks))
        m.setOnMenuItemClickListener { item -> if (item.itemId == 1) importFile() else exportFile(); true }
        m.show()
    }

    private fun exportFile() {
        val save = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("text/html")
            .putExtra(Intent.EXTRA_TITLE, "bookmarks.html")
        val started = browser.startForResult(save) { code, data ->
            val uri = data?.data
            if (code != Activity.RESULT_OK || uri == null) return@startForResult
            g.core.executor.run({
                val html = g.core.call("bookmarks.exportHtml") as String
                activity.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(html.toByteArray()) }
            }) { r -> browser.snack(if (r.isSuccess) t(R.string.bookmarks_exported) else t(R.string.bookmarks_could_not_be_exported)) }
        }
        if (!started) browser.snack(t(R.string.no_app_on_this_phone_can))
    }

    private fun importFile() {
        val open = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("text/html")
        val started = browser.startForResult(open) { code, data ->
            val uri = data?.data
            if (code != Activity.RESULT_OK || uri == null) return@startForResult
            g.core.executor.run({
                val html = activity.contentResolver.openInputStream(uri)!!.use { readCapped(it) }.toString(Charsets.UTF_8)
                (g.core.call("bookmarks.importHtml", JSONObject().put("html", html)) as Number).toInt()
            }) { r ->
                r.onSuccess { n ->
                    store.load()
                    browser.snack(if (n == 0) t(R.string.no_new_bookmarks_in_this_file) else tp(R.plurals.imported_bookmarks, n))
                }.onFailure { browser.snack(t(R.string.this_file_could_not_be_read)) }
            }
        }
        if (!started) browser.snack(t(R.string.no_app_on_this_phone_can_2))
    }

    /** A bookmarks file of 100 000 links is about 20 MB; anything larger is not one. */
    private fun readCapped(input: java.io.InputStream): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(64 * 1024)
        while (true) {
            val n = input.read(buf)
            if (n < 0) return out.toByteArray()
            out.write(buf, 0, n)
            check(out.size() <= 20 * 1024 * 1024) { "file too large" }
        }
    }
}

/**
 * Edit sheet: name, address (bookmarks only), folder, delete. Shared by the menu star and the
 * bookmarks screen (docs/10 §4).
 */
fun editBookmark(browser: BrowserActivity, p: Palette, core: Core, node: Node, onDelete: (() -> Unit)? = null, onSave: (String, String?, Long) -> Unit) {
    core.executor.run({ Node.list(core.call("bookmarks.listFolders")) }) { r ->
        val folders = r.getOrNull() ?: return@run
        var parent = node.parentId ?: folders.first().id
        val sheet = Sheet(browser, p)
        sheet.title(if (node.isFolder) t(R.string.edit_folder) else t(R.string.edit_bookmark))
        val name = inputField(browser, p, node.title, t(R.string.name))
        val address = inputField(browser, p, node.url ?: "", t(R.string.address), url = true)
        val pad = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(browser.dp(20), 0, browser.dp(20), browser.dp(12)) }
        sheet.content.addView(name, pad)
        if (!node.isFolder) sheet.content.addView(address, LinearLayout.LayoutParams(pad))
        val folderValue = text(browser, "", 15f, p.inkMuted)
        fun folderName(id: Long) = folders.firstOrNull { it.id == id }?.let { if (it.parentId == null) ROOT_NAME else it.title } ?: ROOT_NAME
        folderValue.text = folderName(parent)
        sheet.row(R.drawable.ic_folder, t(R.string.folder), end = folderValue, close = false) {
            folderPicker(browser, p, folders, parent, exclude = if (node.isFolder) node.id else null) { picked ->
                parent = picked
                folderValue.text = folderName(picked)
            }
        }
        sheet.content.addView(LinearLayout(browser).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(browser.dp(8), browser.dp(8), browser.dp(20), 0)
            addView(textButton(browser, p, t(R.string.delete), p.alert) {
                sheet.dismiss()
                onDelete?.invoke() ?: core.executor.run({ core.call("bookmarks.deleteBookmark", JSONObject().put("id", node.id)) }) {
                    browser.snack(t(R.string.bookmark_removed))
                }
            })
            addView(View(browser), LinearLayout.LayoutParams(0, 1, 1f))
            addView(primaryButton(browser, p, t(R.string.save)) {
                sheet.dismiss()
                onSave(name.text.toString(), if (node.isFolder) null else address.text.toString(), parent)
            })
        })
        sheet.show()
    }
}

/** Folder tree for "Move to", indented by depth; a folder cannot move into itself. */
fun folderPicker(browser: BrowserActivity, p: Palette, folders: List<Node>, current: Long, exclude: Long?, onPick: (Long) -> Unit) {
    val byParent = folders.groupBy { it.parentId }
    val rows = ArrayList<Pair<Node, Int>>()
    fun walk(parent: Long?, depth: Int) {
        for (f in byParent[parent].orEmpty()) {
            if (f.id == exclude) continue
            rows += f to depth
            walk(f.id, depth + 1)
        }
    }
    walk(null, 0)
    val sheet = Sheet(browser, p)
    sheet.title(t(R.string.move_to))
    for ((f, depth) in rows) {
        val check = if (f.id == current) ImageView(browser).apply { setImageDrawable(icon(browser, R.drawable.ic_check, p.accent)) } else null
        val row = sheet.row(R.drawable.ic_folder, if (f.parentId == null) ROOT_NAME else f.title, end = check) { onPick(f.id) }
        row.setPadding(browser.dp(20 + 24 * depth), 0, browser.dp(16), 0)
    }
    sheet.show()
}

/** The menu star: saves the page at once, or edits the saved bookmark (docs/09 §2.5). */
fun bookmarkStar(browser: BrowserActivity, url: String, title: String) {
    val core = browser.graph.core
    val p = browser.palette
    core.executor.run({ (core.call("bookmarks.findBookmark", JSONObject().put("url", url)) as? JSONObject)?.let { Node.of(it) } }) { r ->
        val saved = r.getOrNull()
        if (saved == null) {
            core.executor.run({ Node.of(core.call("bookmarks.addBookmark", JSONObject().put("parent_id", JSONObject.NULL).put("url", url).put("title", title.ifEmpty { url })) as JSONObject) }) { added ->
                val node = added.getOrElse { browser.snack(t(R.string.could_not_save_the_bookmark)); return@run }
                browser.snack(t(R.string.bookmarked), t(R.string.edit)) { edit(browser, p, node) }
            }
        } else edit(browser, p, saved)
    }
}

/**
 * Saves several pages at the top level (the switcher's selection, docs/09 §11.1), skipping the
 * ones already saved; [done] gets how many were added, or -1 when saving failed.
 */
fun bookmarkPages(browser: BrowserActivity, pages: List<Pair<String, String>>, done: (Int) -> Unit) {
    val core = browser.graph.core
    core.executor.run({
        var added = 0
        for ((url, title) in pages.distinctBy { it.first }) {
            if (core.call("bookmarks.isBookmarked", JSONObject().put("url", url)) == true) continue
            core.call("bookmarks.addBookmark", JSONObject().put("parent_id", JSONObject.NULL).put("url", url).put("title", title.ifEmpty { url }))
            added++
        }
        added
    }) { r -> done(r.getOrElse { -1 }) }
}

private fun edit(browser: BrowserActivity, p: Palette, node: Node) {
    val core = browser.graph.core
    editBookmark(browser, p, core, node) { title, url, parent ->
        core.executor.run({ BookmarksStore.applyEdit(core, node, title, url, parent) }) {}
    }
}

