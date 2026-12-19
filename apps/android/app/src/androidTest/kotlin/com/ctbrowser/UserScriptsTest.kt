package com.ctbrowser

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** My scripts on the device (docs/superpowers/specs/2026-12-19-five-features-design.md §5). */
@RunWith(AndroidJUnit4::class)
class UserScriptsTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
        clear()
    }

    @After
    fun noScriptsLeft() = clear()

    private fun clear() {
        val list = app.graph.core.call("scripts.list") as JSONArray
        for (i in 0 until list.length()) app.graph.core.call("scripts.delete", JSONObject().put("id", list.getJSONObject(i).getLong("id")))
    }

    private fun save(match: String, body: String, enabled: Boolean = true): Long {
        val source = "// ==UserScript==\n// @match $match\n// ==/UserScript==\n$body"
        val id = (app.graph.core.call("scripts.save", JSONObject().put("source", source)) as JSONObject).getLong("id")
        if (!enabled) app.graph.core.call("scripts.setEnabled", JSONObject().put("id", id).put("enabled", false))
        return id
    }

    private fun server() = FixtureServer { path ->
        when (path) {
            "/a", "/b" -> "text/html; charset=utf-8" to "<!doctype html><title>Page</title><p>x</p>".toByteArray()
            else -> null
        }
    }

    @Test
    fun aScriptRunsOnItsSiteAndNotOnOtherPaths(): Unit = server().use { server ->
        save("http://localhost/a*", "document.documentElement.dataset.us = 'a'")
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, server.base + "a", "Page")
            waitFor(s, "the script on /a") { a -> mark(a) == "a" }
            open(s, server.base + "b", "Page")
            SystemClock.sleep(1500)
            waitFor(s, "no script on /b") { a -> mark(a) == "none" }
        }
    }

    @Test
    fun aScriptRunsAfterALinkToAnotherOrigin(): Unit = FixtureServer { path ->
        if (path == "/a") "text/html; charset=utf-8" to "<!doctype html><title>Page</title>".toByteArray() else null
    }.use { server ->
        val port = android.net.Uri.parse(server.base).port
        save("http://127.0.0.1/*", "document.documentElement.dataset.us = 'linked'")
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, server.base + "a", "Page")
            s.onActivity { a ->
                a.graph.tabs.active!!.web!!.evaluateJavascript(
                    "var l=document.createElement('a');l.href='http://127.0.0.1:$port/a';l.textContent='go';document.body.appendChild(l);l.click()", null)
            }
            waitFor(s, "the linked page") { a -> a.graph.tabs.active!!.url == "http://127.0.0.1:$port/a" && !a.graph.tabs.active!!.loading }
            waitFor(s, "the script on the first page of the new origin") { a -> mark(a) == "linked" }
        }
    }

    /** Review finding 1: a new engine or a switch (HostScripts.reset) keeps the scripts for the next link. */
    @Test
    fun aScriptStillRunsOnALinkAfterTheFiltersChange(): Unit = FixtureServer { path ->
        if (path == "/a") "text/html; charset=utf-8" to "<!doctype html><title>Page</title>".toByteArray() else null
    }.use { server ->
        val port = android.net.Uri.parse(server.base).port
        save("http://127.0.0.1/*", "document.documentElement.dataset.us = 'kept'")
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, server.base + "a", "Page")
            s.onActivity { a -> a.myFiltersChanged() }
            link(s, "http://127.0.0.1:$port/a")
            waitFor(s, "the script after the reset") { a -> mark(a) == "kept" }
        }
    }

    /** A script saved while a page is open runs on the next link, before any reload. */
    @Test
    fun aNewScriptRunsOnTheNextLink(): Unit = FixtureServer { path ->
        if (path == "/a") "text/html; charset=utf-8" to "<!doctype html><title>Page</title>".toByteArray() else null
    }.use { server ->
        val port = android.net.Uri.parse(server.base).port
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, server.base + "a", "Page")
            save("http://127.0.0.1/*", "document.documentElement.dataset.us = 'new'")
            s.onActivity { a -> a.userScriptsChanged() }
            link(s, "http://127.0.0.1:$port/a")
            waitFor(s, "the new script") { a -> mark(a) == "new" }
        }
    }

    private fun link(s: ActivityScenario<BrowserActivity>, url: String) {
        s.onActivity { a ->
            a.graph.tabs.active!!.web!!.evaluateJavascript(
                "var l=document.createElement('a');l.href='$url';l.textContent='go';document.body.appendChild(l);l.click()", null)
        }
        waitFor(s, "the linked page") { a -> a.graph.tabs.active!!.url == url && !a.graph.tabs.active!!.loading }
    }

    @Test
    fun noScriptRunsInIncognitoOrWhenSwitchedOff(): Unit = server().use { server ->
        save("http://localhost/*", "document.documentElement.dataset.us = 'on'")
        save("http://localhost/*", "document.documentElement.dataset.off = '1'", enabled = false)
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, server.base + "a", "Page", incognito = true)
            SystemClock.sleep(1500)
            waitFor(s, "no script in incognito") { a -> mark(a) == "none" }
            open(s, server.base + "b", "Page")
            waitFor(s, "the script in a normal tab") { a -> mark(a) == "on" }
            waitFor(s, "no switched-off script") { a -> mark(a, "off") == "none" }
        }
    }

    @Test
    fun aBrokenScriptLeavesTheOthersRunning(): Unit = server().use { server ->
        save("http://localhost/*", "throw new Error('boom')")
        save("http://localhost/*", "this is not javascript (")
        save("http://localhost/*", "document.documentElement.dataset.us = 'after'")
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, server.base + "a", "Page")
            waitFor(s, "the third script") { a -> mark(a) == "after" }
        }
    }

    @Test
    fun theScreenSavesAScriptThatThenRuns(): Unit = server().use { server ->
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            s.onActivity { a -> a.openScreen("my_scripts") }
            waitFor(s, "the empty list") { a -> find(a.window.decorView) { it.tag == "no_scripts" } != null }
            s.onActivity { a -> find(a.window.decorView) { it.contentDescription == a.getString(R.string.add_script) }!!.performClick() }
            waitFor(s, "the editor") { a -> find(a.window.decorView) { it.tag == "script_text" } != null }
            s.onActivity { a ->
                (find(a.window.decorView) { it.tag == "script_text" } as EditText).setText("// no header\nalert(1)")
                find(a.window.decorView) { it.tag == "script_save" }!!.performClick()
            }
            waitFor(s, "the header asked for") { a -> shown(a, a.getString(R.string.script_needs_match)) }
            s.onActivity { a ->
                (find(a.window.decorView) { it.tag == "script_text" } as EditText).setText(
                    "// ==UserScript==\n// @name Mine\n// @match http://localhost/*\n// ==/UserScript==\ndocument.documentElement.dataset.us='ui'")
                find(a.window.decorView) { it.tag == "script_save" }!!.performClick()
            }
            waitFor(s, "the script listed") { a -> shown(a, "Mine") }
            s.onActivity { a -> a.navigator.popAll() }
            open(s, server.base + "a", "Page")
            waitFor(s, "the saved script on the page") { a -> mark(a) == "ui" }
        }
    }

    /** Undo after Delete brings back what was stored, switch included, not the unsaved edit. */
    @Test
    fun undoPutsBackTheStoredScriptWithItsSwitch() {
        save("http://localhost/*", "document.documentElement.dataset.us='kept'", enabled = false)
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            s.onActivity { a -> a.openScreen("my_scripts") }
            waitFor(s, "the script listed") { a -> shown(a, "http://localhost/*") }
            s.onActivity { a ->
                var row = find(a.window.decorView) { it is android.widget.TextView && it.text.toString() == "http://localhost/*" }!!
                while (!row.isClickable) row = row.parent as View
                row.performClick()
            }
            waitFor(s, "the editor") { a -> find(a.window.decorView) { it.tag == "script_text" } != null }
            s.onActivity { a ->
                (find(a.window.decorView) { it.tag == "script_text" } as EditText).setText("// unsaved edit")
                find(a.window.decorView) { it.tag == "script_delete" }!!.performClick()
            }
            waitFor(s, "the Undo") { a -> shown(a, a.getString(R.string.undo)) }
            assertEquals(0, (app.graph.core.call("scripts.list") as JSONArray).length())
            s.onActivity { a ->
                find(a.window.decorView) { it is android.widget.TextView && it.text.toString() == a.getString(R.string.undo) }!!.performClick()
            }
            // The core is not called on the UI thread, so this polls here rather than in onActivity.
            val deadline = SystemClock.uptimeMillis() + 20_000
            while ((app.graph.core.call("scripts.list") as JSONArray).length() != 1 && SystemClock.uptimeMillis() < deadline) SystemClock.sleep(150)
            val back = (app.graph.core.call("scripts.list") as JSONArray).getJSONObject(0)
            assertFalse("the switch stays off", back.getBoolean("enabled"))
            assertTrue("the stored text: ${back.getString("source")}", "'kept'" in back.getString("source"))
        }
    }

    private fun open(s: ActivityScenario<BrowserActivity>, url: String, title: String, incognito: Boolean = false) {
        s.onActivity { a -> a.openInNewTab(url, incognito = incognito) }
        waitFor(s, url) { a -> a.graph.tabs.active!!.let { it.url == url && !it.loading && it.title == title } }
    }

    @Volatile private var lastMark = ""

    /** `data-<key>` on the page's root, or "none"; [waitFor] polls, so the answer catches up. */
    private fun mark(a: BrowserActivity, key: String = "us"): String {
        a.graph.tabs.active!!.web!!.evaluateJavascript("document.documentElement.dataset.$key || 'none'") { lastMark = it.trim('"') }
        return lastMark
    }

    private fun shown(a: BrowserActivity, text: String) =
        find(a.window.decorView) { it is android.widget.TextView && it.isShown && it.text.toString() == text } != null

    private fun find(v: View, match: (View) -> Boolean): View? {
        if (v.isShown && match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), match)?.let { return it }
        return null
    }

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 20_000
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(150)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
