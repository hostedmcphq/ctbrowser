package com.ctbrowser

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.Article
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.OmniboxView
import com.ctbrowser.browser.Reader
import com.ctbrowser.browser.ReaderScreen
import com.ctbrowser.browser.SiteButton
import com.ctbrowser.browser.SiteData
import com.ctbrowser.downloads.Download
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Reading and saving (docs/09 §11.4): the simplified view keeps the article and drops the page's
 * clutter, "Cookies and site data" empties one site, and a downloaded page opens offline in a tab.
 */
@RunWith(AndroidJUnit4::class)
class ReadingTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    private val para = "The quiet harbour wakes before the town does. Boats knock against the pier while the first " +
        "gulls circle the fish market, and the baker two streets up opens his shutters to let the smell of bread " +
        "out into the lane. By seven the ferry has gone twice and the café on the corner has run out of chairs."

    private val article = """<!doctype html><meta name=viewport content="width=device-width,initial-scale=1">
        <title>Fixture article</title><body><nav><a href="/">Home</a> <a href="/about">About us</a></nav>
        <aside class="ad">Buy now, limited offer</aside>
        <article><h1>Fixture article</h1><p class="byline">By Ana Writer</p>
        ${(1..5).joinToString("") { "<p>$para ($it)</p>" }}</article></body>"""

    private val short = """<!doctype html><title>Fixture</title><p>Just a line.</p>"""

    private val site = """<!doctype html><title>Fixture</title><script>
        document.cookie='first=1; path=/';document.cookie='second=2; path=/';localStorage.setItem('k','v')</script><p>Site</p>"""

    private fun server(saved: String = "Fixture") = FixtureServer { path ->
        val html = when (path) {
            "/article" -> article
            "/short" -> short
            "/site" -> site
            "/saved" -> "<!doctype html><title>$saved</title><p>Kept for later</p>"
            else -> null
        }
        html?.let { "text/html; charset=utf-8" to it.toByteArray() }
    }

    @Test
    fun anArticleOffersTheSimplifiedViewWithoutTheClutter() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                open(s, server.base + "short", "Fixture")
                SystemClock.sleep(500)
                s.onActivity { assertFalse("a page of one line is no article", it.graph.tabs.active!!.readerable) }

                open(s, server.base + "article", "Fixture article")
                waitFor(s, "the reader check") { it.graph.tabs.active!!.readerable }

                var found: Article? = null
                var parsed = false
                s.onActivity { a -> Reader.parse(a, a.graph.tabs.active!!.web!!) { found = it; parsed = true } }
                waitFor(s, "Readability") { parsed }
                val art = found!!
                assertEquals("Fixture article", art.title)
                assertTrue(art.html.contains("quiet harbour"))
                assertFalse("the ad stays out", art.html.contains("Buy now"))
                assertFalse("the menu stays out", art.html.contains("About us"))
                var page = ""
                s.onActivity { a -> page = Reader.page(art, a.palette, server.base + "article") }
                assertTrue("the reader page runs no script", page.contains("default-src 'none'"))

                s.onActivity { a -> a.openReader(a.graph.tabs.active!!) }
                waitFor(s, "the simplified view") { it.navigator.top is ReaderScreen }
                waitFor(s, "the site in its bar") { a -> find(a.window.decorView) { it is TextView && it.text.toString() == "localhost" } != null }
                s.onActivity { it.navigator.pop() }
                waitFor(s, "the page again") { it.navigator.top == null }
            }
        }
    }

    @Test
    fun deletingSiteDataEmptiesCookiesAndStorage() {
        server().use { server ->
            val url = server.base + "site"
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                open(s, url, "Fixture")
                waitFor(s, "the cookies") { SiteData.cookieNames(url, it.graph.profiles).containsAll(listOf("first", "second")) }

                var done = false
                s.onActivity { a -> SiteData.delete(url, a.graph.tabs.active!!.web, a.graph.profiles) { done = true } }
                waitFor(s, "the delete") { done }
                s.onActivity { a -> assertTrue(SiteData.cookieNames(url, a.graph.profiles).isEmpty()) }

                var stored: String? = null
                s.onActivity { a -> a.graph.tabs.active!!.web!!.evaluateJavascript("localStorage.getItem('k')") { stored = it } }
                waitFor(s, "localStorage") { stored != null }
                assertEquals("null", stored)
            }
        }
    }

    @Test
    fun aDownloadedPageOpensOfflineInANewTab() {
        val title = "Saved fixture ${UUID.randomUUID().toString().take(8)}"
        server(title).use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                open(s, server.base + "saved", title)
                s.onActivity { a -> a.savePage(a.graph.tabs.active!!) }

                val gateway = app.graph.downloads
                // The gateway answers on its own thread: each poll asks, a later one reads the answer.
                var saved: Download? = null
                waitFor(s, "the saved page in Downloads") {
                    gateway.refresh { r -> r.getOrNull()?.firstOrNull { d -> d.fileName == "$title.mht" }?.let { saved = it } }
                    saved != null
                }
                assertTrue(gateway.isOfflinePage(saved!!))

                s.onActivity { it.openOffline(saved!!) }
                waitFor(s, "the offline copy") { a ->
                    a.graph.tabs.active!!.let { t -> t.url.orEmpty().let { it.startsWith("file://") && it.contains("/offline/") } && !t.loading && t.title == title }
                }

                val latch = CountDownLatch(1)
                InstrumentationRegistry.getInstrumentation().runOnMainSync { gateway.remove(saved!!, withFile = true) { latch.countDown() } }
                latch.await(10, TimeUnit.SECONDS)
            }
        }
    }

    /**
     * One site button (docs/decisions/2026-12-07-omnibox-satu-tombol.md): the warning icon on http
     * and the tune icon on https, the blocked count as a badge, no reader button in the omnibox,
     * and the site sheet offers the simplified view on an article only.
     */
    @Test
    fun theSiteButtonHoldsTheCountAndTheSimplifiedView() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                open(s, server.base + "short", "Fixture")
                s.onActivity { a ->
                    val site = find(a.window.decorView) { it is SiteButton } as SiteButton
                    assertEquals("http is not secure", R.drawable.ic_gpp_maybe, site.iconRes)
                    assertTrue(site.contentDescription.startsWith(a.getString(R.string.not_secure_site_information)))
                    assertNull("no reader button in the omnibox", find(a.window.decorView) { it.contentDescription == a.getString(R.string.show_simplified_view) })
                    site.set(12, true)
                    assertEquals("12", site.badgeText)
                    assertTrue(site.contentDescription.endsWith(a.resources.getQuantityString(R.plurals.ads_blocked_on_page, 12, "12")))
                    site.set(150, true)
                    assertEquals("99+", site.badgeText)
                    site.set(0, true)
                    assertNull(site.badgeText)
                    site.set(5, false)
                    assertNull("no badge while blocking is off for the site", site.badgeText)
                    val omnibox = find(a.window.decorView) { it is OmniboxView } as OmniboxView
                    omnibox.showUrl("https://example.com/", false)
                    assertEquals("https is the tune icon", R.drawable.ic_tune, site.iconRes)
                    omnibox.showUrl(server.base + "short", false)
                    site.performClick()
                }
                waitFor(s, "the site sheet") { a -> shown(a, a.getString(R.string.block_ads_on_this_site)) }
                s.onActivity { a -> assertFalse("no article, no simplified view", shown(a, a.getString(R.string.simplified_view))) }
            }
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                open(s, server.base + "article", "Fixture article")
                waitFor(s, "the reader check") { it.graph.tabs.active!!.readerable }
                s.onActivity { a -> find(a.window.decorView) { it is SiteButton }!!.performClick() }
                waitFor(s, "the simplified view row") { a -> shown(a, a.getString(R.string.simplified_view)) }
                s.onActivity { a ->
                    var row: View? = find(a.window.decorView) { it is TextView && it.isShown && it.text.toString() == a.getString(R.string.simplified_view) }
                    while (row != null && !row.isClickable) row = row.parent as? View
                    row!!.performClick()
                }
                waitFor(s, "the simplified view") { it.navigator.top is ReaderScreen }
            }
        }
    }

    private fun shown(a: BrowserActivity, text: String) =
        find(a.window.decorView) { it is TextView && it.isShown && it.text.toString() == text } != null

    private fun open(s: ActivityScenario<BrowserActivity>, url: String, title: String) {
        waitFor(s, "the tab session") { it.graph.tabs.active != null }
        s.onActivity { it.navigate(url, typed = true) }
        waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == url && !it.loading && it.title == title } }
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
