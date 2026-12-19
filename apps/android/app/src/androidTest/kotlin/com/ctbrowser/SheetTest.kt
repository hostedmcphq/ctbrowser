package com.ctbrowser

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.confirmSheet
import com.ctbrowser.browser.promptSheet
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

    /** Quick taps while the sheet slides out: on the same button, on the other one, on the keyboard's Done. */
    @Test
    fun aSheetAnswersOnce() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            val answers = ArrayList<String>()
            fun rest(what: String) = waitFor(s, what) { a -> panel(a)?.let { it.height > 0 && it.translationY == 0f } == true }
            fun gone() = waitFor(s, "the sheet gone") { panel(it) == null }

            s.onActivity { a -> confirmSheet(a, a.palette, "Delete it?", null, "Delete") { answers += "delete" } }
            rest("the question")
            s.onActivity { a ->
                val yes = text(a, "Delete")!!
                repeat(2) { yes.performClick() }
                text(a, a.getString(R.string.cancel))!!.performClick()
            }
            gone()
            assertEquals("a button", listOf("delete"), answers)

            answers.clear()
            s.onActivity { a -> choiceSheet(a, a.palette, "Size", listOf("s" to "Small", "m" to "Medium", "l" to "Large"), "s") { answers += it } }
            rest("the choices")
            s.onActivity { a ->
                val rows = listOf("Large", "Large", "Medium").map { text(a, it)!!.parent as View }
                rows.forEach { it.performClick() }
            }
            gone()
            assertEquals("a row", listOf("l"), answers)

            answers.clear()
            s.onActivity { a -> promptSheet(a, a.palette, "Name", "", "Save", initial = "News") { answers += it } }
            rest("the field")
            s.onActivity { a ->
                val field = find(panel(a)!!) { it is EditText } as EditText
                repeat(2) { field.onEditorAction(EditorInfo.IME_ACTION_DONE) }
                text(a, "Save")!!.performClick()
            }
            gone()
            assertEquals("Done on the keyboard", listOf("News"), answers)
        }
    }

    /** Edit, Delete, confirm: the second sheet opens while the first one still slides out. */
    @Test
    fun theBrowserIsReadAgainAfterTwoSheetsInARow() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { a -> confirmSheet(a, a.palette, "First?", null, "Yes") {} }
            waitFor(s, "the first sheet") { text(it, "First?") != null && panel(it)!!.let { p -> p.height > 0 && p.translationY == 0f } }
            s.onActivity { a ->
                Sheet.dismissTop()
                confirmSheet(a, a.palette, "Second?", null, "Yes") {}
            }
            waitFor(s, "only the second sheet") { text(it, "First?") == null && text(it, "Second?") != null && panel(it)!!.translationY == 0f }
            s.onActivity { a ->
                assertTrue("TalkBack stays in the sheet", page(a).all { it.importantForAccessibility == View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS })
                Sheet.dismissTop()
            }
            waitFor(s, "no sheet") { panel(it) == null }
            s.onActivity { a -> assertTrue("TalkBack reads the browser", page(a).none { it.importantForAccessibility == View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS }) }
        }
    }

    @Test
    fun anOpenSheetFitsTheWindowAfterATurn() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            fun turn(to: Int, wide: Boolean) {
                s.onActivity { it.requestedOrientation = to }
                waitFor(s, if (wide) "landscape" else "portrait") { a -> a.window.decorView.let { it.width > 0 && (it.width > it.height) == wide } }
            }
            try {
                turn(android.content.pm.ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE, true)
                s.onActivity { a -> confirmSheet(a, a.palette, "Delete it?", "It cannot come back.", "Delete") {} }
                waitFor(s, "the sheet at rest") { a -> panel(a)?.let { it.height > 0 && it.translationY == 0f } == true }
                s.onActivity { a -> assertEquals("a card of its own on a wide window", a.dp(560), panel(a)!!.width) }
                turn(android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT, false)
                SystemClock.sleep(500)
                s.onActivity { a ->
                    val panel = panel(a)!!
                    val frame = panel.parent as View
                    assertTrue("inside the window: ${panel.left}..${panel.right} of ${frame.width}", panel.left >= a.dp(8) && panel.right <= frame.width - a.dp(8))
                    Sheet.dismissTop()
                }
            } finally {
                s.onActivity { it.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED }
            }
        }
    }

    /** What lies under the sheets. */
    private fun page(a: BrowserActivity): List<View> = a.findViewById<ViewGroup>(android.R.id.content).let { host ->
        (0 until host.childCount).map(host::getChildAt).filter { find(it) { v -> v.tag == Sheet.TAG } == null }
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
