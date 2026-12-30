package com.ctbrowser.net

import android.util.Base64
import android.util.Log
import androidx.webkit.ProxyConfig
import androidx.webkit.ProxyController
import androidx.webkit.WebViewFeature
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.URL
import java.security.SecureRandom
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executor
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/** A DNS-over-HTTPS service; addresses first, so a network that answers DNS falsely is bypassed. */
class DohResolver(val id: String, val label: String, val urls: List<String>)

/** Resolvers offered in Settings (docs/09 §10); reachable by IP, so no plain DNS is needed first. */
val DOH_RESOLVERS = listOf(
    DohResolver("cloudflare", "Cloudflare", listOf("https://1.1.1.1/dns-query", "https://1.0.0.1/dns-query")),
    DohResolver("quad9", "Quad9", listOf("https://9.9.9.9/dns-query", "https://149.112.112.112/dns-query")),
    DohResolver("adguard", "AdGuard", listOf("https://94.140.14.14/dns-query", "https://94.140.15.15/dns-query")),
    DohResolver("google", "Google", listOf("https://dns.google/dns-query")),
)

/**
 * DNS over HTTPS (RFC 8484, POST `application/dns-message`) with a TTL cache in memory, one for
 * normal tabs and one for incognito tabs (docs/07 §12). Blocking; called from proxy threads.
 */
class DohClient(private val urls: List<String>) {
    private class Entry(val addresses: List<InetAddress>, val expires: Long)
    private val caches = arrayOf(ConcurrentHashMap<String, Entry>(), ConcurrentHashMap<String, Entry>())
    /** A resolver that just failed is skipped for a while, so each new site does not wait for it. */
    private val downUntil = ConcurrentHashMap<String, Long>()

    fun clearIncognito() = caches[1].clear()

    /** Addresses for [host], IPv4 first; empty when no resolver answered. */
    fun lookup(host: String, incognito: Boolean): List<InetAddress> {
        val cache = caches[if (incognito) 1 else 0]
        val now = System.currentTimeMillis()
        cache[host]?.takeIf { it.expires > now }?.let { return it.addresses }
        if (com.ctbrowser.core.Bench.ON) {
            val begin = android.os.SystemClock.elapsedRealtime()
            return lookupUncached(host, cache, now).also {
                com.ctbrowser.core.Bench.log("doh $host ms=${android.os.SystemClock.elapsedRealtime() - begin} n=${it.size}")
            }
        }
        return lookupUncached(host, cache, now)
    }

    private fun lookupUncached(host: String, cache: ConcurrentHashMap<String, Entry>, now: Long): List<InetAddress> {
        for (url in urls) {
            if ((downUntil[url] ?: 0) > now) continue
            val v4 = runCatching { query(url, host, TYPE_A) }.getOrNull()
            if (v4 == null) {
                downUntil[url] = System.currentTimeMillis() + 30_000
                continue
            }
            downUntil.remove(url)
            val v6 = runCatching { query(url, host, TYPE_AAAA) }.getOrNull()
            val all = v4.first + (v6?.first ?: emptyList())
            if (all.isEmpty() && v4.second < 0) continue // resolver error: try the next one
            val ttl = listOfNotNull(v4.second.takeIf { it > 0 }, v6?.second?.takeIf { it > 0 }).minOrNull() ?: 60
            cache[host] = Entry(all, now + ttl.coerceIn(30, 3600) * 1000L)
            if (cache.size > 2000) cache.clear()
            return all
        }
        return emptyList()
    }

    /** One DNS question; returns the addresses and the smallest TTL, or -1 on a server failure. */
    private fun query(url: String, host: String, type: Int): Pair<List<InetAddress>, Int> {
        val c = URL(url).openConnection() as HttpURLConnection
        try {
            c.connectTimeout = 4000
            c.readTimeout = 4000
            c.doOutput = true
            c.setRequestProperty("Content-Type", "application/dns-message")
            c.setRequestProperty("Accept", "application/dns-message")
            c.outputStream.use { it.write(question(host, type)) }
            if (c.responseCode != 200) throw IOException("DoH ${c.responseCode}")
            return answers(c.inputStream.use { readAll(it, 65_535) }, type)
        } finally {
            c.disconnect()
        }
    }

