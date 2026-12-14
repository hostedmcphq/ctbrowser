package com.ctbrowser

import android.os.SystemClock
import android.view.MotionEvent
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/**
 * Pull to refresh (docs/09 §2.5): only a pull that starts where the page cannot scroll up. A page
 * that scrolls inside an element keeps the WebView at scrollY 0; dragging down there scrolls the
 * element back, it does not reload the page.
 */
@RunWith(AndroidJUnit4::class)
class PullToRefreshTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    /** The welcome screen of a fresh install would cover the browser. */
    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    private val rows = (1..200).joinToString("") { "<p>Row $it</p>" }
    private val style = "p{margin:0;padding:12px;font:18px sans-serif;border-bottom:1px solid #ccc}"
    /** Scrolls inside `#s`, as many web apps do: the document itself never moves. */
    private val inner = "<!doctype html><meta name=viewport content='width=device-width'><title>Inner</title>" +
        "<style>html,body{margin:0;height:100%;overflow:hidden}#s{height:100%;overflow-y:auto}$style</style><div id=s>$rows</div>"
    private val plain = "<!doctype html><meta name=viewport content='width=device-width'><title>Plain</title><style>$style</style>$rows"

    @Test
    fun aDragInAScrolledElementScrollsItBackAndAPullAtTheTopReloads() {
        val loads = AtomicInteger()
        FixtureServer { path ->
            when (path) {
                "/inner" -> { loads.incrementAndGet(); "text/html" to inner.toByteArray() }
                "/plain" -> { loads.incrementAndGet(); "text/html" to plain.toByteArray() }
                else -> null
            }
        }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { it.openInNewTab("${server.base}inner") }
                waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == "${server.base}inner" && !it.loading } }
                assertEquals(1, loads.get())

                // At the top of the element: a pull reloads.
                jsUntil(s, "0", "var e=document.getElementById('s');e?String(Math.round(e.scrollTop)):''")
                drag(s)
                waitFor(s, "the reload") { loads.get() == 2 }

                // Halfway down the element: the drag scrolls it up and the page stays.
                jsUntil(s, "1500", "var e=document.getElementById('s');e?(e.scrollTop=1500,String(Math.round(e.scrollTop))):''")
                drag(s)
                SystemClock.sleep(2000)
                assertEquals("no reload", 2, loads.get())
                val top = js(s, "String(Math.round(document.getElementById('s').scrollTop))").trim('"').toInt()
                assertTrue("the element scrolled up, now at $top", top < 1500)

                // An ordinary page at its top reloads too.
                s.onActivity { it.openInNewTab("${server.base}plain") }
                waitFor(s, "the plain page") { a -> a.graph.tabs.active!!.let { it.url == "${server.base}plain" && !it.loading } }
                assertEquals(3, loads.get())
                drag(s)
                waitFor(s, "the plain reload") { loads.get() == 4 }
                s.onActivity { it.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    /** A finger pulling down 40% of the page, at the pace of a hand (16 ms a step). */
    private fun drag(s: ActivityScenario<BrowserActivity>) {
        val at = IntArray(2)
        var size = 0 to 0
        s.onActivity { a -> a.graph.tabs.active!!.web!!.let { it.getLocationOnScreen(at); size = it.width to it.height } }
        val x = at[0] + size.first / 2f
        val from = at[1] + size.second * 0.25f
        val to = at[1] + size.second * 0.65f
        val steps = 30
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val down = SystemClock.uptimeMillis()
        instrumentation.sendPointerSync(finger(down, down, MotionEvent.ACTION_DOWN, x, from))
        var t = down
        for (i in 1..steps) {
            SystemClock.sleep(16)
            t = SystemClock.uptimeMillis()
            instrumentation.sendPointerSync(finger(down, t, MotionEvent.ACTION_MOVE, x, from + (to - from) * i / steps))
        }
        instrumentation.sendPointerSync(finger(down, t + 16, MotionEvent.ACTION_UP, x, to))
    }

    /** A touch as a finger makes it: WebView reports overscroll only for finger touches. */
    private fun finger(down: Long, time: Long, action: Int, x: Float, y: Float): MotionEvent {
        val props = MotionEvent.PointerProperties().apply { id = 0; toolType = MotionEvent.TOOL_TYPE_FINGER }
        val coords = MotionEvent.PointerCoords().apply { this.x = x; this.y = y; pressure = 1f; size = 1f }
        return MotionEvent.obtain(down, time, action, 1, arrayOf(props), arrayOf(coords), 0, 0, 1f, 1f, 0, 0,
            android.view.InputDevice.SOURCE_TOUCHSCREEN, 0)
    }

    /** Runs [source] until it answers [expected]: the page may still be on its way in. */
    private fun jsUntil(s: ActivityScenario<BrowserActivity>, expected: String, source: String) {
        val deadline = SystemClock.uptimeMillis() + 20_000
        var last = ""
        while (SystemClock.uptimeMillis() < deadline) {
            last = js(s, source).trim('"')
            if (last == expected) return
            SystemClock.sleep(100)
        }
        error("expected $expected from the page, got $last")
    }

    private fun js(s: ActivityScenario<BrowserActivity>, source: String): String {
        val latch = CountDownLatch(1)
        var result = ""
        s.onActivity { a -> a.graph.tabs.active!!.web!!.evaluateJavascript(source) { result = it; latch.countDown() } }
        check(latch.await(5, TimeUnit.SECONDS)) { "no answer for $source" }
        return result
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
