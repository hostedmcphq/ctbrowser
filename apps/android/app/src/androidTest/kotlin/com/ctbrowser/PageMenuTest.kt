package com.ctbrowser

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The page menu (DESIGN.md §5) drops down over its ⋮ button, not up from the bottom of the
 * screen; Back closes it and leaves the page where it was.
 */
@RunWith(AndroidJUnit4::class)
class PageMenuTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    /** The welcome screen of a fresh install would cover the browser. */
    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Test
    fun theMenuDropsDownOverItsButtonAndBackClosesIt() {
        FixtureServer { path -> "text/html; charset=utf-8" to "<!doctype html><title>Page $path</title><p>$path".toByteArray() }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { it.openInNewTab("${server.base}m") }
                waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == "${server.base}m" && !it.loading } }
                s.onActivity { a -> shownWith(a, a.getString(R.string.menu))!!.performClick() }
                waitFor(s, "the menu") { a -> shownWith(a, a.getString(R.string.desktop_site)) != null }
                SystemClock.sleep(400) // its 150 ms opening scale
                InstrumentationRegistry.getInstrumentation().waitForIdleSync()
                s.onActivity { a ->
                    val button = shownWith(a, a.getString(R.string.menu))!!
                    assertNotNull(shownWith(a, a.getString(R.string.desktop_site)))
                    // Its row of page actions sits at the button, at the top of the screen.
                    val back = shownWith(a, a.getString(R.string.back))!!
                    val b = IntArray(2).also { button.getLocationOnScreen(it) }
                    val r = IntArray(2).also { back.getLocationOnScreen(it) }
                    assertTrue("menu top ${r[1]}, button top ${b[1]}", kotlin.math.abs(r[1] - b[1]) < button.height)

                    a.back()
                    assertEquals("${server.base}m", a.graph.tabs.active!!.url)
                }
                waitFor(s, "the menu to close") { a -> shownWith(a, a.getString(R.string.desktop_site)) == null }
                s.onActivity { a -> assertNull(shownWith(a, a.getString(R.string.desktop_site))) }
            }
        }
    }

    /** Settings sits beside Share in the row across the top (owner, 28 December 2026, after a review). */
    @Test
    fun settingsSitsBesideShareInTheTopRow() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { a -> shownWith(a, a.getString(R.string.menu))!!.performClick() }
            waitFor(s, "the menu") { a -> shownWith(a, a.getString(R.string.desktop_site)) != null }
            s.onActivity { a ->
                val share = shownWith(a, a.getString(R.string.share))!!
                val settings = shownWith(a, a.getString(R.string.settings))!!
                val row = share.parent as ViewGroup
                assertTrue("in the row with Share", settings.parent === row)
                assertEquals("right after Share", row.indexOfChild(share) + 1, row.indexOfChild(settings))
                settings.performClick()
            }
            waitFor(s, "the Settings screen") { a ->
                find(a.window.decorView) { it is TextView && it.text.toString() == a.getString(R.string.settings) } != null
            }
        }
    }

    /** A view on screen whose text or description is [label]. */
    private fun shownWith(a: BrowserActivity, label: String): View? = find(a.window.decorView) {
        it.contentDescription?.toString() == label || (it is TextView && it.text.toString() == label)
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
