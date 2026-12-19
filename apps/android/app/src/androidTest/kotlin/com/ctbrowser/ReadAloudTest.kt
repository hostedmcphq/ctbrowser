package com.ctbrowser

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.ReaderScreen
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Read aloud in reader mode (docs/superpowers/specs/2026-12-19-five-features-design.md §1). */
@RunWith(AndroidJUnit4::class)
class ReadAloudTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    private val para = "The quiet harbour wakes before the town does. Boats knock against the pier while the first " +
        "gulls circle the fish market, and the baker two streets up opens his shutters to let the smell of bread out."

    private fun server() = FixtureServer { path ->
        if (path == "/article") "text/html; charset=utf-8" to ("<!doctype html><html lang=en><title>Fixture article</title><body><article>" +
            "<h1>Fixture article</h1>${(1..5).joinToString("") { "<p>$para ($it)</p>" }}</article></body>").toByteArray() else null
    }

    /** The reader on the article, once the speech engine has answered (or 10 s passed). */
    private fun reader(s: ActivityScenario<BrowserActivity>, base: String): ReaderScreen {
        val url = base + "article"
        waitFor(s, "the tab session") { it.graph.tabs.active != null }
        s.onActivity { it.navigate(url, typed = true) }
        waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == url && !it.loading } }
        waitFor(s, "the reader check") { it.graph.tabs.active!!.readerable }
        s.onActivity { a -> a.openReader(a.graph.tabs.active!!) }
        waitFor(s, "the simplified view") { it.navigator.top is ReaderScreen }
        var screen: ReaderScreen? = null
        s.onActivity { screen = it.navigator.top as ReaderScreen }
        val deadline = SystemClock.uptimeMillis() + 10_000
        while (!screen!!.speech.available && SystemClock.uptimeMillis() < deadline) SystemClock.sleep(200)
        return screen!!
    }

    @Test
    fun theControlShowsOnlyWithASpeechEngine(): Unit = server().use { server ->
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            val screen = reader(s, server.base)
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { a ->
                val button = find(a.window.decorView.rootView) { it.tag == "reader_read_aloud" }
                assertEquals(screen.speech.available, button != null)
            }
        }
    }

    @Test
    fun speedCyclesThroughThreeSteps(): Unit = server().use { server ->
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            assumeTrue("this device has a speech engine", reader(s, server.base).speech.available)
            for (label in listOf("1.5×", "0.75×", "1×")) {
                s.onActivity { a -> find(a.window.decorView) { it.tag == "reader_speed" }!!.performClick() }
                waitFor(s, label) { a -> (find(a.window.decorView) { it.tag == "reader_speed" } as TextView).text.toString() == label }
            }
        }
    }

    @Test
    fun closingTheReaderOrLeavingTheAppStopsTheVoice(): Unit = server().use { server ->
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            val screen = reader(s, server.base)
            assumeTrue("this device has a speech engine", screen.speech.available)
            s.onActivity { a -> find(a.window.decorView) { it.tag == "reader_read_aloud" }!!.performClick() }
            waitFor(s, "the voice") { screen.speech.isSpeakingNow() }
            s.moveToState(Lifecycle.State.CREATED)
            SystemClock.sleep(500)
            assertFalse("away from the screen, no voice", screen.speech.speaking)
            assertFalse(screen.speech.isSpeakingNow())
            s.moveToState(Lifecycle.State.RESUMED)

            s.onActivity { a -> find(a.window.decorView) { it.tag == "reader_read_aloud" }!!.performClick() }
            waitFor(s, "the voice again") { screen.speech.isSpeakingNow() }
            s.onActivity { it.navigator.pop() }
            waitFor(s, "the page again") { it.navigator.top == null && it.readAloud == null }
            assertFalse(screen.speech.speaking)
        }
    }

    /** Back from the Home Screen, Play goes on from the paragraph that was reading, not the title. */
    @Test
    fun leavingTheAppKeepsThePlace(): Unit = server().use { server ->
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            val screen = reader(s, server.base)
            assumeTrue("this device has a speech engine", screen.speech.available)
            s.onActivity { a -> find(a.window.decorView) { it.tag == "reader_read_aloud" }!!.performClick() }
            waitFor(s, "the first paragraph") { screen.speech.position >= 1 }
            var place = 0
            s.onActivity { place = screen.speech.position }
            s.moveToState(Lifecycle.State.CREATED)
            SystemClock.sleep(500)
            assertFalse(screen.speech.speaking)
            assertEquals(place, screen.speech.position)
            s.moveToState(Lifecycle.State.RESUMED)
            s.onActivity { screen.speech.stop() }
        }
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
            if (!ok) SystemClock.sleep(150)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
