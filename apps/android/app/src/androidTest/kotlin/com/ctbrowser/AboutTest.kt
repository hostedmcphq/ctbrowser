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
import com.ctbrowser.browser.NewTabView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Settings → About (docs/06 §18, docs/10 §5): versions, every licence with its text, the filter
 * list authors, a diagnostics report without page addresses, and the new tab page's rating card.
 */
@RunWith(AndroidJUnit4::class)
class AboutTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    /** The welcome screen of a fresh install would cover the browser. */
    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Test
    fun aboutShowsVersionsLicencesAndCredits() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { a -> a.openScreen("settings") }
            waitFor(s, "settings") { a -> shownWith(a, a.getString(R.string.about_ctbrowser)) != null }
            s.onActivity { a -> click(shownWith(a, a.getString(R.string.about_ctbrowser))!!) }
            waitFor(s, "about") { a -> shownWith(a, a.getString(R.string.open_source_licences)) != null }
            s.onActivity { a ->
                assertNotNull("version shown", shownWith(a, "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})"))
                click(shownWith(a, a.getString(R.string.open_source_licences))!!)
            }
            // Each group, and the engine's own licence text.
            waitFor(s, "the licences") { a -> shownWith(a, "adblock") != null }
            s.onActivity { a ->
                for (group in listOf(R.string.licences_android, R.string.licences_rust, R.string.licences_web, R.string.licences_design)) {
                    assertNotNull(a.getString(group), shownWith(a, a.getString(group)))
                }
                assertNotNull(shownWith(a, "androidx.webkit:webkit"))
                click(shownWith(a, "adblock")!!)
            }
            waitFor(s, "the adblock licence") { a -> find(a.window.decorView) { it is TextView && it.text.startsWith("Mozilla Public License Version 2.0") } != null }
            s.onActivity { a ->
                a.back()
                a.back()
                click(shownWith(a, a.getString(R.string.filter_list_authors))!!)
            }
            waitFor(s, "the list authors") { a -> shownWith(a, "EasyList") != null }
            s.onActivity { a -> assertNotNull(shownWith(a, a.getString(R.string.starter_list_credit))) }
        }
    }

    @Test
    fun diagnosticsKeepOnlyTheSiteOfAnAddress() {
        val logs = File(app.filesDir, "logs").apply { mkdirs() }
        val log = File(logs, "panic.log")
        val had = log.takeIf { it.isFile }?.readText()
        log.writeText("2026-12-04 10:00:00Z [main] src/x.rs:1: bad https://news.example.com/private/story?id=7\n")
        try {
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { a -> a.openScreen("diagnostics") }
                waitFor(s, "the report") { a -> report(a) != null }
                s.onActivity { a ->
                    val report = report(a)!!
                    assertTrue(report, report.startsWith("CTBrowser ${BuildConfig.VERSION_NAME}"))
                    assertTrue(report, report.contains("https://news.example.com/…"))
                    assertFalse(report, report.contains("private"))
                    assertNotNull(shownWith(a, a.getString(R.string.share)))
                }
            }
        } finally {
            if (had == null) log.delete() else log.writeText(had)
        }
    }

    @Test
    fun theRatingCardClosesForGood() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.graph.tabs.open() }
            waitFor(s, "the new tab page") { a -> find(a.window.decorView) { it is NewTabView } != null }
            var done = false
            s.onActivity { a ->
                // A fresh install is not a week old: no card.
                assertNull(shownWith(a, a.getString(R.string.rate_on_google_play)))
                val ntp = find(a.window.decorView) { it is NewTabView } as NewTabView
                ntp.rating = NewTabView.Rating(due = { true }, rate = {}, done = { done = true })
                ntp.showRate(1234)
                assertNotNull(shownWith(a, a.getString(R.string.rate_on_google_play)))
                assertNotNull(find(a.window.decorView) { it is TextView && it.text.toString() == a.getString(R.string.rate_card_body, java.text.NumberFormat.getIntegerInstance().format(1234)) })
                click(find(a.window.decorView) { it.contentDescription == a.getString(R.string.close) && it.parent is ViewGroup && (it.parent as View).isShown &&
                    find(it.parent as View) { v -> v is TextView && v.text.toString() == a.getString(R.string.rate_on_google_play) } != null }!!)
                assertTrue(done)
                assertNull(shownWith(a, a.getString(R.string.rate_on_google_play)))
            }
        }
    }

    private fun report(a: BrowserActivity): String? =
        (find(a.window.decorView) { it is TextView && it.text.startsWith("CTBrowser ") } as? TextView)?.text?.toString()

    /** A view on screen whose text or description is [label]. */
    private fun shownWith(a: BrowserActivity, label: String): View? = find(a.window.decorView) {
        it.contentDescription?.toString() == label || (it is TextView && it.text.toString() == label)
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
