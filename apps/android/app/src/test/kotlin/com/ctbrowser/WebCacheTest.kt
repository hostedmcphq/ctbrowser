package com.ctbrowser

import com.ctbrowser.browser.WebCache
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class WebCacheTest {
    @get:Rule val dir = TemporaryFolder()

    private fun file(path: String, bytes: Int) = File(dir.root, path).apply { parentFile!!.mkdirs(); writeBytes(ByteArray(bytes)) }

    @Test
    fun theSizeCountsEveryFileUnderWebView() {
        file("WebView/Default/HTTP Cache/Cache_Data/a", 300)
        file("WebView/Default/HTTP Cache/Code Cache/js/b", 200)
        file("WebView/Profile 1/HTTP Cache/c", 100)
        file("share/not-webview.png", 5_000)
        assertEquals(600, WebCache.size(dir.root))
    }

    @Test
    fun overTheLimitOnlyPastIt() {
        file("WebView/Default/HTTP Cache/Cache_Data/a", 1_000)
        assertFalse(WebCache.over(dir.root, limit = 1_000))
        assertTrue(WebCache.over(dir.root, limit = 999))
    }

    @Test
    fun noWebViewFolderIsNotOver() {
        assertEquals(0, WebCache.size(dir.root))
        assertFalse(WebCache.over(dir.root))
    }

    @Test
    fun theLimitIsAHundredMegabytes() = assertEquals(100L * 1024 * 1024, WebCache.LIMIT)
}
