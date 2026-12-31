package com.ctbrowser

import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.Core
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Gate G2 in the native app (docs/08 §5): on a page served from this process, network rules
 * block (`FastInterceptor`), host CSS and generic CSS hide, and a uBO scriptlet runs before the
 * page's own scripts (`HostScripts`). The browser pipeline is the real one; only the list is a
 * fixture, the only enabled list.
 */
@RunWith(AndroidJUnit4::class)
class AdblockPageTest {
    private lateinit var server: FixtureServer
    private lateinit var page: String

    /** The lists that were on before the test, and the fixture list it adds. */
    private val wasOn = mutableListOf<String>()
    private var custom: String? = null

    @Before
    fun setUp() {
        // A fresh install shows the welcome screen over the browser, and Back would close it.
        val app = androidx.test.core.app.ApplicationProvider.getApplicationContext<CtApp>()
        val welcomed = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { welcomed.countDown() } }
        welcomed.await(10, TimeUnit.SECONDS)
        val lists = Core.unwrap(CtCore.call("filters.listFilters", "{}")) as JSONArray
        for (i in 0 until lists.length()) {
            val list = lists.getJSONObject(i)
            val id = list.getString("id")
            if (list.optBoolean("enabled")) wasOn += id
            call("filters.setListEnabled", JSONObject().put("id", id).put("enabled", false))
        }
        val id = (call("filters.addCustomList", JSONObject().put("url", LIST_URL)) as JSONObject).getString("id")
        custom = id
        call("filters.setListEnabled", JSONObject().put("id", id).put("enabled", true))
        Core.unwrap(CtCore.applyList(id, 200, LIST.toByteArray(), null, null))
        rebuild()

