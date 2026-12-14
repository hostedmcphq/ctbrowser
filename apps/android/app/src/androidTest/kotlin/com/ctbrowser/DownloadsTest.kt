package com.ctbrowser

import android.net.Uri
import android.widget.ImageView
import android.widget.TextView
import com.ctbrowser.downloads.DownloadKind
import java.util.Locale
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.downloads.Download
import com.ctbrowser.downloads.DownloadState
import com.ctbrowser.ui.Sheet
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Downloads (docs/06 §9, docs/09 §6): a file goes through `DownloadManager` into the record and
 * out again, a page-made file is saved byte for byte, and the name a page gives its file reaches
 * the confirm sheet.
 */
@RunWith(AndroidJUnit4::class)
class DownloadsTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private val gateway = app.graph.downloads

    @Test
    fun aFileIsDownloadedRecordedAndDeleted() {
        val body = ByteArray(96 * 1024) { (it % 251).toByte() }
        FixtureServer { path -> if (path == "/f.bin") "application/octet-stream" to body else null }.use { server ->
            val name = "ct-test-${SystemClock.uptimeMillis()}.bin"
            val started = await<Result<Download>> { done -> gateway.enqueue("${server.base}f.bin", name, null, "CtTest", null, false, done = done) }
            val d = started.getOrThrow()
            assertNotNull(d.systemId)

            var finished: Download? = null
            val deadline = SystemClock.uptimeMillis() + 30_000
            while (finished == null && SystemClock.uptimeMillis() < deadline) {
                finished = await<Result<List<Download>>> { gateway.refresh(it) }.getOrThrow()
                    .first { it.id == d.id }.takeIf { !it.active }
                if (finished == null) SystemClock.sleep(200)
            }
            assertEquals(DownloadState.Done, finished?.status)
            // DownloadProvider indexes the finished file into MediaStore just after; deleting the
            // download during that crashes android.process.media (and kills its clients, us).
            SystemClock.sleep(1500)
            assertEquals(body.size.toLong(), finished!!.total)
            val uri = app.getSystemService(android.app.DownloadManager::class.java).getUriForDownloadedFile(d.systemId!!)
            assertArrayEquals(body, app.contentResolver.openInputStream(uri)!!.use { it.readBytes() })

            await<Unit> { done -> gateway.remove(finished, withFile = true) { done(Unit) } }
            assertTrue(await<Result<List<Download>>> { gateway.refresh(it) }.getOrThrow().none { it.id == d.id })
        }
    }

    @Test
    fun aPageMadeFileIsSavedByteForByte() {
        val bytes = "a,b\n1,2\n".repeat(100).toByteArray()
        val name = "ct-test-${SystemClock.uptimeMillis()}.csv"
        val d = await<Result<Download>> { gateway.saveBytes("blob:http://localhost/x", name, "text/csv", bytes, false, it) }.getOrThrow()
        assertEquals(DownloadState.Done, d.status)
        assertEquals(name, d.fileName)
        assertArrayEquals(bytes, app.contentResolver.openInputStream(Uri.parse(d.localUri))!!.use { it.readBytes() })
        await<Unit> { done -> gateway.remove(d, withFile = true) { done(Unit) } }
    }

    @Test
    fun theNameAPageGivesItsFileReachesTheSheet() {
        // FileSaver.js style: the link is never added to the page, and is clicked by an event.
        val page = """<!doctype html><title>Export</title><button id=go onclick="
            var b=new Blob(['x,y\n'],{type:'text/csv'});var a=document.createElement('a');
            a.download='quarter-report.csv';a.href=window.URL.createObjectURL(b);window.lastHref=a.href;
            a.dispatchEvent(new MouseEvent('click'))">Export</button>"""
        // The sheet is the subject: it must not depend on what an earlier run left in Settings.
        await<Unit> { done -> app.graph.settings.set("download_ask", true) { done(Unit) } }
        FixtureServer { path -> if (path == "/") "text/html; charset=utf-8" to page.toByteArray() else null }.use { server ->
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { it.navigate(server.base, typed = true) }
                waitFor(s, "the page") { a -> a.graph.tabs.active!!.let { it.url == server.base && !it.loading } }
                // The tab can report the address before the fixture's document commits: ask the
                // page itself until the button is there, then click it.
                var ready = false
                waitFor(s, "the fixture document") { a ->
                    a.graph.tabs.active!!.web!!.evaluateJavascript("!!document.getElementById('go')") { ready = it == "true" }
                    ready
                }
                s.onActivity { it.graph.tabs.active!!.web!!.evaluateJavascript("document.getElementById('go').click()", null) }
                var field: EditText? = null
                waitFor(s, "the download sheet") { a -> field = find(a.window.decorView) { it is EditText && it.text.toString().endsWith(".csv") } as EditText?; field != null }
                assertEquals("quarter-report.csv", field!!.text.toString())
                s.onActivity { Sheet.dismissTop() }
            }
        }
    }

    /**
     * The downloads page (docs/decisions/2026-12-06-halaman-unduhan.md): the storage line, a tab
     * for each kind of file there is, today's heading, "size • site", a picture card with its
     * thumbnail, a tab that filters and a search that filters.
     */
    @Test
    fun thePageGroupsFilesByKindAndDay() {
        // This emulator's list only: earlier runs leave files behind.
        for (old in await<Result<List<Download>>> { gateway.refresh(it) }.getOrThrow()) await<Unit> { done -> gateway.remove(old, withFile = true) { done(Unit) } }
        val tag = SystemClock.uptimeMillis()
        val png = android.util.Base64.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=", 0)
        val files = listOf(
            Triple("photo-$tag.png", "image/png", png),
            Triple("report-$tag.csv", "text/csv", "a,b\n1,2\n".toByteArray()),
            Triple("game-$tag.apk", "application/vnd.android.package-archive", ByteArray(2048) { 1 }),
            Triple("bundle-$tag.zip", "application/zip", ByteArray(1024) { 2 }),
        )
        val made = files.map { (name, mime, bytes) -> await<Result<Download>> { gateway.saveBytes("blob:http://localhost/x", name, mime, bytes, false, it) }.getOrThrow() }
        try {
            ActivityScenario.launch(BrowserActivity::class.java).use { s ->
                waitFor(s, "the tab session") { it.graph.tabs.active != null }
                s.onActivity { it.openScreen("downloads") }
                waitFor(s, "the rows") { a -> shownText(a, "report-$tag.csv") != null }
                s.onActivity { a ->
                    val used = a.getString(R.string.x_used_of_x, "", "").trim()
                    assertNotNull("the storage line", find(a.window.decorView) { it is TextView && it.text.contains(used.substringBefore(' ')) && it.text.contains(" ") })
                    for (k in listOf(R.string.all, R.string.images, R.string.documents, R.string.apk, R.string.archives)) assertNotNull(a.getString(k), shownText(a, a.getString(k)))
                    for (k in listOf(R.string.videos, R.string.audio, R.string.pages)) assertEquals("no tab without files", null, shownText(a, a.getString(k)))
                    val today = DownloadKind.dayLabel(System.currentTimeMillis(), a.resources.configuration.locales[0] ?: Locale.getDefault())
                    assertNotNull("today's heading", shownText(a, today))
                    assertNotNull("size • site", find(a.window.decorView) { it is TextView && it.text.endsWith(" • localhost") })
                }
                waitFor(s, "the picture's thumbnail") { a -> (find(a.window.decorView) { it.tag == "thumb:photo-$tag.png" } as ImageView?)?.drawable != null }

                s.onActivity { a -> click(shownText(a, a.getString(R.string.apk))!!) }
                waitFor(s, "only the APK") { a -> shownText(a, "game-$tag.apk") != null && shownText(a, "report-$tag.csv") == null }

                s.onActivity { a -> click(shownText(a, a.getString(R.string.all))!!) }
                s.onActivity { a -> click(find(a.window.decorView) { it.contentDescription == a.getString(R.string.search_downloads) }!!) }
                s.onActivity { a -> (find(a.window.decorView) { it is EditText && it.hint == a.getString(R.string.search_downloads) } as EditText).setText("bundle") }
                waitFor(s, "only the archive") { a -> shownText(a, "bundle-$tag.zip") != null && shownText(a, "photo-$tag.png") == null }
                s.onActivity { a -> (find(a.window.decorView) { it is EditText && it.hint == a.getString(R.string.search_downloads) } as EditText).setText("nothing-like-it") }
                waitFor(s, "no match") { a -> shownText(a, a.getString(R.string.no_downloads_match)) != null }
            }
        } finally {
            for (d in made) await<Unit> { done -> gateway.remove(d, withFile = true) { done(Unit) } }
        }
    }

    private fun shownText(a: BrowserActivity, text: String): View? = find(a.window.decorView) { it is TextView && it !is EditText && it.text.toString() == text }

    private fun click(v: View) {
        var at: View? = v
        while (at != null && !at.isClickable) at = at.parent as? View
        checkNotNull(at) { "nothing to tap at $v" }.performClick()
    }

    private fun find(v: View, match: (View) -> Boolean): View? {
        if (v.isShown && match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), match)?.let { return it }
        return null
    }

    /** Runs [start] on the main thread and waits for its callback. */
    private fun <T> await(start: (done: (T) -> Unit) -> Unit): T {
        val latch = CountDownLatch(1)
        var value: T? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync { start { value = it; latch.countDown() } }
        check(latch.await(15, TimeUnit.SECONDS)) { "no answer" }
        @Suppress("UNCHECKED_CAST")
        return value as T
    }

    private fun waitFor(s: ActivityScenario<BrowserActivity>, what: String, ready: (BrowserActivity) -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 20_000
        var ok = false
        while (!ok && SystemClock.uptimeMillis() < deadline) {
            InstrumentationRegistry.getInstrumentation().waitForIdleSync()
            s.onActivity { ok = ready(it) }
            if (!ok) SystemClock.sleep(100)
        }
        check(ok) { "timed out waiting for $what" }
    }
}
