package com.ctbrowser

import android.graphics.drawable.ColorDrawable
import android.os.SystemClock
import android.view.ViewGroup
import android.view.WindowManager
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.ui.Palette
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Incognito tabs block screenshots and leave nothing behind when the last one closes (docs/07 §3). */
@RunWith(AndroidJUnit4::class)
class IncognitoTest {
    @Test
    fun incognitoTabSetsSecureFlagAndClosingAllClearsIt() {
        ActivityScenario.launch(BrowserActivity::class.java).use { scenario ->
            waitFor("the tab session") { a -> a.graph.tabs.active != null }(scenario)

            scenario.onActivity { a ->
                assertFalse(secure(a))
                a.newTab(incognito = true)
            }
            scenario.onActivity { a ->
                assertTrue(a.graph.tabs.active!!.incognito)
                assertTrue(secure(a))
                a.graph.tabs.closeAll(incognito = true)
            }
            scenario.onActivity { a ->
                assertFalse(a.graph.tabs.active!!.incognito)
                assertEquals(0, a.graph.tabs.tabs.count { it.incognito })
                assertFalse(secure(a))
            }
        }
    }

    /** The strip behind the status bar takes the bar's colour: light icons never sit on light paper. */
    @Test
    fun theStatusBarStripTakesTheIncognitoBarColour() {
        ActivityScenario.launch(BrowserActivity::class.java).use { scenario ->
            waitFor("the tab session") { a -> a.graph.tabs.active != null }(scenario)
            scenario.onActivity { a -> a.newTab(incognito = true) }
            scenario.onActivity { a -> assertEquals(Palette.INCOGNITO.paper, behindBars(a)) }
            scenario.onActivity { a -> a.graph.tabs.closeAll(incognito = true) }
            scenario.onActivity { a -> assertEquals(a.palette.paper, behindBars(a)) }
        }
    }

    /** The colour drawn behind the status and navigation bars: the browser's root view. */
    private fun behindBars(a: BrowserActivity) =
        ((a.findViewById<ViewGroup>(android.R.id.content).getChildAt(0)).background as ColorDrawable).color

    private fun secure(a: BrowserActivity) =
        a.window.attributes.flags and WindowManager.LayoutParams.FLAG_SECURE != 0

    private fun waitFor(what: String, ready: (BrowserActivity) -> Boolean): (ActivityScenario<BrowserActivity>) -> Unit = { s ->
        val deadline = SystemClock.uptimeMillis() + 10_000
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(50)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
