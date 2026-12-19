package com.ctbrowser

import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.TopBar
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Swipe the address bar to switch tabs (docs/superpowers/specs/2026-12-19-five-features-design.md §4). */
@RunWith(AndroidJUnit4::class)
class BarSwipeDeviceTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    private fun server() = FixtureServer { path -> "text/html; charset=utf-8" to "<!doctype html><title>Page $path</title><p>$path".toByteArray() }

    /** Two normal tabs, a then b; returns their ids. */
    private fun twoTabs(s: ActivityScenario<BrowserActivity>, base: String): Pair<String, String> {
        waitFor(s, "the tab session") { it.graph.tabs.active != null }
        // Incognito tabs an earlier test left would take the new tabs into incognito.
        s.onActivity { it.graph.tabs.closeAll(incognito = true); it.graph.tabs.closeAll(incognito = false) }
        s.onActivity { it.openInNewTab("${base}a", incognito = false) }
        waitFor(s, "page a") { a -> a.graph.tabs.active?.let { it.url == "${base}a" && !it.loading } == true }
        var first = ""
        s.onActivity { first = it.graph.tabs.activeId!! }
        s.onActivity { it.openInNewTab("${base}b", incognito = false) }
        waitFor(s, "page b") { a -> a.graph.tabs.active?.let { it.url == "${base}b" && !it.loading } == true }
        var second = ""
        s.onActivity { second = it.graph.tabs.activeId!! }
        return first to second
    }

    @Test
    fun aLeftSwipeAcrossTheBarGoesToTheNextTab(): Unit = server().use { server ->
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            val (first, second) = twoTabs(s, server.base)
            s.onActivity { it.graph.tabs.activate(first) }
            waitFor(s, "the first tab") { it.graph.tabs.activeId == first }
            swipe(s, left = true)
            s.onActivity { a ->
                val page = find(a.window.decorView) { it is com.ctbrowser.browser.PageRefreshLayout }!!.parent as View
                if (com.ctbrowser.ui.Theme.animate()) assertNotEquals("the page slides in", 0f, page.translationX)
            }
            waitFor(s, "the second tab") { it.graph.tabs.activeId == second }
            swipe(s, left = false)
            waitFor(s, "back to the first tab") { it.graph.tabs.activeId == first }
            s.onActivity { it.graph.tabs.closeAll(incognito = false) }
        }
    }

    @Test
    fun aTapOnTheBarEditsTheAddressAndKeepsTheTab(): Unit = server().use { server ->
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            val (_, second) = twoTabs(s, server.base)
            val (x, y) = barCentre(s)
            val down = SystemClock.uptimeMillis()
            val instrumentation = InstrumentationRegistry.getInstrumentation()
            instrumentation.sendPointerSync(finger(down, down, MotionEvent.ACTION_DOWN, x, y))
            instrumentation.sendPointerSync(finger(down, down + 60, MotionEvent.ACTION_UP, x, y))
            waitFor(s, "the address field to edit") { bar(it).omnibox.isEditing }
            s.onActivity { assertEquals(second, it.graph.tabs.activeId) }
            s.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            s.onActivity { it.graph.tabs.closeAll(incognito = false) }
        }
    }

    @Test
    fun aSwipePastTheLastTabKeepsIt(): Unit = server().use { server ->
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            twoTabs(s, server.base)
            // The last normal tab as the list stands now, whatever an earlier test left behind.
            var last = ""
            var before = ""
            s.onActivity { a ->
                last = a.graph.tabs.tabs.last { !it.incognito }.id
                a.graph.tabs.activate(last)
                before = order(a)
            }
            waitFor(s, "the last tab") { it.graph.tabs.activeId == last }
            swipe(s, left = true)
            s.onActivity { a ->
                if (com.ctbrowser.ui.Theme.animate()) assertNotEquals("a small bounce instead", 0f, bar(a).translationX)
            }
            SystemClock.sleep(500)
            s.onActivity { assertEquals("no tab after the last: $before, then ${order(it)}", last, it.graph.tabs.activeId) }
            s.onActivity { assertEquals("the bar back in place", 0f, bar(it).translationX) }
            s.onActivity { it.graph.tabs.closeAll(incognito = false) }
        }
    }

    private fun bar(a: BrowserActivity) = find(a.window.decorView) { it is TopBar } as TopBar

    /** The tabs in list order, the active one starred, for a failure message. */
    private fun order(a: BrowserActivity) = a.graph.tabs.tabs.joinToString(" ") { t ->
        (if (t.id == a.graph.tabs.activeId) "*" else "") + (t.url?.substringAfterLast('/') ?: "blank") + (if (t.incognito) "(i)" else "")
    }

    private fun barCentre(s: ActivityScenario<BrowserActivity>): Pair<Float, Float> {
        val at = IntArray(2)
        var size = 0 to 0
        s.onActivity { a -> bar(a).omnibox.let { it.getLocationOnScreen(at); size = it.width to it.height } }
        return at[0] + size.first / 2f to at[1] + size.second / 2f
    }

    /** A finger drag across 60 % of the address field, level. */
    private fun swipe(s: ActivityScenario<BrowserActivity>, left: Boolean) {
        val at = IntArray(2)
        var size = 0 to 0
        s.onActivity { a -> bar(a).omnibox.let { it.getLocationOnScreen(at); size = it.width to it.height } }
        val y = at[1] + size.second / 2f
        val a = at[0] + size.first * 0.8f
        val b = at[0] + size.first * 0.2f
        val (from, to) = if (left) a to b else b to a
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val down = SystemClock.uptimeMillis()
        instrumentation.sendPointerSync(finger(down, down, MotionEvent.ACTION_DOWN, from, y))
        var t = down
        for (i in 1..12) {
            SystemClock.sleep(16)
            t = SystemClock.uptimeMillis()
            instrumentation.sendPointerSync(finger(down, t, MotionEvent.ACTION_MOVE, from + (to - from) * i / 12, y))
        }
        instrumentation.sendPointerSync(finger(down, t + 16, MotionEvent.ACTION_UP, to, y))
    }

    private fun finger(down: Long, time: Long, action: Int, x: Float, y: Float): MotionEvent {
        val props = MotionEvent.PointerProperties().apply { id = 0; toolType = MotionEvent.TOOL_TYPE_FINGER }
        val coords = MotionEvent.PointerCoords().apply { this.x = x; this.y = y; pressure = 1f; size = 1f }
        return MotionEvent.obtain(down, time, action, 1, arrayOf(props), arrayOf(coords), 0, 0, 1f, 1f, 0, 0,
            InputDevice.SOURCE_TOUCHSCREEN, 0)
    }

    private fun find(v: View, match: (View) -> Boolean): View? {
        if (v.isShown && match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), match)?.let { return it }
        return null
    }

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 30_000
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(50)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
