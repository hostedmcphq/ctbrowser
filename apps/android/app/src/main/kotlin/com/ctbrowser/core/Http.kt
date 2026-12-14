package com.ctbrowser.core

import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.zip.GZIPInputStream

/** Platform HTTP (ADR-26): filter lists, suggestions, favicons and view source. Blocking; call off the UI thread. */
class Http(private val userAgent: String) {

    class Response(val status: Int, val body: ByteArray, val etag: String?, val lastModified: String?)

    /** Where https requests go instead of straight out: Secure DNS's proxy while it is on (docs/09 §10.4). */
    @Volatile var proxy: (() -> java.net.Proxy?)? = null

    /** A page's source for view source (docs/decisions/2026-12-05-laporan-privasi.md §5.4). */
    class Text(val status: Int, val body: String, val truncated: Boolean, val textual: Boolean)

    /**
     * GETs [url] as text: at most [limit] bytes ([Text.truncated] when there was more), decoded with
     * the charset of `Content-Type`, else `<meta charset>` in the first 1 KB, else UTF-8. Redirects
     * are followed here so each address gets only its own cookies from [cookieFor].
     */
    fun fetchText(url: String, headers: Map<String, String>, limit: Int = 2 shl 20, cookieFor: (String) -> String? = { null }, timeoutMs: Int = 20_000): Text {
        var at = url
        repeat(10) {
            val via = if (at.startsWith("https://", ignoreCase = true)) proxy?.invoke() else null
            val c = (if (via != null) URL(at).openConnection(via) else URL(at).openConnection()) as HttpURLConnection
            try {
                c.connectTimeout = timeoutMs
                c.readTimeout = timeoutMs
                c.instanceFollowRedirects = false
                c.useCaches = false
                c.setRequestProperty("User-Agent", userAgent)
                c.setRequestProperty("Accept-Encoding", "gzip")
                headers.forEach { (k, v) -> c.setRequestProperty(k, v) }
                cookieFor(at)?.takeIf { it.isNotEmpty() }?.let { c.setRequestProperty("Cookie", it) }
                val status = c.responseCode
                if (status in 300..399) {
                    val next = c.getHeaderField("Location")?.let { runCatching { URL(URL(at), it).toString() }.getOrNull() }
                    if (next == null || !(next.startsWith("http://", true) || next.startsWith("https://", true))) return Text(status, "", false, false)
                    at = next
                    return@repeat
                }
                if (status != 200) return Text(status, "", false, false)
                val type = c.contentType?.lowercase()
                val mime = type?.substringBefore(';')?.trim()
                if (mime != null && !textual(mime)) return Text(status, "", false, false)
                val raw = c.inputStream
                val input = if (c.contentEncoding.equals("gzip", ignoreCase = true)) GZIPInputStream(raw) else raw
                val out = ByteArrayOutputStream()
                val buf = ByteArray(64 * 1024)
                var truncated = false
                input.use {
                    while (true) {
                        val n = it.read(buf)
                        if (n < 0) break
                        val room = limit - out.size()
                        if (n > room) {
                            out.write(buf, 0, room)
                            truncated = true
                            break
                        }
                        out.write(buf, 0, n)
                    }
                }
                val bytes = out.toByteArray()
                // No Content-Type: text unless a NUL shows up early.
                if (mime == null && bytes.take(512).any { it == 0.toByte() }) return Text(status, "", false, false)
                return Text(status, String(bytes, charsetOf(type, bytes)), truncated, true)
            } finally {
                c.disconnect()
            }
        }
        return Text(310, "", false, false)
    }

    private fun textual(mime: String) = mime.startsWith("text/") || mime.endsWith("+xml") || mime.endsWith("+json") || mime in setOf(
        "application/xhtml+xml", "application/xml", "application/json", "application/javascript", "application/x-javascript", "application/ecmascript",
    )

    private fun charsetOf(type: String?, bytes: ByteArray): java.nio.charset.Charset {
        val named = type?.let { Regex("charset=\"?([\\w.:-]+)").find(it)?.groupValues?.get(1) }
            ?: Regex("<meta[^>]+charset=[\"']?([\\w.:-]+)", RegexOption.IGNORE_CASE)
                .find(String(bytes, 0, minOf(bytes.size, 1024), Charsets.ISO_8859_1))?.groupValues?.get(1)
        return named?.let { runCatching { java.nio.charset.Charset.forName(it) }.getOrNull() } ?: Charsets.UTF_8
    }

    fun get(url: String, headers: Map<String, String> = emptyMap(), timeoutMs: Int = 20_000, maxBytes: Int = 15 shl 20): Response {
        val via = if (url.startsWith("https://", ignoreCase = true)) proxy?.invoke() else null
        val c = (if (via != null) URL(url).openConnection(via) else URL(url).openConnection()) as HttpURLConnection
        try {
            c.connectTimeout = timeoutMs
            c.readTimeout = timeoutMs
            c.instanceFollowRedirects = true
            c.useCaches = false
            c.setRequestProperty("User-Agent", userAgent)
            c.setRequestProperty("Accept-Encoding", "gzip")
            headers.forEach { (k, v) -> c.setRequestProperty(k, v) }
            val status = c.responseCode
            if (status != 200) return Response(status, ByteArray(0), null, null)
            val raw = c.inputStream
            val input = if (c.contentEncoding.equals("gzip", ignoreCase = true)) GZIPInputStream(raw) else raw
            val out = ByteArrayOutputStream()
            val buf = ByteArray(64 * 1024)
            input.use {
                while (true) {
                    val n = it.read(buf)
                    if (n < 0) break
                    out.write(buf, 0, n)
                    if (out.size() > maxBytes) throw IllegalStateException("too large: $url")
                }
            }
            return Response(status, out.toByteArray(), c.getHeaderField("ETag"), c.getHeaderField("Last-Modified"))
        } finally {
            c.disconnect()
        }
    }
}