    companion object {
        const val TYPE_A = 1
        const val TYPE_AAAA = 28

        fun question(host: String, type: Int): ByteArray {
            val out = ByteArrayOutputStream()
            // id 0 (RFC 8484 §4.1), recursion desired, one question.
            out.write(byteArrayOf(0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0))
            for (label in host.trimEnd('.').split('.')) {
                val b = label.toByteArray(Charsets.US_ASCII)
                require(b.size in 1..63) { "bad label" }
                out.write(b.size); out.write(b)
            }
            out.write(0)
            out.write(byteArrayOf(0, type.toByte(), 0, 1))
            return out.toByteArray()
        }

        /** A and AAAA records of a DNS response (CNAME chains included by the resolver). */
        fun answers(msg: ByteArray, type: Int): Pair<List<InetAddress>, Int> {
            fun u16(i: Int) = ((msg[i].toInt() and 0xff) shl 8) or (msg[i + 1].toInt() and 0xff)
            fun skipName(start: Int): Int {
                var i = start
                while (true) {
                    val len = msg[i].toInt() and 0xff
                    if (len == 0) return i + 1
                    if (len and 0xc0 == 0xc0) return i + 2
                    i += len + 1
                }
            }
            val rcode = msg[3].toInt() and 0x0f
            if (rcode == 2 || rcode == 5) return emptyList<InetAddress>() to -1 // SERVFAIL, REFUSED
            val questions = u16(4)
            val count = u16(6)
            var i = 12
            repeat(questions) { i = skipName(i) + 4 }
            val out = mutableListOf<InetAddress>()
            var ttl = Int.MAX_VALUE
            repeat(count) {
                i = skipName(i)
                val rType = u16(i)
                val rTtl = (u16(i + 4) shl 16) or u16(i + 6)
                val len = u16(i + 8)
                i += 10
                if (rType == type && ((type == TYPE_A && len == 4) || (type == TYPE_AAAA && len == 16))) {
                    out += InetAddress.getByAddress(msg.copyOfRange(i, i + len))
                    ttl = minOf(ttl, rTtl)
                }
                i += len
            }
            return out to (if (ttl == Int.MAX_VALUE) 60 else ttl)
        }

        fun readAll(input: InputStream, max: Int): ByteArray {
            val out = ByteArrayOutputStream()
            val buf = ByteArray(4096)
            while (true) {
                val n = input.read(buf)
                if (n < 0) return out.toByteArray()
                out.write(buf, 0, n)
                if (out.size() > max) throw IOException("too large")
            }
        }
    }
}

/**
 * Secure DNS (ADR-22 stage 1, docs/04 §10): a CONNECT proxy on 127.0.0.1 that WebView uses for
 * https. Names are looked up over DNS-over-HTTPS, then the bytes are passed through untouched; TLS
 * stays between the page and the site. Only this app knows the session token (WebView answers the
 * 407 through `onReceivedHttpAuthRequest`, `Http` through `java.net.Authenticator`), so other apps
 * cannot use the proxy.
 */
class SecureDnsProxy(private val token: String) {
    /** The resolver in use; swapped when Settings change, without restarting the proxy. */
    @Volatile var doh: DohClient? = null
    @Volatile var strict = false
    private val server = ServerSocket(0, 128, InetAddress.getByName("127.0.0.1"))
    val port: Int get() = server.localPort
    private val serial = AtomicInteger()

    /** Names nobody knows, until the page that asked reads why its tunnel failed; the newest 32, in memory only. */
    private val missing = LinkedHashSet<String>()

    @Volatile private var open = true

    init {
        thread("ct-dns-accept") {
            while (open) {
                val client = runCatching { server.accept() }.getOrNull() ?: break
                thread("ct-dns-${serial.incrementAndGet()}") { handle(client) }
            }
        }
    }

    fun close() {
        open = false
        runCatching { server.close() }
    }

