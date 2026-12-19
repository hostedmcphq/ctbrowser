package com.ctbrowser

import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.downloads.Download
import com.ctbrowser.downloads.DownloadState
import com.ctbrowser.profiles.Profile
import com.ctbrowser.profiles.Profiles
import com.ctbrowser.profiles.profileSheet
import com.ctbrowser.tabs.colorRow
import com.ctbrowser.tabs.groupColor
import com.ctbrowser.tabs.groupTint
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.dp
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

    /** Favicons and other slow jobs may hold the core's threads for seconds. */
    @Test
    fun aChangeDoesNotWaitForBusyThreads() {
        val free = CountDownLatch(1)
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            started(s)
            val shop = make(s, "Shop", 4)
            try {
                repeat(4) { app.graph.executor.execute { free.await(12, TimeUnit.SECONDS) } }
                var done = false
                s.onActivity { a -> a.switchProfile(shop.id) { done = true } }
                SystemClock.sleep(2_000)
                assertTrue("the new profile's tabs are there", done)
            } finally {
                free.countDown()
            }
            waitFor(s, "the new profile") { it.graph.tabs.active != null }
        }
    }

    @Test
    fun choicesForASiteStayInTheirProfile() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            started(s)
            val shop = make(s, "Shop", 4)
            s.onActivity { a ->
                a.webviews.httpAllowed += "old.example"
                a.webviews.documentAllowed += "blocked.example"
            }
            go(s, shop.id)
            s.onActivity { a ->
                assertEquals("Continue to http", emptySet<String>(), a.webviews.httpAllowed)
                assertEquals("Open anyway", emptySet<String>(), a.webviews.documentAllowed)
            }
        }
    }

    /** Download ids start at 1 in every profile. */
    @Test
    fun aSavedPageIsItsProfilesOwn() {
        fun saved(text: String) = java.io.File(app.cacheDir, "$text.source").apply { writeText(text) }.let { f ->
            Download(id = 987_654, systemId = null, url = "https://a.example/", fileName = "Page.mht", mime = "multipart/related", total = null,
                status = DownloadState.Done, localUri = android.net.Uri.fromFile(f).toString(), createdAt = 0, incognito = false)
        }
        fun copy(s: ActivityScenario<BrowserActivity>, text: String): java.io.File {
            var file: java.io.File? = null
            s.onActivity { a -> a.graph.downloads.offlineCopy(saved(text)) { file = it.getOrThrow() } }
            waitFor(s, "the copy") { file != null }
            return file!!
        }
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            started(s)
            val main = copy(s, "main")
            val shop = make(s, "Shop", 4)
            go(s, shop.id)
            val other = copy(s, "shop")
            assertEquals("Main's page is still its own", "main", main.readText())
            assertEquals("shop", other.readText())
            assertTrue("the WebView may open it", com.ctbrowser.downloads.DownloadGateway.isOfflineCopy(app, android.net.Uri.fromFile(other).toString()))
            go(s, Profiles.MAIN)
            var deleted = false
            s.onActivity { a -> a.graph.profiles.delete(a, shop.id) { deleted = it.isSuccess } }
            waitFor(s, "the delete") { deleted }
            made.remove(shop.id)
            assertFalse("it goes with its profile", other.exists())
            assertTrue(main.delete())
            for (n in listOf("main", "shop")) java.io.File(app.cacheDir, "$n.source").delete()
        }
    }

    @Test
    fun theAvatarOpensTheSheetWithEveryProfile() {
        assertEquals("a flag is one letter on this Android too", "\uD83C\uDDEE\uD83C\uDDE9", Profile("x", "\uD83C\uDDEE\uD83C\uDDE9 Indonesia", 0, 0).letter("Main"))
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

    /** The sheet of a window 320 dp wide: 8 dp beside the card, five profiles in it. */
    @Test
    fun fiveProfilesFitANarrowWindow() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            started(s)
            for (i in app.graph.profiles.all.size until app.graph.profiles.max) make(s, "P$i", i)
            s.onActivity { profileSheet(it) }
            waitFor(s, "the sheet") { a -> find(a) { it.tag == "profiles" }?.isLaidOut == true }
            s.onActivity { a ->
                val line = find(a) { it.tag == "profiles" } as ViewGroup
                val width = a.dp(320 - 2 * 8)
                line.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY), View.MeasureSpec.UNSPECIFIED)
                line.layout(0, 0, width, line.measuredHeight)
                val rings = (0 until line.childCount).map { i -> (line.getChildAt(i) as ViewGroup).let { cell -> cell.left + cell.getChildAt(0).left to cell.left + cell.getChildAt(0).right } }
                assertEquals(5, rings.size)
                assertTrue("inside the card: $rings", rings.first().first >= 0 && rings.last().second <= width)
                for ((x, y) in rings.zipWithNext()) assertTrue("apart: $rings", y.first - x.second >= a.dp(3))
                com.ctbrowser.ui.Sheet.dismissTop()
            }
        }
    }

    /** The colour a person picks is the one the avatar gets, in the dark theme too; its ring stands out there. */
    @Test
    fun theEditorShowsTheAvatarsColours() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            /** The middle of dot [i] and the ring round it, as drawn. */
            fun dot(a: BrowserActivity, row: ViewGroup, i: Int): Pair<Int, Int> {
                val cell = row.getChildAt(i)
                val size = View.MeasureSpec.makeMeasureSpec(a.dp(48), View.MeasureSpec.EXACTLY)
                cell.measure(size, size)
                cell.layout(0, 0, a.dp(48), a.dp(48))
                val seen = Bitmap.createBitmap(a.dp(48), a.dp(48), Bitmap.Config.ARGB_8888)
                cell.draw(Canvas(seen))
                return seen.getPixel(a.dp(24), a.dp(24)) to seen.getPixel(a.dp(24), a.dp(7))
            }
            s.onActivity { a ->
                for (p in listOf(Palette.LIGHT, Palette.DARK)) for (i in 0 until Profiles.COLORS) {
                    val (fill, ring) = dot(a, colorRow(a, p, i, avatar = true) {}, i)
                    assertEquals("the avatar's colour $i, dark ${p.dark}", groupTint(i), fill)
                    assertEquals("the ring $i, dark ${p.dark}", groupColor(i, p), ring)
                    assertEquals("a group's dot keeps its own", groupColor(i, p) to groupColor(i, p), dot(a, colorRow(a, p, i) {}, i))
                }
            }
            started(s)
            s.onActivity { com.ctbrowser.profiles.editProfileSheet(it, null) }
            fun dots(a: BrowserActivity) = find(a) { v ->
                v is android.widget.LinearLayout && v.isShown && v.childCount == Profiles.COLORS &&
                    (0 until v.childCount).all { v.getChildAt(it).let { c -> c is android.widget.FrameLayout && c.contentDescription != null } }
            } as ViewGroup?
            waitFor(s, "the editor's colours") { dots(it) != null }
            s.onActivity { a ->
                for (i in 0 until Profiles.COLORS) assertEquals("the editor's colour $i", groupTint(i), dot(a, dots(a)!!, i).first)
            }
        }
    }

    /** Two quick taps on Add, and Done on the keyboard, while the sheet slides out. */
    @Test
    fun addTappedTwiceMakesOneProfile() {
        ActivityScenario.launch(BrowserActivity::class.java).use { s ->
            started(s)
            val before = app.graph.profiles.all.map { it.id }.toSet()
            s.onActivity { com.ctbrowser.profiles.editProfileSheet(it, null) }
            waitFor(s, "the editor") { a -> find(a) { it is android.widget.EditText && it.hint == app.getString(R.string.profile_name) } != null }
            s.onActivity { a ->
                val field = find(a) { it is android.widget.EditText && it.hint == app.getString(R.string.profile_name) } as android.widget.EditText
                field.setText("Twice")
                val add = find(a) { it is android.widget.Button && it.text.toString() == app.getString(R.string.add) }!!
                add.performClick()
                add.performClick()
                field.onEditorAction(android.view.inputmethod.EditorInfo.IME_ACTION_DONE)
            }
            waitFor(s, "the new profile") { it.graph.profiles.active.name == "Twice" && it.graph.tabs.active != null }
            SystemClock.sleep(700)
            val new = app.graph.profiles.all.filter { it.id !in before }
            made += new.map { it.id }
            assertEquals(listOf("Twice"), new.map { it.name })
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
