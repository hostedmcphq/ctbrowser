package com.ctbrowser

import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.FixMethodOrder
import org.junit.Test
import org.junit.runners.MethodSorters
import org.junit.runner.RunWith
import java.net.ServerSocket
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The status page instead of a page that did not load (docs/decisions/2026-12-05-halaman-status.md):
 * each failure says what happened in its own words with the technical code under them; an empty
 * 404 gets a way to the site's home, a site's own 404 page shows as it is; the offline page loads
 * again by itself when the network is back.
 */
@RunWith(AndroidJUnit4::class)
@FixMethodOrder(MethodSorters.NAME_ASCENDING) // the offline test last: name lookups are slow for a while after it
class StatusPageTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    /** The welcome screen of a fresh install would cover the browser. */
    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    /**
     * A bad certificate covers the page only when it is the page's own: a request of a page on
     * screen, a tracker's for one, just fails.
     */
    @Test
    fun onlyThePageItselfGetsTheCertificateWarning() {
        SelfSignedServer().use { bad ->
            FixtureServer { path -> if (path == "/") "text/html; charset=utf-8" to "<!doctype html><title>Home</title><p>Home".toByteArray() else null }.use { server ->
                ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                    waitFor(s, "the tab session") { it.graph.tabs.active != null }
                    s.onActivity { it.navigate(server.base, typed = false) }
                    waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == server.base && !it.loading && it.title == "Home" } }

                    s.onActivity { a ->
                        a.graph.tabs.active!!.web!!.evaluateJavascript(
                            "fetch('${bad.base}x', { mode: 'no-cors' }).then(() => 'loaded', () => 'failed').then(r => document.title = r)", null)
                    }
                    waitFor(s, "the request to fail") { it.graph.tabs.active!!.web!!.title == "failed" }
                    s.onActivity { assertNull("no warning over the page", it.graph.tabs.active!!.certHost) }

                    s.onActivity { a -> a.graph.tabs.active!!.web!!.evaluateJavascript("location.href = '${bad.base}'", null) }
                    waitFor(s, "the warning for the page itself") { it.graph.tabs.active!!.certHost == "localhost" }
                }
            }
        }
    }

    @Test
    fun failuresSayWhatHappened() {
        val html = { title: String -> "text/html; charset=utf-8" to "<!doctype html><title>$title</title><p>$title".toByteArray() }
        FixtureServer(statusOf = { if (it == "/gone") 404 else 200 }) { path ->
            when (path) {
                "/" -> html("Home")
                "/gone" -> html("The site's own 404")
                else -> null // 404 with an empty body
            }
        }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }

                // A port nothing listens on.
                val closed = ServerSocket(0).use { it.localPort }
                s.onActivity { it.navigate("http://127.0.0.1:$closed/", typed = false) }
                waitFor(s, "refused to connect") { a -> shownWith(a, a.getString(R.string.x_refused_to_connect, "127.0.0.1")) != null }
                s.onActivity { a -> assertNotNull("the code under the words", shownWith(a, "ERR_CONNECTION_REFUSED")) }

                // A name that cannot exist.
                s.onActivity { it.navigate("http://nothing.invalid/", typed = false) }
                waitFor(s, "can't find") { a -> shownWith(a, a.getString(R.string.can_t_find_x, "nothing.invalid")) != null }

                // An empty 404: our page, and the way to the site's home.
                s.onActivity { it.navigate("${server.base}missing", typed = false) }
                waitFor(s, "page not found") { a -> shownWith(a, a.getString(R.string.page_not_found)) != null }
                s.onActivity { a ->
                    assertNotNull(shownWith(a, "HTTP 404"))
                    click(shownWith(a, a.getString(R.string.go_to_x, "localhost"))!!)
                }
                waitFor(s, "the site's home") { a ->
                    a.graph.tabs.active!!.let { it.url == server.base && !it.loading && it.title == "Home" } &&
                        shownWith(a, a.getString(R.string.page_not_found)) == null
                }

                // A 404 with a page of its own shows that page.
                s.onActivity { it.navigate("${server.base}gone", typed = false) }
                waitFor(s, "the site's own 404") { a -> a.graph.tabs.active!!.let { !it.loading && it.title == "The site's own 404" } }
                SystemClock.sleep(500) // the empty-page check runs after the load
                s.onActivity { a ->
                    assertNull(shownWith(a, a.getString(R.string.page_not_found)))
                    assertNull(a.graph.tabs.active!!.error)
                }
            }
        }
    }

    /**
     * Emulator only: the test turns Wi-Fi and mobile data off. On a phone that cuts wireless adb
     * before the network comes back and leaves the phone offline (7 December 2026, the owner's
     * Redmi), so anything but an emulator skips it.
     */
    @Test
    fun theOfflinePageLoadsAgainWhenTheNetworkIsBack() {
        assumeTrue("turns the network off: emulator only", android.os.Build.HARDWARE == "ranchu" || android.os.Build.HARDWARE == "goldfish")
        val cm = app.getSystemService(ConnectivityManager::class.java)
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            try {
                shell("svc wifi disable")
                shell("svc data disable")
                waitFor(s, "no network") { cm.activeNetwork == null }
                s.onActivity { it.navigate("http://example.com/", typed = false) }
                waitFor(s, "you're offline") { a -> shownWith(a, a.getString(R.string.you_re_offline)) != null }
            } finally {
                shell("svc wifi enable")
                shell("svc data enable")
            }
            waitFor(s, "a working network again", ms = 60_000) {
                cm.activeNetwork?.let(cm::getNetworkCapabilities)?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true
            }
            waitFor(s, "the page, by itself", ms = 60_000) { a ->
                // http:// or, through HTTPS-first, https://.
                a.graph.tabs.active!!.let { it.url?.contains("://example.com/") == true && !it.loading && it.error == null && it.title.isNotEmpty() } &&
                    shownWith(a, a.getString(R.string.you_re_offline)) == null
            }
        }
    }

    private fun shell(command: String) {
        InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command).close()
    }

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

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ms: Long = 20_000, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + ms
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(100)
        }
        var tab = ""
        if (!ok) s.onActivity { a -> a.graph.tabs.active?.let { tab = "url=${it.url} error=${it.error} loading=${it.loading} title=${it.title}" } }
        check(ok) { "timed out waiting for $what ($tab)" }
    }
}
