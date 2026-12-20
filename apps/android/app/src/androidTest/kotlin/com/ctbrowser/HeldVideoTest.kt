package com.ctbrowser

import android.app.Presentation
import android.graphics.PixelFormat
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.ImageReader
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.webkit.WebViewCompat
import com.ctbrowser.core.Core
import com.ctbrowser.core.CtCore
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The data saver's script under a finger (docs/superpowers/specs/2026-12-19-data-saver-design.md):
 * a page asks for nothing of its film, then one tap plays it, whoever takes that tap. On a WebView
 * on a display of the test's own, which nobody sees, so it runs on a locked phone too.
 */
@RunWith(AndroidJUnit4::class)
class HeldVideoTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private lateinit var images: ImageReader
    private lateinit var display: VirtualDisplay
    private lateinit var window: Presentation
    private lateinit var web: WebView
    private lateinit var server: FixtureServer

    @Before
    fun open() {
        server = FixtureServer { path ->
            when {
                path.endsWith(".mp4") -> "video/mp4" to DataSaverTest.CLIP
                path == "/next" -> "text/html; charset=utf-8" to "<!doctype html><title>Next</title>".toByteArray()
                else -> PAGES[path.drop(1)]?.let { "text/html; charset=utf-8" to (HEAD + it).replace("{x}", path.drop(1)).toByteArray() }
            }
        }
        val script = Core.unwrap(CtCore.call("settings.videoScript", "{}")) as String
        main {
            images = ImageReader.newInstance(WIDTH * SCALE, HEIGHT * SCALE, PixelFormat.RGBA_8888, 3)
            images.setOnImageAvailableListener({ it.acquireLatestImage()?.close() }, Handler(Looper.getMainLooper()))
            display = app.getSystemService(DisplayManager::class.java).createVirtualDisplay(
                "held-video", WIDTH * SCALE, HEIGHT * SCALE, 160 * SCALE, images.surface, DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY)
            window = Presentation(app, display.display)
            web = WebView(window.context)
            web.settings.javaScriptEnabled = true
            web.webViewClient = WebViewClient()
            WebViewCompat.addDocumentStartJavaScript(web, script, setOf("*"))
            window.setContentView(web)
            window.show()
        }
    }

    @After
    fun close() {
        main {
            web.destroy()
            window.dismiss()
            display.release()
            images.close()
        }
        server.close()
    }

    @Test
    fun aFilmWithTheBrowsersControls() = plays("plain", FILM)

    @Test
    fun aFilmThePageStartsAndStopsItself() = plays("own", FILM)

    @Test
    fun aFilmUnderSomethingOfThePage() = plays("cover", FILM)

    @Test
    fun aFilmThePagesButtonPlays() = plays("button", BUTTON)

    @Test
    fun theFilmOfAPlayerFromAnotherSite() = plays("frame", BUTTON, film = "framed")

    /** "Loading" lies where the film comes once it has data. */
    @Test
    fun aFilmHiddenUntilItHasData() = plays("hidden", FILM)

    /** The button is off until the film can play: one tap on it fetches the film, the next plays it. */
    @Test
    fun aButtonThatWaitsForItsFilm() {
        waits("waiting")
        tap(BUTTON)
        waitFor("the button") { asked("/on-waiting") }
        assertEquals("nothing plays yet", 0, server.requestsOf("/stays-waiting").size)
        tap(BUTTON)
        waitFor("the film") { asked("/stays-waiting") }
    }

    /** Films on top of each other, one of them in sight: that one plays and the other does not. */
    @Test
    fun onlyTheFilmInSight() {
        waits("stack")
        tap(FILM)
        waitFor("the film") { asked("/stays-stack") }
        assertEquals(0, server.requestsOf("/stays-unseen").size)
    }

    /** The next slide of a carousel lies beside it, cut off: a tap there is for what is in sight. */
    @Test
    fun theNextSlideStaysStill() {
        waits("slides")
        tap(BESIDE)
        SystemClock.sleep(2000)
        assertEquals(0, server.requestsOf("/next-slide.mp4").size)
        assertEquals(0, server.requestsOf("/slides.mp4").size)
    }

    /** The usual remedy for a film that may not start by itself: at the first touch, wherever it is. */
    @Test
    fun aPageThatPlaysAtTheFirstTouch() {
        waits("touch")
        swipe()
        waitFor("the scrolling") { asked("/scrolled-touch") }
        SystemClock.sleep(1000)
        assertEquals("a swipe is no tap", 0, server.requestsOf("/touch.mp4").size)
        tap(NOTHING)
        waitFor("the film") { asked("/stays-touch") }
    }

    @Test
    fun aSoundGotReadyForLaterComesAtTheFirstTap() {
        waits("sound")
        tap(NOTHING)
        waitFor("the sound") { asked("/sound.mp4") }
    }

    @Test
    fun aLinkKeepsItsTap() {
        waits("link")
        tap(FILM)
        waitFor("the link's page") { asked("/next") }
        assertEquals(0, server.requestsOf("/link.mp4").size)
    }

    /** The preview of a file to upload: the page has the film, so looking at it costs nothing. */
    @Test
    fun aFilmThePageHasAlreadyShowsItsLength() {
        load("preview")
        waitFor("the length of the film") { asked("/ready-preview") }
    }

    /** A feed starts its films as it is scrolled; a finger that scrolls is no tap on one of them. */
    @Test
    fun scrollingStartsNothing() {
        waits("feed")
        swipe()
        waitFor("the scrolling") { asked("/scrolled-feed") }
        SystemClock.sleep(1000)
        assertEquals(0, server.requestsOf("/feed.mp4").size)
        tap(FILM)
        waitFor("the film") { asked("/stays-feed") }
    }

    /** Page [name] leaves its film on the server until a tap at [place] plays it. */
    private fun plays(name: String, place: Pair<Float, Float>, film: String = name) {
        waits(name, film)
        tap(place)
        waitFor("the film") { asked("/stays-$film") }
    }

    private fun waits(name: String, film: String = name) {
        load(name)
        SystemClock.sleep(1500)
        assertEquals("$film.mp4 stays on the server", 0, server.requestsOf("/$film.mp4").size)
    }

    private fun load(name: String) {
        main { web.loadUrl(server.base + name) }
        waitFor("the page") { asked("/shown-$name") }
    }

    private fun asked(path: String) = server.requestsOf(path).isNotEmpty()

    private fun tap(place: Pair<Float, Float>) = finger(listOf(place, place))

    private fun swipe() = finger((0..10).map { 180f to 560f - 30f * it })

    /** One finger down at the first place and up at the last, 16 ms between them. */
    private fun finger(places: List<Pair<Float, Float>>) {
        val down = SystemClock.uptimeMillis()
        places.forEachIndexed { i, (x, y) ->
            val action = when (i) {
                0 -> MotionEvent.ACTION_DOWN
                places.lastIndex -> MotionEvent.ACTION_UP
                else -> MotionEvent.ACTION_MOVE
            }
            main {
                val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x * SCALE, y * SCALE, 0)
                event.source = InputDevice.SOURCE_TOUCHSCREEN
                web.dispatchTouchEvent(event)
                event.recycle()
            }
            SystemClock.sleep(16)
        }
    }

    private fun waitFor(what: String, ready: () -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 12_000
        while (!ready()) {
            check(SystemClock.uptimeMillis() < deadline) { "timed out waiting for $what" }
            SystemClock.sleep(50)
        }
    }

    private fun main(run: () -> Unit) = instrumentation.runOnMainSync(run)

    companion object {
        /** The display in CSS pixels, and its density. */
        private const val WIDTH = 360
        private const val HEIGHT = 640
        private const val SCALE = 2
        private val FILM = 160f to 70f
        private val BUTTON = 80f to 330f
        private val NOTHING = 300f to 600f
        private val BESIDE = 260f to 100f

        /**
         * The film and what lies over it are 320 × 240 at 0, 20 and the page's button 160 × 60 at
         * 0, 300. A page says `/shown-x` when it is there; the film `x.mp4` says `/stays-x` when it
         * runs and still runs a second later.
         */
        private const val HEAD = """<!doctype html><title>{x}</title><meta name=viewport content="width=device-width"><style>
            body { margin: 0 } video, .over { position: absolute; top: 20px; width: 320px; height: 240px }
            button { position: absolute; top: 300px; width: 160px; height: 60px }
            iframe { position: absolute; top: 370px; width: 340px; height: 270px; border: 0 }</style><script>
            addEventListener('load', () => fetch('/shown-{x}'));
            addEventListener('playing', (e) => setTimeout(() => e.target.paused || fetch('/stays-' + e.target.currentSrc.match(/([\w-]+)\.mp4/)[1]), 1000), true);
            </script>"""

        private const val FILM_OF_ITS_OWN = """<video id=v autoplay muted loop playsinline src="/{x}.mp4"></video>"""

        private val PAGES = mapOf(
            "plain" to FILM_OF_ITS_OWN,
            "own" to "$FILM_OF_ITS_OWN<script>v.onclick = () => { if (v.paused) v.play(); else v.pause(); };</script>",
            "cover" to "$FILM_OF_ITS_OWN<div class=over></div>",
            "button" to """<video id=v preload=auto muted loop playsinline src="/{x}.mp4"></video><button onclick="v.play()">Play</button>""",
            "frame" to """<iframe id=f allow=autoplay></iframe><button onclick="f.contentWindow.postMessage('play', '*')">Play</button>
                <script>f.src = '//127.0.0.1:' + location.port + '/framed'</script>""",
            "framed" to """<video id=v muted loop playsinline src="/{x}.mp4"></video><script>
                onmessage = (e) => { if (e.data === 'play') v.play(); };</script>""",
            "hidden" to """<div class=over id=w>Loading</div><video id=v autoplay muted loop playsinline style="display:none" src="/{x}.mp4"></video><script>
                v.onloadeddata = () => { w.remove(); v.style.display = 'block'; };</script>""",
            "waiting" to """<video id=v preload=auto muted loop playsinline src="/{x}.mp4"></video><button id=b disabled>Play</button><script>
                v.oncanplay = () => { if (b.disabled) fetch('/on-{x}'); b.disabled = false; }; b.onclick = () => v.play();</script>""",
            "stack" to """$FILM_OF_ITS_OWN<video autoplay muted loop playsinline style="opacity:0" src="/unseen.mp4"></video>""",
            "slides" to """<div style="position:absolute;top:20px;width:200px;height:200px;overflow:hidden"><div style="display:flex;width:400px">
                <video autoplay muted loop playsinline style="position:static;width:200px;height:200px" src="/{x}.mp4"></video>
                <video autoplay muted loop playsinline style="position:static;width:200px;height:200px" src="/next-slide.mp4"></video></div></div>""",
            "touch" to """<div style="height:3000px"></div><video id=v muted loop playsinline style="position:fixed" src="/{x}.mp4"></video><script>
                document.addEventListener('touchstart', () => v.play().catch(() => {})); let said = false;
                onscroll = () => { if (!said) fetch('/scrolled-{x}'); said = true; };</script>""",
            "sound" to "<script>const sound = new Audio('/{x}.mp4'); sound.preload = 'auto';</script>",
            "link" to "<a href=/next>$FILM_OF_ITS_OWN</a>",
            "preview" to """<video id=v muted playsinline preload=metadata></video><script>
                v.onloadedmetadata = () => v.duration > 3 && v.paused && fetch('/ready-{x}');
                fetch('/chosen.mp4').then((r) => r.blob()).then((film) => { v.src = URL.createObjectURL(film); });</script>""",
            "feed" to """<div style="height:3000px"></div><video id=v muted loop playsinline style="position:fixed" src="/{x}.mp4"></video><script>
                let said = false;
                onscroll = () => { v.play().catch(() => {}); if (!said) fetch('/scrolled-{x}'); said = true; };</script>""",
        )
    }
}
