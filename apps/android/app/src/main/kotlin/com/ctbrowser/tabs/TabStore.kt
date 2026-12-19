package com.ctbrowser.tabs

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.webkit.WebView
import com.ctbrowser.core.Core
import com.ctbrowser.profiles.Profiles
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.UUID

/** Group colours: indices 0..5 into `GROUP_COLORS` (docs/02 §2.3 `tab_groups.color`). */
const val GROUP_COLOR_COUNT = 6

/** A tab's WebView exists (live) or was dropped to save memory (frozen, docs/09 §2.3). */
enum class Liveness { LIVE, FROZEN }

/** One tab: what the switcher and session see, and its page state (docs/09 §2.1). */
class Tab(
    val id: String,
    /** `RequestInfo.tab_id` for blocking counters; not stored. */
    val runtimeId: Int,
    /** Own WebView profile, no history, no session, screenshots blocked (docs/07 §3). */
    val incognito: Boolean,
    /** The tab that opened this one: back on an empty history closes it and returns there. */
    val parentId: String?,
) {
    var liveness = Liveness.LIVE
    var lastActiveAt = System.currentTimeMillis()
    /** The tab group it belongs to (docs/09 §11.1), or null. */
    var groupId: String? = null
    var desktop = false
    /** The person flipped Desktop site on this tab: it wins over the site's user agent (§5.2). */
    var desktopChosen = false
    var scrollY = 0
    var thumbnail: Bitmap? = null
    /** The page reads as an article (Readability's check, docs/09 §11.4); reset per page. */
    var readerable = false
    var web: WebView? = null

    /** Back and forward history of a frozen or closed tab (`WebView.saveState`), memory only. */
    var state: android.os.Bundle? = null

    /** Null while the new tab page shows. */
    var url: String? = null
    var title = ""
    var progress = 0
    var loading = false
    var canGoBack = false
    var canGoForward = false
    var blocked = 0

    /** Main-frame failure shown instead of the page. */
    var error: String? = null

    /** Certificate failure shown as a warning instead of the page (docs/07 §4.2). */
    var certHost: String? = null
    var certReason: String? = null

    /** HTTPS-first (docs/09 §11.4): the http:// address now tried over https. */
    var httpsTry: String? = null

    /** The https try failed: this http:// address waits behind a warning. */
    var httpWarning: String? = null

    /** A filter rule blocks this address itself: it waits behind "This page is blocked" (docs/09 §3.7). */
    var blockedPage: String? = null

    /** The next load was typed (history transition). */
    var typed = false

    /**
     * The page that opened this tab with `window.open` or a link to a new window (docs/09 §3.7),
     * until the person goes somewhere in it themselves. Read on the WebView IO thread.
     */
    @Volatile var opener: Opener? = null

    /** The tab showed an http(s) page of its own; before that it is a fresh pop-up. */
    @Volatile var showedPage = false

    /** URL to load once the WebView exists (restored or frozen tab, new tab with a link). */
    var pending: String? = null

    /** The next load brings back a page already in history (restore, unfreeze): no new visit. */
    var restoring = false

    /** A window the opener asked for (onCreateWindow): its WebViewTransport target. */
    var openerMessage: android.os.Message? = null

    /** Opened by a page (a `target=_blank` link, `window.open`): a page, even before its address is known. */
    var openedByPage = false

    /** Shows the new tab page: no address yet, and not a window a page is opening. */
    val isNewTab get() = url == null && !openedByPage
    val isLive get() = liveness == Liveness.LIVE
}

/**
 * Tabs, the live-WebView limit and the saved session (docs/09 §2, ADR-08). WebViews are made and
 * destroyed by the [host] (the browser screen); this class decides when.
 */
/**
 * Tabs kept together (docs/09 §11.1): one card in the switcher, a strip under the toolbar.
 * [color] is an index into the six group colours (`GROUP_COLORS`); "" as [title] shows "N tabs".
 */
class TabGroup(val id: String, var title: String, var color: Int, var collapsed: Boolean = false)

/** A normal tab closed in this run or an earlier one (docs/09 §11.1). */
class ClosedTab(val id: String, val url: String, val title: String, val closedAt: Long, val state: android.os.Bundle? = null)

