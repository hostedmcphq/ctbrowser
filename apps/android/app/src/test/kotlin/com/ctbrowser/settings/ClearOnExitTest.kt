package com.ctbrowser.settings

import org.junit.Assert.assertEquals
import org.junit.Test

/** The kinds of data cleared on exit (docs/decisions/2026-12-07-setelan-via.md §5.3). */
class ClearOnExitTest {
    @Test
    fun typesAreReadFromTheCommaList() {
        assertEquals(setOf("tabs", "history", "cookies", "cache"), ClearOnExit.types("tabs,history,cookies,cache"))
        assertEquals(setOf("cache", "cookies"), ClearOnExit.types(" cache , cookies"))
        assertEquals(emptySet<String>(), ClearOnExit.types(""))
    }

    @Test
    fun unknownKindsAreDropped() {
        assertEquals(setOf("history"), ClearOnExit.types("history,passwords,,tabs2"))
    }

    @Test
    fun aKindIsAddedOrTakenOutInTheCoresOrder() {
        assertEquals("tabs,cache", ClearOnExit.with("cache", "tabs", true))
        assertEquals("tabs,history,cache", ClearOnExit.with("tabs,history,cookies,cache", "cookies", false))
        assertEquals("", ClearOnExit.with("history", "history", false))
    }
}
