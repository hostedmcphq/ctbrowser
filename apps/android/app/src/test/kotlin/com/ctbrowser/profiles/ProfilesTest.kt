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
        fun letter(name: String) = Profile("x", name, 0, 0).letter("Utama")
        assertEquals("an emoji is one letter", "\uD83D\uDC69", letter("\uD83D\uDC69 home"))
        assertEquals("a flag is two code points", "\uD83C\uDDEE\uD83C\uDDE9", letter("\uD83C\uDDEE\uD83C\uDDE9 Indonesia"))
        assertEquals("a skin tone stays", "\uD83D\uDC4D\uD83C\uDFFD", letter("\uD83D\uDC4D\uD83C\uDFFD ok"))
        assertEquals("an accent of its own stays", "E\u0301", letter("e\u0301cole"))
    }

    @Test
    fun onlyOurWebViewProfilesWithoutARowAreOrphans() {
        val names = listOf("Default", "ct_incognito", "ct_p_$work", "ct_p_gone")
        assertEquals(listOf("ct_p_gone"), profiles().orphans(names))
    }

    /** The core did not open at this start: its rows are unknown, not gone. */
    @Test
    fun withoutAListNoWebViewProfileIsAnOrphan() {
        val p = profiles(JSONObject())
        assertEquals("the logins of every profile would go", emptyList<String>(), p.orphans(listOf("Default", "ct_p_$work")))
        p.refresh {}
        assertEquals("a list that came later counts", listOf("ct_p_gone"), p.orphans(listOf("ct_p_$work", "ct_p_gone")))
    }

    /** A run that was killed leaves the incognito profile behind. */
    @Test
    fun orphansAndTheIncognitoProfileAreNoLongerNeeded() {
        val names = listOf("Default", "ct_incognito", "ct_p_$work", "ct_p_gone")
        assertEquals(listOf("ct_p_gone", "ct_incognito"), profiles().unneeded(names))
        assertEquals("the rows are unknown", listOf("ct_incognito"), profiles(JSONObject()).unneeded(names))
    }

    /** WebView lists a new profile only seconds after its first use; a run killed before that left our mark. */
    @Test
    fun aProfileThatWebViewForgotIsKnownByItsMark() {
        for (name in listOf("ct_incognito", "ct_p_$work", "ct_p_gone")) File(dir.root, "used.$name").createNewFile()
        val known = profiles().known(listOf("Default", "ct_p_$work"))
        assertEquals(setOf("Default", "ct_p_$work", "ct_incognito", "ct_p_gone"), known.toSet())
        assertEquals("each once", 4, known.size)
        assertEquals(listOf("ct_p_gone", "ct_incognito"), profiles().unneeded(known).sortedDescending())
    }

    /** WebView's updates were uninstalled: asking it for a profile throws. */
    @Test
    fun withoutWebViewProfilesOnlyMainIsCleared() {
        assertEquals(listOf("main"), profiles(web = false).reachable(listOf("main", work)))
        assertEquals(listOf("main", work), profiles().reachable(listOf("main", work)))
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
        fake.on("settings.loadSession") { JSONObject().put("tabs", JSONArray()) }
        var session: JSONObject? = null
        p.switch(work, JSONObject().put("tabs", JSONArray())) { session = it.getOrThrow() }
        assertEquals("the new profile's tabs come with the change", true, session?.has("tabs"))
        assertEquals(listOf("settings.saveSession", "profiles.switch", "settings.loadSession", "profiles.list"), fake.calls.map { it.first })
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
    fun aSessionThatCannotBeReadStopsTheSwitch() {
        val p = profiles()
        fake.on("profiles.switch") { a -> answer = list(a.getString("id"), row("main", "", 0, 3), row(work, "Work", 2, 1)); null }
        fake.on("settings.loadSession") { error("disk error") }
        var failed = false
        p.switch(work, JSONObject()) { failed = it.isFailure }
        assertTrue("an empty list would be saved over its tabs", failed)
        assertEquals("main", p.active.id)
    }

    /** Five profiles on a window 320 dp wide: each cell is 56 dp, narrower than a full ring. */
    @Test
    fun ringsStayApartInANarrowLine() {
        assertEquals(52, ringSize(cell = 56, full = 64, gap = 4))
        assertEquals("room enough", 64, ringSize(cell = 68, full = 64, gap = 4))
        assertEquals(64, ringSize(cell = 80, full = 64, gap = 4))
    }

    @Test
    fun onlyTheFirstVisitOfARunFollowsReopenTabs() {
        val p = profiles()
        assertFalse("the app started in Main", p.firstOpen("main"))
        assertTrue(p.firstOpen(work))
        assertFalse(p.firstOpen(work))
    }
}
