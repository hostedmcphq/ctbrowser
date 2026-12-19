package com.ctbrowser

import android.graphics.Bitmap
import android.graphics.drawable.ColorDrawable
import android.os.SystemClock
import android.view.ViewGroup
import android.view.WindowManager
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.ReaderScreen
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.ui.Palette
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.ByteArrayOutputStream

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

    /** Of a page seen in incognito nothing stays on the phone: not its address, its text or its cookie (docs/07 §3). */
    @Test
    fun closingTheLastIncognitoTabTakesItsPagesOffTheDisk() {
        val mark = "mark" + SystemClock.elapsedRealtimeNanos()
        val page = """<!doctype html><title>Seen</title><p>$mark</p><script>
            document.cookie='c=$mark; max-age=9999';localStorage.setItem('k','$mark')</script>"""
        FixtureServer { path -> if (path == "/$mark") "text/html; charset=utf-8" to page.toByteArray() else null }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { scenario ->
                waitFor("the tab session") { a -> a.graph.tabs.active != null }(scenario)
                scenario.onActivity { a -> a.newTab(incognito = true) }
                scenario.onActivity { a -> a.navigate(server.base + mark, typed = true) }
                waitFor("the page") { a -> a.graph.tabs.active?.title == "Seen" }(scenario)
                waitFor("its files, without which this test proves nothing") { webFilesWith(mark).isNotEmpty() }(scenario)
                scenario.onActivity { a -> a.graph.tabs.closeAll(incognito = true) }
                val deadline = SystemClock.uptimeMillis() + 8_000
                var left = webFilesWith(mark)
                while (left.isNotEmpty() && SystemClock.uptimeMillis() < deadline) {
                    SystemClock.sleep(250)
                    left = webFilesWith(mark)
                }
                assertEquals(emptyList<String>(), left)
            }
        }
    }

    /** The simplified view of an incognito page asks for its picture as that tab does, never as the profile behind it. */
    @Test
    fun theSimplifiedViewOfAnIncognitoPageStaysIncognito() {
        fun page(title: String, cookie: String, body: String = "") =
            "text/html; charset=utf-8" to "<!doctype html><title>$title</title><script>document.cookie='c=$cookie'</script>$body".toByteArray()
        val text = (1..6).joinToString("") { "<p>$it. The quiet harbour wakes before the town does, and boats knock against the pier while the first gulls circle the fish market, as they have done every morning since the ferry came.</p>" }
        FixtureServer { path ->
            when (path) {
                "/main" -> page("Main", "main")
                "/story" -> page("Story", "secret", "<body><article><h1>Story</h1>$text<img src='/story.png' width=600 height=400></article></body>")
                "/story.png" -> "image/png\r\nCache-Control: no-store" to ByteArrayOutputStream().also {
                    Bitmap.createBitmap(40, 40, Bitmap.Config.ARGB_8888).compress(Bitmap.CompressFormat.PNG, 100, it)
                }.toByteArray()
                else -> null
            }
        }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { scenario ->
                waitFor("the tab session") { a -> a.graph.tabs.active != null }(scenario)
                assumeTrue("this WebView has no profiles", DeviceInfo.multiProfile)
                scenario.onActivity { a -> a.navigate(server.base + "main", typed = true) }
                waitFor("the profile's page") { a -> a.graph.tabs.active?.title == "Main" }(scenario)
                scenario.onActivity { a -> a.newTab(incognito = true) }
                scenario.onActivity { a -> a.navigate(server.base + "story", typed = true) }
                waitFor("the incognito page") { a -> a.graph.tabs.active!!.let { it.title == "Story" && !it.loading } }(scenario)
                waitFor("its picture") { server.requestsOf("/story.png").size == 1 }(scenario)
                scenario.onActivity { a -> a.openReader(a.graph.tabs.active!!) }
                waitFor("the simplified view's picture") { a -> a.navigator.top is ReaderScreen && server.requestsOf("/story.png").size == 2 }(scenario)
                assertEquals(listOf("c=secret", "c=secret"), server.requestsOf("/story.png").map { it["cookie"] })
                scenario.onActivity { a -> a.navigator.pop(); a.graph.tabs.closeAll(incognito = true) }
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
