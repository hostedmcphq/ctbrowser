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
import com.ctbrowser.ui.HapticSwitch
import com.ctbrowser.ui.Toggle
import org.junit.After
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Settings as a short list of groups, each on its own screen (docs/decisions/2026-12-07-settings-kategori.md). */
@RunWith(AndroidJUnit4::class)
class SettingsGroupsTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    private fun set(key: String, value: Any) {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set(key, value) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Before
    fun pastWelcome() = set("onboarding_done", true)

    @After
    fun hapticsBackOn() {
        set("haptics", true)
        HapticSwitch.on = true
    }

    @Test
    fun theFirstScreenListsTheGroupsOnly() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { a -> a.openScreen("settings") }
            waitFor(s, "settings") { a -> shown(a, a.getString(R.string.about_ctbrowser)) != null }
            s.onActivity { a ->
                for (title in listOf(R.string.ad_blocking, R.string.search, R.string.privacy_and_security, R.string.appearance,
                    R.string.tabs_and_browsing, R.string.downloads, R.string.accessibility)) {
                    assertNotNull(a.getString(title), shown(a, a.getString(title)))
                }
                assertNull("rows wait inside their group", shown(a, a.getString(R.string.send_do_not_track)))
                click(shown(a, a.getString(R.string.privacy_and_security))!!)
            }
            waitFor(s, "the privacy screen") { a -> shown(a, a.getString(R.string.send_do_not_track)) != null }
        }
    }

    @Test
    fun hapticFeedbackSwitchesOff() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { a -> a.openScreen("settings:accessibility") }
            waitFor(s, "the accessibility screen") { a -> shown(a, a.getString(R.string.haptic_feedback)) != null }
            s.onActivity { a -> click(shown(a, a.getString(R.string.haptic_feedback))!!) }
            waitFor(s, "haptics off") { a -> !a.graph.settings.haptics }
            assertFalse(HapticSwitch.on)
            s.onActivity { a ->
                val row = shown(a, a.getString(R.string.haptic_feedback))!!
                var at: View? = row
                while (at != null && find(at) { it is Toggle } == null) at = at.parent as? View
                assertFalse("the switch shows off", (find(at!!) { it is Toggle } as Toggle).isChecked)
            }
        }
    }

    private fun shown(a: BrowserActivity, label: String): View? = find(a.window.decorView) {
        it is TextView && it.text.toString() == label
    }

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
