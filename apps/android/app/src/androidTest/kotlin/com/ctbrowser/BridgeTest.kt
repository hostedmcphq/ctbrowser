package com.ctbrowser

import androidx.test.ext.junit.runners.AndroidJUnit4
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.Core
import com.ctbrowser.core.CoreException
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The JNI bridge inside the real app process (ADR-25, docs/03 §10.2). [CtApp] has already run
 * `initCore`, so these call the same `libct_core.so` the browser uses.
 */
@RunWith(AndroidJUnit4::class)
class BridgeTest {
    @Test
    fun dispatcherAnswersOkAndErr() {
        val settings = Core.unwrap(CtCore.call("settings.getSettings", "{}")) as JSONObject
        assertTrue(settings.has("search_engine"))

        try {
            Core.unwrap(CtCore.call("nope.missing", "{}"))
            fail("unknown method must fail")
        } catch (e: CoreException) {
            assertTrue(e.message.orEmpty().contains("nope.missing"))
        }
    }

    @Test
    fun typedOmniboxCallsReturnJson() {
        val url = JSONObject(CtCore.classifyInput("example.com"))
        assertEquals("https://example.com/", url.getJSONObject("Url").getString("url"))

        // The engine is whatever this install has: set the default for the check, then put it back.
        val saved = Core.unwrap(CtCore.call("settings.getSettings", "{}")) as JSONObject
        val engine = saved.getString("search_engine")
        Core.unwrap(CtCore.call("settings.saveSettings", JSONObject().put("settings", saved.put("search_engine", "duckduckgo")).toString()))
        try {
            val search = JSONObject(CtCore.classifyInput("ad blocking browser"))
            assertTrue(search.getJSONObject("Search").getString("url").startsWith("https://duckduckgo.com/"))
        } finally {
            Core.unwrap(CtCore.call("settings.saveSettings", JSONObject().put("settings", saved.put("search_engine", engine)).toString()))
        }

        val display = JSONObject(CtCore.displayUrl("https://news.example.co.uk/a?b=1"))
        assertEquals("example.co.uk", display.getString("domain"))
        assertEquals("news.", display.getString("sub"))
        assertTrue(display.getBoolean("secure"))
    }

    @Test
    fun fixtureListBlocksItsRuleAndAllowsTheRest() {
        val list = Core.unwrap(
            CtCore.call("filters.addCustomList", JSONObject().put("url", FIXTURE_URL).toString()),
        ) as JSONObject
        val id = list.getString("id")
        val outcome = JSONObject(CtCore.applyList(id, 200, FIXTURE.toByteArray(), null, null))
        assertNotNull(outcome.optJSONObject("ok")?.optJSONObject("Updated"))
        Core.unwrap(CtCore.call("filters.rebuildEngine", "{}"))

        val page = "https://news.example.org/story"
        assertNotNull(CtCore.check("https://ads.bi-fixture.test/banner.js", page, false, "*/*", 7))
        assertNull(CtCore.check("https://cdn.example.org/app.js", page, false, "*/*", 7))
        // Main-frame navigations are never blocked by network rules.
        assertNull(CtCore.check("https://example.org/", "", true, "text/html", 7))
        assertEquals(1L, CtCore.tabStats(7) ushr 32)

        CtCore.resetTab(7)
        assertEquals(0L, CtCore.tabStats(7) ushr 32)
    }

    @Test
    fun siteSwitchIsReadBack() {
        assertTrue(CtCore.isSiteEnabled("https://example.net/"))
        assertFalse(CtCore.isBookmarked("https://bi-fixture.test/never-saved"))
    }

    private companion object {
        const val FIXTURE_URL = "https://bi-fixture.test/list.txt"
        val FIXTURE = """
            [Adblock Plus 2.0]
            ! Title: CT bridge fixture
            ||ads.bi-fixture.test^
        """.trimIndent()
    }
}
