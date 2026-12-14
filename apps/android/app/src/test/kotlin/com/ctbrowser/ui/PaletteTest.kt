package com.ctbrowser.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.pow

/** The A · Kunci palette (docs/decisions/2026-12-07-rebrand-ctbrowser.md §4.3). */
class PaletteTest {
    @Test fun lightIsNavyWithSaffron() {
        assertEquals(0xFF0F1A2B.toInt(), Palette.LIGHT.accent)
        assertEquals(0xFFF5B301.toInt(), Palette.LIGHT.onAccent)
        assertEquals(0xFFF4F5F7.toInt(), Palette.LIGHT.paper)
    }

    @Test fun darkTurnsThePairAround() {
        assertEquals(0xFFF5B301.toInt(), Palette.DARK.accent)
        assertEquals(0xFF0F1A2B.toInt(), Palette.DARK.onAccent)
        assertEquals(0xFF0E141D.toInt(), Palette.DARK.paper)
    }

    @Test fun mutedTextKeepsItsContrast() {
        assertTrue(contrast(Palette.LIGHT.inkMuted, Palette.LIGHT.field) >= 4.5)
        assertTrue(contrast(Palette.DARK.inkMuted, Palette.DARK.field) >= 4.5)
        assertTrue(contrast(Palette.INCOGNITO.accent, Palette.INCOGNITO.paper) >= 4.5)
    }

    /** WCAG 2 contrast ratio of two opaque ARGB colors. */
    private fun contrast(a: Int, b: Int): Double {
        val la = luminance(a)
        val lb = luminance(b)
        return (maxOf(la, lb) + 0.05) / (minOf(la, lb) + 0.05)
    }

    private fun luminance(c: Int): Double {
        fun channel(v: Int): Double {
            val s = v / 255.0
            return if (s <= 0.04045) s / 12.92 else ((s + 0.055) / 1.055).pow(2.4)
        }
        return 0.2126 * channel(c shr 16 and 0xFF) + 0.7152 * channel(c shr 8 and 0xFF) + 0.0722 * channel(c and 0xFF)
    }
}
