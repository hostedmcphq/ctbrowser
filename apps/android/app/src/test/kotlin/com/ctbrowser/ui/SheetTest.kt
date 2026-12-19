package com.ctbrowser.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Where a floating sheet rests, and when its two buttons stand on each other (DESIGN.md §5). */
class SheetTest {
    private val gap = 8

    @Test
    fun itFloatsNearTheEdgeOverAGestureBar() {
        // The card runs under the thin bar; its content does not.
        assertEquals(SheetRest(gap = 8, pad = 16), sheetRest(nav = 24, ime = 0, gap = gap, gestures = 32))
        assertEquals(SheetRest(gap = 8, pad = 0), sheetRest(nav = 0, ime = 0, gap = gap, gestures = 32))
    }

    @Test
    fun itStandsAboveThreeButtonsAndTheKeyboard() {
        assertEquals(SheetRest(gap = 56, pad = 0), sheetRest(nav = 48, ime = 0, gap = gap, gestures = 32))
        assertEquals(SheetRest(gap = 308, pad = 0), sheetRest(nav = 24, ime = 300, gap = gap, gestures = 32))
    }

    @Test
    fun buttonsShareALineOnlyWhenBothLabelsFit() {
        assertFalse(sheetStacks(listOf(80, 100), width = 300, gap = 8))
        assertTrue("one long label", sheetStacks(listOf(80, 160), width = 300, gap = 8))
    }
}
