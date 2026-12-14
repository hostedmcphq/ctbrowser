package com.ctbrowser

import android.os.SystemClock
import android.util.Log
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.tabs.GroupStrip
import com.ctbrowser.tabs.Liveness
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Gate G3 in the native app (docs/08 §5, docs/09 §2.3): 30 tabs stay within the live-WebView
 * limit, a live tab shows within 100 ms, and a frozen tab comes back with its page.
 */
@RunWith(AndroidJUnit4::class)
class TabsTest {
    /** The welcome screen of a fresh install would cover the browser. */
    @org.junit.Before
    fun pastWelcome() {
        val app = androidx.test.core.app.ApplicationProvider.getApplicationContext<CtApp>()
        val latch = java.util.concurrent.CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, java.util.concurrent.TimeUnit.SECONDS)
    }

    @Test
    fun thirtyTabsStayWithinTheLiveLimit() {
        FixtureServer { path -> "text/html; charset=utf-8" to "<!doctype html><title>Page $path</title><p>$path".toByteArray() }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                var first = ""
                for (i in 1..30) {
                    s.onActivity { a ->
                        a.openInNewTab("${server.base}p$i")
                        if (i == 1) first = a.graph.tabs.active!!.id
                    }
                    InstrumentationRegistry.getInstrumentation().waitForIdleSync()
                }
                waitFor(s, "the last page") { a -> a.graph.tabs.active!!.let { it.url == "${server.base}p30" && !it.loading } }

                var limit = 0
                s.onActivity { a ->
                    val tabs = a.graph.tabs
                    limit = tabs.liveLimit
                    assertTrue(tabs.tabs.size >= 31)
                    val live = tabs.tabs.count { it.web != null }
                    assertTrue("$live live WebViews, limit $limit", live <= limit)
                    assertEquals(Liveness.FROZEN, tabs.get(first)!!.liveness)
                }

                // A live background tab: the switch is drawn within 100 ms.
                var previous = ""
                s.onActivity { a -> previous = a.graph.tabs.tabs.filter { it.web != null && it.id != a.graph.tabs.activeId }.maxBy { it.lastActiveAt }.id }
                var drawnMs = -1L
                s.onActivity { a ->
                    val root = a.window.decorView
                    val start = SystemClock.uptimeMillis()
                    root.viewTreeObserver.addOnDrawListener(object : ViewTreeObserver.OnDrawListener {
                        override fun onDraw() {
                            if (drawnMs < 0) drawnMs = SystemClock.uptimeMillis() - start
                            root.post { root.viewTreeObserver.removeOnDrawListener(this) }
                        }
                    })
                    a.graph.tabs.activate(previous)
                }
                waitFor(s, "the switch to draw") { drawnMs >= 0 }
                Log.i("CT_TEST", "switch to live tab drawn in $drawnMs ms (limit $limit)")
                assertTrue("switch drawn in $drawnMs ms", drawnMs < 100)

                // The oldest tab was frozen: it gets a WebView again and reloads its page.
                s.onActivity { a -> a.graph.tabs.activate(first) }
                waitFor(s, "the frozen tab to load") { a -> a.graph.tabs.active!!.let { it.web != null && !it.loading && it.url == "${server.base}p1" } }
                s.onActivity { a ->
                    assertNotNull(a.graph.tabs.active!!.web)
                    assertTrue(a.graph.tabs.tabs.count { it.web != null } <= limit)
                    a.graph.tabs.closeAll(incognito = false)
                }
            }
        }
    }

    /** Tab groups (docs/09 §11.1): the strip shows the group's tabs and switches between them. */
    @Test
    fun aGroupShowsItsStripAndSwitchesTabs() {
        FixtureServer { path -> "text/html; charset=utf-8" to "<!doctype html><title>Page $path</title><p>$path".toByteArray() }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { it.openInNewTab("${server.base}a") }
                waitFor(s, "the first page") { a -> a.graph.tabs.active!!.let { it.url == "${server.base}a" && !it.loading } }
                var first = ""
                var second = ""
                s.onActivity { a ->
                    val tabs = a.graph.tabs
                    first = tabs.activeId!!
                    second = tabs.openInGroup("${server.base}b", tabs.active!!).id
                    a.graph.tabs.activate(first)
                }
                var strip: GroupStrip? = null
                waitFor(s, "the group strip") { a -> strip = find(a.window.decorView) { it is GroupStrip } as GroupStrip?; strip != null }
                s.onActivity { a ->
                    val name = a.resources.getQuantityString(R.plurals.tabs_count, 2, 2)
                    assertNotNull("an unnamed group says how many tabs it has", find(strip!!) { it is TextView && it.text.toString() == name })
                    // The second chip is the tab opened in the group.
                    val chips = find(strip!!) { it is LinearLayout && it.childCount == 2 && it.getChildAt(0) is FrameLayout } as LinearLayout
                    chips.getChildAt(1).performClick()
                }
                waitFor(s, "the second tab") { a -> a.graph.tabs.activeId == second && a.graph.tabs.active!!.web != null }

                s.onActivity { a -> a.graph.tabs.ungroup(a.graph.tabs.active!!.groupId!!) }
                waitFor(s, "the strip to hide") { a -> find(a.window.decorView) { it is GroupStrip } == null }
                s.onActivity { a -> a.graph.tabs.closeAll(incognito = false) }
            }
        }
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
