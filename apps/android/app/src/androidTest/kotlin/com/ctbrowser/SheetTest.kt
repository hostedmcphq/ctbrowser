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
import com.ctbrowser.browser.confirmSheet
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.choiceSheet
import com.ctbrowser.ui.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** The one sheet as a person sees it (owner, 19 December 2026): a card off the edges, wide buttons, a filled choice. */
@RunWith(AndroidJUnit4::class)
class SheetTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Test
    fun aQuestionFloatsWithItsActionAboveCancel() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            var said = 0
            s.onActivity { a -> confirmSheet(a, a.palette, "Delete it?", "It cannot come back.", "Delete") { said++ } }
            waitFor(s, "the sheet at rest") { a -> panel(a)?.let { it.height > 0 && it.translationY == 0f } == true }
            s.onActivity { a ->
                val panel = panel(a)!!
                val frame = panel.parent as View
                assertTrue("off the left edge", panel.left >= a.dp(8))
                assertEquals("centred", panel.left, frame.width - panel.right)
                assertTrue("off the bottom edge", frame.height - panel.bottom >= a.dp(8))
                val yes = text(a, "Delete")!!
                val no = text(a, a.getString(R.string.cancel))!!
                assertTrue("the action stands above Cancel", y(yes) + yes.height <= y(no))
                assertEquals("equally wide", yes.width, no.width)
                yes.performClick()
            }
            waitFor(s, "the sheet gone") { panel(it) == null }
            assertEquals(1, said)
        }
    }

    @Test
    fun theCurrentChoiceIsFilledAndAnotherOneAnswers() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            var picked: String? = null
            s.onActivity { a -> choiceSheet(a, a.palette, "Size", listOf("s" to "Small", "l" to "Large"), "s") { picked = it } }
            waitFor(s, "the choices") { text(it, "Large") != null }
            s.onActivity { a ->
                assertTrue((text(a, "Small")!!.parent as View).isSelected)
                val other = text(a, "Large")!!.parent as View
                assertFalse(other.isSelected)
                other.performClick()
            }
            waitFor(s, "the sheet gone") { panel(it) == null }
            assertEquals("l", picked)

            picked = null
            s.onActivity { a -> choiceSheet(a, a.palette, "Size", listOf("s" to "Small", "l" to "Large"), "s") { picked = it } }
            waitFor(s, "the choices again") { text(it, "Small") != null }
            s.onActivity { a -> (text(a, "Small")!!.parent as View).performClick() }
            waitFor(s, "the sheet gone again") { panel(it) == null }
            assertNull("the current choice changes nothing", picked)
        }
    }

    private fun y(v: View) = IntArray(2).also { v.getLocationInWindow(it) }[1]
    private fun panel(a: BrowserActivity): View? = a.window.decorView.findViewWithTag(Sheet.TAG)
    private fun text(a: BrowserActivity, value: String): View? = panel(a)?.let { p -> find(p) { it is TextView && it.text.toString() == value } }

    private fun find(v: View, match: (View) -> Boolean): View? {
        if (match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), match)?.let { return it }
        return null
    }

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 15_000
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(50)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
