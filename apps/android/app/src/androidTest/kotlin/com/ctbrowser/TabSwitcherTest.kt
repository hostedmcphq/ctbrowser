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
import com.ctbrowser.ui.Snack
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The tab switcher's menu and select mode (docs/09 §11.1): ⋮ opens over its button; "Select tabs"
 * closes several tabs at once with one Undo; Back leaves select mode first; "New tab group" makes a
 * group around a new tab and asks for its name. The Undo message takes the New tab button's place
 * and goes with the switcher.
 */
@RunWith(AndroidJUnit4::class)
class TabSwitcherTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    /** The welcome screen of a fresh install would cover the browser. */
    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Test
    fun selectedTabsCloseTogetherAndANewGroupGetsItsName() {
        FixtureServer { path -> "text/html; charset=utf-8" to "<!doctype html><title>Page $path</title><p>$path".toByteArray() }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { a -> a.graph.tabs.closeAll(incognito = false) }
                for (p in listOf("a", "b", "c")) {
                    s.onActivity { it.openInNewTab("${server.base}$p") }
                    waitFor(s, "page $p") { a -> a.graph.tabs.active!!.let { it.url == "${server.base}$p" && !it.loading && it.title.isNotEmpty() } }
                }
                var before = 0
                s.onActivity { a ->
                    before = a.graph.tabs.tabs.size
                    a.openScreen("tabs")
                }
                waitFor(s, "the switcher") { a -> shownWith(a, a.getString(R.string.search_your_tabs)) != null }

                // ⋮ → Select tabs → two cards → Close.
                selectTabs(s)
                s.onActivity { a ->
                    click(shownWith(a, "Page /a")!!)
                    click(shownWith(a, "Page /b")!!)
                    val count = a.resources.getQuantityString(R.plurals.x_selected, 2, 2)
                    assertEquals(count, (shownWith(a, count) as TextView).text.toString())
                    click(shownWith(a, a.getString(R.string.close))!!)
                    assertEquals(before - 2, a.graph.tabs.tabs.size)
                    assertNull("select mode ends", shownWith(a, count))
                }
                // The message sits where New tab was, as wide as its words; the button waits under it.
                waitFor(s, "the message to settle") { a ->
                    a.window.decorView.findViewWithTag<View>(Snack.TAG)?.let { it.height > 0 && it.translationY == 0f } == true
                }
                s.onActivity { a ->
                    val snack = a.window.decorView.findViewWithTag<View>(Snack.TAG)
                    val fab = newTabButton(a)
                    assertFalse("New tab waits", fab.isEnabled)
                    assertEquals("as low as New tab", bottomOf(fab), bottomOf(snack))
                    assertTrue("as wide as its words", snack.width < a.window.decorView.width / 4 * 3)
                }
                // One Undo brings both back.
                s.onActivity { a -> click(shownWith(a, a.getString(R.string.undo))!!) }
                s.onActivity { a ->
                    assertTrue("New tab is back", newTabButton(a).isEnabled)
                    assertEquals(before, a.graph.tabs.tabs.size)
                    assertEquals(listOf("Page /a", "Page /b", "Page /c"), a.graph.tabs.tabs.map { it.title }.filter { it.startsWith("Page") })
                }

                // Back leaves select mode, not the switcher.
                selectTabs(s)
                s.onActivity { a ->
                    a.back()
                    assertNull(shownWith(a, a.getString(R.string.stop_selecting)))
                    assertEquals(a.getString(R.string.search_your_tabs), (shownWith(a, a.getString(R.string.search_your_tabs)) as TextView).hint.toString())
                }

                // New tab group: a new tab in a group of its own, then its name.
                s.onActivity { a ->
                    click(shownWith(a, a.getString(R.string.more))!!)
                    click(shownWith(a, a.getString(R.string.new_tab_group))!!)
                }
                waitFor(s, "the name sheet") { a -> shownWith(a, a.getString(R.string.name_this_group)) != null }
                s.onActivity { a ->
                    val tab = a.graph.tabs.active!!
                    assertEquals(true, tab.isNewTab)
                    val field = find(a.window.decorView) { it is EditText && it.hint?.toString() == a.getString(R.string.group_name) } as EditText
                    field.setText("Research")
                    click(shownWith(a, a.getString(R.string.save))!!)
                    assertEquals("Research", a.graph.tabs.group(tab.groupId)!!.title)
                }

                // Leaving the switcher takes its Undo message along; over the page it would cover the bar.
                s.onActivity { a -> a.openScreen("tabs") }
                // The switcher New tab group left fades out for 150 ms; until it is gone its ⋮ is found first.
                waitFor(s, "the switcher again, alone") { a -> countShown(a, a.getString(R.string.search_your_tabs)) == 1 }
                // The switcher opens on the active tab, the group's, last; on a shorter screen (the
                // Redmi, 853 dp) the first cards are above it.
                s.onActivity { a -> (find(a.window.decorView) { it is androidx.recyclerview.widget.RecyclerView } as androidx.recyclerview.widget.RecyclerView).scrollToPosition(0) }
                waitFor(s, "the first card") { a -> shownWith(a, "Page /a") != null }
                selectTabs(s)
                s.onActivity { a ->
                    click(shownWith(a, "Page /a")!!)
                    click(shownWith(a, a.getString(R.string.close))!!)
                    assertTrue(a.window.decorView.findViewWithTag<View>(Snack.TAG) != null)
                    a.back()
                }
                waitFor(s, "the message to go with the switcher", ms = 2_000) { a ->
                    shownWith(a, a.getString(R.string.search_your_tabs)) == null && a.window.decorView.findViewWithTag<View>(Snack.TAG) == null
                }
                s.onActivity { a -> a.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    /** The switcher's New tab button: the lowest view with that text (a new tab's card has it too). */
    private fun newTabButton(a: BrowserActivity): View {
        val all = ArrayList<View>()
        a.window.decorView.findViewsWithText(all, a.getString(R.string.new_tab), View.FIND_VIEWS_WITH_TEXT)
        return all.filter { it.isShown }.maxBy { bottomOf(it) }
    }

    private fun bottomOf(v: View): Int = IntArray(2).also { v.getLocationOnScreen(it) }[1] + v.height

    private fun selectTabs(s: ActivityScenario<BrowserActivity>) {
        s.onActivity { a ->
            click(shownWith(a, a.getString(R.string.more))!!)
            click(shownWith(a, a.getString(R.string.select_tabs))!!)
        }
        // The menu fades out before it leaves the screen. Until then its rows are still found, and the
        // next ⋮ would open a second menu that "Select tabs" of the fading one leaves open.
        waitFor(s, "select mode") { a ->
            shownWith(a, a.getString(R.string.stop_selecting)) != null && shownWith(a, a.getString(R.string.recent_tabs)) == null
        }
    }

    /** A view on screen whose text or description is [label]. */
    private fun shownWith(a: BrowserActivity, label: String): View? = find(a.window.decorView) {
        it.contentDescription?.toString() == label || (it is TextView && it !is EditText && it.text.toString() == label) ||
            (it is EditText && it.hint?.toString() == label)
    }

    /** How many views on screen have the text, description or hint [label]. */
    private fun countShown(a: BrowserActivity, label: String): Int {
        var n = 0
        fun walk(v: View) {
            if (!v.isShown) return
            if (v.contentDescription?.toString() == label || (v is TextView && v !is EditText && v.text.toString() == label) ||
                (v is EditText && v.hint?.toString() == label)) n++
            if (v is ViewGroup) for (i in 0 until v.childCount) walk(v.getChildAt(i))
        }
        walk(a.window.decorView)
        return n
    }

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

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ms: Long = 20_000, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + ms
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(100)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
