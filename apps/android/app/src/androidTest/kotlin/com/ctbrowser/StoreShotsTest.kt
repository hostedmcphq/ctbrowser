package com.ctbrowser

import android.app.LocaleManager
import android.graphics.Bitmap
import android.os.LocaleList
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.SiteButton
import com.ctbrowser.core.CtCore
import org.json.JSONObject
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Store screenshots (docs/11 §4, tool/make_store_shots.py): the real app on the demo news site
 * `riverside-daily.pages.dev`, in each listing language. Not part of the suite: it needs the
 * network and runs only with `-Pandroid.testInstrumentationRunnerArguments.storeShots=<tags>`
 * (comma-separated app language tags, or `all`). Pictures go to the app's files, `shots/<tag>/`.
 */
@RunWith(AndroidJUnit4::class)
class StoreShotsTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    @Test
    fun capture() {
        val wanted = InstrumentationRegistry.getArguments().getString("storeShots")
        assumeTrue("store screenshots only on request", wanted != null)
        val tags = if (wanted == "all") ALL else wanted!!.split(',')
        val latch = CountDownLatch(1)
        instrumentation.runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
        val locales = app.getSystemService(LocaleManager::class.java)
        try {
            for (tag in tags) {
                instrumentation.runOnMainSync { locales.applicationLocales = LocaleList.forLanguageTags(tag) }
                SystemClock.sleep(500)
                shoot(tag)
            }
        } finally {
            instrumentation.runOnMainSync { locales.applicationLocales = LocaleList.getEmptyLocaleList() }
        }
    }

    private fun shoot(tag: String) {
        val dir = File(app.getExternalFilesDir("shots"), tag).apply { deleteRecursively(); mkdirs() }
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            waitFor(s, "the tab session") { it.graph.tabs.active != null }
            // Pages that load before the filter engine is in place are not filtered.
            waitFor(s, "the filter engine", ms = 60_000) { it.graph.adblock.engine.rules > 0 }
            s.onActivity { a ->
                a.graph.tabs.closeAll(incognito = true)
                a.graph.tabs.closeAll(incognito = false)
                a.openInNewTab(HOME)
            }
            loaded(s, HOME, blocking = true)

            // 1. The shield over the clean page: what it blocked here.
            s.onActivity { a -> find(a.window.decorView) { it is SiteButton }!!.performClick() }
            SystemClock.sleep(900)
            save(dir, "1_shield")
            s.onActivity { it.back() }
            SystemClock.sleep(600)

            // 2. The same page, clean and then with blocking off for the site.
            save(dir, "2_clean")
            site(s, enabled = false)
            loaded(s, HOME, blocking = false)
            SystemClock.sleep(1500) // the ad script adds its sticky banner
            save(dir, "3_ads")
            site(s, enabled = true)
            loaded(s, HOME, blocking = true)

            // 3. Tabs: three more articles, then the switcher.
            for (p in listOf("weather", "bakeries", "football")) {
                s.onActivity { it.openInNewTab("$BASE$p") }
                loaded(s, "$BASE$p", blocking = true)
            }
            // Only the four articles, each with its picture (taken when a tab is left).
            s.onActivity { a -> a.graph.tabs.tabs.filter { it.isNewTab }.forEach { a.graph.tabs.close(it.id) } }
            for (p in listOf("", "weather", "bakeries", "football", "")) {
                s.onActivity { a -> a.graph.tabs.activate(a.graph.tabs.tabs.first { it.url == "$BASE$p" }.id) }
                loaded(s, "$BASE$p", blocking = true)
                s.onActivity { it.captureActive() }
            }
            s.onActivity { it.openScreen("tabs") }
            SystemClock.sleep(1500)
            save(dir, "4_tabs")
            s.onActivity { it.back() }
            SystemClock.sleep(800)

            // 4. A new incognito tab. FLAG_SECURE keeps it out of screenshots; the test lifts it.
            s.onActivity { a -> a.graph.tabs.open(incognito = true) }
            SystemClock.sleep(1500)
            s.onActivity { a -> a.window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE) }
            SystemClock.sleep(600)
            save(dir, "5_incognito")
            s.onActivity { a -> a.graph.tabs.closeAll(incognito = true) }
            SystemClock.sleep(800)

            // 5. Ad blocking settings.
            s.onActivity { it.openScreen("adblock") }
            SystemClock.sleep(1500)
            save(dir, "6_adblock")
            s.onActivity { it.back() }
            s.onActivity { a -> a.graph.tabs.closeAll(incognito = false) }
        }
    }

    /** [url] loaded in the active tab; with [blocking], until the shield has counted something. */
    private fun loaded(s: ActivityScenario<BrowserActivity>, url: String, blocking: Boolean) {
        waitFor(s, "$url loaded", ms = 45_000) { a ->
            val tab = a.graph.tabs.active ?: return@waitFor false
            tab.url == url && !tab.loading && tab.progress >= 100 && tab.title.isNotEmpty()
        }
        if (blocking && !counted(s, 20_000)) {
            s.onActivity { a -> a.siteSettingsChanged(null) } // reload once
            check(counted(s, 30_000)) { "the shield counted nothing on $url" }
        }
        s.onActivity { a -> a.graph.tabs.active?.let { t ->
            android.util.Log.i("CT_SHOTS", "$url blocking=$blocking blocked=${CtCore.tabStats(t.runtimeId) ushr 32} web=${t.web != null}")
        } }
        SystemClock.sleep(1200) // cosmetic rules and the counter settle
    }

    /** Within [ms], the shield of the active tab counted something. */
    private fun counted(s: ActivityScenario<BrowserActivity>, ms: Long): Boolean {
        val deadline = SystemClock.uptimeMillis() + ms
        while (SystemClock.uptimeMillis() < deadline) {
            var n = 0L
            s.onActivity { a -> a.graph.tabs.active?.let { n = CtCore.tabStats(it.runtimeId) ushr 32 } }
            if (n > 0) return true
            SystemClock.sleep(300)
        }
        return false
    }

    private fun site(s: ActivityScenario<BrowserActivity>, enabled: Boolean) {
        app.graph.core.call("adblock.setSiteEnabled", JSONObject().put("url_or_host", HOME).put("enabled", enabled))
        s.onActivity { a -> a.siteSettingsChanged(null) }
        SystemClock.sleep(500)
    }

    private fun save(dir: File, name: String) {
        instrumentation.waitForIdleSync()
        val shot: Bitmap = instrumentation.uiAutomation.takeScreenshot() ?: error("no screenshot for $name")
        File(dir, "$name.png").outputStream().use { shot.compress(Bitmap.CompressFormat.PNG, 100, it) }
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
            instrumentation.waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(200)
        }
        var state = ""
        if (!ok) s.onActivity { a ->
            a.graph.tabs.active?.let { t ->
                state = "url=${t.url} loading=${t.loading} progress=${t.progress} title=${t.title} error=${t.error} " +
                    "blocked=${CtCore.tabStats(t.runtimeId) ushr 32} engine=${a.graph.adblock.engine} "
            }
        }
        check(ok) { "timed out waiting for $what ($state)" }
    }

    private companion object {
        const val BASE = "https://riverside-daily.pages.dev/"
        const val HOME = BASE
        /** App language tags of the 13 listing languages (tool/locales.json). */
        val ALL = listOf("en", "id", "es-419", "pt-BR", "de", "fr", "ru", "tr", "ja", "ko", "hi", "vi", "ar")
    }
}