    private fun handle(client: Socket) {
        var upstream: Socket? = null
        try {
            client.tcpNoDelay = true
            client.soTimeout = 15_000
            val input = client.getInputStream()
            val out = client.getOutputStream()
            var parts: List<String>
            var user: String?
            var asked = 0
            while (true) {
                val lines = (readHead(input) ?: return client.close()).split("\r\n")
                parts = lines.first().split(' ')
                if (parts.size < 3 || parts[0] != "CONNECT") return reply(out, "405 Method Not Allowed", client)
                user = authUser(lines.drop(1))
                if (user != null) break
                if (++asked > 2) return reply(out, "407 Proxy Authentication Required", client)
                // The connection stays open: Android's HttpURLConnection sends the answer to a
                // 407 on the same socket, and WebView handles either way.
                out.write("HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"$REALM\"\r\nContent-Length: 0\r\n\r\n".toByteArray())
                out.flush()
            }
            val (host, port) = target(parts[1]) ?: return reply(out, "400 Bad Request", client)
            val addresses = resolve(host, incognito = user == USER_INCOGNITO)
            if (addresses.isEmpty()) {
                // In strict mode the resolver may be what failed: that has a page of its own.
                if (!strict) synchronized(missing) {
                    missing += host.lowercase()
                    if (missing.size > 32) missing.remove(missing.first())
                }
                return reply(out, "502 Bad Gateway", client)
            }
            wasMissing(host) // it exists now: a later failure has another reason
            upstream = dial(addresses, port) ?: return reply(out, "504 Gateway Timeout", client)
            client.soTimeout = 0
            out.write("HTTP/1.1 200 Connection Established\r\n\r\n".toByteArray())
            out.flush()
            val up = upstream
            val back = thread("ct-dns-${serial.get()}r") { pipe(up.getInputStream(), out, client, up) }
            pipe(input, up.getOutputStream(), up, client)
            back.join()
        } catch (_: IOException) {
        } finally {
            runCatching { client.close() }
            runCatching { upstream?.close() }
        }
    }

    /** True once when the last tunnel to [host] failed because no DNS knows the name. */
    fun wasMissing(host: String): Boolean = synchronized(missing) { missing.remove(host.lowercase()) }

    fun forgetMissing() = synchronized(missing) { missing.clear() }

    private fun resolve(host: String, incognito: Boolean): List<InetAddress> {
        if (IP_LITERAL.matches(host)) return listOf(InetAddress.getByName(host.trim('[', ']')))
        val found = doh?.lookup(host, incognito) ?: emptyList()
        if (found.isNotEmpty() || strict) return found
        // Not strict: when every resolver fails, the network's own DNS (docs/09 §10.2).
        return runCatching { InetAddress.getAllByName(host).toList() }.getOrDefault(emptyList())
    }

    private fun authUser(headers: List<String>): String? {
        val value = headers.firstOrNull { it.startsWith("Proxy-Authorization:", ignoreCase = true) }
            ?.substringAfter(':')?.trim() ?: return null
        if (!value.startsWith("Basic ", ignoreCase = true)) return null
        val pair = runCatching { String(Base64.decode(value.substring(6).trim(), Base64.DEFAULT)) }.getOrNull() ?: return null
        val user = pair.substringBefore(':')
        return user.takeIf { pair.substringAfter(':') == token && (it == USER_NORMAL || it == USER_INCOGNITO) }
    }

    private fun reply(out: OutputStream, status: String, client: Socket) {
        runCatching {
            out.write("HTTP/1.1 $status\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".toByteArray())
            out.flush()
        }
        runCatching { client.close() }
    }

