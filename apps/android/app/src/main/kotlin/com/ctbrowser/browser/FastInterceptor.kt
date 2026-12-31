package com.ctbrowser.browser

import android.net.Uri
import android.util.Base64
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.Bench
import java.io.ByteArrayInputStream
import java.io.IOException
import java.io.InputStream
import java.net.URLDecoder
import java.util.Collections
import java.util.WeakHashMap
import java.util.concurrent.ConcurrentHashMap

/**
 * Ad blocking on the WebView IO thread (docs/01 §5.3, docs/06 §8.2): Kotlin → JNI → Rust. Runs
 * for every request, so it allocates little and never waits on another thread.
 */
object FastInterceptor {
    /** Top document of each WebView: the "source" of its subresource requests. */
    private val pages: MutableMap<WebView, String> = Collections.synchronizedMap(WeakHashMap())

    /** Runtime tab id per WebView (`RequestInfo.tab_id`). */
    private val tabs: MutableMap<WebView, Int> = Collections.synchronizedMap(WeakHashMap())

    /** WebViews whose next `onPageStarted` belongs to a main-frame request already seen here. */
    private val started: MutableSet<WebView> = Collections.synchronizedSet(Collections.newSetFromMap(WeakHashMap()))

    /** WebViews whose page the data saver holds images of, each with the images let through all the same. */
    private val held: MutableMap<WebView, MutableSet<String>> = Collections.synchronizedMap(WeakHashMap())

    fun attach(view: WebView, tabId: Int) {
        tabs[view] = tabId
    }

    /**
     * Network images of [view] wait, each on its own, or no longer
     * (docs/superpowers/specs/2026-12-31-image-boxes-design.md).
     */
    fun hold(view: WebView, on: Boolean) {
        if (!on) held.remove(view) else if (!holds(view)) held[view] = ConcurrentHashMap.newKeySet()
    }

    fun holds(view: WebView): Boolean = view in held

    /** [image] would not load on the page of [view] now. */
    fun waits(view: WebView, image: String): Boolean = held[view]?.let { key(image) !in it } == true

    /** Lets [image] load on the page of [view], until its next page. */
    fun show(view: WebView, image: String) {
        // A page can post addresses without end.
        held[view]?.takeIf { it.size < 1000 }?.add(key(image))
    }

    /** WebView asks for a page's http image over https, and never for the fragment. */
    private fun key(url: String) = url.substringAfter("://").substringBefore('#')

    private fun isImage(accept: String?) = accept?.startsWith("image/", ignoreCase = true) == true

    /**
     * `onPageStarted` of [view]: false when the tab's counts still have to be reset there (no
     * main-frame request came through here, e.g. a page from the back-forward cache or from the
     * site's service worker); [url] is then the source of its requests.
     */
    fun pageStarted(view: WebView, url: String): Boolean {
        if (started.remove(view)) return true
        if (url.startsWith("http")) pages[view] = url
        return false
    }

    /** True from a page's main-frame request until that page starts: [view] still shows the one before. */
    fun navigating(view: WebView): Boolean = view in started

    fun intercept(view: WebView, request: WebResourceRequest): WebResourceResponse? {
        val url = request.url.toString()
        if (!url.startsWith("http")) return null // data:, blob:, file: are not checked
        val tab = tabs[view] ?: return null
        if (request.isForMainFrame) {
            pages[view] = url
            // On this thread, before the new page's own requests: onPageStarted comes later on
            // the UI thread, after a fast page's subresources were already counted.
            CtCore.resetTab(tab)
            started.add(view)
            held[view]?.clear()
            return null
        }
        val source = pages[view] ?: ""
        val accept = request.requestHeaders["Accept"]
        if (Bench.ON) Bench.record(url, source, accept, tab)
        val verdict = (if (Bench.ON) {
            val start = android.os.SystemClock.elapsedRealtimeNanos()
            CtCore.check(url, source, false, accept, tab).also { Bench.core.add(android.os.SystemClock.elapsedRealtimeNanos() - start) }
        } else CtCore.check(url, source, false, accept, tab)) ?: return if (isImage(accept) && waits(view, url)) failed() else null
        return when {
            verdict.isNotEmpty() -> fromDataUrl(verdict)
            // A frame that fails shows WebView's own error page; an empty one is an empty box.
            accept?.startsWith("text/html", ignoreCase = true) == true -> empty()
            else -> failed()
        }
    }

    /**
     * An image that a service worker fetches; such a request names no WebView. It waits as on the
     * open pages of the host in its `Referer`, or on all open pages when that names none of them.
     */
    fun interceptWorker(request: WebResourceRequest): WebResourceResponse? {
        val url = request.url.toString()
        if (held.isEmpty() || !url.startsWith("http") || !isImage(request.requestHeaders["Accept"])) return null
        val open = synchronized(pages) { pages.toMap() }
        val from = request.requestHeaders["Referer"]?.let { Uri.parse(it).host }
        val here = open.filterValues { from != null && Uri.parse(it).host == from }.ifEmpty { open }.keys
        return if (here.all { waits(it, url) }) failed() else null
    }

    private fun empty() =
        WebResourceResponse("text/plain", "utf-8", 200, "OK", emptyMap(), ByteArrayInputStream(ByteArray(0)))

    /**
     * The request fails (`net::ERR_FAILED`), as in other blockers: `onerror` runs and `fetch`
     * rejects. Any status, 4xx too, is an answer to a page that cannot read it (`no-cors`).
     */
    private fun failed() = WebResourceResponse("text/plain", "utf-8", Broken)

    /** WebView asks for the size before it takes the answer, and gives the request up when that throws. */
    private object Broken : InputStream() {
        override fun available(): Int = throw IOException("blocked")
        override fun read(): Int = throw IOException("blocked")
    }

    private val OPEN = mapOf("Access-Control-Allow-Origin" to "*")

    /** `data:<mime>;base64,<payload>` from a `$redirect` resource; readable for a tag with `crossorigin`. */
    private fun fromDataUrl(dataUrl: String): WebResourceResponse {
        val comma = dataUrl.indexOf(',')
        if (!dataUrl.startsWith("data:") || comma < 0) return empty()
        val meta = dataUrl.substring(5, comma)
        val payload = dataUrl.substring(comma + 1)
        val bytes = if (meta.endsWith(";base64")) Base64.decode(payload, Base64.DEFAULT)
        else URLDecoder.decode(payload, "UTF-8").toByteArray()
        return WebResourceResponse(meta.substringBefore(';'), "utf-8", 200, "OK", OPEN, ByteArrayInputStream(bytes))
    }
}
