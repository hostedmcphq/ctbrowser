package com.ctbrowser.browser

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The user agent a page gets (docs/decisions/2026-12-07-setelan-via.md §5.2). */
class UserAgentChoiceTest {
    private val device = "Mozilla/5.0 (Linux; Android 16; Phone) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Mobile Safari/537.36"
    private val desktop = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36"
    private val presets = mapOf(
        "iphone" to "Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Mobile/15E148 Safari/604.1",
        "android" to "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Mobile Safari/537.36",
    )

    private fun ua(choice: String, desktopChosen: Boolean = false, tabDesktop: Boolean = false) =
        UserAgentChoice.userAgentFor(choice, device, desktop, presets, desktopChosen, tabDesktop)

    @Test
    fun defaultFollowsDesktopSiteByDefault() {
        assertEquals(device, ua("").ua)
        assertFalse(ua("").desktop)
        assertEquals(desktop, ua("", tabDesktop = true).ua)
        assertTrue(ua("", tabDesktop = true).desktop)
    }

    @Test
    fun siteChoiceWinsOverDesktopSiteByDefault() {
        assertEquals(presets["iphone"], ua("iphone", tabDesktop = true).ua)
        assertEquals("iOS", ua("iphone").platform)
        assertTrue(ua("iphone").mobile)
        assertEquals(desktop, ua("desktop").ua)
        assertTrue(ua("desktop").desktop)
        assertEquals("Linux", ua("desktop").platform)
        // On its own platform the Android choice is the device's own string.
        assertEquals(device, ua("android", tabDesktop = true).ua)
        assertFalse(ua("android", tabDesktop = true).desktop)
    }

    @Test
    fun theTabsDesktopSwitchWinsOverTheSite() {
        assertEquals(desktop, ua("iphone", desktopChosen = true, tabDesktop = true).ua)
        assertEquals(device, ua("desktop", desktopChosen = true, tabDesktop = false).ua)
        assertFalse(ua("desktop", desktopChosen = true, tabDesktop = false).desktop)
    }

    @Test
    fun customIsUsedAsWrittenWithAMatchingPlatform() {
        val windows = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Foo/1"
        assertEquals(windows, ua("custom:$windows").ua)
        assertEquals("Windows", ua("custom:$windows").platform)
        assertFalse(ua("custom:$windows").mobile)
        assertFalse(ua("custom:$windows").desktop)
        assertEquals("Android", ua("custom:Bot/1.0 Mobile").platform)
        assertTrue(ua("custom:Bot/1.0 Mobile").mobile)
    }

    @Test
    fun anUnknownChoiceIsTheDefault() {
        assertEquals(device, ua("mobile").ua)
        assertEquals(device, ua("custom:").ua)
    }
}
