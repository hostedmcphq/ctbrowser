package com.ctbrowser

import android.os.SystemClock
import android.webkit.HttpAuthHandler
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.profiles.Profiles
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * What clearing a WebView profile takes away (docs/07 §3), on bare WebViews: no screen is needed,
 * so these run on a locked phone too.
 */
@RunWith(AndroidJUnit4::class)
class WebDataTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val views = ArrayList<WebView>()
    private var asked = 0

    @Before
    fun hasProfiles() = main { assumeTrue("this WebView has no profiles", DeviceInfo.multiProfile) }

    @After
    fun close() = main { views.forEach { it.destroy() } }

    /** Page `/seen` keeps [mark] in every store a site has; `/look` says what is there; `/private` needs a sign-in. */
    private fun server(mark: String): FixtureServer {
        lateinit var server: FixtureServer
        server = FixtureServer({ path -> if (path == "/private" && server.headersOf(path)["authorization"] == null) 401 else 200 }) { path ->
            when (path) {
                "/seen" -> "text/html; charset=utf-8" to """<!doctype html><title>…</title><p>$mark</p><script>(async () => {
                    document.cookie = 'c=$mark; max-age=9999';
                    localStorage.setItem('k', '$mark');
                    await navigator.serviceWorker.register('/worker.js');
                    await navigator.serviceWorker.ready;
                    await (await caches.open('c')).put('/kept', new Response('$mark'));
                    document.title = 'kept';
                    })().catch(e => document.title = 'error ' + e)</script>""".toByteArray()
                "/worker.js" -> "text/javascript" to "// $mark\nonactivate = e => e.waitUntil(clients.claim())".toByteArray()
                "/look" -> "text/html; charset=utf-8" to """<!doctype html><title>…</title><script>(async () => {
                    const workers = await navigator.serviceWorker.getRegistrations(), kept = await caches.keys();
                    document.title = [document.cookie, localStorage.getItem('k'), workers.length, kept.length].join('|');
                    })().catch(e => document.title = 'error ' + e)</script>""".toByteArray()
                "/private" -> "text/html; charset=utf-8\r\nWWW-Authenticate: Basic realm=\"r\"" to "<!doctype html><title>in</title>".toByteArray()
                else -> null
            }
        }
        return server
    }

    @Test
    fun theEndOfIncognitoTakesWorkersStoredAnswersAndSignInsToo() = leavesNothing(Profiles.INCOGNITO) { done ->
        app.graph.profiles.endIncognito(app)
        whenMarked(done)
    }

    /** The mark that it is empty comes last; the next start may then delete its folder at once. */
    private fun whenMarked(done: () -> Unit) {
        if (app.graph.profiles.emptied(DeviceInfo.INCOGNITO_PROFILE).exists()) done()
        else app.graph.executor.postDelayed({ whenMarked(done) }, 50)
    }

    @Test
    fun clearingCookiesAndSiteDataTakesThemToo() = leavesNothing(Profiles.MAIN) { done ->
        app.graph.profiles.clearWeb(app, listOf(Profiles.MAIN), cookies = true, cache = true, done)
    }

    /**
     * WebView writes the name of a new profile down seconds after its files, so a run killed in
     * between leaves files that no name leads to, and the next new profile would get them.
     */
    @Test
    fun theStartEmptiesAProfileThatWebViewForgot() {
        val name = "ct_p_forgotten" + SystemClock.elapsedRealtimeNanos()
        val used = File(app.filesDir, "used.$name")
        main {
            used.createNewFile()
            app.graph.profiles.sweep(app)
        }
        waitFor("it to be emptied") { app.graph.profiles.emptied(name).exists() }
        assertFalse(used.exists())
    }

    private fun leavesNothing(profile: String, clear: (done: () -> Unit) -> Unit) {
        val mark = "mark" + SystemClock.elapsedRealtimeNanos()
        server(mark).use { server ->
            val web = view(profile)
            load(web, server.base + "seen", "kept")
            load(web, server.base + "private", "in")
            load(web, server.base + "private", "in")
            assertEquals("the second time it knows the sign-in", 1, asked)
            waitFor("its files, without which this test proves nothing") { webFilesWith(mark).isNotEmpty() }

            var done = false
            main { web.destroy(); clear { done = true } }
            waitFor("the end of it") { done }
            assertEquals(emptyList<String>(), webFilesWith(mark))

            val next = view(profile)
            load(next, server.base + "look", "||0|0")
            assertNull("the server saw no cookie", server.headersOf("/look")["cookie"])
            load(next, server.base + "private", "in")
            assertEquals("the sign-in was forgotten", 2, asked)
            assertFalse("in use again", app.graph.profiles.emptied(DeviceInfo.INCOGNITO_PROFILE).exists() && profile == Profiles.INCOGNITO)
        }
    }

    private fun view(profile: String): WebView {
        lateinit var web: WebView
        main {
            web = WebView(app)
            app.graph.profiles.apply(web, profile)
            web.settings.javaScriptEnabled = true
            web.settings.domStorageEnabled = true
            web.webViewClient = object : WebViewClient() {
                override fun onReceivedHttpAuthRequest(view: WebView, handler: HttpAuthHandler, host: String?, realm: String?) {
                    asked++
                    handler.proceed("name", "word")
                }
            }
            views += web
        }
        return web
    }

    /** Opens [url] and waits until the page's title is [title]. */
    private fun load(web: WebView, url: String, title: String) {
        main { web.loadUrl("about:blank") }
        waitFor("a blank page") { titleOf(web) != title }
        main { web.loadUrl(url) }
        val deadline = SystemClock.uptimeMillis() + 10_000
        while (titleOf(web) != title && SystemClock.uptimeMillis() < deadline) SystemClock.sleep(50)
        assertEquals(url, title, titleOf(web))
    }

    private fun titleOf(web: WebView): String? {
        var title: String? = null
        main { title = web.title }
        return title
    }

    private fun main(work: () -> Unit) = instrumentation.runOnMainSync(work)

    private fun waitFor(what: String, ready: () -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 10_000
        while (!ready()) {
            check(SystemClock.uptimeMillis() < deadline) { "timed out waiting for $what" }
            SystemClock.sleep(100)
        }
    }
}
