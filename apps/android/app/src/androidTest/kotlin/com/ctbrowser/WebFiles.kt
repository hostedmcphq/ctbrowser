package com.ctbrowser

import androidx.test.core.app.ApplicationProvider
import java.io.File

/** The files of WebView, its data and its disk cache, that hold [text]: what a page left on the phone. */
fun webFilesWith(text: String): List<String> {
    val app = ApplicationProvider.getApplicationContext<CtApp>()
    val data = File(app.applicationInfo.dataDir)
    return listOf(File(app.cacheDir, "WebView"), File(data, "app_webview")).flatMap { dir ->
        dir.walkTopDown().filter { f -> f.isFile && runCatching { text in String(f.readBytes(), Charsets.ISO_8859_1) }.getOrDefault(false) }
            .map { it.relativeTo(data).path }
    }
}
