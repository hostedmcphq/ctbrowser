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
import com.ctbrowser.browser.BrandMark
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.NewTabView
import com.ctbrowser.browser.SiteButton
import com.ctbrowser.ui.Toggle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The site sheet in two levels and the new tab page's brand and week (owner, 7 December 2026: the
 * site sheet "double" so it opens small, the home page "more modern, not just a button"). The
 * summary shows the connection as one row; its explanation and the blocked split open on a second
 * level in the same sheet, and Back returns to the summary before it closes the sheet.
 */
@RunWith(AndroidJUnit4::class)
class SiteSheetTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    private fun server() = FixtureServer { path ->
        if (path == "/page") "text/html; charset=utf-8" to "<!doctype html><title>Fixture</title><p>Page</p>".toByteArray() else null
    }

    @Test
    fun theSummaryOpensTheConnectionOnASecondLevel() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                openSheet(s, server.base + "page")
                s.onActivity { a ->
                    val panel = a.window.decorView.findViewWithTag<View>(com.ctbrowser.ui.Sheet.TAG)
                    assertEquals("on the address bar, edge to edge", (panel.parent as View).width, panel.width)
                    assertTrue("the connection is one row", shown(a, a.getString(R.string.connection_is_not_secure)))
                    assertFalse("its explanation waits on the second level", shown(a, a.getString(R.string.this_site_does_not_use_encryption)))
                    assertFalse("so does the blocked split", shown(a, a.getString(R.string.ads_and_other)))
                    click(shownView(a, a.getString(R.string.connection_is_not_secure))!!)
                }
                // The fade keeps the level that leaves on screen while it runs (Theme.ms(180)).
                waitFor(s, "the connection level, the summary gone") { a ->
                    shown(a, a.getString(R.string.this_site_does_not_use_encryption)) && !shown(a, a.getString(R.string.block_ads_on_this_site))
                }
                s.onActivity { a -> a.back() }
                waitFor(s, "the summary again, the connection gone") { a ->
                    shown(a, a.getString(R.string.block_ads_on_this_site)) && !shown(a, a.getString(R.string.this_site_does_not_use_encryption))
                }
                s.onActivity { a -> a.back() }
                waitFor(s, "the sheet closed") { a -> !shown(a, a.getString(R.string.block_ads_on_this_site)) }
            }
        }
    }

    @Test
    fun theBlockedSplitIsOneTapAway() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                openSheet(s, server.base + "page")
                s.onActivity { a -> click(shownView(a, a.getString(R.string.ads_and_trackers_blocked_on_this))!!) }
                waitFor(s, "the blocking level") { a ->
                    shown(a, a.getString(R.string.ads_and_other)) && shown(a, a.getString(R.string.ad_blocking_settings))
                }
                s.onActivity { a -> click(find(a.window.decorView) { it.contentDescription == a.getString(R.string.back) }!!) }
                waitFor(s, "the summary again") { a -> shown(a, a.getString(R.string.block_ads_on_this_site)) }
            }
        }
    }

    /**
     * The ad-blocking switch stands alone on the summary, so a finger on it must flip it (owner,
     * 7 December 2026: "switch button adblocker di modal tdk bisa"). A real touch, injected at the
     * switch, and not performClick(), which flips a switch that no finger can.
     */
    @Test
    fun theSiteSwitchFlipsUnderAFinger() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                openSheet(s, server.base + "page")
                var toggle: Toggle? = null
                s.onActivity { a -> toggle = find(a.window.decorView) { it is Toggle } as Toggle }
                // Whatever the site was left at: the first tap flips it, the second puts it back.
                val before = toggle!!.isChecked
                tap(toggle!!)
                waitFor(s, "the switch flipped and Reload offered") { a ->
                    toggle!!.isChecked != before && shown(a, a.getString(R.string.reload_page))
                }
                tap(toggle!!)
                waitFor(s, "the switch back, Reload gone") { a ->
                    toggle!!.isChecked == before && !shown(a, a.getString(R.string.reload_page))
                }
            }
        }
    }

    /** A finger down and up at the middle of [v], through the window like a real touch. */
    private fun tap(v: View) {
        // The sheet slides up with animations on (a phone, not the test emulator): tap where the
        // view rests, not where it passes.
        val at = IntArray(2)
        val was = IntArray(2) { -1 }
        val deadline = SystemClock.uptimeMillis() + 5_000
        while (SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { v.getLocationOnScreen(at) }
            if (at.contentEquals(was)) break
            at.copyInto(was)
            SystemClock.sleep(120)
        }
        val x = at[0] + v.width / 2f
        val y = at[1] + v.height / 2f
        val down = SystemClock.uptimeMillis()
        val i = InstrumentationRegistry.getInstrumentation()
        i.sendPointerSync(MotionEvent.obtain(down, down, MotionEvent.ACTION_DOWN, x, y, 0))
        i.sendPointerSync(MotionEvent.obtain(down, down + 50, MotionEvent.ACTION_UP, x, y, 0))
    }

    /** The mark and the wordmark above the field, voice in it where the phone has a recognizer, and the week with its level from the first day. */
    @Test
    fun theNewTabPageCarriesTheMarkAndTheWeek() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.graph.tabs.open() }
            waitFor(s, "the week card, also with nothing blocked yet") { a ->
                (find(a.window.decorView) { it is NewTabView } as? NewTabView)?.let { ntp -> find(ntp) { it is TextView && it.text.toString() == a.getString(R.string.this_week) } } != null
            }
            s.onActivity { a ->
                val ntp = find(a.window.decorView) { it is NewTabView }!!
                assertNotNull("the mark", find(ntp) { it is BrandMark })
                assertNotNull("the wordmark", find(ntp) { it.contentDescription == "CTBrowser" })
                val level = a.getString(if (a.graph.settings.filterPreset == "maksimal") R.string.maximum else R.string.standard)
                assertNotNull("the week names the blocking level", find(ntp) { it is TextView && it.text.toString() == level })
                assertEquals("voice in the field where the phone has it", a.omniboxVoice,
                    find(ntp) { it.contentDescription == a.getString(R.string.search_by_voice) } != null)
            }
        }
    }

    private fun openSheet(s: ActivityScenario<BrowserActivity>, url: String) {
        waitFor(s, "the tab session") { it.graph.tabs.active != null }
        s.onActivity { it.navigate(url, typed = true) }
        waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == url && !it.loading && it.title == "Fixture" } }
        s.onActivity { a -> find(a.window.decorView) { it is SiteButton }!!.performClick() }
        waitFor(s, "the summary") { a -> shown(a, a.getString(R.string.block_ads_on_this_site)) }
    }

    private fun shownView(a: BrowserActivity, text: String) =
        find(a.window.decorView) { it is TextView && it.isShown && it.text.toString() == text }

    private fun shown(a: BrowserActivity, text: String) = shownView(a, text) != null

    /** Taps [v], or the row it is part of. */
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
