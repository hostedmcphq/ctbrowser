package com.ctbrowser

import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.core.CtCore
import com.ctbrowser.settings.SitePermission
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Site settings (docs/03 §6.9, docs/06 §8.7): a site's JavaScript setting holds from the page's
 * first script, and Reset gives the site back the default.
 */
@RunWith(AndroidJUnit4::class)
class SiteSettingsTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private val core = app.graph.core

    @Test
    fun aSiteWithJavascriptBlockedRunsNoScriptUntilReset() {
        val page = "<!doctype html><title>no script</title><script>document.title='script ran'</script>"
        FixtureServer { path -> if (path == "/") "text/html; charset=utf-8" to page.toByteArray() else null }.use { server ->
            core.call("sites.setSitePermission", JSONObject().put("url_or_host", server.base).put("permission", "Javascript").put("state", "Block"))
            assertEquals(2, CtCore.sitePermission(server.base, SitePermission.Javascript.ordinal))
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { it.navigate(server.base, typed = true) }
                waitFor(s, "the page without its script") { a -> a.graph.tabs.active!!.let { it.title == "no script" && !it.loading } }
                SystemClock.sleep(500)
                s.onActivity { assertEquals("no script", it.graph.tabs.active!!.title) }

                core.call("sites.resetSiteSettings", JSONObject().put("url_or_host", server.base))
                assertEquals(1, CtCore.sitePermission(server.base, SitePermission.Javascript.ordinal))
                s.onActivity { it.siteSettingsChanged(null) }
                waitFor(s, "the page with its script") { a -> a.graph.tabs.active!!.title == "script ran" }
            }
        }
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
