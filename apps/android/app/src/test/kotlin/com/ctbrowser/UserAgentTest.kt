package com.ctbrowser

import org.junit.Assert.assertEquals
import org.junit.Test

/** The agent of the app's own requests (docs/decisions/2026-12-07-rebrand-ctbrowser.md §5). */
class UserAgentTest {
    @Test fun theAgentNamesCtbrowserAndItsSite() =
        assertEquals("CTBrowser/1.0.0 (+https://ctbrowser.com)", CtApp.userAgent("1.0.0"))
}
