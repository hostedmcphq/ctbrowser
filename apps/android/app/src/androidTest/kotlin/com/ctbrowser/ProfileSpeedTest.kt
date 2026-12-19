package com.ctbrowser

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.FrameMetrics
import android.view.View
import android.view.Window
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.profiles.Profiles
import com.ctbrowser.profiles.profileSheet
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.Collections

/**
 * A change of profile must not freeze the screen: with twelve tabs on each side, no single task on
 * the main thread may take long. The numbers go to logcat under `CT_SMOOTH`.
 */
@RunWith(AndroidJUnit4::class)
class ProfileSpeedTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        var done = false
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            assumeTrue("this WebView has no profiles", DeviceInfo.multiProfile)
            app.graph.settings.set("onboarding_done", true) { done = true }
        }
        while (!done) SystemClock.sleep(20)
    }

    private val page = ("<!doctype html><title>Login</title><style>div{float:left;width:30%;margin:1%;padding:8px;border:1px solid #888}</style>" +
        (1..400).joinToString("") { "<div><b>Item $it</b><p>Text of this item, long enough for a few lines on a phone.</p></div>" }).toByteArray()

    /** Tasks on the main thread and frames of the window between [begin] and [end]. */
    private class Watch(private val window: Window) {
        val tasks: MutableList<Pair<Long, String>> = Collections.synchronizedList(ArrayList())
        val frames: MutableList<Long> = Collections.synchronizedList(ArrayList())
        private var at = 0L
        private val metrics = Window.OnFrameMetricsAvailableListener { _, m, _ -> frames += m.getMetric(FrameMetrics.TOTAL_DURATION) / 1_000_000 }

        fun begin() {
            Looper.getMainLooper().setMessageLogging { line ->
                if (line.startsWith(">")) at = SystemClock.elapsedRealtimeNanos()
                else if (at != 0L) tasks += (SystemClock.elapsedRealtimeNanos() - at) / 1_000_000 to line.substringAfter("to ").take(120)
            }
            window.addOnFrameMetricsAvailableListener(metrics, Handler(Looper.getMainLooper()))
        }

        fun end(what: String, took: Long): Long {
            Looper.getMainLooper().setMessageLogging(null)
            window.removeOnFrameMetricsAvailableListener(metrics)
            val worst = tasks.sortedByDescending { it.first }.take(3)
            Log.i("CT_SMOOTH", "$what took=${took}ms longest=${worst.map { it.first }} frames=${frames.size} over32=${frames.count { it > 32 }} worstFrame=${frames.maxOrNull()} | ${worst.firstOrNull()?.second}")
            return worst.firstOrNull()?.first ?: 0
        }
    }

    private fun measure(s: ActivityScenario<BrowserActivity>, what: String, start: (BrowserActivity, () -> Unit) -> Unit): Long {
        var done = false
        var took = 0L
        lateinit var watch: Watch
        s.onActivity { watch = Watch(it.window) }
        SystemClock.sleep(400)
        s.onActivity { watch.begin() }
        s.onActivity { a ->
            val t = SystemClock.elapsedRealtime()
            start(a) { a.window.decorView.postOnAnimation { took = SystemClock.elapsedRealtime() - t; done = true } }
        }
        waitFor(s, what) { done }
        SystemClock.sleep(700)
        var worst = 0L
        s.onActivity { worst = watch.end(what, took) }
        return worst
    }

    @Test
    fun aChangeOfProfileDoesNotFreezeTheScreen() {
        FixtureServer { path -> if (path.startsWith("/p")) "text/html; charset=utf-8" to page else null }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                var shop = ""
                s.onActivity { a -> a.graph.profiles.create("Speed", 4) { shop = it.getOrThrow().id } }
                waitFor(s, "the new profile") { shop.isNotEmpty() }
                try {
                    fill(s, server.base)
                    measure(s, "reference: tab to tab") { a, done -> a.captureActive(); a.graph.tabs.activate(a.graph.tabs.tabs[a.graph.tabs.tabs.size - 3].id); done() }
                    measure(s, "reference: new tab") { a, done -> a.newTab(incognito = false); done() }
                    val first = measure(s, "first open, new profile") { a, done -> a.switchProfile(shop, done) }
                    fill(s, server.base)
                    s.onActivity { it.newTab(incognito = false) }
                    val worst = ArrayList<Long>()
                    repeat(3) {
                        worst += measure(s, "to Main") { a, done -> a.switchProfile(Profiles.MAIN, done) }
                        s.onActivity { a -> a.graph.tabs.tabs.takeLast(9).dropLast(1).forEach { t -> a.graph.tabs.activate(t.id) }; a.newTab(incognito = false) }
                        SystemClock.sleep(1500)
                        worst += measure(s, "to Speed") { a, done -> a.switchProfile(shop, done) }
                        s.onActivity { a -> a.graph.tabs.tabs.takeLast(9).dropLast(1).forEach { t -> a.graph.tabs.activate(t.id) } }
                        SystemClock.sleep(1500)
                    }
                    measure(s, "reference: frozen tab") { a, done -> a.graph.tabs.freezeBackground(); a.graph.tabs.activate(a.graph.tabs.tabs[2].id); done() }
                    measure(s, "from a page to Main") { a, done -> a.switchProfile(Profiles.MAIN, done) }
                    measure(s, "the sheet") { a, done -> profileSheet(a); done() }
                    worst += measure(s, "a tap in the sheet") { a, done ->
                        a.window.decorView.findViewWithTag<View>("profile:$shop").performClick()
                        fun wait() { if (a.graph.profiles.active.id == shop && a.graph.tabs.active != null) done() else a.window.decorView.postOnAnimation(::wait) }
                        wait()
                    }
                    assertTrue("longest task on the main thread: first $first, then $worst ms", (worst + first).max() <= LIMIT_MS)
                } finally {
                    var gone = false
                    s.onActivity { a -> a.switchProfile(Profiles.MAIN) { a.graph.profiles.delete(a, shop) { gone = true } } }
                    waitFor(s, "the delete") { gone }
                }
            }
        }
    }

    /** Twelve tabs with a page and a picture each. */
    private fun fill(s: ActivityScenario<BrowserActivity>, base: String) = repeat(12) { i ->
        s.onActivity { it.openInNewTab(base + "p$i", incognito = false) }
        waitFor(s, "page $i") { a -> a.graph.tabs.active?.let { it.url == base + "p$i" && !it.loading && it.title == "Login" } == true }
        SystemClock.sleep(150)
        s.onActivity { it.captureActive() }
    }

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 15_000
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(50)
        }
        check(ok) { "timed out waiting for $what" }
    }

    private companion object {
        /** Debug build; a frame at 120 Hz is 8 ms, and a person sees a stop from about 100 ms. */
        const val LIMIT_MS = 100L
    }
}