    companion object {
        /**
         * The first of [addresses] to connect, IPv4 first (many mobile networks still lack working
         * IPv6), at most 4. Like RFC 8305: the next address starts [stagger] ms after the one before,
         * or at once when one fails; the first to connect wins and the others close. Nothing within
         * [deadline] ms gives null (docs/09 §10.2).
         */
        fun dial(addresses: List<InetAddress>, port: Int, stagger: Long = 1000, deadline: Long = 10_000): Socket? {
            val list = addresses.sortedBy { if (it.address.size == 4) 0 else 1 }.take(4)
            if (list.isEmpty()) return null
            val results = LinkedBlockingQueue<Pair<Socket, Boolean>>()
            val sockets = mutableListOf<Socket>()
            fun start() {
                val address = list[sockets.size]
                val socket = Socket().also { sockets += it }
                thread("ct-dns-dial") {
                    val ok = runCatching {
                        socket.tcpNoDelay = true
                        socket.connect(InetSocketAddress(address, port), deadline.toInt())
                    }.isSuccess
                    results.put(socket to ok)
                }
            }
            val end = System.nanoTime() + deadline * 1_000_000
            var failed = 0
            start()
            while (true) {
                val left = end - System.nanoTime()
                if (left <= 0) break
                val more = sockets.size < list.size
                val result = results.poll(if (more) minOf(stagger * 1_000_000, left) else left, TimeUnit.NANOSECONDS)
                when {
                    result == null -> if (more) start()
                    result.second -> {
                        for (other in sockets) if (other !== result.first) runCatching { other.close() }
                        return result.first
                    }
                    ++failed == list.size -> break
                    more -> start()
                }
            }
            for (socket in sockets) runCatching { socket.close() }
            return null
        }

        const val REALM = "CTBrowser Secure DNS"
        const val USER_NORMAL = "tab"
        const val USER_INCOGNITO = "incognito"
        private val IP_LITERAL = Regex("""^(\d{1,3}(\.\d{1,3}){3}|\[[0-9a-fA-F:.]+])$""")
        private val HOST = Regex("""^[A-Za-z0-9]([A-Za-z0-9-]{0,62}\.)*[A-Za-z0-9-]{1,63}\.?$""")

        /** `host:port` of a CONNECT line; null for anything that is not a plain name or address. */
        fun target(authority: String): Pair<String, Int>? {
            val colon = authority.lastIndexOf(':')
            if (colon <= 0) return null
            val host = authority.substring(0, colon)
            val port = authority.substring(colon + 1).toIntOrNull()?.takeIf { it in 1..65535 } ?: return null
            if (host.length > 253 || !(HOST.matches(host) || IP_LITERAL.matches(host))) return null
            return host to port
        }

        /** The request head up to the blank line; null when it is malformed or over 8 KB. */
        fun readHead(input: InputStream): String? {
            val buf = ByteArrayOutputStream()
            var last4 = 0
            while (buf.size() < 8192) {
                val b = input.read()
                if (b < 0) return null
                buf.write(b)
                last4 = (last4 shl 8) or b
                if (last4 == 0x0d0a0d0a) return buf.toString("ISO-8859-1").trimEnd()
            }
            return null
        }

        private fun pipe(from: InputStream, to: OutputStream, toSocket: Socket, fromSocket: Socket) {
            val buf = ByteArray(16 * 1024)
            try {
                while (true) {
                    val n = from.read(buf)
                    if (n < 0) break
                    to.write(buf, 0, n)
                    to.flush()
                }
            } catch (_: IOException) {
            } finally {
                runCatching { toSocket.shutdownOutput() }
                runCatching { fromSocket.shutdownInput() }
            }
        }

        private fun thread(name: String, run: () -> Unit) =
            Thread(null, run, name, 128 * 1024).apply { isDaemon = true; start() }
    }
}

/**
 * Turns Secure DNS on and off for every WebView in the app (`ProxyController`, process wide).
 * http:// stays direct: the proxy only tunnels https. The proxy and its token live as long as the
 * process, so WebView's cached proxy credentials stay valid when the resolver changes.
 */
class SecureDns(private val main: Executor) {
    private val token: String = ByteArray(18).also { SecureRandom().nextBytes(it) }
        .let { Base64.encodeToString(it, Base64.NO_WRAP or Base64.URL_SAFE) }
    @Volatile private var proxy: SecureDnsProxy? = null
    private var applied: String? = null
    @Volatile private var overridden = false
    private var authenticator = false
    private var pending = 0
    private val waiting = mutableListOf<() -> Unit>()

