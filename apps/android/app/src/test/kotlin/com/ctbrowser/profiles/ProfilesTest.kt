package com.ctbrowser.profiles

import com.ctbrowser.FakeCore
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class ProfilesTest {
    @get:Rule val dir = TemporaryFolder()
    private val fake = FakeCore()
    private val work = "0f8fad5b-d9cb-469f-a165-70867728950e"
    private var answer = list("main", row("main", "", 0, 3), row(work, "Work", 2, 1))

    private fun row(id: String, name: String, color: Int, tabs: Int) =
        JSONObject().put("id", id).put("name", name).put("color", color).put("tabs", tabs)

    private fun list(active: String, vararg rows: JSONObject) =
        JSONObject().put("active", active).put("max", 5).put("profiles", JSONArray(rows.toList()))

    private fun profiles(first: JSONObject = answer, web: Boolean = true): Profiles {
        fake.on("profiles.list") { answer }
        return Profiles(fake.core, dir.root, first) { web }
    }

    @Test
    fun readsTheList() {
        val p = profiles()
        assertEquals("main", p.active.id)
        assertTrue(p.active.main)
        assertEquals(listOf("main", work), p.all.map { it.id })
        assertEquals(2, p.all[1].color)
        assertEquals(1, p.all[1].tabs)
        assertFalse(p.full)
    }

    @Test
    fun withoutAListThereIsOnlyMain() {
        val p = profiles(JSONObject())
        assertEquals("main", p.active.id)
        assertEquals(1, p.all.size)
    }

    @Test
    fun mainKeepsTodaysFolderAndWebView() {
        val p = profiles()
        assertEquals(dir.root, p.dir("main"))
        assertEquals(File(dir.root, "profiles/$work"), p.dir(work))
        assertNull("the default WebView profile", Profiles.webName("main"))
        assertEquals("ct_p_$work", Profiles.webName(work))
    }

    @Test
    fun mainWithoutANameShowsTheTranslatedOne() {
        val p = profiles()
        assertEquals("Utama", p.all[0].label("Utama"))
        assertEquals("Work", p.all[1].label("Utama"))
        assertEquals("U", p.all[0].letter("Utama"))
        assertEquals("an emoji is one letter", "\uD83D\uDC69", Profile("x", "\uD83D\uDC69 home", 0, 0).letter("Utama"))
    }

    @Test
    fun onlyOurWebViewProfilesWithoutARowAreOrphans() {
        val names = listOf("Default", "ct_incognito", "ct_p_$work", "ct_p_gone")
        assertEquals(listOf("ct_p_gone"), Profiles.orphans(names, profiles().all))
    }

    @Test
    fun aChangeReadsTheListAgain() {
        val p = profiles()
        fake.on("profiles.create") { a ->
            answer = list("main", row("main", "", 0, 3), row(work, "Work", 2, 1), row(a.getString("id"), a.getString("name"), a.getInt("color"), 0))
            row(a.getString("id"), a.getString("name"), a.getInt("color"), 0)
        }
        var made: Profile? = null
        p.create("Shop", 4) { made = it.getOrThrow() }
        assertEquals("Shop", made!!.name)
        assertTrue("a lower-case UUID", Regex("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}").matches(made!!.id))
        assertEquals(3, p.all.size)
    }

    @Test
    fun aRefusedChangeKeepsTheList() {
        val p = profiles()
        fake.on("profiles.create") { error("too many profiles") }
        var failed = false
        p.create("Shop", 4) { failed = it.isFailure }
        assertTrue(failed)
        assertEquals(2, p.all.size)
    }

    @Test
    fun withoutWebViewProfilesNothingIsOffered() {
        assertFalse(profiles(web = false).supported)
        assertTrue(profiles().supported)
    }

    @Test
    fun theFirstFreeColourIsSuggested() {
        assertEquals("0 and 2 are taken", 1, profiles().freeColor())
    }

    @Test
    fun aSwitchSavesTheOldSessionFirst() {
        val p = profiles()
        fake.on("profiles.switch") { a -> answer = list(a.getString("id"), row("main", "", 0, 3), row(work, "Work", 2, 1)); null }
        var done = false
        p.switch(work, JSONObject().put("tabs", JSONArray())) { done = it.isSuccess }
        assertTrue(done)
        assertEquals(listOf("settings.saveSession", "profiles.switch", "profiles.list"), fake.calls.map { it.first })
        assertEquals("the tabs of the profile that is left", "main", fake.calls[0].second.getString("profile"))
        assertEquals(work, p.active.id)
    }

    @Test
    fun aSessionThatCannotBeSavedStopsTheSwitch() {
        val p = profiles()
        fake.on("settings.saveSession") { error("disk full") }
        var failed = false
        p.switch(work, JSONObject()) { failed = it.isFailure }
        assertTrue(failed)
        assertTrue("the tabs would be lost", fake.called("profiles.switch").isEmpty())
        assertEquals("main", p.active.id)
    }

    @Test
    fun onlyTheFirstVisitOfARunFollowsReopenTabs() {
        val p = profiles()
        assertFalse("the app started in Main", p.firstOpen("main"))
        assertTrue(p.firstOpen(work))
        assertFalse(p.firstOpen(work))
    }
}