class TabStore(
    private val core: Core,
    totalRamMb: Int,
    maxLiveTabs: Int,
    /** `filesDir`: the incognito mark lives under it. */
    private val dataDir: File,
    /** The profile the tabs belong to, and the folder of its thumbnails and site icons. */
    private var profile: String = Profiles.MAIN,
    private var home: File = dataDir,
) {
    interface Host {
        /** Make the tab's WebView (and load `pending`); called when a live tab needs one. */
        fun createWebView(tab: Tab)

        /** Drop the tab's WebView (frozen or closed). */
        fun destroyWebView(tab: Tab)

        /** The last incognito tab is gone: its profile data can go. */
        fun incognitoEnded()
    }

    var host: Host? = null
    var desktopByDefault = false
    val tabs = mutableListOf<Tab>()
    var activeId: String? = null
        private set
    val active: Tab? get() = tabs.firstOrNull { it.id == activeId }

    val liveLimit = if (maxLiveTabs > 0) maxLiveTabs else when {
        totalRamMb <= 3072 -> 3
        totalRamMb <= 6144 -> 5
        else -> 8
    }
    private var nextRuntimeId = 1
    private val tabListeners = mutableListOf<() -> Unit>()
    private val pageListeners = mutableListOf<(Tab) -> Unit>()
    private var dirty = false
    /** A change of profile or the start's restore is under way: [tabs] is not the session, so it is not saved. */
    private var changing = false
    private val saveLater = Runnable { saveSession() }

    val thumbsDir get() = File(home, THUMBS)
    val iconDir get() = File(home, ICONS)
    private val incognitoMark = File(dataDir, "incognito.open")

    /** The last run ended with incognito tabs open (killed app): clear them at start. */
    val incognitoLeftOver get() = incognitoMark.exists()

    fun addTabsListener(l: () -> Unit) = tabListeners.add(l)
    fun addPageListener(l: (Tab) -> Unit) = pageListeners.add(l)
    fun removeTabsListener(l: () -> Unit) = tabListeners.remove(l)
    fun removePageListener(l: (Tab) -> Unit) = pageListeners.remove(l)

    /** The Activity went away: its WebViews go, every tab keeps its URL to load again. */
    fun detachAll() {
        for (t in tabs) {
            t.web?.let { t.scrollY = it.scrollY }
            t.web = null
            if (t.url != null) { t.pending = t.url; t.restoring = true }
            if (t.id != activeId) t.liveness = Liveness.FROZEN
        }
    }

    /** A new Activity: the active tab gets its WebView again. */
    fun reattach() {
        active?.let { if (it.web == null && it.pending != null) host?.createWebView(it) }
    }
    private fun tabsChanged() = tabListeners.toList().forEach { it() }

    /** The page state of [tab] changed (url, title, progress, counts). */
    fun pageChanged(tab: Tab) = pageListeners.toList().forEach { it(tab) }

    fun get(id: String) = tabs.firstOrNull { it.id == id }

    /** Tab groups, in no particular order; their tabs say where they are. */
    val groups = mutableListOf<TabGroup>()

    fun group(id: String?): TabGroup? = id?.let { g -> groups.firstOrNull { it.id == g } }
    fun groupTabs(id: String): List<Tab> = tabs.filter { it.groupId == id }

    /**
     * Opens a tab after the active one; without [url] it shows the new tab page. With [groupId]
     * it joins that group, after the group's last tab.
     */
    fun open(url: String? = null, parentId: String? = null, incognito: Boolean = false, background: Boolean = false,
             message: android.os.Message? = null, state: android.os.Bundle? = null, groupId: String? = null): Tab {
        if (incognito) runCatching { incognitoMark.createNewFile() }
        val tab = Tab(UUID.randomUUID().toString(), nextRuntimeId++, incognito, parentId)
        tab.desktop = desktopByDefault
        tab.openerMessage = message
        tab.openedByPage = message != null
        if (url != null) {
            tab.url = url
            tab.pending = url
            tab.restoring = state != null
            tab.state = state
        }
        val group = group(groupId)
        tab.groupId = group?.id
        val at = if (group != null) tabs.indexOfLast { it.groupId == group.id } else tabs.indexOfFirst { it.id == activeId }
        tabs.add(if (at < 0) tabs.size else at + 1, tab)
        if (background) {
            tab.liveness = Liveness.FROZEN
            tab.lastActiveAt = 0
            tabsChanged()
        } else switchTo(tab.id)
        changed()
        return tab
    }

    fun activate(id: String) {
        if (id == activeId) return
        switchTo(id)
    }

    /**
     * "Open in new tab in group" (docs/09 §11.3): [from]'s group, made for it when it has none.
     * The new tab waits behind.
     */
    fun openInGroup(url: String?, from: Tab, background: Boolean = true): Tab {
        val g = group(from.groupId) ?: newGroup(from)
        return open(url = url, parentId = from.id, incognito = from.incognito, background = background, groupId = g.id)
    }

    /** A group of one, for [tab]: the first colour no other group uses. */
    fun newGroup(tab: Tab): TabGroup {
        val used = groups.map { it.color }.toSet()
        val g = TabGroup(UUID.randomUUID().toString(), "", (0 until GROUP_COLOR_COUNT).firstOrNull { it !in used } ?: groups.size % GROUP_COLOR_COUNT)
        groups.add(g)
        tab.groupId = g.id
        tabsChanged()
        changed()
        return g
    }

    /** [tab] joins group [id], placed after the group's last tab. */
    fun addToGroup(tab: Tab, id: String) {
        if (group(id) == null || tab.groupId == id) return
        val from = tab.groupId
        tabs.remove(tab)
        tab.groupId = id
        tabs.add(tabs.indexOfLast { it.groupId == id } + 1, tab)
        dropEmptyGroups(from)
        tabsChanged()
        changed()
    }

    /** [tab] leaves its group and stands right after it. */
    fun removeFromGroup(tab: Tab) {
        val id = tab.groupId ?: return
        tab.groupId = null
        if (tabs.any { it.groupId == id }) {
            tabs.remove(tab)
            tabs.add(tabs.indexOfLast { it.groupId == id } + 1, tab)
        }
        dropEmptyGroups(id)
        tabsChanged()
        changed()
    }

    /** Every tab of group [id] stays, without the group. */
    fun ungroup(id: String) {
        tabs.filter { it.groupId == id }.forEach { it.groupId = null }
        groups.removeAll { it.id == id }
        tabsChanged()
        changed()
    }

    /** Closes every tab of group [id]; each goes to Recent tabs. */
    fun closeGroup(id: String) {
        tabs.filter { it.groupId == id }.forEach { close(it.id) }
    }

    fun updateGroup(id: String, title: String? = null, color: Int? = null) {
        val g = group(id) ?: return
        title?.let { g.title = it.trim().take(MAX_GROUP_TITLE) }
        color?.let { g.color = it.coerceIn(0, GROUP_COLOR_COUNT - 1) }
        tabsChanged()
        changed()
    }

    /** A group whose last tab left goes too (docs/02 §2.3). */
    private fun dropEmptyGroups(vararg ids: String?) {
        for (id in ids) if (id != null && tabs.none { it.groupId == id }) groups.removeAll { it.id == id }
    }

    /** Next or previous tab of the same kind, for the toolbar swipe (docs/09 §11.1). */
    fun neighbour(step: Int): Tab? {
        val cur = active ?: return null
        val same = tabs.filter { it.incognito == cur.incognito }
        val i = same.indexOf(cur) + step
        return same.getOrNull(i)
    }

    /**
     * Recently closed normal tabs, newest first (docs/09 §11.1): 25 in memory, the 10 newest
     * saved with the session.
     */
    val closed = ArrayDeque<ClosedTab>()

    /**
     * A closed tab as Undo needs it: its place, the empty tab opened because it was the last, and
     * the group that went with it (its only tab).
     */
    private class Closed(val tab: Tab, val index: Int, val placeholder: String?, val group: TabGroup?)
    /** What [close] or [closeTabs] removed last, in the order closed. */
    private var undo: List<Closed> = emptyList()

    /** Closes a tab; the parent, else the neighbour, becomes active. The last tab leaves a new tab page. */
    fun close(id: String) {
        undo = listOfNotNull(closeOne(id))
    }

    /** Closes several tabs (the switcher's selection, docs/09 §11.1); one Undo brings them all back. */
    fun closeTabs(ids: List<String>) {
        undo = ids.mapNotNull { closeOne(it) }
    }

    private fun closeOne(id: String): Closed? {
        val i = tabs.indexOfFirst { it.id == id }
        if (i < 0) return null
        val closing = tabs.removeAt(i)
        // Its history goes with it: to Recent tabs, and back with Undo.
        closing.state = history(closing) ?: closing.state
        if (!closing.incognito && closing.url != null) {
            closed.addFirst(ClosedTab(closing.id, closing.url!!, closing.title, System.currentTimeMillis(), closing.state))
            while (closed.size > MAX_CLOSED) closed.removeLast()
        }
        closing.web?.let { closing.scrollY = it.scrollY }
        forget(closing)
        val lastOfGroup = group(closing.groupId)?.takeIf { g -> tabs.none { it.groupId == g.id } }
        dropEmptyGroups(closing.groupId)
        if (closing.incognito && tabs.none { it.incognito }) endIncognito()
        if (tabs.isEmpty()) {
            activeId = null
            return Closed(closing, i, open().id, lastOfGroup)
        }
        if (id == activeId) {
            val parent = tabs.firstOrNull { it.id == closing.parentId }
            activeId = null
            switchTo(parent?.id ?: tabs[i.coerceAtMost(tabs.size - 1)].id)
        } else tabsChanged()
        changed()
        return Closed(closing, i, null, lastOfGroup)
    }

    /**
     * Undo of [close] or [closeTabs]: the tabs return to their places with their titles and
     * thumbnails, and load their pages again when shown (not a new visit). False when [id] is not
     * among the tabs closed last.
     */
    fun undoClose(id: String): Boolean {
        val batch = undo.takeIf { b -> b.any { it.tab.id == id } } ?: return false
        undo = emptyList()
        var placeholder: Pair<Tab, String>? = null
        // Newest first: each goes back to the index it left, and Recent tabs loses them in order.
        for (c in batch.asReversed()) {
            val tab = c.tab
            if (!tab.incognito) closed.firstOrNull()?.takeIf { it.id == tab.id }?.let { closed.removeFirst() }
            if (tab.incognito) runCatching { incognitoMark.createNewFile() }
            tab.web = null
            tab.loading = false
            tab.liveness = Liveness.FROZEN
            if (tab.url != null) { tab.pending = tab.url; tab.restoring = true }
            c.group?.let { g -> if (g.id == tab.groupId && group(g.id) == null) groups.add(g) }
            if (group(tab.groupId) == null) tab.groupId = null
            tabs.add(c.index.coerceAtMost(tabs.size), tab)
            c.placeholder?.let { placeholder = tab to it }
        }
        val empty = placeholder?.let { (tab, id) -> get(id)?.takeIf { it.isNewTab }?.let { tab to it } }
        if (empty != null) {
            tabs.remove(empty.second)
            forget(empty.second)
            activeId = null
            switchTo(empty.first.id)
        } else {
            tabsChanged()
            changed()
        }
        return true
    }

    /** Closes every tab of one kind (the switcher shows normal and incognito tabs apart). */
    fun closeAll(incognito: Boolean) {
        tabs.filter { it.incognito == incognito }.forEach { forget(it) }
        tabs.removeAll { it.incognito == incognito }
        groups.removeAll { g -> tabs.none { it.groupId == g.id } }
        if (incognito) endIncognito()
        if (tabs.isEmpty()) {
            activeId = null
            open()
            return
        }
        if (tabs.none { it.id == activeId }) {
            activeId = null
            switchTo(tabs.maxBy { it.lastActiveAt }.id)
        } else tabsChanged()
        changed()
    }

    /** Desktop site on or off for one tab; the page reloads in the new mode. */
    fun setDesktop(tab: Tab, on: Boolean) {
        tab.desktop = on
        tab.desktopChosen = true
        tabsChanged()
    }

    /**
     * Clear data on exit (docs/decisions/2026-12-07-setelan-via.md §5.3): every tab, group, closed
     * tab and thumbnail goes, and nothing is saved for them. Only before the activity finishes or
     * before the session is restored: no listener hears of it.
     */
    fun forgetAll() {
        core.executor.cancel(saveLater)
        dirty = false
        val incognito = tabs.any { it.incognito }
        for (t in tabs.toList()) forget(t)
        tabs.clear()
        groups.clear()
        closed.clear()
        undo = emptyList()
        activeId = null
        thumbsDir.deleteRecursively()
        if (incognito) endIncognito()
    }

    fun endIncognito() {
        host?.incognitoEnded()
        incognitoMark.delete()
    }

    private fun forget(tab: Tab) {
        File(thumbsDir, "${tab.id}.jpg").delete()
        if (tab.web != null) host?.destroyWebView(tab)
        tab.web = null
    }

    private fun switchTo(id: String) {
        val tab = get(id) ?: return
        active?.web?.onPause()
        activeId = id
        tab.lastActiveAt = System.currentTimeMillis()
        if (!tab.isLive) {
            tab.liveness = Liveness.LIVE
            if (tab.url != null && tab.pending == null) { tab.pending = tab.url; tab.restoring = true }
        }
        withinLimit()
        if (tab.web == null && (tab.pending != null || tab.openerMessage != null)) host?.createWebView(tab)
        tab.web?.onResume()
        tabsChanged()
        changed()
    }

    /** The active tab needs a WebView now (first navigation on a new tab page). */
    fun ensureWebView(tab: Tab) {
        if (tab.web == null) host?.createWebView(tab)
    }

    /** Keeps at most the live limit of WebViews: least recently used background tabs freeze first. */
    private fun withinLimit() {
        val live = tabs.filter { it.isLive && it.id != activeId && it.web != null }.sortedBy { it.lastActiveAt }
        val over = live.size + 1 - liveLimit
        if (over > 0) live.take(over).forEach { freeze(it) }
    }

    /** The tab's back and forward list, when its WebView can give it. */
    private fun history(tab: Tab): android.os.Bundle? {
        val web = tab.web ?: return null
        val b = android.os.Bundle()
        return if (runCatching { web.saveState(b) }.getOrNull() != null) b else null
    }

    private fun freeze(tab: Tab) {
        tab.web?.let { tab.scrollY = it.scrollY }
        tab.state = history(tab) ?: tab.state
        if (tab.web != null) host?.destroyWebView(tab)
        tab.web = null
        tab.liveness = Liveness.FROZEN
        if (tab.url != null) { tab.pending = tab.url; tab.restoring = true }
    }

    /** Memory pressure (docs/09 §2.3 rule 2): every background tab freezes. */
    fun freezeBackground() {
        tabs.filter { it.id != activeId && it.isLive && it.web != null }.forEach { freeze(it) }
        tabsChanged()
    }

    /** A thumbnail of the active page before the switcher opens (docs/06 §8.5). */
    fun setThumbnail(tab: Tab, bitmap: Bitmap?) {
        if (bitmap == null) return
        tab.thumbnail = bitmap
        if (tab.incognito) return
        val dir = thumbsDir // the tab's profile, whichever is active when the job runs
        core.executor.execute {
            runCatching {
                dir.mkdirs()
                File(dir, "${tab.id}.jpg").outputStream().use { bitmap.compress(Bitmap.CompressFormat.JPEG, 60, it) }
            }
        }
    }

    /** Something worth saving changed (url, title, order): saved within 10 s. */
    fun changed() {
        dirty = true
        core.executor.postDelayed(saveLater, 10_000)
    }

    /** A recently closed tab left the list (reopened): the saved session follows. */
    fun forgetClosed(url: String): ClosedTab? {
        val c = closed.firstOrNull { it.url == url } ?: return null
        closed.removeAll { it.url == url }
        changed()
        return c
    }

    /** Writes normal tabs with a page, and the 10 newest closed ones, to tab_session (docs/09 §2.6). */
    fun saveSession() {
        core.executor.cancel(saveLater)
        // Without a tab the saved ones are not back yet: a running browser always has one.
        if (!dirty || changing || tabs.isEmpty()) return
        dirty = false
        val of = profile
        val args = JSONObject().put("session", session()).put("profile", of)
        // One lane with the profile change, so saves keep their order.
        core.executor.serial {
            if (runCatching { core.call("settings.saveSession", args) }.isFailure) core.executor.post { if (profile == of) dirty = true }
        }
    }

    private fun session(): JSONObject {
        val snaps = JSONArray()
        // The new tab page and incognito tabs are not saved: the page used last comes to the front instead.
        val saved = tabs.filter { !it.incognito && it.url != null }
        val front = saved.firstOrNull { it.id == activeId } ?: saved.maxByOrNull { it.lastActiveAt }
        for (t in tabs) {
            val url = t.url ?: continue
            if (t.incognito) continue // never written (docs/02 §2.1)
            snaps.put(JSONObject().put("tab_id", t.id).put("position", snaps.length()).put("url", url)
                .put("title", t.title).put("scroll_y", t.web?.scrollY ?: t.scrollY).put("is_active", t === front)
                .put("group_id", t.groupId ?: JSONObject.NULL))
        }
        val groupsJson = JSONArray()
        for (g in groups) {
            if (tabs.none { it.groupId == g.id && !it.incognito && it.url != null }) continue
            groupsJson.put(JSONObject().put("group_id", g.id).put("title", g.title).put("color", g.color).put("collapsed", g.collapsed))
        }
        closed.take(SAVED_CLOSED).forEachIndexed { i, c ->
            snaps.put(JSONObject().put("tab_id", c.id).put("position", i).put("url", c.url).put("title", c.title).put("closed_at", c.closedAt))
        }
        return JSONObject().put("tabs", snaps).put("groups", groupsJson)
    }

    // ---------- profiles ----------

    /**
     * Before a change of profile: the session to save with it. Incognito tabs close and every
     * WebView goes down, so no page of this profile runs on in the next one. The other tabs wait
     * for [enterProfile], or for [stay] when the change fails.
     */
    fun leaveProfile(): JSONObject {
        val session = session()
        core.executor.cancel(saveLater)
        dirty = false
        changing = true
        val incognito = tabs.filter { it.incognito }
        incognito.forEach(::forget)
        tabs.removeAll(incognito)
        groups.removeAll { g -> tabs.none { it.groupId == g.id } }
        if (incognito.isNotEmpty()) endIncognito()
        tabs.forEach(::freeze)
        return session
    }

    /** The tabs of profile [id] from its [saved] session; its thumbnails and icons are in [dir]. As [restore] at start. */
    fun enterProfile(id: String, dir: File, saved: JSONObject?, reopen: Boolean, done: () -> Unit) {
        core.executor.cancel(saveLater)
        dirty = false
        // One made by an Activity that was recreated in the middle of the change.
        tabs.forEach { if (it.web != null) host?.destroyWebView(it) }
        tabs.clear()
        groups.clear()
        closed.clear()
        undo = emptyList()
        activeId = null
        profile = id
        home = dir
        // A task of its own: the old pages coming down and the new one starting are one long stop together.
        core.executor.post { show(saved, reopen, done) }
    }

    /** The change of profile after [leaveProfile] failed: the same tabs go on. */
    fun stay() {
        changing = false
        if (tabs.isEmpty()) open() else switchTo(activeId.takeIf { get(it ?: "") != null } ?: tabs.last().id)
    }

    /** Restores the saved session: the active tab live, the others frozen (docs/09 §2.6). */
    fun restore(reopen: Boolean, done: () -> Unit) {
        File(dataDir, "favicons").deleteRecursively()
        if (!reopen) {
            // A new tab at once; the recently closed list still comes back.
            val of = profile
            open(); done()
            core.executor.run({ core.call("settings.loadSession") as? JSONObject }) { r ->
                if (profile != of) return@run
                r.getOrNull()?.let { s -> closedFrom(s.optJSONArray("tabs")).forEach { closed.addLast(it) } }
            }
            return
        }
        changing = true
        core.executor.run({ core.call("settings.loadSession") as? JSONObject }) { r -> show(r.getOrNull(), reopen = true, done) }
    }

    /** The tabs, groups and recently closed tabs of [session]; one new tab when it has none, or without [reopen]. */
    private fun show(session: JSONObject?, reopen: Boolean, done: () -> Unit) {
        changing = false
        val rows = session?.optJSONArray("tabs")
        closed.addAll(closedFrom(rows))
        val saved = rows?.takeIf { reopen }?.let { a -> (0 until a.length()).map { a.getJSONObject(it) }.filter { it.isNull("closed_at") || !it.has("closed_at") } }
        // A tab opened while the session loaded (a link the system restarted the app for)
        // stays in front, after the saved tabs.
        val opened = tabs.toList()
        if (saved.isNullOrEmpty()) {
            if (opened.isEmpty()) open()
            return done()
        }
        val items = saved.sortedBy { it.optInt("position") }
        val now = System.currentTimeMillis()
        session.optJSONArray("groups")?.let { a ->
            for (i in 0 until a.length()) a.optJSONObject(i)?.let { g ->
                groups.add(TabGroup(g.getString("group_id"), g.optString("title"), g.optInt("color").coerceIn(0, GROUP_COLOR_COUNT - 1), g.optBoolean("collapsed")))
            }
        }
        var activeIdSaved: String? = null
        val restored = mutableListOf<Tab>()
        for (s in items) {
            val tab = Tab(s.getString("tab_id"), nextRuntimeId++, false, null)
            tab.url = s.getString("url")
            tab.title = s.optString("title")
            tab.scrollY = s.optInt("scroll_y")
            tab.pending = tab.url
            tab.restoring = true
            tab.liveness = Liveness.FROZEN
            tab.desktop = desktopByDefault
            tab.groupId = if (s.isNull("group_id")) null else s.optString("group_id").takeIf { id -> groups.any { it.id == id } }
            tab.lastActiveAt = now - 1000L * (items.size - s.optInt("position"))
            if (s.optBoolean("is_active")) activeIdSaved = tab.id
            restored += tab
        }
        tabs.addAll(0, restored)
        switchTo(activeId.takeIf { id -> opened.any { it.id == id } } ?: activeIdSaved ?: tabs.last().id)
        done()
        loadThumbnails(restored)
    }

    /** The stored pictures of [restored], read off the main thread: a dozen of them take 100 ms. */
    private fun loadThumbnails(restored: List<Tab>) {
        val dir = thumbsDir
        core.executor.run({
            restored.map { tab -> File(dir, "${tab.id}.jpg").takeIf { it.exists() }?.let { BitmapFactory.decodeFile(it.path) } }
        }) { r ->
            val pictures = r.getOrNull() ?: return@run
            // One taken since then is newer.
            restored.forEachIndexed { i, tab -> if (tab.thumbnail == null) tab.thumbnail = pictures[i] }
            tabsChanged()
        }
    }

    /** The closed rows of a saved session, newest first. */
    private fun closedFrom(rows: JSONArray?): List<ClosedTab> {
        if (rows == null) return emptyList()
        return (0 until rows.length()).map { rows.getJSONObject(it) }
            .filter { it.has("closed_at") && !it.isNull("closed_at") }
            .map { ClosedTab(it.getString("tab_id"), it.getString("url"), it.optString("title"), it.getLong("closed_at")) }
            .sortedByDescending { it.closedAt }
    }

    /** A site's icon for the new tab page, per registrable domain (docs/06 §8.6). */
    fun faviconFile(domain: String): File? =
        if (domain.isEmpty()) null else File(iconDir, java.net.URLEncoder.encode(domain, "UTF-8"))

    /** True when the domain has no icon yet, or one older than a week. */
    fun wantsFavicon(domain: String): Boolean {
        val f = faviconFile(domain) ?: return false
        return !f.exists() || System.currentTimeMillis() - f.lastModified() > 7L * 86_400_000
    }

    companion object {
        /** Folders under a profile's own (`Profiles.dir`). */
        const val THUMBS = "thumbs"
        const val ICONS = "site_icons"

        /** Closed tabs kept in memory, and how many of them the session saves (docs/09 §11.1). */
        private const val MAX_CLOSED = 25
        private const val SAVED_CLOSED = 10
        private const val MAX_GROUP_TITLE = 60
    }
}

/** The page that opened a tab, and its tab's `runtimeId` for the blocking counter. */
class Opener(val url: String, val runtimeId: Int)
