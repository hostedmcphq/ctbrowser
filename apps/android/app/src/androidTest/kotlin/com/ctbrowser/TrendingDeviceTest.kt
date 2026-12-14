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
import com.ctbrowser.browser.Trending
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Trending searches from the phone's own network (docs/decisions/2026-12-07-trending.md). */
@RunWith(AndroidJUnit4::class)
class TrendingDeviceTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Test
    fun theEndpointAnswersThroughTheAppsHttp() {
        val geo = Trending.country(app)
        val res = app.graph.http.get("https://ctbrowser.com/api/trending?geo=$geo", timeoutMs = 8000, maxBytes = 16 * 1024)
        assertEquals("status for geo=$geo", 200, res.status)
        assertTrue("terms in ${String(res.body)}", Trending.parse(String(res.body)).isNotEmpty())
    }

    @Test
    fun theEmptyFieldShowsThem() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { a -> a.findViewById<View>(android.R.id.content).let { find(it) { v -> v is com.ctbrowser.browser.OmniboxView } as com.ctbrowser.browser.OmniboxView }.startEditing() }
            val geo = Trending.country(app)
            val place = java.util.Locale("", geo).getDisplayCountry(java.util.Locale.getDefault())
            waitFor(s, "the trending heading") { a -> shown(a, a.getString(R.string.trending_in_x, place)) != null }
        }
    }

    private fun shown(a: BrowserActivity, label: String): View? = find(a.window.decorView) { it is TextView && it.isShown && it.text.toString() == label }

    private fun find(v: View, match: (View) -> Boolean): View? {
        if (match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), match)?.let { return it }
        return null
    }

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 20_000
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(200)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
