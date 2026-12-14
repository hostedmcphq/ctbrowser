package com.ctbrowser.browser

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PageProblemTest {
    @Test
    fun chromiumErrorsGetTheirKind() {
        assertEquals(PageProblem.OFFLINE, PageProblem.of("net::ERR_INTERNET_DISCONNECTED"))
        assertEquals(PageProblem.OFFLINE, PageProblem.of("net::ERR_NETWORK_IO_SUSPENDED"))
        assertEquals(PageProblem.NOT_FOUND, PageProblem.of("net::ERR_NAME_NOT_RESOLVED"))
        assertEquals(PageProblem.NOT_FOUND, PageProblem.of("net::ERR_NAME_RESOLUTION_FAILED"))
        assertEquals(PageProblem.TIMED_OUT, PageProblem.of("net::ERR_TIMED_OUT"))
        assertEquals(PageProblem.TIMED_OUT, PageProblem.of("net::ERR_CONNECTION_TIMED_OUT"))
        for (e in listOf("REFUSED", "RESET", "CLOSED", "ABORTED", "FAILED")) {
            assertEquals(e, PageProblem.REFUSED, PageProblem.of("net::ERR_CONNECTION_$e"))
        }
        assertEquals(PageProblem.REFUSED, PageProblem.of("net::ERR_EMPTY_RESPONSE"))
        assertEquals(PageProblem.REFUSED, PageProblem.of("net::ERR_ADDRESS_UNREACHABLE"))
        assertEquals(PageProblem.REDIRECTS, PageProblem.of("net::ERR_TOO_MANY_REDIRECTS"))
        assertEquals(PageProblem.SECURE_DNS, PageProblem.of("net::ERR_TUNNEL_CONNECTION_FAILED"))
        assertEquals(PageProblem.OTHER, PageProblem.of("net::ERR_ADDRESS_INVALID"))
        assertEquals(PageProblem.OTHER, PageProblem.of("Unknown error"))
    }

    @Test
    fun emptyHttpErrorPagesGetTheirKind() {
        assertEquals(PageProblem.HTTP_NOT_FOUND, PageProblem.of(PageProblem.http(404)))
        assertEquals(PageProblem.HTTP_NOT_FOUND, PageProblem.of(PageProblem.http(410)))
        assertEquals(PageProblem.HTTP_SERVER, PageProblem.of(PageProblem.http(500)))
        assertEquals(PageProblem.HTTP_SERVER, PageProblem.of(PageProblem.http(503)))
        assertEquals(PageProblem.HTTP_OTHER, PageProblem.of(PageProblem.http(403)))
        assertEquals(PageProblem.HTTP_OTHER, PageProblem.of(PageProblem.http(429)))
    }

    @Test
    fun aRendererThatDiedIsItsOwnKind() {
        assertEquals(PageProblem.CRASHED, PageProblem.of(PageProblem.CRASH))
    }

    @Test
    fun theCodeLineIsTheTechnicalName() {
        assertEquals("ERR_NAME_NOT_RESOLVED", PageProblem.code("net::ERR_NAME_NOT_RESOLVED"))
        assertEquals("HTTP 404", PageProblem.code(PageProblem.http(404)))
        assertEquals("Unknown error", PageProblem.code("Unknown error"))
        assertNull("no code to show for a page that stopped working", PageProblem.code(PageProblem.CRASH))
    }
}