        server = FixtureServer { path ->
            when (path) {
                "/" -> "text/html; charset=utf-8" to PAGE.toByteArray()
                "/content.js" -> "application/javascript" to "window.contentRan = true;".toByteArray()
                "/ads/ad.js" -> "application/javascript" to "window.adRan = true;".toByteArray()
                "/ads/pixel.gif" -> "image/gif" to PIXEL
                "/popup" -> "text/html; charset=utf-8" to newTabLink("https://pop-ad.example/offer").toByteArray()
                "/link" -> "text/html; charset=utf-8" to newTabLink("/other").toByteArray()
                "/tracklink" -> "text/html; charset=utf-8" to newTabLink("/other?bi_track=1").toByteArray()
                "/other" -> "text/html; charset=utf-8" to "<!doctype html><title>Other</title><p>Other page</p>".toByteArray()
                else -> null
            }
        }
        page = server.base
    }

    /** The lists as they were: the fixture list's `||127.0.0.1^` would block later tests' servers. */
    @After
    fun tearDown() {
        server.close()
        custom?.let { call("filters.setListEnabled", JSONObject().put("id", it).put("enabled", false)) }
        for (id in wasOn) call("filters.setListEnabled", JSONObject().put("id", id).put("enabled", true))
        rebuild()
    }

    @Test
    fun adsOnTheFixturePageAreBlockedAndHidden() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.navigate(page, typed = true) }
            waitFor(s, "the fixture page") { a ->
                val tab = a.graph.tabs.active!!
                tab.url == page && !tab.loading && tab.progress >= 100
            }
            // The generic script batches names after 120 ms and answers through the core lane.
            SystemClock.sleep(1000)

            val state = js(s, "location.href + ' ' + document.title + ' ' + document.readyState")
            assertEquals("first-party content loads ($state)", "true", js(s, "window.contentRan === true"))
            assertEquals("/ads/ad.js is blocked", "false", js(s, "window.adRan === true"))
            assertEquals("/ads/pixel.gif is blocked", "0", js(s, "document.getElementById('pixel').naturalWidth"))
            assertEquals("host CSS", "\"none\"", js(s, "getComputedStyle(document.getElementById('host-ad')).display"))
            assertEquals("generic CSS", "\"none\"", js(s, "getComputedStyle(document.getElementById('generic-ad')).display"))
            assertEquals("scriptlet ran first", "\"true\"", js(s, "window.ctScriptletSeen"))
            assertEquals("content stays visible", "\"block\"", js(s, "getComputedStyle(document.getElementById('body')).display"))
        }
    }

    /**
     * A blocked request fails, as in other blockers: a page (or an ad-block test) that asks gets an
     * error and not an empty answer that looks like success. A blocked frame stays an empty box
     * instead of WebView's error page. What a page asks for after it loaded counts on the badge too.
     */
    @Test
    fun aBlockedRequestFailsAndCountsAfterThePageLoaded() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.navigate(page, typed = true) }
            waitFor(s, "the fixture page") { a ->
                a.graph.tabs.active!!.let { it.url == page && !it.loading && it.progress >= 100 }
            }
            SystemClock.sleep(1500) // past the last look a loading page's count gets
            var before = 0
            s.onActivity { before = it.graph.tabs.active!!.blocked }

            js(s, LATE_REQUESTS)
            val deadline = SystemClock.uptimeMillis() + 10_000
            while (js(s, "window.late.length") != "6" && SystemClock.uptimeMillis() < deadline) SystemClock.sleep(100)
            assertEquals("what the page saw", "\"fetch:failed head:failed own:200 script:error image:error frame:empty\"", js(s, "window.late.join(' ')"))
            waitFor(s, "the badge to count the 5 late requests after $before") { it.graph.tabs.active!!.blocked == before + 5 }
        }
    }

    /**
     * A script a list replaces loads for a tag that asks with `crossorigin` too, as Google's own ad
     * snippet does: without the header the page would get an error and take it for an ad blocker.
     */
    @Test
    fun aReplacedScriptLoadsFromAnotherSite() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.navigate(page, typed = true) }
            waitFor(s, "the fixture page") { a ->
                a.graph.tabs.active!!.let { it.url == page && !it.loading && it.progress >= 100 }
            }
            js(s, SWAPPED)
            val deadline = SystemClock.uptimeMillis() + 10_000
            while (js(s, "window.swaps.length") != "2" && SystemClock.uptimeMillis() < deadline) SystemClock.sleep(100)
            assertEquals("\"plain:loaded crossorigin:loaded\"", js(s, "window.swaps.join(' ')"))
        }
    }

    /** A page goes on asking behind another tab: its count is up to date when it shows again. */
    @Test
    fun whatATabBlockedInTheBackgroundShowsWhenItComesBack() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.navigate(page, typed = true) }
            waitFor(s, "the fixture page") { a ->
                a.graph.tabs.active!!.let { it.url == page && !it.loading && it.progress >= 100 }
            }
            SystemClock.sleep(1500)
            var id = ""
            var before = 0
            s.onActivity { a -> a.graph.tabs.active!!.let { id = it.id; before = it.blocked } }
            js(s, "setTimeout(() => { for (let i = 0; i < 3; i++) fetch('/ads/late' + i, { mode: 'no-cors' }).catch(() => {}); }, 1000)")
            s.onActivity { it.graph.tabs.open() }
            SystemClock.sleep(3500)
            s.onActivity { it.graph.tabs.activate(id) }
            waitFor(s, "the badge to count 3 more than $before") { it.graph.tabs.active!!.let { t -> t.id == id && t.blocked == before + 3 } }
        }
    }

    /**
     * Pages through the filters (docs/09 §3.7): a tracking parameter goes before the page loads, a
     * page whose site a rule blocks waits behind "This page is blocked" (typed or reached by a
     * link), Go back returns to the page before, and Open anyway loads it.
     */
    @Test
    fun blockedSitesWaitBehindTheirPageAndTrackingParametersGo() {
        // The same server under another name: `||127.0.0.1^` blocks it, `localhost` stays open.
        val blocked = page.replace("localhost", "127.0.0.1")
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.navigate(page + "?bi_track=1&keep=2", typed = true) }
            waitFor(s, "the page without bi_track") { a ->
                a.graph.tabs.active!!.let { it.url == page + "?keep=2" && !it.loading }
            }

            s.onActivity { it.navigate(blocked, typed = true) }
            waitFor(s, "the blocked page") { it.graph.tabs.active!!.blockedPage == blocked }
            s.onActivity { it.back() }
            waitFor(s, "the page before") { a -> a.graph.tabs.active!!.let { it.blockedPage == null && it.url == page + "?keep=2" } }

            s.onActivity { a -> a.graph.tabs.active!!.web!!.evaluateJavascript("location.href='$blocked'", null) }
            waitFor(s, "the blocked page from a link") { it.graph.tabs.active!!.blockedPage == blocked }
            s.onActivity { a ->
                val open = a.getString(R.string.open_anyway)
                find(a.window.decorView) { it is android.widget.TextView && it.text.toString() == open }!!.performClick()
            }
            waitFor(s, "the page, opened anyway") { a ->
                a.graph.tabs.active!!.let { it.blockedPage == null && it.url == blocked && !it.loading }
            }
        }
    }

    /**
     * Pop-ups (docs/09 §3.7): a tap that opens an ad in a new tab closes it again at once, counts
     * on the page's shield and leaves the page in view; a link to an ordinary page in a new tab
     * opens as before.
     */
    @Test
    fun popUpAdsCloseAndOtherNewTabsOpen() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.navigate(page + "popup", typed = true) }
            waitFor(s, "the page with the ad link") { a ->
                a.graph.tabs.active!!.let { it.url == page + "popup" && !it.loading && it.progress >= 100 }
            }
            var before = 0
            var opener = 0
            s.onActivity { a -> before = a.graph.tabs.tabs.size; opener = a.graph.tabs.active!!.runtimeId }
            tapPage(s)
            waitFor(s, "the ad counted") { (CtCore.tabStats(opener) ushr 32) >= 1 }
            SystemClock.sleep(500)
            s.onActivity { a ->
                assertEquals("the ad tab is gone", before, a.graph.tabs.tabs.size)
                assertEquals("the page stays in view", page + "popup", a.graph.tabs.active!!.url)
            }

            s.onActivity { it.navigate(page + "link", typed = true) }
            waitFor(s, "the page with an ordinary link") { a ->
                a.graph.tabs.active!!.let { it.url == page + "link" && !it.loading && it.progress >= 100 }
            }
            tapPage(s)
            waitFor(s, "the linked page in a new tab") { a ->
                a.graph.tabs.tabs.size == before + 1 && a.graph.tabs.active!!.let { it.url == page + "other" && !it.loading }
            }
        }
    }

    /**
     * A link that opens a new tab with a tracking parameter (bishare.app's "Download on Google
     * Play"): the new tab loads the address without it, and WebView keeps running. Loading the
     * clean address inside shouldOverrideUrlLoading of a new window crashed WebView 158.
     */
    @Test
    fun aNewTabLinkWithATrackingParameterOpensWithoutIt() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.navigate(page + "tracklink", typed = true) }
            waitFor(s, "the page with the tracking link") { a ->
                a.graph.tabs.active!!.let { it.url == page + "tracklink" && !it.loading && it.progress >= 100 }
            }
            var before = 0
            s.onActivity { a -> before = a.graph.tabs.tabs.size }
            tapPage(s)
            waitFor(s, "the clean page in a new tab") { a ->
                a.graph.tabs.tabs.size == before + 1 && a.graph.tabs.active!!.let { it.url == page + "other" && !it.loading }
            }
        }
    }

    @Test
    fun aLinkThatOpensATabShowsThePageNotTheNewTabPage() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.navigate(page + "link", typed = true) }
            waitFor(s, "the page with an ordinary link") { a ->
                a.graph.tabs.active!!.let { it.url == page + "link" && !it.loading && it.progress >= 100 }
            }
            // Every change while the opened tab shows, after the browser has drawn its state.
            var sawNewTabPage = false
            var opener = ""
            var onTabs: (() -> Unit)? = null
            var onPage: ((com.ctbrowser.tabs.Tab) -> Unit)? = null
            s.onActivity { a ->
                opener = a.graph.tabs.active!!.id
                val look = {
                    if (a.graph.tabs.active?.id != opener && find(a.window.decorView) { it is com.ctbrowser.browser.NewTabView } != null) sawNewTabPage = true
                }
                onTabs = look
                onPage = { _ -> look() }
                a.graph.tabs.addTabsListener(look)
                a.graph.tabs.addPageListener(onPage!!)
            }
            try {
                tapPage(s)
                waitFor(s, "the linked page in a new tab") { a ->
                    a.graph.tabs.active!!.let { it.id != opener && it.url == page + "other" && !it.loading }
                }
            } finally {
                // The tab store lives as long as the process: later tests must not run these.
                s.onActivity { a -> onTabs?.let(a.graph.tabs::removeTabsListener); onPage?.let(a.graph.tabs::removePageListener) }
            }
            assertEquals("the new tab page showed before the linked page", false, sawNewTabPage)
        }
    }

    /** A real tap in the middle of the page, so the page acts on a user gesture. */
    private fun tapPage(s: ActivityScenario<BrowserActivity>) {
        val at = IntArray(2)
        var size = 0 to 0
        s.onActivity { a -> a.graph.tabs.active!!.web!!.let { it.getLocationOnScreen(at); size = it.width to it.height } }
        val x = at[0] + size.first / 2f
        val y = at[1] + size.second / 2f
        val down = SystemClock.uptimeMillis()
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        instrumentation.sendPointerSync(android.view.MotionEvent.obtain(down, down, android.view.MotionEvent.ACTION_DOWN, x, y, 0))
        instrumentation.sendPointerSync(android.view.MotionEvent.obtain(down, down + 50, android.view.MotionEvent.ACTION_UP, x, y, 0))
    }

    private fun find(v: android.view.View, match: (android.view.View) -> Boolean): android.view.View? {
        if (v.isShown && match(v)) return v
        if (v is android.view.ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), match)?.let { return it }
        return null
    }

    private fun js(s: ActivityScenario<BrowserActivity>, source: String): String {
        val latch = CountDownLatch(1)
        var result = ""
        s.onActivity { a ->
            a.graph.tabs.active!!.web!!.evaluateJavascript(source) { result = it; latch.countDown() }
        }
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

    /** The app may be building its own engine at start: retry while the build lock is held. */
    private fun rebuild() {
        val deadline = SystemClock.uptimeMillis() + 30_000
        while (true) {
            val answer = JSONObject(CtCore.call("filters.rebuildEngine", "{}"))
            if (answer.has("ok")) return
            check(SystemClock.uptimeMillis() < deadline) { "engine build: $answer" }
            SystemClock.sleep(200)
        }
    }

    private fun call(method: String, args: JSONObject) = Core.unwrap(CtCore.call(method, args.toString()))

    private companion object {
        const val LIST_URL = "https://bi-fixture.test/g2.txt"

        /** A 1×1 GIF: served, it would load with a natural width of 1. */
        val PIXEL: ByteArray = android.util.Base64.decode("R0lGODlhAQABAIAAAP///wAAACH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==", 0)

        /** Five requests a rule blocks and one of the page's own; `window.late` says how each ended. */
        val LATE_REQUESTS = """
            window.late = [];
            (async () => {
              const ask = (path, options) => fetch(path, options).then(r => r.status, () => 'failed');
              const load = (tag, src) => new Promise(done => {
                const e = document.createElement(tag);
                e.onload = () => done('loaded');
                e.onerror = () => done('error');
                e.src = src;
                document.body.append(e);
                if (tag === 'iframe') e.onload = () => done(e.contentDocument?.body?.innerText === '' ? 'empty' : 'error page');
              });
              late.push('fetch:' + await ask('/ads/late.json', { mode: 'no-cors' }));
              late.push('head:' + await ask('/ads/late.html', { method: 'HEAD', mode: 'no-cors' }));
              late.push('own:' + await ask('/content.js'));
              late.push('script:' + await load('script', '/ads/late.js'));
              late.push('image:' + await load('img', '/ads/late.gif'));
              late.push('frame:' + await load('iframe', '/ads/frame.html'));
            })();
        """.trimIndent()

        /** The script the list replaces, asked for with and without `crossorigin`. */
        val SWAPPED = """
            window.swaps = [];
            (async () => {
              for (const cors of [null, 'anonymous']) await new Promise(done => {
                const e = document.createElement('script');
                e.crossOrigin = cors;
                e.onload = () => done(swaps.push((cors ? 'crossorigin' : 'plain') + ':loaded'));
                e.onerror = () => done(swaps.push((cors ? 'crossorigin' : 'plain') + ':error'));
                e.src = 'https://swapped-ad.example/ads-lib.js?' + cors;
                document.body.append(e);
              });
            })();
        """.trimIndent()

        val LIST = """
            ! Title: G2 fixture list
            /ads/*
            localhost##.sponsored
            ##.ad-banner
            localhost##+js(set-constant, ctTestFlag, true)
            ||127.0.0.1^
            ${'$'}removeparam=bi_track
            ||pop-ad.example^${'$'}popup
            ||swapped-ad.example^${'$'}script,redirect=noop.js
        """.trimIndent()

        /** A page that is one big link opening [href] in a new tab. */
        fun newTabLink(href: String) = """
            <!doctype html><meta name="viewport" content="width=device-width, initial-scale=1">
            <title>Link</title>
            <a href="$href" target="_blank" style="display:block;height:100vh">Open</a>
        """.trimIndent()

        val PAGE = """
            <!doctype html>
            <html lang="en">
            <head>
            <meta charset="utf-8">
            <meta name="viewport" content="width=device-width, initial-scale=1">
            <title>CTBrowser fixture</title>
            <script src="/ads/ad.js"></script>
            <script src="/content.js"></script>
            </head>
            <body>
            <h1 id="headline">Fixture article</h1>
            <div class="ad-banner" id="generic-ad">Generic ad box</div>
            <div class="sponsored" id="host-ad">Host-specific ad box</div>
            <img id="pixel" src="/ads/pixel.gif" alt="">
            <p id="body">Article text.</p>
            <script>
              window.ctScriptletSeen = typeof ctTestFlag === 'undefined' ? 'unset' : String(ctTestFlag);
            </script>
            </body>
            </html>
        """.trimIndent()
    }
}
