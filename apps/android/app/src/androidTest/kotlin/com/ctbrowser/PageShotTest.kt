package com.ctbrowser

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.net.Uri
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.downloads.Download
import com.ctbrowser.ui.PopupMenu
import org.json.JSONArray
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.math.abs

/**
 * Menu › Full-page screenshot (docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md): one
 * picture of the whole page, what stands still on it once, and the page as it was afterwards.
 */
@RunWith(AndroidJUnit4::class)
class PageShotTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private val title = "Shot ${UUID.randomUUID().toString().take(8)}"

    /**
     * 4,000 CSS px: a bar that stays at the top (red), one at the bottom (magenta), a sticky one at
     * 600 (blue), one that says `fixed` in a box it scrolls along with at 1,200 (yellow), a part made
     * once it is scrolled to at 2,000 (green), a band at 3,900 (orange), and down the left side a grey
     * that tells how far down the page it is.
     */
    private val page = """<!doctype html><meta name=viewport content="width=device-width,initial-scale=1"><title>$title</title>
        <style>html{scroll-behavior:smooth}body{margin:0;background:#fff;position:relative}div{box-sizing:border-box}
        #ruler{position:absolute;left:0;top:0;width:40px;height:4000px;background:linear-gradient(#000,#fff)}
        #head,#foot{position:fixed;left:60px;right:0;height:40px;background:#f00;transition:opacity 2s}#head{top:0}#foot{bottom:0;height:30px;background:#f0f}
        #bar{position:sticky;top:40px;height:30px;margin-left:60px;background:#00f}
        #box{position:absolute;top:1200px;left:60px;right:0;height:50px;transform:translateZ(0)}#held{position:fixed;inset:0;background:#ff0}
        .late{height:100px;margin-left:60px}.late.in{background:#0c0}#band{height:50px;margin-left:60px;background:#f80}</style>
        <div id=ruler></div><div id=head></div><div style="height:600px"></div><div id=bar style="top: 40px;"></div><div style="height:1370px"></div>
        <div class=late></div><div style="height:1800px"></div><div id=band></div><div style="height:50px"></div><div id=foot></div>
        <div id=box><div id=held></div></div>
        <script>new IntersectionObserver(function(l){l.forEach(function(e){if(e.isIntersecting)e.target.classList.add('in')})}).observe(document.querySelector('.late'))
        // ?shift: once the page was scrolled through, a part of 100 px comes in above what was passed.
        // ?swap: the same, and the page gets shorter by as much further down. ?pair: that, where many things are.
        // ?grow: then one of 100 px comes in further down than what is in view.
        // ?more: once its end is in view it asks for a part of 1,000 px, which takes 0.7 s.
        // ?header: a part of 40 px at the top is there only while the page is at its top.
        // ?slow: an image comes in at 3,000 at the first scroll, and 2 s later what is in it: so long it is at work.
        // Below it a background, which takes a little longer.
        if(location.search=='?header'){var h=document.createElement('div');h.id='lead';h.style.height='40px';document.body.prepend(h);document.getElementById('ruler').style.top='40px';document.getElementById('box').style.top='1240px'}
        if(location.search=='?swap')document.querySelector('.late').style.pointerEvents='none';
        if(location.search=='?pair')for(var n=0;n<27;n++){var c=document.createElement('div');c.style.height='50px';document.querySelector('.late').previousElementSibling.append(c)}
        var tops=0,deep=false,once=false;onscroll=function(){
          if(location.search=='?header'){var up=scrollY>0;document.getElementById('lead').style.display=up?'none':'';document.getElementById('ruler').style.top=up?'0px':'40px';document.getElementById('box').style.top=up?'1200px':'1240px'}
          if(scrollY<1&&deep)tops++;deep=deep||scrollY>1500;
          if(location.search=='?shift'&&tops&&scrollY>1500&&!once){once=true;document.getElementById('ruler').style.top='100px';document.getElementById('box').style.top='1300px';var d=document.createElement('div');d.style.height='100px';document.body.prepend(d)}
          if((location.search=='?swap'||location.search=='?pair')&&tops&&scrollY>1500&&!once){once=true;var r=document.getElementById('ruler');r.style.top='100px';r.style.height='3900px';if(location.search=='?pair')r.style.backgroundSize='100% 4000px';document.getElementById('box').style.top='1300px';document.querySelector('.late').nextElementSibling.style.height='1700px';var w=document.createElement('div');w.style.height='100px';document.body.prepend(w)}
          if(location.search=='?grow'&&tops&&scrollY>1500&&!once){once=true;var g=document.createElement('div');g.style.height='100px';document.body.insertBefore(g,document.getElementById('band'))}
          if(location.search=='?more'&&!once&&scrollY+innerHeight>3990){once=true;fetch('/part').then(function(){var g=document.createElement('div');g.style.height='1000px';document.body.insertBefore(g,document.getElementById('band'))})}
          if(location.search.startsWith('?slow')&&!once){once=true;var i=new Image(100,100);i.style.cssText='position:absolute;left:60px;top:3000px';i.src='/slow';var k=document.createElement('div');k.style.cssText='position:absolute;left:60px;top:3100px;width:100px;height:100px;background-image:url(/back)';document.body.append(i,k)}
        }</script>"""

    private val server = FixtureServer { path ->
        when (path) {
            "/" -> "text/html; charset=utf-8" to page.toByteArray()
            "/part" -> {
                Thread.sleep(700)
                "text/plain" to ByteArray(0)
            }
            "/slow", "/back" -> {
                Thread.sleep(if (path == "/slow") 2000 else 3000)
                "image/svg+xml" to "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'><rect width='100' height='100' fill='#0cc'/></svg>".toByteArray()
            }
            else -> null
        }
    }

    /** The welcome screen of a fresh install would cover the page. */
    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @After
    fun cleanUp() {
        server.close()
        for (d in files()) {
            val latch = CountDownLatch(1)
            InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.downloads.remove(d, withFile = true) { latch.countDown() } }
            latch.await(10, TimeUnit.SECONDS)
        }
    }

    @Test
    fun theWholePageIsOnePictureAndThePageStaysAsItWas() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s)
            js(s, "scrollTo({top:900,behavior:'instant'})")
            waitFor(s, "the place") { it.graph.tabs.active!!.web!!.scrollY > 0 }
            SystemClock.sleep(400) // the toolbar rests
            val before = state(s)
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
            waitFor(s, "the notice") { a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.downloaded_x, "$title.jpg") } != null }
            waitFor(s, "the page in view") { !it.pageShot.running }
            val picture = picture()
            var width = 0
            s.onActivity { width = it.graph.tabs.active!!.web!!.width }
            assertEquals("as sharp as the screen", width, picture.width)
            check(picture, pageWidth(s))
            assertEquals("the page as it was", before, state(s))

            // The page still draws in its window: both bars stand still over it.
            s.onActivity { it.clearSnack() }
            js(s, "scrollTo({top:1300,behavior:'instant'})")
            SystemClock.sleep(500)
            val rows = onScreen(s)
            assertEquals("the top bar on the screen", 40f, rows.count { it == Color.RED } / (width / pageWidth(s)), 1.5f)
            assertEquals("the bottom bar on the screen", 30f, rows.count { it == Color.MAGENTA } / (width / pageWidth(s)), 1.5f)
        }
    }

    /** The colours down the page as the screen shows them. */
    private fun onScreen(s: ActivityScenario<BrowserActivity>): List<Int> {
        lateinit var seen: Bitmap
        val latch = CountDownLatch(1)
        s.onActivity { a ->
            val web = a.graph.tabs.active!!.web!!
            val at = IntArray(2).also { web.getLocationInWindow(it) }
            seen = Bitmap.createBitmap(web.width, web.height, Bitmap.Config.ARGB_8888)
            android.view.PixelCopy.request(a.window, android.graphics.Rect(at[0], at[1], at[0] + web.width, at[1] + web.height), seen,
                { latch.countDown() }, android.os.Handler(android.os.Looper.getMainLooper()))
        }
        assertTrue(latch.await(5, TimeUnit.SECONDS))
        return colours(seen, seen.width / 2)
    }

    @Test
    fun aZoomedPageIsTakenWhole() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s)
            val css = pageWidth(s)
            s.onActivity { it.graph.tabs.active!!.web!!.zoomBy(2f) }
            SystemClock.sleep(500)
            var zoom = 0f
            s.onActivity { a -> a.graph.tabs.active!!.web!!.let { it.scrollTo(200, 1500); @Suppress("DEPRECATION") run { zoom = it.scale } } }
            SystemClock.sleep(400)
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
            waitFor(s, "the notice") { a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.downloaded_x, "$title.jpg") } != null }
            waitFor(s, "the page in view") { !it.pageShot.running }
            check(picture(), css)
            s.onActivity { a ->
                val web = a.graph.tabs.active!!.web!!
                @Suppress("DEPRECATION")
                assertEquals("the zoom", zoom, web.scale, 0.02f * zoom)
                assertTrue("the place: ${web.scrollX}, ${web.scrollY}", abs(web.scrollX - 200) < 8 && abs(web.scrollY - 1500) < 8)
            }
        }
    }

    /** The picture goes on as the page was: what came in is above what was drawn already. */
    @Test
    fun aPageThatShiftsMeanwhileHasNoSeam() = shifted("?shift", from = 0f, high = 4000f)

    /** Two things side by side or one below the other moved as far: so did the page. */
    @Test
    fun aPageThatShiftsInItselfHasNoSeam() = shifted("?pair", from = 0f, high = 3900f)

    /** One thing moved and the page is not longer, which may be anything: from the top again. */
    @Test
    fun aPageWhereOneThingMovedIsTakenAgain() = shifted("?swap", from = 100f, high = 4000f)

    private fun shifted(query: String, from: Float, high: Float) {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, query)
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
            waitFor(s, "the notice") { a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.downloaded_x, "$title.jpg") } != null }
            val picture = picture()
            val px = picture.width / pageWidth(s)
            assertEquals("the height", high, picture.height / px, 2f)
            val ruler = colours(picture, (20 * px).toInt())
            val start = ruler.indexOfFirst { Color.green(it) < 128 }
            assertEquals("where the page begins", from, start / px, 1f)
            val grey = ruler.drop(start)
            for (y in grey.indices) assertEquals("row $y is from elsewhere", 255f * y / px / (4000f - from), Color.green(grey[y]).toFloat(), 3f)
            val rows = colours(picture, (200 * px).toInt())
            assertEquals("the top bar, once", 40f, rows.count { it == Color.RED } / px, 1.5f)
            assertEquals("the bottom bar, once", 30f, rows.count { it == Color.MAGENTA } / px, 1.5f)
            waitFor(s, "the page in view") { !it.pageShot.running }
            assertEquals("the page's own edge", "null", js(s, "document.documentElement.getAttribute('style')"))
        }
    }

    @Test
    fun aPageThatGrowsFurtherDownMeanwhileIsTakenToItsEnd() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, "?grow")
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
            waitFor(s, "the notice") { a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.downloaded_x, "$title.jpg") } != null }
            val picture = picture()
            val px = picture.width / pageWidth(s)
            assertEquals("the height", 4100f, picture.height / px, 2f)
            val rows = colours(picture, (200 * px).toInt())
            val band = rows.indices.filter { near(rows[it], Color.rgb(255, 136, 0)) }
            assertEquals("the band further down", 4000f, band.first() / px, 5f)
            assertEquals("the band, once", 50f, band.size / px, 5f)
            assertEquals("the bottom bar, once", 30f, rows.count { it == Color.MAGENTA } / px, 1.5f)
        }
    }

    /** The page asks for its next part only once its end is in view. */
    @Test
    fun thePartThatComesAtTheEndIsWaitedFor() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, "?more")
            js(s, "window.own=[fetch,XMLHttpRequest.prototype.send],0")
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
            waitFor(s, "the notice") { a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.downloaded_x, "$title.jpg") } != null }
            val picture = picture()
            assertEquals("the height", 5000f, picture.height / (picture.width / pageWidth(s)), 2f)
            assertEquals("the page's own again", "true", js(s, "own[0] === fetch && own[1] === XMLHttpRequest.prototype.send"))
        }
    }

    /** What is below the header shifts on every scroll. */
    @Test
    fun aPageWhoseHeaderGetsSmallerHasNoSeam() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, "?header")
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
            waitFor(s, "the notice") { a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.downloaded_x, "$title.jpg") } != null }
            waitFor(s, "the page in view") { !it.pageShot.running }
            val picture = picture()
            val px = picture.width / pageWidth(s)
            assertEquals("the height", 4040f, picture.height / px, 2f)
            val ruler = colours(picture, (20 * px).toInt())
            val start = ruler.indexOfFirst { Color.green(it) < 128 }
            assertEquals("the header", 40f, start / px, 1f)
            val grey = ruler.drop(start)
            for (y in grey.indices) assertEquals("row $y is from elsewhere", 255f * y / grey.size, Color.green(grey[y]).toFloat(), 3f)
            val rows = colours(picture, (200 * px).toInt())
            for ((colour, at) in listOf(Color.BLUE to 640f, Color.YELLOW to 1240f, Color.rgb(0, 204, 0) to 2040f, Color.rgb(255, 136, 0) to 3940f, Color.MAGENTA to 4010f)) {
                assertEquals("$colour", at, rows.indexOfFirst { near(it, colour) } / px, 5f)
            }
            assertEquals("the page's own edge", "null", js(s, "document.documentElement.getAttribute('style')"))
        }
    }

    /** The page left for another one: that one keeps its own place. */
    @Test
    fun anotherPageHalfwayLeavesNoFileAndIsNotScrolled() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, "?slow")
            js(s, "scrollTo({top:900,behavior:'instant'})")
            waitFor(s, "the place") { it.graph.tabs.active!!.web!!.scrollY > 0 }
            SystemClock.sleep(400) // the toolbar rests
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
            SystemClock.sleep(900)
            s.onActivity { a -> assertTrue(a.pageShot.running); a.graph.tabs.active!!.web!!.loadUrl(server.base + "?other") }
            waitFor(s, "the notice") { a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.x_could_not_be_saved, "$title.jpg") } != null }
            waitFor(s, "the other page") { !it.pageShot.running && !it.graph.tabs.active!!.loading }
            SystemClock.sleep(500)
            assertEquals("its place", "0", js(s, "[location.search === '?other' ? Math.round(scrollY) : -1][0]"))
            assertEquals(emptyList<Download>(), files())
        }
    }

    @Test
    fun anImageStillOnItsWayIsWaitedFor() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, "?slow")
            val before = state(s)
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
            waitFor(s, "the notice") { a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.downloaded_x, "$title.jpg") } != null }
            waitFor(s, "the page in view") { !it.pageShot.running }
            val picture = picture()
            val px = picture.width / pageWidth(s)
            assertTrue("the image", near(picture.getPixel((110 * px).toInt(), (3050 * px).toInt()), Color.rgb(0, 204, 204)))
            assertTrue("the background", near(picture.getPixel((110 * px).toInt(), (3150 * px).toInt()), Color.rgb(0, 204, 204)))
            assertEquals("the page as it was", before, state(s))
        }
    }

    @Test
    fun aPageTooLongIsCutAndTheNoticeSaysSo() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s)
            s.onActivity { it.pageShot.maxPixels = 1_500_000.0 }
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
            waitFor(s, "the notice") { a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.downloaded_x_without_its_end, "$title.jpg") } != null }
            val picture = picture()
            var width = 0
            s.onActivity { width = it.graph.tabs.active!!.web!!.width }
            assertEquals("half as sharp", width / 2, picture.width)
            assertTrue("${picture.width} × ${picture.height}", picture.width * picture.height in 1_490_000..1_500_000)
            val px = picture.width / pageWidth(s)
            val rows = colours(picture, (200 * px).toInt())
            assertEquals("the top bar, once", 40f, rows.count { it == Color.RED } / px, 1.5f)
            assertEquals("no bottom bar", 0, rows.count { it == Color.MAGENTA })
        }
    }

    /** The other tests see that it is in no picture. */
    @Test
    fun theStillPictureFlashesOnceAsItStarts() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            open(s, "?slow")
            val alpha = { a: BrowserActivity -> (find(a) { it is ImageView && it.foreground is ColorDrawable }?.foreground as? ColorDrawable)?.alpha ?: -1 }
            val seen = mutableListOf<Int>()
            // At once, and then on: a busy phone can be late for the next look.
            s.onActivity { a -> a.saveShot(a.graph.tabs.active!!); seen += alpha(a) }
            repeat(12) {
                SystemClock.sleep(50)
                s.onActivity { a -> seen += alpha(a) }
            }
            assertTrue("$seen", seen.max() > 60)
            assertEquals("$seen", 0, seen.last())
            s.onActivity { a -> assertTrue(a.pageShot.running); a.pageShot.cancel() }
            waitFor(s, "the page in view") { !it.pageShot.running }
        }
    }

    @Test
    fun cancelAndBackLeaveNoFileAndThePageAsItWas() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            val ways = listOf<(BrowserActivity) -> Unit>({ a -> find(a) { it is TextView && it.text.toString() == a.getString(R.string.cancel) }!!.performClick() }, { it.back() })
            for ((i, way) in ways.withIndex()) {
                open(s, "?slow$i")
                val before = state(s)
                s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
                SystemClock.sleep(700)
                s.onActivity { a -> assertTrue(a.pageShot.running); way(a) }
                waitFor(s, "the page in view") { !it.pageShot.running }
                assertEquals("the page as it was", before, state(s))
                s.onActivity { a -> assertNull("no notice", a.window.decorView.findViewWithTag<View>(com.ctbrowser.ui.Snack.TAG)) }
            }
            SystemClock.sleep(500)
            assertEquals(emptyList<Download>(), files())
        }
    }

    /** Closed while the page is scrolled through, and while its screenfuls are drawn. */
    @Test
    fun aTabClosedHalfwayLeavesNoFileAndSaysSo() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            for (after in listOf(200L, 500L, 800L, 1200L, 1600L)) {
                s.onActivity { it.openInNewTab(server.base) }
                open(s, "?slow")
                s.onActivity { a -> a.saveShot(a.graph.tabs.active!!) }
                SystemClock.sleep(after)
                s.onActivity { a ->
                    assertTrue("$after ms: still at work", a.pageShot.running)
                    a.graph.tabs.close(a.graph.tabs.active!!.id)
                    assertNotNull("$after ms: the notice", find(a) { it is TextView && it.text.toString() == a.getString(R.string.x_could_not_be_saved, "$title.jpg") })
                }
                waitFor(s, "the next page in view") { !it.pageShot.running }
            }
            assertEquals(emptyList<Download>(), files())
        }
    }

    @Test
    fun theRowIsOffOnTheNewTabPageAndInIncognito() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { it.newTab(incognito = false) }
            assertFalse("the new tab page", rowIsOn(s))
            open(s)
            assertTrue("a page", rowIsOn(s))
            s.onActivity { it.newTab(incognito = true) }
            open(s)
            assertFalse("an incognito page", rowIsOn(s))
            s.onActivity { a -> a.graph.tabs.tabs.filter { it.incognito }.forEach { a.graph.tabs.close(it.id) } }
        }
    }

    /**
     * Every part once and in its place; [css] is the page's width in CSS px. An edge may be 5 of them
     * off: JPEG keeps colours in blocks of 16 px.
     */
    private fun check(picture: Bitmap, css: Float) {
        val px = picture.width / css
        assertEquals("the height", 4000f, picture.height / px, 2f)
        val rows = colours(picture, (200 * px).toInt())
        fun band(name: String, colour: Int, from: Int, to: Int) {
            val at = rows.indices.filter { near(rows[it], colour) }
            assertTrue("$name is there", at.isNotEmpty())
            assertEquals("$name starts", from.toFloat(), at.first() / px, 5f)
            assertEquals("$name ends", to.toFloat(), (at.last() + 1) / px, 5f)
            assertEquals("$name once", (to - from).toFloat(), at.size / px, 8f)
        }
        band("the top bar", Color.RED, 0, 40)
        band("the sticky bar", Color.BLUE, 600, 630)
        band("the bar in a box", Color.YELLOW, 1200, 1250)
        band("the late part", Color.rgb(0, 204, 0), 2000, 2100)
        band("the band", Color.rgb(255, 136, 0), 3900, 3950)
        band("the bottom bar", Color.MAGENTA, 3970, 4000)
        val grey = colours(picture, (20 * px).toInt())
        for (y in grey.indices) assertEquals("row $y is from elsewhere", 255f * y / grey.size, Color.green(grey[y]).toFloat(), 3f)
    }

    private fun near(a: Int, b: Int) = abs(Color.red(a) - Color.red(b)) < 12 && abs(Color.green(a) - Color.green(b)) < 12 && abs(Color.blue(a) - Color.blue(b)) < 12

    private fun colours(b: Bitmap, x: Int) = IntArray(b.height).also { b.getPixels(it, 0, 1, x, 0, 1, b.height) }.map { c ->
        listOf(Color.RED, Color.BLUE, Color.MAGENTA).firstOrNull { near(c, it) } ?: c
    }

    /** Place, zoom and styles of the page. */
    private fun state(s: ActivityScenario<BrowserActivity>) = js(s, """JSON.stringify([scrollX,Math.round(scrollY),visualViewport.scale,
        ['head','foot','bar','held'].map(function(i){return document.getElementById(i).getAttribute('style')}),Object.getOwnPropertySymbols(window).filter(function(k){return /^ct\.(shot|capture)/.test(k.description)}).length])""")

    private fun pageWidth(s: ActivityScenario<BrowserActivity>) = js(s, "document.documentElement.clientWidth").toFloat()

    private fun js(s: ActivityScenario<BrowserActivity>, script: String): String {
        var answer: String? = null
        s.onActivity { a -> a.graph.tabs.active!!.web!!.evaluateJavascript(script) { answer = it } }
        waitFor(s, "the page's answer") { answer != null }
        return JSONArray("[$answer]").get(0).toString()
    }

    private fun files(): List<Download> {
        val latch = CountDownLatch(1)
        var found = emptyList<Download>()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            app.graph.downloads.refresh { r -> found = r.getOrThrow().filter { it.fileName.startsWith(title) }; latch.countDown() }
        }
        assertTrue(latch.await(10, TimeUnit.SECONDS))
        return found
    }

    private fun picture(): Bitmap {
        val d = files().single()
        assertEquals("image/jpeg", d.mime)
        val b = app.contentResolver.openInputStream(Uri.parse(d.localUri))!!.use { BitmapFactory.decodeStream(it) }!!
        InstrumentationRegistry.getArguments().getString("keep")?.let { java.io.File(app.getExternalFilesDir(null), it).outputStream().use { o -> b.compress(Bitmap.CompressFormat.PNG, 100, o) } }
        return b
    }

    private fun rowIsOn(s: ActivityScenario<BrowserActivity>): Boolean {
        s.onActivity { a -> find(a) { it.contentDescription == a.getString(R.string.menu) }!!.performClick() }
        var row: View? = null
        waitFor(s, "the menu") { a -> row = find(a) { it is TextView && it.text.toString() == a.getString(R.string.full_page_screenshot) }?.parent as View?; row != null }
        var on = false
        s.onActivity { on = row!!.isEnabled; PopupMenu.dismissTop() }
        return on
    }

    private fun open(s: ActivityScenario<BrowserActivity>, query: String = "") {
        waitFor(s, "the tab session") { it.graph.tabs.active != null }
        s.onActivity { it.navigate(server.base + query, typed = true) }
        waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { !it.loading && it.title == title } }
        SystemClock.sleep(300)
    }

    private fun find(a: BrowserActivity, match: (View) -> Boolean): View? = find(a.window.decorView, match)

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
            if (!ok) SystemClock.sleep(50)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
