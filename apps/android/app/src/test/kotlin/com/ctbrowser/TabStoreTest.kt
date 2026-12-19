package com.ctbrowser

import com.ctbrowser.tabs.Liveness
import com.ctbrowser.tabs.Tab
import com.ctbrowser.tabs.TabStore
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class TabStoreTest {
    @get:Rule val dir = TemporaryFolder()
    private val fake = FakeCore()
    private val created = mutableListOf<String>()
    private var incognitoEnded = 0

    private fun store() = TabStore(fake.core, totalRamMb = 8192, maxLiveTabs = 0, dataDir = dir.root).apply {
        host = object : TabStore.Host {
            // As the browser does: the WebView loads `pending` and keeps it from loading twice.
            override fun createWebView(tab: Tab) { created += tab.url ?: "ntp"; tab.pending = null }
            override fun destroyWebView(tab: Tab) {}
            override fun incognitoEnded() { incognitoEnded++ }
        }
    }

    @Test
    fun opensAfterTheActiveTab() {
        val s = store()
        val a = s.open("https://a.example/")
        val b = s.open("https://b.example/")
        s.activate(a.id)
        val c = s.open("https://c.example/", background = true)
        assertEquals(listOf(a, c, b), s.tabs)
        assertEquals("a background tab does not take over", a.id, s.activeId)
        assertEquals(Liveness.FROZEN, c.liveness)
        assertEquals(listOf("https://a.example/", "https://b.example/"), created)
    }

    @Test
    fun undoPutsTheClosedTabBackInPlaceWithoutANewVisit() {
        val s = store()
        val a = s.open("https://a.example/")
        val b = s.open("https://b.example/")
        b.title = "B page"
        s.open("https://c.example/")
        s.close(b.id)
        assertEquals("https://b.example/", s.closed.first().url)
        assertEquals("B page", s.closed.first().title)

        assertTrue(s.undoClose(b.id))
        assertEquals(listOf(a.id, b.id), s.tabs.take(2).map { it.id })
        assertEquals("B page", b.title)
        assertTrue("its page loads again without a history visit", b.restoring)
        assertEquals("https://b.example/", b.pending)
        assertTrue("it leaves the recent list again", s.closed.isEmpty())
        assertFalse("only once", s.undoClose(b.id))
    }

    @Test
    fun closingTheLastTabLeavesANewTabThatUndoReplaces() {
        val s = store()
        val a = s.open("https://a.example/")
        s.close(a.id)
        assertEquals(1, s.tabs.size)
        assertTrue(s.active!!.isNewTab)

        assertTrue(s.undoClose(a.id))
        assertEquals(listOf(a.id), s.tabs.map { it.id })
        assertEquals(a.id, s.activeId)
    }

    @Test
    fun selectedTabsCloseTogetherAndOneUndoBringsThemAllBack() {
        val s = store()
        val a = s.open("https://a.example/")
        val b = s.openInGroup("https://b.example/", a)
        val c = s.open("https://c.example/")
        val group = a.groupId!!
        val before = s.tabs.map { it.id to it.groupId }
        s.closeTabs(listOf(c.id, a.id, b.id))
        assertEquals("the last tab leaves a new tab page", 1, s.tabs.size)
        assertTrue(s.active!!.isNewTab)
        assertTrue("its group went with its tabs", s.groups.isEmpty())
        assertEquals(listOf(b.id, a.id, c.id), s.closed.take(3).map { it.id })

        assertTrue("any of them undoes the whole close", s.undoClose(a.id))
        assertEquals("each in its place, the group back", before, s.tabs.map { it.id to it.groupId })
        assertEquals(listOf(group), s.groups.map { it.id })
        assertTrue(s.closed.isEmpty())
        assertFalse("only once", s.undoClose(c.id))
    }

    @Test
    fun closingAnActiveChildReturnsToItsOpener() {
        val s = store()
        val a = s.open("https://a.example/")
        s.open("https://b.example/")
        val child = s.open("https://c.example/", parentId = a.id)
        s.close(child.id)
        assertEquals(a.id, s.activeId)
    }

    @Test
    fun incognitoTabsStayOutOfRecentAndTheSession() {
        val s = store()
        s.open("https://a.example/")
        val secret = s.open("https://secret.example/", incognito = true)
        assertTrue(s.incognitoLeftOver)
        s.saveSession()
        val saved = fake.called("settings.saveSession").single().getJSONObject("session").getJSONArray("tabs")
        assertEquals(1, saved.length())
        assertEquals("https://a.example/", saved.getJSONObject(0).getString("url"))

        s.close(secret.id)
        assertTrue(s.closed.isEmpty())
        assertEquals("the last incognito tab clears its data", 1, incognitoEnded)
        assertFalse(s.incognitoLeftOver)
    }

    @Test
    fun savesOnlyWhenSomethingChangedAndAfterADelay() {
        val s = store()
        s.open("https://a.example/")
        assertTrue("waits, so a burst of changes is one write", fake.called("settings.saveSession").isEmpty())
        fake.executor.runDelayed()
        assertEquals(1, fake.called("settings.saveSession").size)
        s.saveSession()
        assertEquals("nothing new", 1, fake.called("settings.saveSession").size)
    }

    /** The system restarted the app for a link: the link's tab opens before the saved tabs are back. */
    @Test
    fun aTabOpenedWhileTheSessionLoadsStaysInFront() {
        lateinit var s: TabStore
        lateinit var link: Tab
        fake.on("settings.loadSession") {
            link = s.open("https://link.example/")
            JSONObject().put("groups", JSONArray()).put("tabs", JSONArray()
                .put(JSONObject().put("tab_id", "t1").put("position", 0).put("url", "https://a.example/").put("title", "A").put("is_active", true)))
        }
        s = store()
        s.restore(reopen = true) {}
        assertEquals("the saved tabs come back before it", listOf("t1", link.id), s.tabs.map { it.id })
        assertEquals(link.id, s.activeId)
        assertEquals("only the link's tab gets a WebView", listOf("https://link.example/"), created)
    }

    @Test
    fun aTabOpenedWhileAnEmptySessionLoadsIsTheOnlyTab() {
        lateinit var s: TabStore
        lateinit var link: Tab
        fake.on("settings.loadSession") {
            link = s.open("https://link.example/")
            JSONObject().put("groups", JSONArray()).put("tabs", JSONArray())
        }
        s = store()
        s.restore(reopen = true) {}
        assertEquals("no new tab page beside it", listOf(link.id), s.tabs.map { it.id })
        assertEquals(link.id, s.activeId)
    }

    @Test
    fun restoreBringsTabsBackFrozenExceptTheActiveOne() {
        fake.on("settings.loadSession") {
            JSONObject().put("groups", JSONArray()).put("tabs", JSONArray()
                .put(JSONObject().put("tab_id", "t2").put("position", 1).put("url", "https://b.example/").put("title", "B").put("scroll_y", 40).put("is_active", true))
                .put(JSONObject().put("tab_id", "t1").put("position", 0).put("url", "https://a.example/").put("title", "A").put("scroll_y", 0).put("is_active", false))
                .put(JSONObject().put("tab_id", "c1").put("position", 0).put("url", "https://old.example/").put("title", "Old").put("closed_at", 100))
                .put(JSONObject().put("tab_id", "c2").put("position", 1).put("url", "https://older.example/").put("title", "Older").put("closed_at", 50)))
        }
        val s = store()
        var done = false
        s.restore(reopen = true) { done = true }
        assertTrue(done)
        assertEquals(listOf("t1", "t2"), s.tabs.map { it.id })
        assertEquals("t2", s.activeId)
        val (a, b) = s.tabs
        assertEquals(Liveness.FROZEN, a.liveness)
        assertEquals(Liveness.LIVE, b.liveness)
        assertTrue("restored pages are not new visits", a.restoring && b.restoring)
        assertEquals(40, b.scrollY)
        assertEquals("only the active tab gets a WebView", listOf("https://b.example/"), created)
        assertEquals("closed tabs come back to Recent tabs, not as tabs", listOf("c1", "c2"), s.closed.map { it.id })
    }

    @Test
    fun theTenNewestClosedTabsAreSavedWithTheSession() {
        val s = store()
        s.open("https://keep.example/")
        val opened = (0 until 12).map { s.open("https://t$it.example/") }
        opened.forEach { s.close(it.id) }
        s.saveSession()
        val rows = fake.called("settings.saveSession").single().getJSONObject("session").getJSONArray("tabs")
        val all = (0 until rows.length()).map { rows.getJSONObject(it) }
        assertEquals(listOf("https://keep.example/"), all.filter { !it.has("closed_at") }.map { it.getString("url") })
        val closedRows = all.filter { it.has("closed_at") }
        assertEquals(10, closedRows.size)
        assertEquals("newest first", "https://t11.example/", closedRows.first().getString("url"))

        s.forgetClosed("https://t11.example/")
        assertEquals("a reopened tab leaves the list", "https://t10.example/", s.closed.first().url)
    }

    @Test
    fun openInGroupMakesAGroupAndKeepsItsTabsTogether() {
        val s = store()
        val a = s.open("https://a.example/")
        val b = s.open("https://b.example/")
        s.activate(a.id)
        val x = s.openInGroup("https://x.example/", a)
        val g = s.group(a.groupId)!!
        assertEquals("the opener joins the group made for it", g.id, x.groupId)
        assertEquals(listOf(a, x, b), s.tabs)
        assertEquals("the new tab waits behind", a.id, s.activeId)
        assertEquals(Liveness.FROZEN, x.liveness)

        val y = s.openInGroup("https://y.example/", x)
        assertEquals("after the group's last tab", listOf(a, x, y, b), s.tabs)
        assertEquals(1, s.groups.size)

        val other = s.newGroup(b)
        assertTrue("a new group takes a colour no other group has", other.color != g.color)
        s.addToGroup(b, g.id)
        assertEquals(listOf(a, x, y, b), s.tabs)
        assertEquals("a group whose last tab left goes too", listOf(g.id), s.groups.map { it.id })

        s.removeFromGroup(x)
        assertNull(x.groupId)
        assertEquals("a tab that leaves stands right after the group", listOf(a, y, b, x), s.tabs)
    }

    @Test
    fun ungroupKeepsTheTabsAndCloseGroupSendsThemToRecent() {
        val s = store()
        val a = s.open("https://a.example/")
        val b = s.openInGroup("https://b.example/", a)
        val id = a.groupId!!
        s.updateGroup(id, title = "  ${"r".repeat(80)}  ", color = 42)
        assertEquals("trimmed and capped", 60, s.group(id)!!.title.length)
        assertEquals("a colour outside the six is the last one", 5, s.group(id)!!.color)

        s.ungroup(id)
        assertTrue(s.groups.isEmpty())
        assertEquals(listOf(a, b), s.tabs)
        assertTrue(s.tabs.all { it.groupId == null })

        val c = s.openInGroup("https://c.example/", a)
        val keep = s.open("https://keep.example/", background = true)
        s.closeGroup(a.groupId!!)
        assertEquals(listOf(keep.id, b.id), s.tabs.map { it.id })
        assertTrue(s.groups.isEmpty())
        assertEquals(setOf(a.id, c.id), s.closed.take(2).map { it.id }.toSet())
    }

    @Test
    fun groupsAreSavedAndComeBackWithTheirTabs() {
        val s = store()
        val a = s.open("https://a.example/")
        s.openInGroup("https://b.example/", a)
        s.updateGroup(a.groupId!!, title = "Research", color = 1)
        s.saveSession()
        val session = fake.called("settings.saveSession").single().getJSONObject("session")
        val g = session.getJSONArray("groups").getJSONObject(0)
        assertEquals("Research", g.getString("title"))
        assertEquals(1, g.getInt("color"))
        val rows = session.getJSONArray("tabs")
        assertEquals(listOf(a.groupId, a.groupId), (0 until rows.length()).map { rows.getJSONObject(it).getString("group_id") })

        val back = FakeCore()
        back.on("settings.loadSession") {
            JSONObject().put("groups", JSONArray().put(JSONObject().put("group_id", "g1").put("title", "Research").put("color", 9).put("collapsed", false)))
                .put("tabs", JSONArray()
                    .put(JSONObject().put("tab_id", "t1").put("position", 0).put("url", "https://a.example/").put("group_id", "g1").put("is_active", true))
                    .put(JSONObject().put("tab_id", "t2").put("position", 1).put("url", "https://b.example/").put("group_id", "gone")))
        }
        val r = TabStore(back.core, totalRamMb = 8192, maxLiveTabs = 0, dataDir = dir.newFolder()).apply {
            host = object : TabStore.Host {
                override fun createWebView(tab: Tab) { tab.pending = null }
                override fun destroyWebView(tab: Tab) {}
                override fun incognitoEnded() {}
            }
        }
        r.restore(reopen = true) {}
        assertEquals("Research", r.group("g1")!!.title)
        assertEquals("a saved colour outside the six is clamped", 5, r.group("g1")!!.color)
        assertEquals("g1", r.get("t1")!!.groupId)
        assertNull("a tab whose group was not saved stands alone", r.get("t2")!!.groupId)
    }

    @Test
    fun noSessionOrOffGivesOneNewTab() {
        val s = store()
        s.restore(reopen = false) {}
        assertEquals(1, s.tabs.size)
        assertNull(s.active!!.url)
        assertEquals("only the closed tabs are read", 1, fake.called("settings.loadSession").size)
    }

    /** A normal restart: the app was left on a new tab page, or on an incognito tab. */
    @Test
    fun withoutASavedTabInFrontTheOneUsedLastIsMarked() {
        for (incognito in listOf(false, true)) {
            fake.calls.clear()
            val s = store()
            val a = s.open("https://a.example/")
            val b = s.open("https://b.example/")
            val c = s.open("https://c.example/")
            s.open("https://behind.example/", background = true)
            a.lastActiveAt = 10; b.lastActiveAt = 30; c.lastActiveAt = 20
            s.open(if (incognito) "https://secret.example/" else null, incognito = incognito)
            s.saveSession()
            val rows = fake.called("settings.saveSession").single().getJSONObject("session").getJSONArray("tabs")
            val front = (0 until rows.length()).map { rows.getJSONObject(it) }.filter { it.getBoolean("is_active") }
            assertEquals("incognito $incognito", listOf("https://b.example/"), front.map { it.getString("url") })
        }
    }

    /** Home pressed while the saved tabs still load: the list is empty or holds only a link's tab. */
    @Test
    fun nothingIsSavedWhileTheSessionLoads() {
        fake.on("settings.loadSession") { session("https://a.example/", "https://b.example/") }
        for (link in listOf(null, "https://link.example/")) {
            val s = store()
            fake.executor.hold = true
            s.restore(reopen = true) {}
            link?.let { s.open(it) }
            s.changed()
            s.saveSession()
            assertTrue("the saved tabs would be lost", fake.called("settings.saveSession").isEmpty())
            fake.executor.runHeld()
            s.changed()
            s.saveSession()
            assertEquals(if (link == null) 2 else 3, fake.called("settings.saveSession").single().getJSONObject("session").getJSONArray("tabs").length())
            fake.calls.clear()
        }
    }

    // ---------- profiles (docs/superpowers/specs/2026-12-19-profiles-design.md) ----------

    private fun session(vararg urls: String) = JSONObject().put("groups", JSONArray()).put("tabs", JSONArray(
        urls.mapIndexed { i, u -> JSONObject().put("tab_id", "t$i").put("position", i).put("url", u).put("is_active", i == 0) }))

    @Test
    fun aSessionIsSavedForItsProfile() {
        val s = store()
        s.open("https://a.example/")
        s.saveSession()
        assertEquals("main", fake.called("settings.saveSession").single().getString("profile"))
    }

    @Test
    fun leavingAProfileHandsOverItsSessionAndSavesNothingLater() {
        val s = store()
        s.open("https://a.example/")
        s.open("https://secret.example/", incognito = true)
        val left = s.leaveProfile()
        assertEquals("https://a.example/", left.getJSONArray("tabs").getJSONObject(0).getString("url"))
        assertEquals("incognito tabs never reach a session", 1, left.getJSONArray("tabs").length())
        assertEquals("they close with the profile", 1, incognitoEnded)

        s.enterProfile("b", dir.newFolder("b"), session("https://shop.example/"), reopen = true) {}
        val before = fake.called("settings.saveSession").size
        fake.executor.runDelayed()
        assertTrue("the old tabs are not written to the new profile",
            fake.called("settings.saveSession").drop(before).all { it.getString("profile") == "b" &&
                it.getJSONObject("session").getJSONArray("tabs").getJSONObject(0).getString("url") == "https://shop.example/" })
    }

    /** `onStop` in the middle of a change of profile, with the threads busy. */
    @Test
    fun aHomePressDuringAChangeWritesNoHalfSession() {
        val s = store()
        s.open("https://a.example/")
        s.leaveProfile()
        s.changed()
        s.saveSession()
        assertTrue("the change itself saves the tabs that are left", fake.called("settings.saveSession").isEmpty())

        fake.executor.hold = true // favicons load on the same threads
        var done = false
        s.enterProfile("b", dir.newFolder("b"), session("https://shop.example/"), reopen = true) { done = true }
        assertTrue("the tabs do not wait for those threads", done)
        s.changed()
        s.saveSession()
        val saved = fake.called("settings.saveSession").single()
        assertEquals("b", saved.getString("profile"))
        assertEquals("its tabs, not an empty list", 1, saved.getJSONObject("session").getJSONArray("tabs").length())
    }

    @Test
    fun aRefusedChangeSavesAgain() {
        val s = store()
        s.open("https://a.example/")
        s.leaveProfile()
        s.stay()
        s.saveSession()
        assertEquals("main", fake.called("settings.saveSession").single().getString("profile"))
    }

    @Test
    fun enteringAProfileBringsItsOwnTabsAndFolders() {
        val s = store()
        val a = s.open("https://a.example/")
        s.open("https://gone.example/").also { s.close(it.id) }
        val thumb = java.io.File(s.thumbsDir, "${a.id}.jpg").apply { parentFile!!.mkdirs(); writeText("x") }
        s.leaveProfile()
        val home = dir.newFolder("b")
        var done = false
        s.enterProfile("b", home, session("https://shop.example/"), reopen = true) { done = true }
        assertTrue(done)
        assertEquals(listOf("https://shop.example/"), s.tabs.map { it.url })
        assertEquals("t0", s.activeId)
        assertTrue("recently closed tabs belong to the other profile", s.closed.isEmpty())
        assertEquals(java.io.File(home, "thumbs"), s.thumbsDir)
        assertEquals(java.io.File(home, "site_icons"), s.iconDir)
        assertTrue("the other profile keeps its thumbnails", thumb.exists())
    }

    @Test
    fun enteringWithoutReopenGivesOneNewTab() {
        val s = store()
        s.open("https://a.example/")
        s.leaveProfile()
        val saved = session("https://shop.example/")
        saved.getJSONArray("tabs").put(JSONObject().put("tab_id", "c1").put("position", 0).put("url", "https://old.example/").put("title", "Old").put("closed_at", 100))
        s.enterProfile("b", dir.newFolder("b"), saved, reopen = false) {}
        assertEquals(1, s.tabs.size)
        assertTrue(s.active!!.isNewTab)
        assertEquals("the recently closed list still comes back", listOf("c1"), s.closed.map { it.id })
    }

    @Test
    fun aRefusedChangeGoesOnWithTheSameTabs() {
        val s = store()
        val a = s.open("https://a.example/")
        val b = s.open("https://b.example/")
        s.leaveProfile()
        created.clear()
        s.stay()
        assertEquals(listOf(a.id, b.id), s.tabs.map { it.id })
        assertEquals(b.id, s.activeId)
        assertEquals("the page in view comes back", listOf("https://b.example/"), created)
    }
}
