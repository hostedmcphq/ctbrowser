package com.ctbrowser.browser

import org.junit.Assert.assertEquals
import org.junit.Test

class SiteCookiesTest {
    @Test
    fun eachPairIsSplitAtItsFirstEqualsSign() {
        assertEquals(listOf("a" to "1", "b" to "x=y", "c" to "", "d" to ""), SiteCookies.parse("a=1; b=x=y; c=; d"))
    }

    @Test
    fun duplicatesStayInOrderAndBlanksGo() {
        assertEquals(listOf("s" to "1", "s" to "2"), SiteCookies.parse(" s=1 ;; s=2 ; "))
        assertEquals(emptyList<Pair<String, String>>(), SiteCookies.parse(null))
    }
}