    val supported: Boolean by lazy { WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE) }

    /** True when pages are being looked up through DoH now. */
    val active get() = overridden && proxy?.doh != null

    /** [choice]: off, a resolver id, or an https:// URL. Main thread. */
    fun apply(choice: String, strict: Boolean) {
        val key = "$choice|$strict"
        if (key == applied) return
        val first = applied == null
        applied = key
        val urls = resolverUrls(choice)
        if (urls == null) {
            proxy?.doh = null
            // Nothing was overridden yet at start: WebView need not even load for "off".
            if (overridden && supported) change { ProxyController.getInstance().clearProxyOverride(main, it) }
            overridden = false
            return
        }
        if (!supported) return
        val p = proxy ?: runCatching { SecureDnsProxy(token) }
            .onFailure { Log.w("CT", "Secure DNS proxy did not start", it) }.getOrNull()?.also { proxy = it } ?: return
        p.doh = DohClient(urls)
        p.strict = strict
        if (overridden) return
        overridden = true
        val config = ProxyConfig.Builder()
            .addProxyRule("http://127.0.0.1:${p.port}", ProxyConfig.MATCH_HTTPS)
            .addDirect()
            .build()
        change { ProxyController.getInstance().setProxyOverride(config, main, it) }
        if (first) Log.i("CT", "Secure DNS on at start")
    }

    /**
     * The app's own requests before any page, as in the background filter job: the proxy and its
     * resolver, without WebView's proxy (that waits for [apply] when the browser starts). Main thread.
     */
    fun prepareForApp(choice: String, strict: Boolean) {
        if (applied != null || !supported) return
        val urls = resolverUrls(choice) ?: return
        val p = proxy ?: runCatching { SecureDnsProxy(token) }
            .onFailure { Log.w("CT", "Secure DNS proxy did not start", it) }.getOrNull()?.also { proxy = it } ?: return
        p.doh = DohClient(urls)
        p.strict = strict
    }

    private fun resolverUrls(choice: String): List<String>? =
        DOH_RESOLVERS.firstOrNull { it.id == choice }?.urls
            ?: choice.takeIf { it.startsWith("https://") }?.let { listOf(it) }

    /** Runs [then] once WebView uses the current proxy setting (pages wait for it at start). */
    fun whenReady(then: () -> Unit) {
        if (pending == 0) then() else waiting += then
    }

    private fun change(start: (Runnable) -> Unit) {
        pending++
        start(Runnable {
            pending--
            if (pending == 0) waiting.toList().also { waiting.clear() }.forEach { it() }
        })
    }

    /** Credentials for the proxy's 407, or null when it is not this proxy asking. */
    fun credentials(host: String?, realm: String?, incognito: Boolean): Pair<String, String>? {
        if (proxy == null || realm != SecureDnsProxy.REALM || host == null || !host.startsWith("127.0.0.1")) return null
        return (if (incognito) SecureDnsProxy.USER_INCOGNITO else SecureDnsProxy.USER_NORMAL) to token
    }

    /** True once when the proxy failed the tunnel to [host] because no DNS knows the name. */
    fun wasMissing(host: String): Boolean = proxy?.wasMissing(host) == true

    fun clearIncognito() {
        proxy?.forgetMissing()
        proxy?.doh?.clearIncognito()
    }

    /**
     * The app's own https requests (search suggestions, filter lists) through the same lookups as
     * pages: the proxy while Secure DNS is on, else null. Its credentials go only to this proxy's
     * 407, through `java.net.Authenticator`; a header on the request would travel to the site.
     */
    fun proxyForApp(): java.net.Proxy? {
        val p = proxy?.takeIf { it.doh != null } ?: return null
        synchronized(this) {
            if (!authenticator) {
                authenticator = true
                java.net.Authenticator.setDefault(object : java.net.Authenticator() {
                    override fun getPasswordAuthentication(): java.net.PasswordAuthentication? {
                        val loopback = requestingSite?.isLoopbackAddress == true || requestingHost == "127.0.0.1" || requestingHost == "localhost"
                        if (requestorType != RequestorType.PROXY || !loopback || requestingPort != proxy?.port || requestingPrompt != SecureDnsProxy.REALM) return null
                        return java.net.PasswordAuthentication(SecureDnsProxy.USER_NORMAL, token.toCharArray())
                    }
                })
            }
        }
        return java.net.Proxy(java.net.Proxy.Type.HTTP, java.net.InetSocketAddress("127.0.0.1", p.port))
    }
}
