package com.ctbrowser.browser

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The toolbar while scrolling (docs/decisions/2026-12-07-setelan-via.md §5.6). */
class BarVisibilityTest {
    private val h = 52
    private val threshold = 8
    private val free = BarState(atTop = false, error = false, editing = false, keyboard = false, shortPage = false,
        accessibility = false, enabled = true, newTab = false)

    /** Scrolls by each step in turn from a shown bar; the hidden part at the end. */
    private fun scroll(vararg dys: Int): Int {
        var m = BarMotion()
        for (dy in dys) m = BarVisibility.step(m, dy, h, threshold)
        return m.offset
    }

    @Test
    fun lessThanEightDpDownKeepsTheBar() {
        assertEquals(0, scroll(3, 4))
    }

    @Test
    fun downPastEightDpHidesItWithThePage() {
        assertEquals(8, scroll(4, 4, 4, 4))
        assertEquals(h, scroll(8, 100))
    }

    @Test
    fun upShowsItAgain() {
        assertEquals(h - 20, scroll(8, 100, -20))
        assertEquals(0, scroll(8, 100, -200))
    }

    @Test
    fun upResetsTheThreshold() {
        assertEquals(0, scroll(6, -1, 6))
    }

    @Test
    fun settlesToTheNearerEnd() {
        assertEquals(h, BarVisibility.settle(30, h))
        assertEquals(0, BarVisibility.settle(20, h))
    }

    @Test
    fun aFreePageLetsItHide() {
        assertFalse(BarVisibility.pinned(free))
    }

    @Test
    fun theBarStaysWhenItMust() {
        for (s in listOf(
            free.copy(atTop = true), free.copy(error = true), free.copy(editing = true), free.copy(keyboard = true),
            free.copy(shortPage = true), free.copy(accessibility = true), free.copy(enabled = false), free.copy(newTab = true),
        )) assertTrue(s.toString(), BarVisibility.pinned(s))
    }
}
