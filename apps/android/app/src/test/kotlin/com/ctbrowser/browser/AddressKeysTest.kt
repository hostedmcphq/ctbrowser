package com.ctbrowser.browser

import org.junit.Assert.assertEquals
import org.junit.Test

class AddressKeysTest {
    /** The keys above the keyboard end as the sites of the person's country do (docs/10 §4). */
    @Test
    fun theEndingsAreThoseOfTheCountry() {
        for ((country, endings) in mapOf(
            "ID" to listOf(".co.id", ".id"), "my" to listOf(".com.my", ".my"), "GB" to listOf(".co.uk", ".uk"),
            "jp" to listOf(".co.jp", ".jp"), "br" to listOf(".com.br", ".br"), "de" to listOf(".de", ".org"),
            "fr" to listOf(".fr", ".org"), "us" to listOf(".org", ".net"), "" to listOf(".org", ".net"),
        )) assertEquals(country, listOf("www.", ".com") + endings + "/", addressKeysFor(country))
    }
}
