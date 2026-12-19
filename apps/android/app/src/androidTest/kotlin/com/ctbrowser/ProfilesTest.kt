package com.ctbrowser

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.profiles.Profile
import com.ctbrowser.profiles.Profiles
import com.ctbrowser.profiles.profileSheet
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Profiles on the real WebView (docs/superpowers/specs/2026-12-19-profiles-design.md): logins and tabs stay apart. */
@RunWith(AndroidJUnit4::class)
class ProfilesTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private val made = ArrayList<String>()

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            assumeTrue("this WebView has no profiles", DeviceInfo.multiProfile)
            app.graph.settings.set("onboarding_done", true) { latch.countDown() }
        }
        latch.await(10, TimeUnit.SECONDS)
    }

    /** Back in Main, without the profiles the test made. */
    @After
    fun mainAlone() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            started(s)
            go(s, Profiles.MAIN)
            for (id in made) {
                var done = false
                s.onActivity { a -> a.graph.profiles.delete(a, id) { done = true } }
                waitFor(s, "the delete") { done }
            }
        }
    }

    private val page = """<!doctype html><title>Login</title><p>Page</p><script>
        if(location.pathname=='/login'){document.cookie='who=main; path=/; max-age=9999';localStorage.setItem('who','main')}</script>"""

    private fun server() = FixtureServer { path ->
        if (path == "/login" || path == "/site") "text/html; charset=utf-8" to page.toByteArray() else null
    }

    @Test
    fun aLoginAndTheTabsStayInTheirProfile() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                started(s)
                open(s, server.base + "login")
                assertEquals("\"who=main\"", js(s, "document.cookie"))

                val shop = make(s, "Shop", 4)
                go(s, shop.id)
                s.onActivity { a ->
                    assertTrue("the new profile starts on a new tab", a.graph.tabs.active!!.isNewTab)
                    assertEquals(1, a.graph.tabs.tabs.size)
                    assertNull("no login came along", a.graph.profiles.cookies()?.getCookie(server.base))
                }
                open(s, server.base + "site")
                assertEquals("\"\"", js(s, "document.cookie"))
                assertEquals("null", js(s, "localStorage.getItem('who')"))
                assertEquals("the server saw no cookie", null, server.headersOf("/site")["cookie"])

                go(s, Profiles.MAIN)
                waitFor(s, "Main's page") { it.graph.tabs.active?.url == server.base + "login" && it.graph.tabs.active?.title == "Login" }
                assertEquals("the login is still there", "\"who=main\"", js(s, "document.cookie"))

                go(s, shop.id)
                s.onActivity { a -> assertEquals("its tab as it was left", server.base + "site", a.graph.tabs.active!!.url) }
            }
        }
    }

    @Test
    fun historyAndBookmarksFollowTheProfile() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                started(s)
                val shop = make(s, "Shop", 4)
                go(s, shop.id)
                open(s, server.base + "site")
                SystemClock.sleep(500) // the visit is written in its lane
                val page = JSONObject().put("limit", 20)
                fun visited() = JSONArray(app.graph.core.call("history.listHistory", page).toString()).let { a ->
                    (0 until a.length()).any { a.getJSONObject(it).getString("url") == server.base + "site" }
                }
                assertTrue("the profile that opened the page", visited())
                go(s, Profiles.MAIN)
                assertFalse("Main never saw the page", visited())
            }
        }
    }

    @Test
    fun deletingAProfileTakesItsDataAndReturnsToMain() {
        server().use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                started(s)
                val shop = make(s, "Gone", 1)
                go(s, shop.id)
                open(s, server.base + "login")
                go(s, Profiles.MAIN)
                var deleted = false
                s.onActivity { a -> a.graph.profiles.delete(a, shop.id) { deleted = it.isSuccess } }
                waitFor(s, "the delete") { deleted }
                made.remove(shop.id)
                waitFor(s, "its cookies gone") {
                    runCatching { androidx.webkit.ProfileStore.getInstance().getProfile(Profiles.webName(shop.id)!!) }.getOrNull()
                        ?.cookieManager?.getCookie(server.base) == null
                }
                s.onActivity { a ->
                    assertEquals(Profiles.MAIN, a.graph.profiles.active.id)
                    assertTrue(a.graph.profiles.all.none { it.id == shop.id })
                    assertFalse(a.graph.profiles.dir(shop.id).exists())
                }
            }
        }
    }

    @Test
    fun theAvatarOpensTheSheetWithEveryProfile() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            started(s)
            val shop = make(s, "Shop", 4)
            s.onActivity { it.newTab(incognito = false) }
            waitFor(s, "the avatar") { a -> find(a) { it.contentDescription == app.getString(R.string.profile_x, app.getString(R.string.profile_main)) }?.isShown == true }
            s.onActivity { profileSheet(it) }
            waitFor(s, "the sheet") { a -> find(a) { it.tag == "profile:" + shop.id } != null }
            s.onActivity { a ->
                assertTrue("the active one is marked", find(a) { it.tag == "profile:main" }!!.isSelected)
                assertNotNull(find(a) { it.tag == "profile:" + shop.id }!!.apply { performClick() })
            }
            waitFor(s, "the switch") { it.graph.profiles.active.id == shop.id && it.graph.tabs.active != null }
        }
    }

    // ---------- steps ----------

    private fun started(s: ActivityScenario<BrowserActivity>) = waitFor(s, "the tab session") { it.graph.tabs.active != null }

    private fun make(s: ActivityScenario<BrowserActivity>, name: String, color: Int): Profile {
        var profile: Profile? = null
        s.onActivity { a -> a.graph.profiles.create(name, color) { profile = it.getOrThrow() } }
        waitFor(s, "the new profile") { profile != null }
        return profile!!.also { made += it.id }
    }

    private fun go(s: ActivityScenario<BrowserActivity>, id: String) {
        var done = false
        s.onActivity { a -> a.switchProfile(id) { done = true } }
        waitFor(s, "profile $id") { done && it.graph.profiles.active.id == id && it.graph.tabs.active != null }
    }

    private fun open(s: ActivityScenario<BrowserActivity>, url: String) {
        s.onActivity { it.openInNewTab(url, incognito = false) }
        waitFor(s, url) { a -> a.graph.tabs.active?.let { it.url == url && !it.loading && it.title == "Login" } == true }
    }

    private fun js(s: ActivityScenario<BrowserActivity>, code: String): String {
        waitFor(s, "a page") { it.graph.tabs.active?.web != null && it.graph.tabs.active?.loading == false }
        var out: String? = null
        s.onActivity { a -> a.graph.tabs.active!!.web!!.evaluateJavascript(code) { out = it } }
        waitFor(s, code) { out != null }
        return out!!
    }

    private fun find(a: BrowserActivity, match: (View) -> Boolean): View? = find(a.window.decorView, match)

    private fun find(v: View, match: (View) -> Boolean): View? {
        if (match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), match)?.let { return it }
        return null
    }

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 15_000
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(50)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
