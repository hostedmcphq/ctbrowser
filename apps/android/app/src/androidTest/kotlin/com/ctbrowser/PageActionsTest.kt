package com.ctbrowser

import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.FindBar
import com.ctbrowser.ui.Sheet
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Page actions (docs/09 §11): Find in page counts and steps through matches, and a long press
 * on a link opens its menu, whose "Open in new tab" leaves the page in view.
 */
@RunWith(AndroidJUnit4::class)
class PageActionsTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    /** The welcome screen of a fresh install would cover the page. */
    @org.junit.Before
    fun pastWelcome() {
        val latch = java.util.concurrent.CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, java.util.concurrent.TimeUnit.SECONDS)
    }

    private val page = """<!doctype html><meta name=viewport content="width=device-width,initial-scale=1">
        <title>Fixture</title><style>body{font:20px sans-serif;margin:16px}a{display:block;padding:16px 0}</style>
        <a id=l href="/next">Next page link</a><p>apple banana apple cherry apple</p>"""

    private fun server() = FixtureServer { path ->
        when (path) {
            "/" -> "text/html; charset=utf-8" to page.toByteArray()
            "/next" -> "text/html; charset=utf-8" to "<!doctype html><title>Next</title>".toByteArray()
            else -> null
        }
    }

    @Test
    fun findInPageCountsAndStepsThroughMatches() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                open(s, server.base)
                s.onActivity { it.findInPage() }
                var bar: FindBar? = null
                waitFor(s, "the find bar") { a -> bar = find(a.window.decorView) { it is FindBar } as FindBar?; bar != null }
                s.onActivity { bar!!.field.setText("apple") }
                waitFor(s, "three matches") { a -> find(a.window.decorView) { it is TextView && it.text.toString() == "1/3" } != null }
                s.onActivity { (find(bar!!) { it.contentDescription == it.context.getString(R.string.next_match) })!!.performClick() }
                waitFor(s, "the second match") { a -> find(a.window.decorView) { it is TextView && it.text.toString() == "2/3" } != null }
                s.onActivity { it.back() }
                waitFor(s, "the find bar to close") { a -> find(a.window.decorView) { it is FindBar } == null }
            }
        }
    }

    @Test
    fun aLongPressOnALinkOpensItsMenuAndANewTabBehind() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                open(s, server.base)
                // Where the link is on screen: its box in CSS pixels, scaled, from the WebView's corner.
                var rect: JSONObject? = null
                waitFor(s, "the link's place") { a ->
                    a.graph.tabs.active!!.web!!.evaluateJavascript("JSON.stringify(document.getElementById('l').getBoundingClientRect())") { r ->
                        rect = runCatching { JSONObject(JSONObject("{\"v\":$r}").getString("v")) }.getOrNull()
                    }
                    rect != null && rect!!.getDouble("height") > 0
                }
                var x = 0f
                var y = 0f
                s.onActivity { a ->
                    val web = a.graph.tabs.active!!.web!!
                    val at = IntArray(2).also { web.getLocationOnScreen(it) }
                    val scale = a.resources.displayMetrics.density
                    x = at[0] + (rect!!.getDouble("left") + 30).toFloat() * scale
                    y = at[1] + (rect!!.getDouble("top") + rect!!.getDouble("height") / 2).toFloat() * scale
                }
                val tabsBefore = count(s)
                longPress(x, y)
                var openRow: View? = null
                waitFor(s, "the link menu") { a ->
                    openRow = find(a.window.decorView) { it is TextView && it.text.toString() == a.getString(R.string.open_in_new_tab) }
                    openRow != null
                }
                assertNotNull("the menu offers to copy the address", findText(s, R.string.copy_link_address))
                s.onActivity { (openRow!!.parent as View).performClick() }
                waitFor(s, "the new tab") { count(s) == tabsBefore + 1 }
                s.onActivity { a ->
                    assertEquals("the page stays in view", server.base, a.graph.tabs.active!!.url)
                    Sheet.dismissTop()
                }
            }
        }
    }

    private fun open(s: ActivityScenario<BrowserActivity>, url: String) {
        waitFor(s, "the tab session") { it.graph.tabs.active != null }
        s.onActivity { it.navigate(url, typed = true) }
        waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == url && !it.loading && it.title == "Fixture" } }
        SystemClock.sleep(300)
    }

    private fun count(s: ActivityScenario<BrowserActivity>): Int {
        var n = 0
        s.onActivity { a -> n = a.graph.tabs.tabs.count { !it.incognito } }
        return n
    }

    private fun findText(s: ActivityScenario<BrowserActivity>, res: Int): View? {
        var v: View? = null
        s.onActivity { a -> v = find(a.window.decorView) { it is TextView && it.text.toString() == a.getString(res) } }
        return v
    }

    /** A finger held for a second: WebView's own long press, as a person makes it. */
    private fun longPress(x: Float, y: Float) {
        val inst = InstrumentationRegistry.getInstrumentation()
        val down = SystemClock.uptimeMillis()
        inst.sendPointerSync(MotionEvent.obtain(down, down, MotionEvent.ACTION_DOWN, x, y, 0))
        SystemClock.sleep(1000)
        inst.sendPointerSync(MotionEvent.obtain(down, SystemClock.uptimeMillis(), MotionEvent.ACTION_UP, x, y, 0))
    }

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
            if (!ok) SystemClock.sleep(100)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
