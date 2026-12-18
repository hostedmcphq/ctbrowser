package com.ctbrowser

import android.os.SystemClock
import androidx.lifecycle.Lifecycle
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
 * A browser in the background runs no page timers (docs/09 §2.3 rule 4): `pauseTimers` when the
 * whole app goes away, `resumeTimers` when it comes back. A hidden page alone still ticks about
 * once a second, so the test looks for any tick inside the time the app was stopped.
 */
@RunWith(AndroidJUnit4::class)
class BackgroundTimersTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    private val page = "<!doctype html><title>Ticks</title><script>window.ticks=[];" +
        "setInterval(function(){window.ticks.push(Date.now())},50)</script>"

    @Test
    fun pageTimersStopWhileTheAppIsAwayAndRunAgainAfter() {
        FixtureServer { path -> if (path == "/ticks") "text/html" to page.toByteArray() else null }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { it.openInNewTab("${server.base}ticks") }
                waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == "${server.base}ticks" && !it.loading } }
                SystemClock.sleep(500)

                s.moveToState(Lifecycle.State.CREATED)
                val stoppedAt = System.currentTimeMillis()
                SystemClock.sleep(3000)
                val backAt = System.currentTimeMillis()
                s.moveToState(Lifecycle.State.RESUMED)

                val ticks = js(s, "JSON.stringify(window.ticks)").trim('"').replace("\\", "")
                    .removePrefix("[").removeSuffix("]").split(",").filter { it.isNotBlank() }.map { it.toLong() }
                val away = ticks.filter { it in (stoppedAt + 300)..(backAt - 300) }
                assertEquals("ticks while the app was away: $away", 0, away.size)

                val before = ticks.size
                SystemClock.sleep(1000)
                val after = js(s, "String(window.ticks.length)").trim('"').toInt()
                assertTrue("timers run again after the app came back ($before then $after)", after - before >= 5)
                s.onActivity { it.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    private fun js(s: ActivityScenario<BrowserActivity>, source: String): String {
        val latch = CountDownLatch(1)
        var result = ""
        s.onActivity { a -> a.graph.tabs.active!!.web!!.evaluateJavascript(source) { result = it; latch.countDown() } }
        check(latch.await(5, TimeUnit.SECONDS)) { "no answer for $source" }
        return result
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
