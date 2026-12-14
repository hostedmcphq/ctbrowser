package com.ctbrowser.browser

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Trending searches in the empty omnibox (docs/decisions/2026-12-07-trending.md). */
class TrendingTest {
    @Test
    fun theServersTermsAtMostSixWithoutJunk() {
        val json = """{"geo":"ID","terms":["timnas indonesia","  harga emas  ","","timnas indonesia","a\u0007b","x1","x2","x3","x4"]}"""
        assertEquals(listOf("timnas indonesia", "harga emas", "x1", "x2", "x3", "x4"), Trending.parse(json))
    }

    @Test
    fun anythingElseIsNoTerms() {
        assertEquals(emptyList<String>(), Trending.parse("<html>"))
        assertEquals(emptyList<String>(), Trending.parse("""{"terms":"nope"}"""))
        assertEquals(emptyList<String>(), Trending.parse(""))
    }

    @Test
    fun aListIsGoodForThreeHoursInItsCountry() {
        val hour = 3_600_000L
        assertFalse(Trending.stale(fetchedAt = 10 * hour, now = 12 * hour, cachedGeo = "ID", geo = "ID"))
        assertTrue("older than 3 hours", Trending.stale(10 * hour, 13 * hour + 1, "ID", "ID"))
        assertTrue("another country (roaming)", Trending.stale(10 * hour, 10 * hour, "ID", "SG"))
        assertTrue("never fetched", Trending.stale(0, 10 * hour, "", "ID"))
        assertTrue("an empty list is asked for again", Trending.stale(10 * hour, 10 * hour, "ID", "ID", empty = true))
    }

    @Test
    fun theCountryIsTheNetworksThenTheSimsThenTheRegion() {
        assertEquals("SG", Trending.country(network = "sg", sim = "id", region = "ID"))
        assertEquals("ID", Trending.country(network = "", sim = "id", region = "US"))
        assertEquals("US", Trending.country(network = null, sim = null, region = "US"))
        assertEquals("", Trending.country(network = "xyz", sim = "", region = ""))
    }
}
