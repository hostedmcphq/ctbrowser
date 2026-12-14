package com.ctbrowser.browser

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ProblemPageTest {
    @Test
    fun withoutAnyNetworkAFailedLookupOrConnectionIsOffline() {
        assertTrue(ProblemPage.offline("net::ERR_INTERNET_DISCONNECTED", anyNetwork = true))
        for (e in listOf("ERR_NAME_NOT_RESOLVED", "ERR_CONNECTION_TIMED_OUT", "ERR_CONNECTION_REFUSED", "ERR_TUNNEL_CONNECTION_FAILED", "ERR_ADDRESS_INVALID")) {
            assertTrue(e, ProblemPage.offline("net::$e", anyNetwork = false))
            assertFalse(e, ProblemPage.offline("net::$e", anyNetwork = true))
        }
    }

    @Test
    fun aSiteThatAnsweredIsNeverOffline() {
        assertFalse(ProblemPage.offline(PageProblem.http(404), anyNetwork = false))
        assertFalse(ProblemPage.offline("net::ERR_TOO_MANY_REDIRECTS", anyNetwork = false))
        assertFalse(ProblemPage.offline(PageProblem.CRASH, anyNetwork = false))
    }
}
