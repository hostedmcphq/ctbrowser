package com.ctbrowser.browser

import java.io.File

/**
 * The WebView's own disk cache (HTTP and compiled JavaScript) under `cacheDir/WebView`. Chromium
 * sizes it from the free space, so a phone with a large disk let it reach 330 MB (Redmi Note 17
 * Pro, 19 Dec 2026). WebView has no setting for its size: past [LIMIT] the browser clears it when
 * the app goes away.
 */
object WebCache {
    const val LIMIT = 100L * 1024 * 1024

    fun size(cacheDir: File): Long =
        File(cacheDir, "WebView").walkTopDown().filter { it.isFile }.sumOf { it.length() }

    fun over(cacheDir: File, limit: Long = LIMIT) = size(cacheDir) > limit
}
