package com.ctbrowser.adblock

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Rules the browser writes into My filters (docs/decisions/2026-12-07-setelan-via.md §5.1, §6). */
class MyFilterRulesTest {
    @Test fun aDomainRuleCoversTheHostWithoutWww() {
        assertEquals("||ads.example^", MyFilterRules.domain("ads.example"))
        assertEquals("||example.com^", MyFilterRules.domain("WWW.Example.com"))
    }

    @Test fun aLinkRuleIsThatAddressAsAPage() {
        assertEquals("|https://a.example/p?x=1|\$document,subdocument", MyFilterRules.link("https://a.example/p?x=1"))
        // `$` and `|` would end the pattern early: no rule rather than a wrong one.
        assertNull(MyFilterRules.link("https://a.example/p?\$x"))
        assertNull(MyFilterRules.link("https://a.example/a|b"))
        assertNull(MyFilterRules.link("javascript:void(0)"))
    }

    @Test fun anElementRuleIsForThePageHostWithoutWww() {
        assertEquals("news.example##.promo > a", MyFilterRules.element("https://www.news.example/a?b", ".promo > a"))
        assertEquals("m.news.example##div:nth-of-type(2)", MyFilterRules.element("https://m.news.example/", "div:nth-of-type(2)"))
        assertNull(MyFilterRules.element("about:blank", ".x"))
        assertNull(MyFilterRules.element("https://news.example/", "  "))
    }

    @Test fun onlyAnotherSiteIsOfferedForBlocking() {
        assertTrue(MyFilterRules.offersDomain(pageSite = "news.example", targetSite = "ads.example"))
        assertFalse(MyFilterRules.offersDomain(pageSite = "news.example", targetSite = "news.example"))
        assertFalse(MyFilterRules.offersDomain(pageSite = "news.example", targetSite = ""))
    }

    @Test fun theHostOfALink() {
        assertEquals("cdn.ads.example", MyFilterRules.host("https://cdn.ads.example:8443/x.png"))
        assertNull(MyFilterRules.host("data:image/png;base64,AAAA"))
    }
}
