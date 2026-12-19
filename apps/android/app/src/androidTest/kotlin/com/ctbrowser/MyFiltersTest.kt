package com.ctbrowser

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** My filters on the device (docs/decisions/2026-12-07-setelan-via.md §5.1): the picker and the editor. */
@RunWith(AndroidJUnit4::class)
class MyFiltersTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
        mine("")
    }

    @After
    fun noRulesLeft() = mine("")

    private fun mine(text: String) {
        app.graph.core.call("adblock.setMyFilters", JSONObject().put("text", text))
    }

    private fun stored() = (app.graph.core.call("adblock.myFilters") as JSONObject).optString("text")

    private fun server() = FixtureServer { path ->
        if (path == "/page") "text/html; charset=utf-8" to
            "<!doctype html><title>Fixture</title><div class=promo style='height:80px'>Promo</div><p>Text</p>".toByteArray() else null
    }

    @Test
    fun aPickedElementIsBlockedAndUndoTakesTheRuleBack() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                val url = server.base + "page"
                s.onActivity { a -> a.openInNewTab(url, incognito = false) }
                waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == url && !it.loading && it.title == "Fixture" } }
                s.onActivity { a -> a.picker.start(a.graph.tabs.active!!) }
                waitFor(s, "the panel asking for a tap") { a -> shown(a, a.getString(R.string.tap_the_part_to_block)) }
                // A tap on the promo, as the page sees it.
                s.onActivity { a ->
                    a.graph.tabs.active!!.web!!.evaluateJavascript(
                        "var r=document.querySelector('.promo').getBoundingClientRect();" +
                            "window.dispatchEvent(new MouseEvent('click',{clientX:r.left+5,clientY:r.top+5,bubbles:true,cancelable:true}))", null)
                }
                waitFor(s, "the selector in the panel") { a -> shown(a, "div.promo") }
                s.onActivity { a -> find(a.window.decorView) { it.tag == "picker_block" }!!.performClick() }
                val rule = android.net.Uri.parse(url).host + "##div.promo"
                waitOff("the rule stored") { stored() == rule }
                waitFor(s, "the promo hidden at once") { a -> display(a) == "none" }
                s.onActivity { a -> click(shownView(a, a.getString(R.string.undo))!!) }
                waitOff("the rule gone") { stored() == "" }
                waitFor(s, "the promo back") { a -> display(a) != "none" }
            }
        }
    }

    @Test
    fun theEditorKeepsALineThatIsNotARuleAndSaysWhichOne() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            s.onActivity { a -> a.openScreen("my_filters") }
            waitFor(s, "the editor") { a -> find(a.window.decorView) { it.tag == "my_filters_text" } != null }
            s.onActivity { a ->
                (find(a.window.decorView) { it.tag == "my_filters_text" } as EditText).setText("||mine.example^\n||bad.example^\$nonsense-option")
                find(a.window.decorView) { it.tag == "my_filters_save" }!!.performClick()
            }
            waitFor(s, "line 2 reported") { a -> shown(a, a.getString(R.string.line_x_not_a_rule, "2", "||bad.example^\$nonsense-option")) }
            assertEquals("||mine.example^\n||bad.example^\$nonsense-option", stored())
            s.onActivity { a -> assertTrue(shown(a, a.getString(R.string.rules_x, "1"))) }
        }
    }

    /** A procedural rule (`:has-text`) hides only the element whose text matches. */
    @Test
    fun aProceduralRuleHidesOnlyTheMatchingElement() {
        FixtureServer { path ->
            if (path == "/proc") "text/html; charset=utf-8" to
                "<!doctype html><title>Proc</title><div class=sp>Sponsored</div><div class=news>News</div>".toByteArray() else null
        }.use { server ->
            val url = server.base + "proc"
            mine(android.net.Uri.parse(url).host + "##div:has-text(Sponsored)")
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                s.onActivity { a -> a.openInNewTab(url, incognito = false) }
                waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == url && !it.loading && it.title == "Proc" } }
                waitFor(s, "the sponsored box hidden") { a -> display(a, ".sp") == "none" }
                waitFor(s, "the news box shown") { a -> display(a, ".news") == "block" }
            }
        }
    }

    /** Review findings 2 and 3: a link to another origin (the fallback script) and :has around :has-text. */
    @Test
    fun aProceduralRuleHidesOnAPageReachedByALink() {
        FixtureServer { path ->
            if (path == "/proc") "text/html; charset=utf-8" to
                "<!doctype html><title>Proc</title><div class=sp>Sponsored</div><div class=news>News</div><div class=has><span>Sponsored</span></div>".toByteArray() else null
        }.use { server ->
            val port = android.net.Uri.parse(server.base).port
            val linked = "http://127.0.0.1:$port/proc"
            mine("127.0.0.1##div.sp:has-text(Sponsored)\n127.0.0.1##div.has:has(> span:has-text(Sponsored))")
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                s.onActivity { a -> a.openInNewTab(server.base + "proc", incognito = false) }
                waitFor(s, "the first page") { a -> a.graph.tabs.active!!.let { it.url == server.base + "proc" && !it.loading } }
                // A link the page follows itself; tapped again if the first tap came before the page could take it.
                var reached = false
                for (attempt in 1..3) {
                    s.onActivity { a ->
                        a.graph.tabs.active!!.web!!.evaluateJavascript(
                            "var l=document.createElement('a');l.href='$linked';l.textContent='go';document.body.appendChild(l);l.click()", null)
                    }
                    reached = reachedWithin(s, 10_000) { a -> a.graph.tabs.active!!.let { it.url == linked && !it.loading } }
                    if (reached) break
                }
                check(reached) { "timed out waiting for the linked page" }
                waitFor(s, "the sponsored box hidden") { a -> display(a, ".sp") == "none" }
                waitFor(s, "the :has box hidden") { a -> display(a, ".has") == "none" }
                waitFor(s, "the news box shown") { a -> display(a, ".news") == "block" }
            }
        }
    }

    private fun reachedWithin(s: ActivityScenario<BrowserActivity>, ms: Long, ready: (BrowserActivity) -> Boolean): Boolean {
        val deadline = SystemClock.uptimeMillis() + ms
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(150)
        }
        return ok
    }

    @Volatile private var lastDisplay = ""

    /** The promo's computed display as last read; [waitFor] polls, so the answer catches up. */
    private fun display(a: BrowserActivity, selector: String = ".promo"): String {
        a.graph.tabs.active!!.web!!.evaluateJavascript("getComputedStyle(document.querySelector('$selector')).display") { lastDisplay = it.trim('"') }
        return lastDisplay
    }

    private fun shownView(a: BrowserActivity, text: String) =
        find(a.window.decorView) { it is TextView && it.isShown && it.text.toString() == text }

    private fun shown(a: BrowserActivity, text: String) = shownView(a, text) != null

    private fun click(v: View) {
        var at: View? = v
        while (at != null && !at.isClickable) at = at.parent as? View
        check(at != null && at.isEnabled) { "nothing to tap at $v" }
        at.performClick()
    }

    private fun find(v: View, match: (View) -> Boolean): View? {
        if (v.isShown && match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), match)?.let { return it }
        return null
    }

    /** Waits for [ready], read on the test thread: core calls refuse the UI thread. */
    private fun waitOff(what: String, ready: () -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 20_000
        while (!ready()) {
            check(SystemClock.uptimeMillis() < deadline) { "timed out waiting for $what; My filters: \"${stored()}\"" }
            SystemClock.sleep(150)
        }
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
