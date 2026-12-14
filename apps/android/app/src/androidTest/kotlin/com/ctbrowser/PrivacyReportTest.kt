package com.ctbrowser

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.SiteButton
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.Core
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.ui.tp
import org.json.JSONArray
import org.json.JSONObject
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
 * The privacy report (docs/decisions/2026-12-05-laporan-privasi.md §5.3): what the page blocked
 * and which other sites it contacted, its cookies one by one, its storage item by item, closed
 * when the page changes, and an incognito tab's own cookies.
 */
@RunWith(AndroidJUnit4::class)
class PrivacyReportTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private lateinit var server: FixtureServer
    private lateinit var page: String
    private val wasOn = mutableListOf<String>()
    private var custom: String? = null

    @Before
    fun setUp() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
        // A list of this test's own: `/ads/` blocks the fixture's ad script.
        val lists = Core.unwrap(CtCore.call("filters.listFilters", "{}")) as JSONArray
        for (i in 0 until lists.length()) {
            val l = lists.getJSONObject(i)
            if (l.optBoolean("enabled")) wasOn += l.getString("id")
            call("filters.setListEnabled", JSONObject().put("id", l.getString("id")).put("enabled", false))
        }
        custom = (call("filters.addCustomList", JSONObject().put("url", "https://bi-fixture.test/report.txt")) as JSONObject).getString("id")
        call("filters.setListEnabled", JSONObject().put("id", custom).put("enabled", true))
        Core.unwrap(CtCore.applyList(custom!!, 200, "! Title: report fixture\n/ads/\n".toByteArray(), null, null))
        rebuild()
        lateinit var port: String
        server = FixtureServer { path ->
            val html = "text/html; charset=utf-8"
            when (path) {
                "/" -> html to ("<!doctype html><title>Report</title><p>report" +
                    "<script src=\"http://localhost:$port/lib.js\"></script><script src=\"/ads/ad.js\"></script>" +
                    "<script>document.cookie='a=1';document.cookie='b=x=y';localStorage.setItem('k','v')</script>").toByteArray()
                "/inc" -> html to "<!doctype html><title>Incognito</title><p>inc<script>document.cookie='a=2'</script>".toByteArray()
                "/other" -> html to "<!doctype html><title>Other</title><p>other".toByteArray()
                "/lib.js", "/ads/ad.js" -> "application/javascript" to "window.x=1".toByteArray()
                else -> null
            }
        }
        port = server.base.substringAfterLast(':').trimEnd('/')
        page = "http://127.0.0.1:$port/"
    }

    @After
    fun tearDown() {
        if (::server.isInitialized) server.close()
        CookieManager.getInstance().removeAllCookies(null)
        custom?.let { call("filters.setListEnabled", JSONObject().put("id", it).put("enabled", false)) }
        for (id in wasOn) call("filters.setListEnabled", JSONObject().put("id", id).put("enabled", true))
        rebuild()
    }

    @Test
    fun theReportShowsBlockedAndOtherSites() = onPage { s ->
        s.onActivity { a -> find(a.window.decorView) { it is SiteButton }!!.performClick() }
        waitFor(s, "the shield sheet") { a -> shownText(a, a.getString(R.string.privacy_report)) != null }
        s.onActivity { a -> click(shownText(a, a.getString(R.string.privacy_report))!!) }
        waitFor(s, "the report") { a -> tagged(a, "blocked:127.0.0.1") != null && tagged(a, "other:localhost") != null }
        s.onActivity { a ->
            val blocked = tagged(a, "blocked:127.0.0.1")!!
            assertTrue(texts(blocked).any { it.startsWith(tp(R.plurals.requests_count, 1)) })
        }
    }

    @Test
    fun oneCookieGoesTheOtherStays() = onPage { s ->
        s.onActivity { it.openPrivacyReport(cookies = true) }
        waitFor(s, "both cookies") { a -> tagged(a, "cookie:a") != null && tagged(a, "cookie:b") != null }
        s.onActivity { a -> assertTrue(texts(tagged(a, "cookie:b")!!).contains("x=y")) }
        s.onActivity { a -> click(find(tagged(a, "cookie:a")!!) { it.contentDescription == a.getString(R.string.delete_item_x, "a") }!!) }
        waitFor(s, "only b left") { CookieManager.getInstance().getCookie(page) == "b=x=y" }
        waitFor(s, "the row gone") { a -> tagged(a, "cookie:a") == null && tagged(a, "cookie:b") != null }
    }

    @Test
    fun storageItemIsListedAndDeleted() = onPage { s ->
        s.onActivity { it.openPrivacyReport() }
        waitFor(s, "local storage") { a -> tagged(a, "storage:local")?.let { texts(it).contains(tp(R.plurals.items_count, 1)) } == true }
        s.onActivity { a -> click(tagged(a, "storage:local")!!) }
        waitFor(s, "the item") { a -> tagged(a, "item:k") != null }
        s.onActivity { a -> click(find(tagged(a, "item:k")!!) { it.contentDescription == a.getString(R.string.delete_item_x, "k") }!!) }
        var length = ""
        waitFor(s, "storage emptied") { a ->
            a.graph.tabs.active!!.web!!.evaluateJavascript("String(localStorage.length)") { length = it }
            length == "\"0\""
        }
    }

    @Test
    fun theReportClosesWhenThePageChanges() = onPage { s ->
        s.onActivity { it.openPrivacyReport() }
        waitFor(s, "the report") { a -> tagged(a, "report") != null }
        s.onActivity { it.navigate("${page}other", typed = false) }
        waitFor(s, "the report gone") { a -> tagged(a, "report") == null }
    }

    @Test
    fun incognitoUsesItsOwnCookies() {
        assumeTrue("incognito profile", DeviceInfo.multiProfile)
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            s.onActivity { a -> a.graph.tabs.open(incognito = true) }
            waitFor(s, "the incognito tab") { it.graph.tabs.active?.incognito == true }
            s.onActivity { it.navigate("${page}inc", typed = false) }
            waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.title == "Incognito" && !it.loading } }
            s.onActivity { it.openPrivacyReport(cookies = true) }
            waitFor(s, "its cookie") { a -> tagged(a, "cookie:a")?.let { texts(it).contains("2") } == true }
            s.onActivity { a -> a.graph.tabs.closeAll(incognito = true) }
        }
    }

    /** Runs [body] with the fixture page loaded in the active tab, its ad blocked. */
    private fun onPage(body: (ActivityScenario<BrowserActivity>) -> Unit) {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            waitFor(s, "the filter engine") { it.graph.adblock.engine.rules > 0 }
            s.onActivity { it.navigate(page, typed = false) }
            var seen = ""
            try {
                waitFor(s, "the page and its blocked ad") { a ->
                    a.graph.tabs.active!!.let {
                        seen = "${it.url} '${it.title}' loading=${it.loading} blocked=${CtCore.tabStats(it.runtimeId) ushr 32} rules=${a.graph.adblock.engine.rules}"
                        it.title == "Report" && !it.loading && (CtCore.tabStats(it.runtimeId) ushr 32) > 0
                    }
                }
            } catch (e: IllegalStateException) {
                throw IllegalStateException("${e.message}: $seen", e)
            }
            body(s)
        }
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

    private fun shownText(a: BrowserActivity, text: String): View? = find(a.window.decorView) { it is TextView && it.text.toString() == text }

    private fun click(v: View) {
        var at: View? = v
        while (at != null && !at.isClickable) at = at.parent as? View
        checkNotNull(at) { "nothing to tap at $v" }.performClick()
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
            if (!ok) SystemClock.sleep(150)
        }
        check(ok) { "timed out waiting for $what" }
    }

    private fun rebuild() {
        val deadline = SystemClock.uptimeMillis() + 30_000
        while (true) {
            val answer = JSONObject(CtCore.call("filters.rebuildEngine", "{}"))
            if (answer.has("ok")) return
            // A fresh install has not downloaded the lists turned back on: nothing to build.
            if (answer.optJSONObject("err")?.optString("message")?.contains("no list downloaded") == true) return
            check(SystemClock.uptimeMillis() < deadline) { "engine build: $answer" }
            SystemClock.sleep(200)
        }
    }

    private fun call(method: String, args: JSONObject) = Core.unwrap(CtCore.call(method, args.toString()))
}
