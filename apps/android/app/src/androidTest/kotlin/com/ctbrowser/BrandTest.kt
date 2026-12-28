package com.ctbrowser

import android.view.View
import android.widget.ImageView
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrandMark
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.SiteIconView
import com.ctbrowser.onboarding.ENGINES
import com.ctbrowser.onboarding.ENGINE_MARKS
import com.ctbrowser.onboarding.WelcomeScreen
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.xmlpull.v1.XmlPullParser

/** The app is CTBrowser (docs/decisions/2026-12-07-rebrand-ctbrowser.md §5). */
@RunWith(AndroidJUnit4::class)
class BrandTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Test
    fun thePackageIsCtbrowser() = assertEquals("com.ctbrowser.dev", app.packageName)

    @Test
    fun theDevLabelIsCtDev() =
        assertEquals("CT Dev", app.packageManager.getApplicationLabel(app.applicationInfo).toString())

    @Test
    fun theShortcutsOpenThisApp() {
        val xml = app.resources.getXml(R.xml.shortcuts)
        val targets = mutableListOf<Pair<String, String>>()
        while (xml.next() != XmlPullParser.END_DOCUMENT) {
            if (xml.eventType == XmlPullParser.START_TAG && xml.name == "intent") {
                targets += xml.getAttributeValue(ANDROID, "targetPackage") to xml.getAttributeValue(ANDROID, "targetClass")
            }
        }
        assertEquals(2, targets.size)
        targets.forEach { (pkg, cls) ->
            assertEquals(app.packageName, pkg)
            assertEquals(BrowserActivity::class.java.name, cls)
        }
    }

    @Test
    fun welcomeShowsTheWordmark() {
        var found: View? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val g = app.graph
            val screen = WelcomeScreen(app, Palette.LIGHT, g.core, g.settings, g.adblock) {}
            val hits = ArrayList<View>()
            screen.view.findViewsWithText(hits, "CTBrowser", View.FIND_VIEWS_WITH_CONTENT_DESCRIPTION)
            found = hits.singleOrNull()
        }
        val mark = found as ImageView
        assertNotNull(mark.drawable)
        assertEquals(app.dp(22), mark.layoutParams.height)
    }

    /** Each search engine is shown by its own mark on a site tile, in both themes. */
    @Test
    fun everySearchEngineHasItsMark() {
        assertEquals(ENGINES.map { it.first }.toSet(), ENGINE_MARKS.keys)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            for (palette in listOf(Palette.LIGHT, Palette.DARK)) for ((id, res) in ENGINE_MARKS) {
                val view = SiteIconView(app, palette).apply { setMark(res) }
                view.layout(0, 0, 120, 120)
                val b = android.graphics.Bitmap.createBitmap(120, 120, android.graphics.Bitmap.Config.ARGB_8888)
                view.draw(android.graphics.Canvas(b))
                assertEquals("$id: the tile", palette.field, b.getPixel(60, 8))
                val drawn = (0 until 120 * 120).count { b.getPixel(it % 120, it / 120) != palette.field && it % 120 in 28..92 && it / 120 in 28..92 }
                assertTrue("$id: $drawn pixels of the mark", drawn > 900)
            }
        }
    }

    /** Android 12+: the mark without the white tile, on the theme's paper (owner, 7 December 2026). */
    @Test
    fun theSplashIsTheMarkWithoutATile() {
        assumeTrue(android.os.Build.VERSION.SDK_INT >= 31)
        val a = app.obtainStyledAttributes(R.style.Theme_Ct, intArrayOf(
            android.R.attr.windowSplashScreenAnimatedIcon, android.R.attr.windowSplashScreenIconBackgroundColor))
        try {
            assertEquals(R.drawable.ic_splash, a.getResourceId(0, 0))
            assertEquals("no tile behind the mark", android.graphics.Color.TRANSPARENT, a.getColor(1, android.graphics.Color.RED))
        } finally {
            a.recycle()
        }
    }

    /**
     * The intro (owner, 7 December 2026: "more modern, not just buttons"): the mark beside the
     * wordmark, the level as two ways with what the chosen one blocks under it, the engines as tiles.
     */
    @Test
    fun welcomeOffersTwoWaysAndEngineTiles() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val g = app.graph
            val screen = WelcomeScreen(app, Palette.LIGHT, g.core, g.settings, g.adblock) {}
            fun described(label: String): View {
                val hits = ArrayList<View>()
                screen.view.findViewsWithText(hits, label, View.FIND_VIEWS_WITH_CONTENT_DESCRIPTION)
                return hits.single { it.contentDescription.toString() == label }
            }
            fun all(v: View, match: (View) -> Boolean): List<View> =
                (if (match(v)) listOf(v) else emptyList()) + ((v as? android.view.ViewGroup)?.let { gr -> (0 until gr.childCount).flatMap { all(gr.getChildAt(it), match) } } ?: emptyList())
            assertEquals("the mark", 1, all(screen.view) { it is BrandMark }.size)
            val standard = described(app.getString(R.string.standard) + ". " + app.getString(R.string.ads_trackers_cookie_notices_and_app))
            val maximum = described(app.getString(R.string.maximum) + ". " + app.getString(R.string.also_social_widgets_pop_ups_newsletter))
            val onMaximum = g.settings.filterPreset == "maksimal"
            assertEquals(!onMaximum, standard.isSelected)
            maximum.performClick()
            assertTrue(maximum.isSelected)
            assertFalse(standard.isSelected)
            assertEquals("what the chosen level blocks", 1,
                all(screen.view) { it is android.widget.TextView && it.contentDescription == null && it.text.toString() == app.getString(R.string.also_social_widgets_pop_ups_newsletter) }.size)
            val tiles = com.ctbrowser.onboarding.ENGINES.map { (_, name) -> described(name) }
            tiles.forEach { assertEquals("a tile with the engine's icon", 1, all(it) { v -> v is SiteIconView }.size) }
            tiles[2].performClick()
            assertEquals(listOf(false, false, true, false, false, false), tiles.map { it.isSelected })
            val start = all(screen.view) { it is android.widget.Button && it.text.toString() == app.getString(R.string.start_browsing) }.single()
            assertFalse("Start browsing stays on screen, outside the scrolling choices",
                generateSequence(start.parent) { it.parent }.any { it is android.widget.ScrollView })
        }
    }

    /**
     * The intro asks where the address bar goes (owner, 28 December 2026, after a review asked for
     * it at the bottom: the setting was there, under Settings › Appearance, but nobody found it).
     */
    @Test
    fun welcomeAsksWhereTheAddressBarGoes() {
        val g = app.graph
        val wasBottom = g.settings.addressBarBottom
        val wasDone = g.settings.onboardingDone
        val done = java.util.concurrent.CountDownLatch(1)
        fun all(v: View, match: (View) -> Boolean): List<View> =
            (if (match(v)) listOf(v) else emptyList()) + ((v as? android.view.ViewGroup)?.let { gr -> (0 until gr.childCount).flatMap { all(gr.getChildAt(it), match) } } ?: emptyList())
        try {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { g.settings.set("address_bar_bottom", false) }
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                val screen = WelcomeScreen(app, Palette.LIGHT, g.core, g.settings, g.adblock) { done.countDown() }
                fun described(label: String): View {
                    val hits = ArrayList<View>()
                    screen.view.findViewsWithText(hits, label, View.FIND_VIEWS_WITH_CONTENT_DESCRIPTION)
                    return hits.single { it.contentDescription.toString() == label }
                }
                assertEquals("the heading", 1,
                    all(screen.view) { it is android.widget.TextView && it.text.toString() == app.getString(R.string.address_bar) }.size)
                val top = described(app.getString(R.string.top))
                val bottom = described(app.getString(R.string.bottom_within_thumb_reach))
                assertTrue("top is the default", top.isSelected)
                assertFalse(bottom.isSelected)
                // Each way is a small phone with the bar drawn where it goes (owner, 28 December 2026:
                // "so people know what it is").
                for ((choice, barOnTop) in listOf(top to true, bottom to false)) {
                    val sketch = all(choice) { it.javaClass.simpleName == "PhoneSketch" }.single()
                    val w = app.dp(60)
                    val h = app.dp(100)
                    sketch.measure(View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(h, View.MeasureSpec.EXACTLY))
                    sketch.layout(0, 0, w, h)
                    val b = android.graphics.Bitmap.createBitmap(w, h, android.graphics.Bitmap.Config.ARGB_8888)
                    sketch.draw(android.graphics.Canvas(b))
                    val atTop = b.getPixel(app.dp(9), app.dp(13)) == Palette.LIGHT.accent
                    val atBottom = b.getPixel(app.dp(9), h - app.dp(13)) == Palette.LIGHT.accent
                    assertEquals("${choice.contentDescription}: the bar at the top", barOnTop, atTop)
                    assertEquals("${choice.contentDescription}: the bar at the bottom", !barOnTop, atBottom)
                }
                bottom.performClick()
                assertTrue(bottom.isSelected)
                assertFalse(top.isSelected)
                all(screen.view) { it is android.widget.Button && it.text.toString() == app.getString(R.string.start_browsing) }.single().performClick()
            }
            assertTrue("Start browsing finished", done.await(10, java.util.concurrent.TimeUnit.SECONDS))
            assertTrue("the choice is saved", g.settings.addressBarBottom)
        } finally {
            val restored = java.util.concurrent.CountDownLatch(1)
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                g.settings.set("address_bar_bottom", wasBottom) { g.settings.set("onboarding_done", wasDone) { restored.countDown() } }
            }
            restored.await(10, java.util.concurrent.TimeUnit.SECONDS)
        }
    }

    private companion object {
        const val ANDROID = "http://schemas.android.com/apk/res/android"
    }
}
