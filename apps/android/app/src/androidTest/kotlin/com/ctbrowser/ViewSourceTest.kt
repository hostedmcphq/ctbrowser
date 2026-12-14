package com.ctbrowser

import android.os.SystemClock
import android.util.Log
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.OmniboxView
import com.ctbrowser.core.DeviceInfo
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * View page source (docs/decisions/2026-12-05-laporan-privasi.md §5.4): from the page menu and
 * from `view-source:` in the omnibox, search with a count, the 2 MB cut, pages without a source,
 * and an incognito tab's own cookie on the request.
 */
@RunWith(AndroidJUnit4::class)
class ViewSourceTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private lateinit var server: FixtureServer
    private lateinit var page: String

    @Before
    fun setUp() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
        val html = "text/html; charset=utf-8"
        server = FixtureServer { path ->
            when (path) {
                "/" -> html to "<!doctype html>\n<title>Source</title>\n<p>needle</p>\n".toByteArray()
                "/pic.png" -> "image/png" to byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0, 0, 0, 0)
                "/big" -> html to ByteArray(3 shl 20) { i -> if (i % 100 == 99) '\n'.code.toByte() else 'a'.code.toByte() }
                "/mega" -> html to mega()
                "/echo" -> html to ("<!doctype html><title>Echo</title><script>document.cookie='s=inc'</script>\n" +
                    "cookie:[${server.headersOf("/echo")["cookie"].orEmpty()}]\n").toByteArray()
                else -> null
            }
        }
        page = server.base
    }

    @After
    fun tearDown() {
        if (::server.isInitialized) server.close()
    }

    @Test
    fun theMenuOpensTheSourceAndSearchCounts() = ActivityScenario.launch(BrowserActivity::class.java).use { s ->
        load(s, page, "Source")
        s.onActivity { a -> shownWith(a, a.getString(R.string.menu))!!.performClick() }
        waitFor(s, "the menu") { a -> shownWith(a, a.getString(R.string.view_page_source)) != null }
        s.onActivity { a -> click(shownWith(a, a.getString(R.string.view_page_source))!!) }
        waitFor(s, "line 1") { a -> tagged(a, "line:1")?.let { texts(it).contains("<!doctype html>") } == true }
        s.onActivity { a -> assertTrue(shownWith(a, a.getString(R.string.this_is_what_the_site_sends)) != null) }
        s.onActivity { a -> click(shownWith(a, a.getString(R.string.find_in_page))!!) }
        waitFor(s, "the search field") { a -> tagged(a, "source-find") != null }
        s.onActivity { a -> (tagged(a, "source-find") as EditText).setText("needle") }
        waitFor(s, "one match") { a -> (tagged(a, "source-count") as? TextView)?.text?.toString() == a.getString(R.string.x_of_y, 1, 1) }
    }

    @Test
    fun viewSourceInTheOmniboxOpensTheViewer() = ActivityScenario.launch(BrowserActivity::class.java).use { s ->
        load(s, page, "Source")
        s.onActivity { a ->
            val omnibox = find(a.window.decorView, shownOnly = false) { it is OmniboxView } as OmniboxView
            omnibox.startEditing()
            omnibox.field.setText("view-source:$page")
            omnibox.field.onEditorAction(EditorInfo.IME_ACTION_GO)
        }
        waitFor(s, "line 3") { a -> tagged(a, "line:3")?.let { texts(it).contains("<p>needle</p>") } == true }
        var stayed: String? = null
        s.onActivity { a -> stayed = a.graph.tabs.active!!.url }
        assertEquals("the tab stays on its page", page, stayed)
    }

    @Test
    fun errorsAndImagesHaveNoSource() = ActivityScenario.launch(BrowserActivity::class.java).use { s ->
        load(s, page, "Source")
        for (path in listOf("missing", "pic.png")) {
            s.onActivity { it.openViewSource(page + path) }
            waitFor(s, "no source for $path") { a -> shownWith(a, a.getString(R.string.source_isn_t_available)) != null }
            s.onActivity { it.navigator.pop() }
            waitFor(s, "the viewer gone") { a -> tagged(a, "source") == null }
        }
    }

    @Test
    fun aBigPageIsCutAt2Mb() = ActivityScenario.launch(BrowserActivity::class.java).use { s ->
        load(s, page, "Source")
        s.onActivity { it.openViewSource(page + "big") }
        waitFor(s, "the cut note") { a -> shownWith(a, a.getString(R.string.showing_the_first_2_mb)) != null }
        waitFor(s, "line 1") { a -> tagged(a, "line:1") != null }
    }

    @Test
    fun aMegabyteOpensQuickly() = ActivityScenario.launch(BrowserActivity::class.java).use { s ->
        load(s, page, "Source")
        var start = 0L
        s.onActivity { a ->
            start = SystemClock.uptimeMillis()
            a.openViewSource(page + "mega")
        }
        waitFor(s, "line 1", ms = 10_000) { a -> tagged(a, "line:1") != null }
        val ms = SystemClock.uptimeMillis() - start
        Log.i("CT_BENCH", "view source 1 MB: $ms ms")
        assertTrue("1 MB opened in $ms ms", ms < 5000)
    }

    @Test
    fun anIncognitoTabSendsItsOwnCookie() {
        assumeTrue("incognito profile", DeviceInfo.multiProfile)
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { a -> a.graph.tabs.open(incognito = true) }
            waitFor(s, "the incognito tab") { it.graph.tabs.active?.incognito == true }
            load(s, page + "echo", "Echo")
            s.onActivity { it.openViewSource(page + "echo") }
            waitFor(s, "the echoed cookie") { a -> tagged(a, "line:2")?.let { texts(it).contains("cookie:[s=inc]") } == true }
            s.onActivity { a -> a.graph.tabs.closeAll(incognito = true) }
        }
    }

    /** About 1 MB of ordinary markup in 10 000 lines. */
    private fun mega(): ByteArray {
        val sb = StringBuilder("<!doctype html>\n<html><head><title>Mega</title></head><body>\n")
        var i = 0
        while (sb.length < (1 shl 20)) {
            sb.append("<div class=\"row r").append(i).append("\" data-x='").append(i).append("'><!-- row --><a href=\"/p/").append(i)
                .append("\">Item ").append(i).append("</a> some text for the row</div>\n")
            i++
        }
        return sb.append("</body></html>\n").toString().toByteArray()
    }

    private fun load(s: ActivityScenario<BrowserActivity>, url: String, title: String) {
        waitFor(s, "the tab session") { it.graph.tabs.active != null }
        s.onActivity { it.navigate(url, typed = false) }
        waitFor(s, "the page $title") { a -> a.graph.tabs.active!!.let { it.title == title && !it.loading } }
    }

    private fun texts(v: View): List<String> {
        val out = mutableListOf<String>()
        fun walk(x: View) {
            if (x is TextView) out += x.text.toString()
            if (x is ViewGroup) for (i in 0 until x.childCount) walk(x.getChildAt(i))
        }
        walk(v)
        return out
    }

    private fun tagged(a: BrowserActivity, tag: String): View? = find(a.window.decorView) { it.tag == tag }

    private fun shownWith(a: BrowserActivity, label: String): View? = find(a.window.decorView) {
        it.contentDescription?.toString() == label || (it is TextView && it.text.toString() == label)
    }

    private fun click(v: View) {
        var at: View? = v
        while (at != null && !at.isClickable) at = at.parent as? View
        checkNotNull(at) { "nothing to tap at $v" }.performClick()
    }

    private fun find(v: View, shownOnly: Boolean = true, match: (View) -> Boolean): View? {
        if ((!shownOnly || v.isShown) && match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), shownOnly, match)?.let { return it }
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
        check(ok) { "timed out waiting for $what" }
    }
}
