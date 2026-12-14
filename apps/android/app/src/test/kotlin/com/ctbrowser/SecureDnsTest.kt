package com.ctbrowser

import com.ctbrowser.net.DohClient
import com.ctbrowser.net.SecureDnsProxy
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.net.InetAddress
import java.net.ServerSocket

/** Secure DNS (docs/09 §10): the DNS wire format and the CONNECT request the proxy accepts. */
class SecureDnsTest {
    @Test
    fun aQuestionIsEncodedAsRfc1035() {
        val q = DohClient.question("ddg.gg", DohClient.TYPE_A)
        val expected = byteArrayOf(0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 3, 'd'.code.toByte(), 'd'.code.toByte(), 'g'.code.toByte(),
            2, 'g'.code.toByte(), 'g'.code.toByte(), 0, 0, 1, 0, 1)
        assertArrayEquals(expected, q)
    }

    @Test
    fun aCnameChainGivesItsAddressesAndTheSmallestTtl() {
        val q = DohClient.question("www.example.com", DohClient.TYPE_A)
        val answer = q.copyOf().also {
            it[2] = 0x81.toByte(); it[3] = 0x80.toByte() // response, no error
            it[7] = 3 // three answers
        } + byteArrayOf(
            // www.example.com CNAME example.com (compressed), TTL 300
            0xc0.toByte(), 12, 0, 5, 0, 1, 0, 0, 1, 44, 0, 2, 0xc0.toByte(), 16,
            // example.com A 93.184.215.14, TTL 120
            0xc0.toByte(), 16, 0, 1, 0, 1, 0, 0, 0, 120, 0, 4, 93, 184.toByte(), 215.toByte(), 14,
            // example.com A 93.184.215.15, TTL 600
            0xc0.toByte(), 16, 0, 1, 0, 1, 0, 0, 2, 88, 0, 4, 93, 184.toByte(), 215.toByte(), 15,
        )
        val (addresses, ttl) = DohClient.answers(answer, DohClient.TYPE_A)
        assertEquals(listOf("93.184.215.14", "93.184.215.15"), addresses.map { it.hostAddress })
        assertEquals(120, ttl)
    }

    @Test
    fun aServerFailureIsNotAnEmptyAnswer() {
        val q = DohClient.question("example.com", DohClient.TYPE_A).also { it[2] = 0x81.toByte(); it[3] = 0x82.toByte() }
        assertEquals(-1, DohClient.answers(q, DohClient.TYPE_A).second)
    }

    @Test
    fun onlyPlainHostsAndPortsAreTunnelled() {
        assertEquals("duckduckgo.com" to 443, SecureDnsProxy.target("duckduckgo.com:443"))
        assertEquals("[2606:4700::1111]" to 443, SecureDnsProxy.target("[2606:4700::1111]:443"))
        assertEquals("1.1.1.1" to 853, SecureDnsProxy.target("1.1.1.1:853"))
        assertNull(SecureDnsProxy.target("duckduckgo.com"))
        assertNull(SecureDnsProxy.target("bad host:443"))
        assertNull(SecureDnsProxy.target("x.com:0"))
        assertNull(SecureDnsProxy.target("x.com:70000"))
    }

    @Test
    fun theRequestHeadEndsAtTheBlankLineAndIsCapped() {
        val head = "CONNECT a.com:443 HTTP/1.1\r\nHost: a.com:443\r\n\r\n"
        assertEquals(head.trimEnd(), SecureDnsProxy.readHead(ByteArrayInputStream((head + "tls bytes").toByteArray())))
        assertNull(SecureDnsProxy.readHead(ByteArrayInputStream("CONNECT a.com:443 HTTP/1.1\r\n".toByteArray())))
        assertNull(SecureDnsProxy.readHead(ByteArrayInputStream(("X-A: " + "a".repeat(9000) + "\r\n\r\n").toByteArray())))
    }

    /** 192.0.2.x (TEST-NET-1) never answers: a dead address must not hold up a live one. */
    @Test
    fun aDeadAddressDoesNotHoldUpALiveOne() {
        ServerSocket(0, 50, InetAddress.getByName("127.0.0.1")).use { server ->
            val start = System.nanoTime()
            val socket = SecureDnsProxy.dial(
                listOf(InetAddress.getByName("192.0.2.1"), InetAddress.getByName("127.0.0.1")), server.localPort, stagger = 300,
            )
            val ms = (System.nanoTime() - start) / 1_000_000
            assertNotNull(socket)
            socket?.close()
            assertTrue("took $ms ms", ms < 3000)
        }
    }

    @Test
    fun deadAddressesGiveUpAtTheDeadline() {
        val dead = (1..4).map { InetAddress.getByName("192.0.2.$it") }
        val start = System.nanoTime()
        val socket = SecureDnsProxy.dial(dead, 443, stagger = 300, deadline = 1500)
        val ms = (System.nanoTime() - start) / 1_000_000
        assertNull(socket)
        assertTrue("took $ms ms", ms < 4000)
    }
}
