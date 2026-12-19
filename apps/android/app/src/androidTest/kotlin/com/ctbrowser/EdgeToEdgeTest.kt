package com.ctbrowser

import android.view.ViewGroup
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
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

/**
 * The page draws under the system bars (targetSdk 36, Play's edge-to-edge checks): the browser's
 * column is padded by the bars' insets, and the bar icons follow the chrome's theme.
 */
@RunWith(AndroidJUnit4::class)
class EdgeToEdgeTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Test
    fun theColumnIsPaddedByTheSystemBarsAndTheIconsFollowTheChrome() {
        ActivityScenario.launch(BrowserActivity::class.java).use { scenario ->
            val deadline = System.currentTimeMillis() + 10_000
            var checked = false
            while (!checked && System.currentTimeMillis() < deadline) {
                Thread.sleep(200)
                scenario.onActivity { a ->
                    val root = a.findViewById<ViewGroup>(android.R.id.content).getChildAt(0) as ViewGroup
                    val insets = ViewCompat.getRootWindowInsets(root) ?: return@onActivity
                    val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
                    if (bars.top == 0) return@onActivity
                    val column = root.getChildAt(0)
                    assertEquals("under the status bar", bars.top, column.paddingTop)
                    assertEquals("above the navigation bar", bars.bottom, column.paddingBottom)
                    assertTrue("the window draws behind the bars", root.top == 0)
                    val light = WindowCompat.getInsetsController(a.window, a.window.decorView).isAppearanceLightStatusBars
                    assertEquals("dark icons on light chrome", !a.palette.dark, light)
                    checked = true
                }
            }
            assertTrue("insets arrived", checked)
        }
    }
}
