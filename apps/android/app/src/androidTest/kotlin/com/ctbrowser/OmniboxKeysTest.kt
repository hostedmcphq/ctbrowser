package com.ctbrowser

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.OmniboxView
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The address keys above the keyboard (docs/10 §4): a key puts its text in at the cursor, over an
 * inline completion, so "kompas" and ".com" make "kompas.com" with any keyboard.
 */
@RunWith(AndroidJUnit4::class)
class OmniboxKeysTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    /** The welcome screen of a fresh install would cover the browser. */
    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Test
    fun addressKeysTypeIntoTheOmnibox() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            var omnibox: OmniboxView? = null
            s.onActivity { a ->
                // On the new tab page the bar's omnibox is hidden; its search box starts the same editing.
                omnibox = find(a.window.decorView, shownOnly = false) { it is OmniboxView } as OmniboxView
                omnibox!!.startEditing()
            }
            waitFor(s, "the address keys") { a -> key(a, ".com") != null }
            s.onActivity { omnibox!!.field.setText("kompas"); omnibox!!.field.setSelection(6) }
            s.onActivity { a -> key(a, ".com")!!.performClick() }
            s.onActivity { assertEquals("kompas.com", omnibox!!.field.text.toString()) }
            s.onActivity { a -> omnibox!!.field.setSelection(0); key(a, "www.")!!.performClick() }
            s.onActivity { assertEquals("www.kompas.com", omnibox!!.field.text.toString()) }
        }
    }

    /**
     * A keyboard that composes words (Xiaomi's on the Redmi) sends the next key as new composing
     * text before it has seen the inline completion: the completion goes instead of staying behind
     * the typed text ("bishare" + "ishare.app"). Backspace removes only the completion.
     */
    @Test
    fun aComposingKeyboardTypesOverTheInlineCompletion() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            var omnibox: OmniboxView? = null
            s.onActivity { a ->
                omnibox = find(a.window.decorView, shownOnly = false) { it is OmniboxView } as OmniboxView
                omnibox!!.startEditing()
            }
            s.onActivity {
                val o = omnibox!!
                val ic = o.field.onCreateInputConnection(EditorInfo())!!
                ic.setComposingText("b", 1)
                o.applyInline("b", "ishare.app")
                assertEquals("bishare.app", o.field.text.toString())
                ic.setComposingText("bi", 1)
                assertEquals("bi", o.field.text.toString())

                ic.finishComposingText()
                o.applyInline("bi", "share.app")
                ic.commitText("s", 1)
                assertEquals("bis", o.field.text.toString())

                o.applyInline("bis", "hare.app")
                ic.deleteSurroundingText(1, 0)
                assertEquals("bis", o.field.text.toString())
            }
        }
    }

    private fun key(a: BrowserActivity, text: String) =
        find(a.window.decorView) { it is TextView && it !is android.widget.EditText && it.text.toString() == text }

    private fun find(v: View, shownOnly: Boolean = true, match: (View) -> Boolean): View? {
        if ((v.isShown || !shownOnly) && match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), shownOnly, match)?.let { return it }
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
