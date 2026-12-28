package com.ctbrowser

import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewFeature
import com.ctbrowser.browser.BrowserActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Passkeys for any site: WebView refuses WebAuthn unless told (androidx.webkit 1.12), and a passkey
 * did nothing in CTBrowser (owner, 28 December 2026). Normal and incognito tabs alike, as in Chrome.
 * Whether a password manager answers is its own choice: Google Password Manager serves approved
 * browsers only.
 */
@RunWith(AndroidJUnit4::class)
class PasskeyTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Test
    fun everyTabMayAskForAPasskeyForItsSite() {
        assertTrue("this WebView has no WebAuthn", WebViewFeature.isFeatureSupported(WebViewFeature.WEB_AUTHENTICATION))
        val page = "<!doctype html><title>Sign in</title>".toByteArray()
        FixtureServer { path -> if (path == "/sign-in") "text/html" to page else null }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                for (incognito in listOf(false, true)) {
                    s.onActivity { it.openInNewTab("${server.base}sign-in", incognito) }
                    waitFor(s, "the page, incognito $incognito") { a ->
                        a.graph.tabs.active!!.let { it.incognito == incognito && it.web != null && !it.loading }
                    }
                    var support = -1
                    s.onActivity { support = WebSettingsCompat.getWebAuthenticationSupport(it.graph.tabs.active!!.web!!.settings) }
                    assertEquals("incognito $incognito", WebSettingsCompat.WEB_AUTHENTICATION_SUPPORT_FOR_BROWSER, support)
                }
                s.onActivity { it.graph.tabs.closeAll(incognito = true); it.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 20_000
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(100)
        }
        check(ok) { "no $what" }
    }
}
