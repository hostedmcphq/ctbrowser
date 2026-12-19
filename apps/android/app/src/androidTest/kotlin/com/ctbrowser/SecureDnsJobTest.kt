package com.ctbrowser

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.net.SecureDns
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Review finding 5: the background filter job downloads through Secure DNS like the browser does
 * (docs/09 §10.4), although no page and no WebView has started in its process.
 */
@RunWith(AndroidJUnit4::class)
class SecureDnsJobTest {
    private fun main(run: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(run)

    @Test
    fun appRequestsUseTheProxyBeforeAnyPage() {
        val dns = SecureDns { it.run() }
        assertNull(dns.proxyForApp())
        main { dns.prepareForApp("cloudflare", false) }
        assertNotNull("the job's downloads go through Secure DNS", dns.proxyForApp())
        // The browser starting later still turns WebView's proxy on.
        main { dns.apply("cloudflare", false) }
        assertTrue(dns.active)
    }

    @Test
    fun offLeavesAppRequestsDirect() {
        val dns = SecureDns { it.run() }
        main { dns.prepareForApp("off", false) }
        assertNull(dns.proxyForApp())
    }
}
