package com.ctbrowser

import android.graphics.Bitmap
import android.os.SystemClock
import android.util.Base64
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.Reader
import com.ctbrowser.browser.ReaderScreen
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Data saver (docs/superpowers/specs/2026-12-19-data-saver-design.md): what a page still asks the network for. */
@RunWith(AndroidJUnit4::class)
class DataSaverTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    private fun set(key: String, value: Any) {
        val latch = CountDownLatch(1)
        instrumentation.runOnMainSync { app.graph.settings.set(key, value) { latch.countDown() } }
        check(latch.await(10, TimeUnit.SECONDS)) { "$key was not saved" }
    }

    @Before
    fun fresh() {
        set("onboarding_done", true)
        set("images", "always")
        set("data_saver", "off")
    }

    @After
    fun off() = set("data_saver", "off")

    /** Page `/x` shows `/x.png`, starts `/x.mp4` by itself and would load `/x-ahead.mp4` and the sound `/x-sound.mp4` ahead. */
    private fun server() = FixtureServer { path ->
        when {
            path == "/fed" -> "text/html; charset=utf-8" to FED.toByteArray()
            path == "/boxes" -> "text/html; charset=utf-8" to BOXES.toByteArray()
            path == "/worker" -> "text/html; charset=utf-8" to WORKER_PAGE.toByteArray()
            path == "/worker.js" -> "text/javascript" to WORKER.toByteArray()
            path == "/gone.png" -> null
            path.endsWith(".png") -> "image/png" to PIC
            path.endsWith(".mp4") -> "video/mp4" to CLIP
            path.count { it == '/' } == 1 && path.length > 1 && '.' !in path -> "text/html; charset=utf-8" to
                ("<!doctype html><title>page $path</title><meta name=viewport content='width=device-width'><body style='margin:0'>" +
                    "<video id=v autoplay muted loop playsinline style='display:block;width:300px;height:200px' src='$path.mp4'></video>" +
                    "<img id=p width=100 height=100 src='$path.png'><video id=w preload=auto muted width=100 src='$path-ahead.mp4'></video>" +
                    "<script>var sound = new Audio('$path-sound.mp4')</script>").toByteArray()
            else -> null
        }
    }

    private fun FixtureServer.asked(path: String) = headersOf(path).isNotEmpty()

    /** Images and videos the data saver held in the last 7 days, as Ad blocking counts them. */
    private fun heldThisWeek(): Int =
        (app.graph.core.call("adblock.statsSummary", JSONObject().put("days", 7)) as org.json.JSONArray)
            .let { a -> (0 until a.length()).sumOf { a.getJSONObject(it).getInt("held") } }

    @Test
    fun imagesAndVideosWaitUntilAllowedOrTapped() {
        server().use { web ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                open(s, web, "/before")
                waitJs(s, "the page as always", "!v.paused && p.naturalWidth > 0")
                assertTrue(web.asked("/before-ahead.mp4") && web.asked("/before-sound.mp4"))

                set("data_saver", "always")
                open(s, web, "/held")
                SystemClock.sleep(1500)
                assertEquals("\"true 0 true\"", js(s, "v.paused + ' ' + p.naturalWidth + ' ' + w.paused"))
                for (file in listOf("/held.png", "/held.mp4", "/held-ahead.mp4", "/held-sound.mp4")) assertTrue("$file stays on the server", !web.asked(file))

                // A tap on the video plays it, and only it.
                tap(s, 150f, 100f)
                waitJs(s, "the tapped video", "!v.paused && v.currentTime > 0")
                assertTrue(!web.asked("/held-ahead.mp4"))

                set("data_saver", "off")
                open(s, web, "/after")
                waitJs(s, "the page as before", "!v.paused && p.naturalWidth > 0")
                s.onActivity { it.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    /** Menu › Show everything on this site: images and videos, now and on the next visit, until Undo. */
    @Test
    fun oneSiteCanShowEverything() {
        server().use { web ->
            try {
                ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                    waitFor(s, "the tab session") { it.graph.tabs.active != null }
                    val row = R.string.show_everything_on_this_site
                    fun menuHasRow(): Boolean {
                        s.onActivity { a -> find(a.window.decorView) { it.contentDescription == a.getString(R.string.menu) }!!.performClick() }
                        waitFor(s, "the menu") { a -> shown(a, R.string.desktop_site) != null }
                        var there = false
                        s.onActivity { a -> there = shown(a, row) != null }
                        return there
                    }
                    fun closeMenu() {
                        s.onActivity { it.back() }
                        waitFor(s, "the closed menu") { a -> shown(a, R.string.desktop_site) == null }
                    }
                    open(s, web, "/free")
                    assertTrue("nothing is held", !menuHasRow())
                    closeMenu()

                    set("data_saver", "always")
                    open(s, web, "/one")
                    SystemClock.sleep(1500)
                    assertTrue(!web.asked("/one.png") && !web.asked("/one.mp4"))
                    assertTrue("the page is held", menuHasRow())
                    s.onActivity { a -> click(shown(a, row)!!) }
                    waitJs(s, "the page in full", "!v.paused && v.currentTime > 0 && p.naturalWidth > 0")
                    assertTrue(web.asked("/one-ahead.mp4"))
                    waitFor(s, "the message") { a -> shown(a, R.string.undo) != null }

                    s.onActivity { a -> click(shown(a, R.string.undo)!!) }
                    waitJs(s, "the page held again", "v.paused && p.naturalWidth === 0 && document.readyState === 'complete'")
                    assertTrue("held again", menuHasRow())
                    s.onActivity { a -> click(shown(a, row)!!) }
                    waitJs(s, "the page in full again", "!v.paused && p.naturalWidth > 0")

                    open(s, web, "/two")
                    waitJs(s, "the next visit", "!v.paused && v.currentTime > 0 && p.naturalWidth > 0")
                    assertTrue("nothing is held here now", !menuHasRow())
                    closeMenu()

                    // A link from there to another site, which is held as before.
                    js(s, "location.href = '${web.base.replace("localhost", "127.0.0.1")}other'")
                    waitJs(s, "the other site", "location.pathname === '/other' && document.readyState === 'complete'")
                    SystemClock.sleep(1500)
                    assertTrue(!web.asked("/other.png") && !web.asked("/other.mp4") && !web.asked("/other-ahead.mp4"))
                    assertTrue("the other site is held", menuHasRow())
                    closeMenu()
                    js(s, "history.back()")
                    waitJs(s, "the first site again", "location.pathname === '/two' && !v.paused && v.currentTime > 0")
                    s.onActivity { it.graph.tabs.closeAll(incognito = false) }
                }
            } finally {
                app.graph.core.call("sites.resetSiteSettings", JSONObject().put("url_or_host", web.base))
            }
        }
    }

    /**
     * Each held image is a box in its shape with its words. A tap loads the one it is on; in a link
     * the tap stays the link's, and a long press has Load image
     * (docs/superpowers/specs/2026-12-31-image-boxes-design.md).
     */
    @Test
    fun aHeldImageIsABoxUntilItIsLetThrough() {
        server().use { web ->
            set("data_saver", "mobile")
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                fun network(metered: Boolean) = s.onActivity { it.webviews.metered = { metered }; it.webviews.networkChanged() }
                network(metered = true)
                val before = heldThisWeek()
                open(s, web, "/boxes")
                until(s, "the boxes", "[a, b, g].every(box) && lost === 0")
                SystemClock.sleep(1500)
                for (file in listOf("/a.png", "/b.png", "/gone.png")) assertTrue("$file stays on the server", !web.asked(file))
                val counted = SystemClock.uptimeMillis() + 20_000
                while (heldThisWeek() != before + 3 && SystemClock.uptimeMillis() < counted) SystemClock.sleep(100)
                assertEquals("their count", before + 3, heldThisWeek())
                s.onActivity { it.openScreen("adblock") }
                val line = app.getString(R.string.images_and_videos_held_this_week, com.ctbrowser.core.Format.digits(before + 3))
                waitFor(s, "the week's line") { a -> find(a.window.decorView) { it is TextView && it.text.toString() == line } != null }
                s.onActivity { it.navigator.pop() }
                // The screen takes 150 ms to leave, and a tap in that time is its own.
                waitFor(s, "the page without the screen") { a -> find(a.window.decorView) { it is TextView && it.text.toString() == line } == null }
                assertEquals("\"300 × 150\"", js(s, "a.getBoundingClientRect().width + ' × ' + a.getBoundingClientRect().height"))
                until(s, "its description", "decodeURIComponent(a.style.content).includes('Boats &amp; &lt;gulls>')")

                tap(s, 150f, 75f)
                until(s, "the tapped image", "a.naturalWidth > 0 && !box(a) && a.style.height === 'auto'")
                assertTrue(!web.asked("/b.png"))

                // The box in the link: a long press, then its row.
                val (x, y) = middle(s, "b")
                s.onActivity { a -> press(a, x, y) }
                waitFor(s, "the image's menu") { a -> shown(a, R.string.load_image) != null && shown(a, R.string.open_in_new_tab) != null }
                s.onActivity { a -> click(shown(a, R.string.load_image)!!) }
                until(s, "the image in the link", "b.naturalWidth > 0 && !box(b)")
                assertTrue(!web.asked("/gone.png"))
                waitFor(s, "the closed menu") { a -> shown(a, R.string.open_in_new_tab) == null }

                middle(s, "g").let { (x, y) -> tap(s, x, y) }
                until(s, "an image that is not there", "lost === 1 && !box(g)")

                // On Wi-Fi all that wait come at once; the next page waits for nothing.
                js(s, "var late = new Image(); late.src = '/late.png'; document.body.append(late); 1")
                until(s, "the late box", "box(late)")
                assertTrue(!web.asked("/late.png"))
                network(metered = false)
                until(s, "the late image", "late.naturalWidth > 0 && !box(late)")

                network(metered = true)
                open(s, web, "/boxes")
                until(s, "the boxes again", "[a, b, g].every(box)")
                tap(s, 100f, 200f)
                waitFor(s, "the link") { a -> a.graph.tabs.active!!.title == "page /next" }
                s.onActivity { it.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    /** A site whose service worker fetches its images: they come past the page's own requests. */
    @Test
    fun imagesOfAServiceWorkerWaitToo() {
        server().use { web ->
            set("data_saver", "always")
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                open(s, web, "/worker")
                until(s, "the service worker", "!!navigator.serviceWorker.controller")
                js(s, "var p = new Image(); p.src = '/through.png'; document.body.append(p); 1")
                until(s, "the box", "box(p)")
                assertTrue("/through.png stays on the server", !web.asked("/through.png"))
                s.onActivity { a -> a.webviews.showImage(a.graph.tabs.active!!, web.base + "through.png") }
                until(s, "the image", "p.naturalWidth > 0 && !box(p)")
                js(s, "navigator.serviceWorker.getRegistrations().then(all => all.forEach(r => r.unregister())); 1")
                s.onActivity { it.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    @Test
    fun playersThatFeedThemselvesWaitForATapToo() {
        server().use { web ->
            set("data_saver", "always")
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                open(s, web, "/fed")
                SystemClock.sleep(1500)
                assertEquals("\"0 NotAllowedError\"", js(s, "opened + ' ' + said"))
                for (file in listOf("/fed.mp4", "/fed-ahead.mp4")) assertTrue("$file stays on the server", !web.asked(file))

                tap(s, 150f, 100f)
                waitJs(s, "the film it feeds", "!v.paused && v.currentTime > 0 && opened === 1")
                assertTrue(!web.asked("/fed-ahead.mp4"))
                tap(s, 150f, 300f)
                waitJs(s, "the video that waits for its data", "!w.paused && w.currentTime > 0")
                s.onActivity { it.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    @Test
    fun onMobileDataItFollowsTheNetwork() {
        server().use { web ->
            set("data_saver", "mobile")
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                fun network(metered: Boolean) = s.onActivity { it.webviews.metered = { metered }; it.webviews.networkChanged() }
                network(metered = false)
                open(s, web, "/wifi")
                waitJs(s, "the page on Wi-Fi", "!v.paused && p.naturalWidth > 0")

                network(metered = true)
                open(s, web, "/cell")
                SystemClock.sleep(1500)
                for (file in listOf("/cell.png", "/cell.mp4", "/cell-ahead.mp4", "/cell-sound.mp4")) assertTrue("$file stays on the server", !web.asked(file))

                // Back on Wi-Fi the held image comes by itself.
                network(metered = false)
                waitJs(s, "the held image", "p.naturalWidth > 0")
                s.onActivity { it.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    /**
     * The article of a held page shows without its images, and a video in it waits for play. Once the
     * network costs nothing, its image comes by itself, as on the page.
     */
    @Test
    fun theSimplifiedViewHoldsThemToo() {
        FixtureServer { path ->
            when (path) {
                "/story" -> "text/html; charset=utf-8" to STORY.toByteArray()
                "/story.png" -> "image/png\r\nCache-Control: no-store" to PIC
                "/story.mp4" -> "video/mp4" to CLIP
                else -> null
            }
        }.use { web ->
            set("data_saver", "mobile")
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { it.webviews.metered = { true }; it.webviews.networkChanged() }
                val url = web.base + "story"
                s.onActivity { it.navigate(url, typed = true) }
                waitFor(s, "the story") { a -> a.graph.tabs.active!!.let { it.title == "Story" && !it.loading } }

                var html = ""
                s.onActivity { a -> Reader.parse(a, a.graph.tabs.active!!.web!!) { html = it!!.html } }
                waitFor(s, "Readability") { html.isNotEmpty() }
                val video = Regex("<video[^>]*>").find(html)!!.value
                assertTrue(video, "preload=\"none\"" in video && "controls" in video && "autoplay" !in video)
                assertTrue("<img" in html)

                s.onActivity { a -> a.openReader(a.graph.tabs.active!!) }
                waitFor(s, "the simplified view") { it.navigator.top is ReaderScreen }
                SystemClock.sleep(1500)
                for (file in listOf("/story.png", "/story.mp4")) assertTrue("$file stays on the server", !web.asked(file))

                fun held(a: BrowserActivity) = a.webviews.reader!!.first.settings.blockNetworkImage
                s.onActivity { a ->
                    assertTrue(held(a))
                    a.webviews.metered = { false }
                    a.webviews.networkChanged()
                    assertTrue("the simplified view's own image comes too", !held(a))
                }
                waitFor(s, "the held image") { web.asked("/story.png") }
                assertTrue("a film waits for play", !web.asked("/story.mp4"))
                s.onActivity { it.navigator.pop(); it.graph.tabs.closeAll(incognito = false) }
            }
        }
    }

    @Test
    fun theSettingIsOnTheFirstScreenAndSaysWhatItDoes() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.openScreen("settings") }
            waitFor(s, "settings") { a -> shown(a, R.string.data_saver) != null }
            s.onActivity { a -> click(shown(a, R.string.data_saver)!!) }
            waitFor(s, "the choices") { a -> shown(a, R.string.on_mobile_data) != null }
            s.onActivity { a ->
                assertNotNull(shown(a, R.string.data_saver_explained))
                click(shown(a, R.string.always)!!)
            }
            // The sheet has the same word in it: it must be gone.
            waitFor(s, "the choice") { a ->
                a.graph.settings.dataSaver == "always" && shown(a, R.string.data_saver_explained) == null && shown(a, R.string.always) != null
            }
            // Site settings do not claim that images show.
            s.onActivity { it.openScreen("site_settings") }
            waitFor(s, "site settings") { a -> shown(a, R.string.held_by_data_saver) != null }
            s.onActivity { it.openScreen("site:example.com") }
            waitFor(s, "a site") { a -> shown(a, R.string.blocked_default) != null }
        }
    }

    private fun open(s: ActivityScenario<BrowserActivity>, web: FixtureServer, path: String) {
        val url = web.base + path.drop(1)
        s.onActivity { it.navigate(url, typed = true) }
        waitFor(s, path) { a -> a.graph.tabs.active!!.let { it.title == "page $path" && !it.loading } }
    }

    private fun tap(s: ActivityScenario<BrowserActivity>, cssX: Float, cssY: Float) {
        val at = IntArray(2)
        var scale = 1f
        s.onActivity { a -> a.graph.tabs.active!!.web!!.let { it.getLocationOnScreen(at); scale = it.resources.displayMetrics.density } }
        val down = SystemClock.uptimeMillis()
        val x = at[0] + cssX * scale
        val y = at[1] + cssY * scale
        instrumentation.sendPointerSync(MotionEvent.obtain(down, down, MotionEvent.ACTION_DOWN, x, y, 0))
        instrumentation.sendPointerSync(MotionEvent.obtain(down, down + 50, MotionEvent.ACTION_UP, x, y, 0))
    }

    /** The middle of element [id] on the page: an image that came may have moved the ones below it. */
    private fun middle(s: ActivityScenario<BrowserActivity>, id: String): Pair<Float, Float> {
        val (x, y) = js(s, "(r => [r.x + r.width / 2, r.y + r.height / 2].join())($id.getBoundingClientRect())").trim('"').split(',').map { it.toFloat() }
        return x to y
    }

    private fun js(s: ActivityScenario<BrowserActivity>, source: String): String =
        checkNotNull(answer(s, source, 10)) { "no answer for $source" }

    /** Null without an answer: a page that goes while it is asked takes the question with it. */
    private fun answer(s: ActivityScenario<BrowserActivity>, source: String, seconds: Long): String? {
        val latch = CountDownLatch(1)
        var result: String? = null
        s.onActivity { a -> a.graph.tabs.active!!.web!!.evaluateJavascript(source) { result = it; latch.countDown() } }
        return if (latch.await(seconds, TimeUnit.SECONDS)) result else null
    }

    private fun waitJs(s: ActivityScenario<BrowserActivity>, what: String, source: String) {
        val deadline = SystemClock.uptimeMillis() + 20_000
        while (answer(s, source, 3) != "true") {
            check(SystemClock.uptimeMillis() < deadline) { "timed out waiting for $what: " + js(s, "v.paused + ' ' + v.currentTime + ' ' + v.readyState + ' ' + p.naturalWidth") }
            SystemClock.sleep(150)
        }
    }

    private fun until(s: ActivityScenario<BrowserActivity>, what: String, source: String) {
        val deadline = SystemClock.uptimeMillis() + 20_000
        while (answer(s, source, 3) != "true") {
            check(SystemClock.uptimeMillis() < deadline) { "timed out waiting for $what: " + js(s, "[...document.images].map(i => i.outerHTML.slice(0, 160)).join()") }
            SystemClock.sleep(150)
        }
    }

    /** A long press on the page: the finger stays until the page has its menu. */
    private fun press(a: BrowserActivity, cssX: Float, cssY: Float) {
        val web = a.graph.tabs.active!!.web!!
        val scale = web.resources.displayMetrics.density
        val down = SystemClock.uptimeMillis()
        fun send(action: Int) = web.dispatchTouchEvent(MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, cssX * scale, cssY * scale, 0))
        send(MotionEvent.ACTION_DOWN)
        web.postDelayed({ send(MotionEvent.ACTION_UP) }, 1200)
    }

    private fun shown(a: BrowserActivity, label: Int): View? = find(a.window.decorView) { it is TextView && it.text.toString() == a.getString(label) }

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
            instrumentation.waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(100)
        }
        check(ok) { "timed out waiting for $what" }
    }

    companion object {
        private val PIC: ByteArray = ByteArrayOutputStream().also {
            Bitmap.createBitmap(40, 40, Bitmap.Config.ARGB_8888).compress(Bitmap.CompressFormat.PNG, 100, it)
        }.toByteArray()

        private val STORY = "<!doctype html><title>Story</title><body><article><h1>Story</h1>" +
            (1..6).joinToString("") { "<p>$it. The quiet harbour wakes before the town does, and boats knock against the pier while the first gulls circle the fish market, as they have done every morning since the ferry came.</p>" } +
            "<img src='/story.png' width=600 height=400><video autoplay muted loop playsinline preload=auto width=600 src='/story.mp4'></video></article></body>"

        private const val BOX = "<script>var lost = 0, box = (i) => i.style.content.startsWith('url(\"data:image/svg+xml');</script>"

        /** Images of a known shape: `a` drawn at half its size, `b` in a link, `g` not on the server; `lost` counts what the page hears. */
        private const val BOXES = "<!doctype html><title>page /boxes</title><meta name=viewport content='width=device-width'><body style='margin:0'>" + BOX +
            "<style>img{display:block}</style><img id=a width=600 height=300 style='width:300px;height:auto' alt='Boats &amp; <gulls>' src='/a.png'>" +
            "<a href='/next'><img id=b width=200 height=100 src='/b.png'></a><img id=g width=200 height=100 onerror='lost++' src='/gone.png'>"

        private const val WORKER_PAGE = "<!doctype html><title>page /worker</title><body>" + BOX + "<script>navigator.serviceWorker.register('/worker.js')</script>"
        private const val WORKER = "addEventListener('install', () => skipWaiting()); addEventListener('activate', e => e.waitUntil(clients.claim()));" +
            "addEventListener('fetch', e => { if (e.request.destination === 'image') e.respondWith(fetch(e.request)); });"

        /** As the big sites play: `v` fetches its film itself once its source has opened, `w` starts only once it has data. */
        private val FED = """<!doctype html><title>page /fed</title><meta name=viewport content='width=device-width'><body style='margin:0'>
            <style>video{display:block;width:300px;height:200px}</style><video id=v muted playsinline></video>
            <video id=w muted playsinline src='/fed-ahead.mp4'></video><script>
            var opened = 0, said = 'nothing', source = new MediaSource();
            source.addEventListener('sourceopen', async () => {
              opened++;
              const film = await (await fetch('/fed.mp4')).arrayBuffer();
              source.addSourceBuffer('video/mp4; codecs="avc1.42c00a"').appendBuffer(film);
            });
            v.src = URL.createObjectURL(source);
            v.play().then(() => said = 'played', e => said = e.name);
            v.onclick = () => v.play();
            w.onclick = () => { if (w.readyState) w.play(); else w.onloadedmetadata = () => w.play(); };
            </script>"""

        /** Four seconds of one colour, 64 × 48. Fragmented, so that a player can feed itself with it too. */
        val CLIP: ByteArray = Base64.decode(
            "AAAAHGZ0eXBpc281AAACAGlzbzVpc282bXA0MQAAAtltb292AAAAbG12aGQAAAAAAAAAAAAAAAAAACgAAAAAAAABAAABAAAAAAAAAAAAAAAAAQAAAAAAAAAA" +
            "AAAAAAAAAAEAAAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAACAAACAHRyYWsAAABcdGtoZAAAAAMAAAAAAAAAAAAAAAEAAAAA" +
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAQAAAAAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAEAAAAAAQAAAADAAAAAAAZxtZGlhAAAAIG1kaGQAAAAAAAAAAAAA" +
            "AAAAACgAAAAAAFXEAAAAAAAtaGRscgAAAAAAAAAAdmlkZQAAAAAAAAAAAAAAAFZpZGVvSGFuZGxlcgAAAAFHbWluZgAAABR2bWhkAAAAAQAAAAAAAAAAAAAA" +
            "JGRpbmYAAAAcZHJlZgAAAAAAAAABAAAADHVybCAAAAABAAABB3N0YmwAAAC7c3RzZAAAAAAAAAABAAAAq2F2YzEAAAAAAAAAAQAAAAAAAAAAAAAAAAAAAAAA" +
            "QAAwAEgAAABIAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAY//8AAAAxYXZjQwFCwAr/4QAYZ0LACqYREewEQAAAAwBAAAADAoPE" +
            "iYRgAQAGaMhCA5LIAAAAEHBhc3AAAAABAAAAAQAAABRidHJ0AAAAAAAABsAAAAbAAAAAEHN0dHMAAAAAAAAAAAAAABBzdHNjAAAAAAAAAAAAAAAUc3RzegAA" +
            "AAAAAAAAAAAAAAAAABBzdGNvAAAAAAAAAAAAAAAobXZleAAAACB0cmV4AAAAAAAAAAEAAAABAAAAAAAAAAAAAAAAAAAAPXVkdGEAAAA1bWV0YQAAAAAAAAAh" +
            "aGRscgAAAAAAAAAAbWRpcmFwcGwAAAAAAAAAAAAAAAAIaWxzdAAAALhtb29mAAAAEG1maGQAAAAAAAAAAQAAAKB0cmFmAAAAHHRmaGQAAgA4AAAAAQAACAAA" +
            "AAAgAQEAAAAAABR0ZmR0AQAAAAAAAAAAAAAAAAAAaHRydW4AAAIFAAAAFAAAAMACAAAAAAAAIAAAAAoAAAAKAAAACgAAAAsAAAALAAAACwAAAAsAAAALAAAA" +
            "CwAAAAsAAAALAAAACwAAAAsAAAALAAAACwAAAAoAAAAKAAAACgAAAAoAAADybWRhdAAAABxliIICPiMUAAQW44AAgFRwABBfvvvrrrrrrrrwAAAABkGaHAR8" +
            "bAAAAAZBmioBHxsAAAAGQZo7AR8bAAAAB0GaSQBHxsAAAAAHQZpZQEfGwAAAAAdBmmmAR8bAAAAAB0GaecBHxsAAAAAHQZqIgBHxsAAAAAdBmpiQEfGwAAAA" +
            "B0GaqKAR8bAAAAAHQZq4sBHxsAAAAAdBmsjAEfGwAAAAB0Ga2NAR8bAAAAAHQZro4BHxsAAAAAdBmvjwEfGwAAAABkGbAAj42AAAAAZBmxAI+NgAAAAGQZsg" +
            "CHjYAAAABkGbMB/jYAAAAENtZnJhAAAAK3RmcmEBAAAAAAAAAQAAAAAAAAABAAAAAAAAAAAAAAAAAAAC9QEBAQAAABBtZnJvAAAAAAAAAEM=", Base64.DEFAULT)
    }
}
