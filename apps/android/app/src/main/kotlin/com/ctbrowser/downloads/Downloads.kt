package com.ctbrowser.downloads

import android.app.Activity
import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.graphics.Bitmap
import android.graphics.drawable.InsetDrawable
import android.os.StatFs
import android.text.Editable
import android.text.InputType
import android.text.TextUtils
import android.text.TextWatcher
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import com.ctbrowser.ui.whenTapped
import java.util.Locale
import java.util.concurrent.Executors
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import android.text.format.Formatter
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.ctbrowser.CtApp
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.core.Core
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.text
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import com.ctbrowser.ui.t

/** `DownloadStatus` (docs/03 §6.7), same names as the Rust enum. */
enum class DownloadState { Pending, Running, Paused, Done, Failed, Cancelled }

/** One row of the downloads table (`DownloadRecord`, docs/03 §6.7). */
data class Download(
    val id: Long,
    val systemId: Long?,
    val url: String,
    val fileName: String,
    val mime: String?,
    val total: Long?,
    val status: DownloadState,
    val localUri: String?,
    val createdAt: Long,
    val incognito: Boolean,
) {
    val active get() = status == DownloadState.Pending || status == DownloadState.Running || status == DownloadState.Paused

    companion object {
        fun of(o: JSONObject) = Download(
            id = o.getLong("id"),
            systemId = if (o.isNull("system_id")) null else o.getLong("system_id"),
            url = o.optString("url"),
            fileName = o.optString("file_name"),
            mime = if (o.isNull("mime_type")) null else o.optString("mime_type"),
            total = if (o.isNull("total_bytes")) null else o.getLong("total_bytes"),
            status = runCatching { DownloadState.valueOf(o.optString("status")) }.getOrDefault(DownloadState.Failed),
            localUri = if (o.isNull("local_uri")) null else o.optString("local_uri"),
            createdAt = o.optLong("created_at"),
            incognito = o.optBoolean("incognito"),
        )

        fun list(v: Any?): List<Download> = (v as? JSONArray)?.let { a -> (0 until a.length()).map { of(a.getJSONObject(it)) } } ?: emptyList()
    }
}

/**
 * Files through the system `DownloadManager` (docs/06 §9, docs/09 §6, ADR-09): Rust keeps the
 * list, the system does the transfer and owns the real status. `blob:`/`data:` files made by a
 * page are written here directly ([saveBytes]).
 */
class DownloadGateway(private val app: Context, private val core: Core, private val profiles: com.ctbrowser.profiles.Profiles) {
    companion object {
        const val OFFLINE_DIR = "offline"

        private var offlineDir: java.io.File? = null

        /** The file of download [id]'s offline copy; ids start at 1 in every [profile]. Main's has the id alone. */
        fun offlineName(profile: String, id: Long): String = if (profile == com.ctbrowser.profiles.Profiles.MAIN) "$id.mht" else "$profile-$id.mht"

        /** The offline copies of a deleted [profile] go with it. */
        fun forgetOffline(cacheDir: java.io.File, profile: String) {
            java.io.File(cacheDir, OFFLINE_DIR).listFiles { f -> f.name.startsWith("$profile-") }?.forEach { it.delete() }
        }

        /**
         * True when [url] is one of the browser's own offline copies (`cache/offline/<file>`).
         * The path is decoded and resolved first, so `%2e%2e` or a link cannot step out.
         */
        fun isOfflineCopy(context: Context, url: String?): Boolean {
            if (url == null || !url.startsWith("file:", ignoreCase = true)) return false
            val path = Uri.parse(url).path ?: return false
            val dir = offlineDir ?: java.io.File(context.cacheDir, OFFLINE_DIR).canonicalFile.also { offlineDir = it }
            return runCatching { java.io.File(path).canonicalFile.parentFile == dir }.getOrDefault(false)
        }
    }

    private val dm = app.getSystemService(DownloadManager::class.java)

    /** Bytes received so far per system id, while a transfer runs (not stored). */
    val received = ConcurrentHashMap<Long, Long>()
    private val listeners = mutableListOf<(Download) -> Unit>()

    fun addListener(l: (Download) -> Unit) = listeners.add(l)
    fun removeListener(l: (Download) -> Unit) = listeners.remove(l)

    fun suggestName(url: String, disposition: String?, mime: String?, done: (String) -> Unit) {
        val args = JSONObject().put("url", url).put("content_disposition", disposition?.ifEmpty { null } ?: JSONObject.NULL)
            .put("mime", mime?.ifEmpty { null } ?: JSONObject.NULL)
        core.async("downloads.suggestFileName", args, { it as String }) { done(it.getOrDefault("download")) }
    }

    /** Hands the file to `DownloadManager` with the tab's cookies, then records it. */
    fun enqueue(url: String, name: String, mime: String?, userAgent: String, referer: String?, incognito: Boolean,
                wifiOnly: Boolean = false, done: (Result<Download>) -> Unit) {
        val systemId = runCatching {
            val req = DownloadManager.Request(Uri.parse(url))
                .setTitle(name)
                .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name)
            if (!mime.isNullOrEmpty()) req.setMimeType(mime)
            if (wifiOnly) req.setAllowedOverMetered(false)
            cookies(url, incognito)?.let { req.addRequestHeader("Cookie", it) }
            req.addRequestHeader("User-Agent", userAgent)
            if (referer != null && referer.startsWith("http")) req.addRequestHeader("Referer", referer)
            dm.enqueue(req)
        }
        systemId.onFailure { done(Result.failure(it)); return }
        record(url, name, mime, systemId.getOrThrow(), incognito, done)
    }

    private fun record(url: String, name: String, mime: String?, systemId: Long?, incognito: Boolean, done: (Result<Download>) -> Unit) {
        val args = JSONObject().put("url", url).put("file_name", name).put("mime", mime ?: JSONObject.NULL)
            .put("system_id", systemId ?: JSONObject.NULL).put("incognito", incognito).put("profile", profiles.active.id)
        core.async("downloads.createDownload", args, { Download.of(it as JSONObject) }, done)
    }

    private fun cookies(url: String, incognito: Boolean): String? = runCatching { profiles.cookies(incognito)?.getCookie(url) }.getOrNull()

    /** The active profile's list, newest first, with running transfers brought up to date from the system. */
    fun refresh(done: (Result<List<Download>>) -> Unit) {
        val profile = profiles.active.id
        core.executor.run({ sync(profile) }, done)
    }

    /** Names its [profile] in every call: ids repeat between profiles, and a switch can come in between. */
    private fun sync(profile: String): List<Download> {
        val all = Download.list(core.call("downloads.listDownloads", JSONObject().put("profile", profile)))
        val active = all.filter { it.active && it.systemId != null }
        if (active.isEmpty()) return all
        val rows = HashMap<Long, Triple<DownloadState, Long, String?>>()
        dm.query(DownloadManager.Query().setFilterById(*active.map { it.systemId!! }.toLongArray()))?.use { c ->
            while (c.moveToNext()) {
                val id = c.getLong(c.getColumnIndexOrThrow(DownloadManager.COLUMN_ID))
                val state = when (c.getInt(c.getColumnIndexOrThrow(DownloadManager.COLUMN_STATUS))) {
                    DownloadManager.STATUS_PENDING -> DownloadState.Pending
                    DownloadManager.STATUS_RUNNING -> DownloadState.Running
                    DownloadManager.STATUS_PAUSED -> DownloadState.Paused
                    DownloadManager.STATUS_SUCCESSFUL -> DownloadState.Done
                    else -> DownloadState.Failed
                }
                received[id] = c.getLong(c.getColumnIndexOrThrow(DownloadManager.COLUMN_BYTES_DOWNLOADED_SO_FAR))
                val total = c.getLong(c.getColumnIndexOrThrow(DownloadManager.COLUMN_TOTAL_SIZE_BYTES))
                rows[id] = Triple(state, total, c.getString(c.getColumnIndexOrThrow(DownloadManager.COLUMN_LOCAL_URI)))
            }
        }
        return all.map { d ->
            if (!d.active || d.systemId == null) return@map d
            // Gone from the system (removed from its notification): cancelled.
            val (state, total, uri) = rows[d.systemId] ?: Triple(DownloadState.Cancelled, -1L, null)
            val size = total.takeIf { it > 0 } ?: d.total
            if (state == d.status && size == d.total) return@map d
            core.call("downloads.updateDownloadStatus", JSONObject().put("id", d.id).put("status", state.name)
                .put("total", size ?: JSONObject.NULL).put("local_uri", uri ?: d.localUri ?: JSONObject.NULL).put("profile", profile))
            if (!state.let { it == DownloadState.Pending || it == DownloadState.Running || it == DownloadState.Paused }) received.remove(d.systemId)
            // The system adds "-1" when the name is taken: the list shows the file's real name.
            val saved = if (state == DownloadState.Done) shownName(uri)?.takeIf { it != d.fileName } else null
            if (saved != null) runCatching { core.call("downloads.renameDownload", JSONObject().put("id", d.id).put("file_name", saved).put("profile", profile)) }
            d.copy(status = state, total = size, localUri = uri ?: d.localUri, fileName = saved ?: d.fileName)
        }
    }

    /** `ACTION_DOWNLOAD_COMPLETE`: the record catches up, and an open browser shows "Downloaded". */
    fun completed(systemId: Long, done: () -> Unit) = refresh { r ->
        r.getOrNull()?.firstOrNull { it.systemId == systemId }?.let { d -> listeners.toList().forEach { it(d) } }
        done()
    }

    /** A page saved with Download page (docs/09 §11.4): it opens in a tab of the browser. */
    fun isOfflinePage(d: Download) = d.mime == "multipart/related" ||
        d.fileName.endsWith(".mht", ignoreCase = true) || d.fileName.endsWith(".mhtml", ignoreCase = true)

    /**
     * A private copy of an offline page for the WebView, which reads MHTML only from a `file:`
     * path: `cache/offline/`, under [offlineName], replaced on each open.
     */
    fun offlineCopy(d: Download, done: (Result<java.io.File>) -> Unit) = offlineCopy(d, offlineName(profiles.active.id, d.id), done)

    private fun offlineCopy(d: Download, name: String, done: (Result<java.io.File>) -> Unit) = core.executor.run({
        val uri = d.systemId?.let { runCatching { dm.getUriForDownloadedFile(it) }.getOrNull() }
            ?: d.localUri?.let(Uri::parse) ?: error("no file")
        val dir = java.io.File(app.cacheDir, OFFLINE_DIR).apply { mkdirs() }
        val out = java.io.File(dir, name)
        val input = if (uri.scheme == "file") java.io.FileInputStream(uri.path!!) else app.contentResolver.openInputStream(uri) ?: error("no file")
        input.use { i -> out.outputStream().use { o -> i.copyTo(o) } }
        out
    }, done)

    /**
     * A picture of a finished image or video for the downloads page, about [w]×[h] or larger;
     * null when the file cannot be read. Blocking: call off the main thread.
     */
    fun thumbnail(d: Download, video: Boolean, w: Int, h: Int): android.graphics.Bitmap? {
        val uri = d.systemId?.let { runCatching { dm.getUriForDownloadedFile(it) }.getOrNull() } ?: d.localUri?.let(Uri::parse) ?: return null
        if (video) {
            val r = android.media.MediaMetadataRetriever()
            return try {
                if (uri.scheme == "file") r.setDataSource(uri.path) else r.setDataSource(app, uri)
                if (Build.VERSION.SDK_INT >= 27) r.getScaledFrameAtTime(1_000_000, android.media.MediaMetadataRetriever.OPTION_CLOSEST_SYNC, w, h)
                else r.getFrameAtTime(1_000_000)
            } finally {
                r.release()
            }
        }
        val open = { if (uri.scheme == "file") java.io.FileInputStream(uri.path!!) else app.contentResolver.openInputStream(uri) ?: error("no file") }
        val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
        open().use { android.graphics.BitmapFactory.decodeStream(it, null, bounds) }
        var sample = 1
        while (bounds.outWidth / (sample * 2) >= w && bounds.outHeight / (sample * 2) >= h) sample *= 2
        return open().use { android.graphics.BitmapFactory.decodeStream(it, null, android.graphics.BitmapFactory.Options().apply { inSampleSize = sample }) }
    }

    /** Opens a finished file in the app the system picks; false when nothing can open it. */
    fun open(activity: Activity, d: Download): Boolean {
        if (isOfflinePage(d) && activity is com.ctbrowser.browser.BrowserActivity) {
            activity.openOffline(d)
            return true
        }
        val uri = d.systemId?.let { runCatching { dm.getUriForDownloadedFile(it) }.getOrNull() }
            ?: d.localUri?.let(Uri::parse)?.takeIf { it.scheme == "content" } ?: return false
        val type = d.mime ?: d.systemId?.let { runCatching { dm.getMimeTypeForDownloadedFile(it) }.getOrNull() } ?: "*/*"
        return try {
            activity.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
            true
        } catch (_: ActivityNotFoundException) {
            false
        }
    }

    /** Stops a running transfer; the partial file goes with it. */
    fun cancel(d: Download, done: () -> Unit) = core.executor.run({
        d.systemId?.let { dm.remove(it) }
        core.call("downloads.updateDownloadStatus", JSONObject().put("id", d.id).put("status", DownloadState.Cancelled.name)
            .put("total", d.total ?: JSONObject.NULL).put("local_uri", JSONObject.NULL))
    }) { done() }

    /** Takes the row off the list, and the file too when [withFile]. */
    fun remove(d: Download, withFile: Boolean, done: () -> Unit) = core.executor.run({
        if (withFile) {
            if (d.systemId != null) dm.remove(d.systemId)
            else d.localUri?.let(Uri::parse)?.takeIf { it.scheme == "content" }?.let { app.contentResolver.delete(it, null, null) }
        }
        core.call("downloads.deleteDownload", JSONObject().put("id", d.id))
    }) { done() }

    /**
     * A file a page built in memory (`blob:`, `data:`, docs/09 §6.3): written to the Downloads
     * folder through `MediaStore` (API 29+) or as a completed `DownloadManager` entry below that.
     */
    fun saveBytes(url: String, name: String, mime: String?, bytes: ByteArray, incognito: Boolean, done: (Result<Download>) -> Unit) {
        val profile = profiles.active.id
        core.executor.run({
            val type = mime?.ifEmpty { null } ?: "application/octet-stream"
            var systemId: Long? = null
            val uri: String
            var saved = name
            if (Build.VERSION.SDK_INT >= 29) {
                val resolver = app.contentResolver
                val values = ContentValues().apply {
                    put(MediaStore.MediaColumns.DISPLAY_NAME, name)
                    put(MediaStore.MediaColumns.MIME_TYPE, type)
                    put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
                    put(MediaStore.MediaColumns.IS_PENDING, 1)
                }
                val target = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values) ?: error("no Downloads folder")
                resolver.openOutputStream(target)!!.use { it.write(bytes) }
                values.clear()
                values.put(MediaStore.MediaColumns.IS_PENDING, 0)
                resolver.update(target, values, null, null)
                uri = target.toString()
                saved = shownName(uri) ?: name
            } else {
                @Suppress("DEPRECATION")
                val dir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).apply { mkdirs() }
                val file = unique(dir, name)
                file.writeBytes(bytes)
                @Suppress("DEPRECATION")
                systemId = dm.addCompletedDownload(file.name, file.name, true, type, file.path, bytes.size.toLong(), true)
                uri = Uri.fromFile(file).toString()
                saved = file.name
            }
            val args = JSONObject().put("url", url.take(2048)).put("file_name", saved).put("mime", type)
                .put("system_id", systemId ?: JSONObject.NULL).put("incognito", incognito).put("profile", profile)
            val d = Download.of(core.call("downloads.createDownload", args) as JSONObject)
            core.call("downloads.updateDownloadStatus", JSONObject().put("id", d.id).put("status", DownloadState.Done.name)
                .put("total", bytes.size).put("local_uri", uri).put("profile", profile))
            d.copy(status = DownloadState.Done, total = bytes.size.toLong(), localUri = uri)
        }, done)
    }

    /** The file name behind a `file:` or `content:` URI. */
    private fun shownName(uri: String?): String? {
        val u = uri?.let(Uri::parse) ?: return null
        return when (u.scheme) {
            "file" -> u.lastPathSegment
            "content" -> runCatching {
                app.contentResolver.query(u, arrayOf(MediaStore.MediaColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                    if (c.moveToFirst()) c.getString(0) else null
                }
            }.getOrNull()
            else -> null
        }?.ifEmpty { null }
    }

    private fun unique(dir: File, name: String): File {
        var f = File(dir, name)
        val dot = name.lastIndexOf('.').takeIf { it > 0 } ?: name.length
        var n = 1
        while (f.exists()) f = File(dir, "${name.substring(0, dot)} ($n)${name.substring(dot)}").also { n++ }
        return f
    }
}

/** `ACTION_DOWNLOAD_COMPLETE` from the system, also when the app is not running. */
class DownloadReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != DownloadManager.ACTION_DOWNLOAD_COMPLETE) return
        val id = intent.getLongExtra(DownloadManager.EXTRA_DOWNLOAD_ID, -1)
        if (id < 0) return
        val pending = goAsync()
        (context.applicationContext as CtApp).graph.downloads.completed(id) { pending.finish() }
    }
}

/**
 * The downloads screen (docs/09 §6.2, docs/decisions/2026-12-06-halaman-unduhan.md): the storage
 * the files take, a tab for each kind of file there is, files under their day with the newest
 * first, finished pictures and videos as cards with their thumbnail, and a search over names and
 * sites. Running rows refresh every second.
 */
class DownloadsScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.downloads), { browser.navigator.pop() }) {
    private val gateway = browser.graph.downloads
    private val storage = text(activity, "", 14f, p.inkMuted).apply {
        tag = "storage"
        setPadding(activity.dp(16), 0, activity.dp(16), activity.dp(4))
        visibility = View.GONE
    }
    private val search = EditText(activity).apply {
        hint = t(R.string.search_downloads)
        setSingleLine()
        style(16f, p.ink)
        setHintTextColor(p.inkMuted)
        inputType = InputType.TYPE_CLASS_TEXT
        background = rounded(p.field, activity.dpf(24f))
        setPadding(activity.dp(16), activity.dp(14), activity.dp(16), activity.dp(14))
        setCompoundDrawablesRelativeWithIntrinsicBounds(icon(activity, R.drawable.ic_search, p.inkMuted), null, null, null)
        compoundDrawablePadding = activity.dp(12)
        visibility = View.GONE
        addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun afterTextChanged(s: Editable?) {
                query = s.toString().trim()
                render()
            }
        })
    }
    private val chips = LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        setPadding(activity.dp(16), 0, activity.dp(8), 0)
    }
    private val chipScroll = HorizontalScrollView(activity).apply {
        isHorizontalScrollBarEnabled = false
        addView(chips)
        visibility = View.GONE
    }
    private val list = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
    private val main = Handler(Looper.getMainLooper())
    private val poll = Runnable { refresh() }
    /** Thumbnails are read off the main thread, one at a time, and kept while the screen is open. */
    private val reader = Executors.newSingleThreadExecutor()
    private val thumbs = HashMap<Long, Bitmap?>()
    private var items: List<Download> = emptyList()
    private var kind: DownloadKind? = null
    private var query = ""
    /** The rows on screen, by download id, and what the list was built from. */
    private val rows = HashMap<Long, Row>()
    private var built: List<Any?>? = null
    private var loaded = false
    private var closed = false

    private class Row(val view: View, val status: TextView)

    init {
        action(R.drawable.ic_search, t(R.string.search_downloads)) {
            val show = search.visibility != View.VISIBLE
            search.visibility = if (show) View.VISIBLE else View.GONE
            if (show) {
                search.requestFocus()
                activity.getSystemService(android.view.inputmethod.InputMethodManager::class.java)?.showSoftInput(search, 0)
            } else search.setText("")
        }
        body.addView(storage)
        body.addView(search, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(activity.dp(16), activity.dp(8), activity.dp(16), activity.dp(4)) })
        body.addView(chipScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = activity.dp(4) })
        body.addView(list)
        refresh()
    }

    override fun onResume() = refresh()

    override fun onClosed() {
        closed = true
        main.removeCallbacks(poll)
        reader.shutdownNow()
    }

    private fun refresh() {
        main.removeCallbacks(poll)
        gateway.refresh { r ->
            if (closed) return@refresh
            items = r.getOrDefault(items)
            loaded = true
            render()
            if (items.any { it.active }) main.postDelayed(poll, 1000)
        }
    }

    private fun kindOf(d: Download) = DownloadKind.of(d.mime, d.fileName)

    private fun site(d: Download) = DisplayUrl.of(d.url.removePrefix("blob:")).domain

    private fun render() {
        storageLine()
        val kinds = items.map(::kindOf).toSet()
        if (kind != null && kind !in kinds) kind = null
        renderChips(kinds)
        val q = query.lowercase()
        val shown = items.filter { d ->
            (kind == null || kindOf(d) == kind) && (q.isEmpty() || d.fileName.lowercase().contains(q) || site(d).lowercase().contains(q))
        }
        // While files download only their byte counts change: update those texts in place, so
        // focus, a press in progress and screen readers are not disturbed every second.
        val shape = listOf(kind, q) + shown.map { listOf(it.id, it.status, it.total, it.fileName, thumbs.containsKey(it.id)) }
        if (shape == built) {
            for (d in shown) rows[d.id]?.let { row ->
                val state = status(d)
                if (row.status.text.toString() != state) {
                    row.status.text = state
                    row.view.contentDescription = "${d.fileName}, $state"
                }
            }
            return
        }
        built = shape
        list.removeAllViews()
        rows.clear()
        if (shown.isEmpty()) {
            if (!loaded) return
            val message = if (items.isEmpty()) t(R.string.files_you_download_show_up_here) else t(R.string.no_downloads_match)
            list.addView(LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                setPadding(activity.dp(32), activity.dp(64), activity.dp(32), 0)
                addView(ImageView(activity).apply { setImageDrawable(icon(activity, if (items.isEmpty()) R.drawable.ic_download else R.drawable.ic_search, p.inkMuted)) },
                    LinearLayout.LayoutParams(activity.dp(48), activity.dp(48)))
                addView(text(activity, message, 15f, p.inkMuted).apply { gravity = Gravity.CENTER; setPadding(0, activity.dp(12), 0, 0) })
            })
            return
        }
        val locale = activity.resources.configuration.locales[0] ?: Locale.getDefault()
        var day = 0
        for (d in shown) {
            val today = DownloadKind.day(d.createdAt)
            if (today != day) {
                day = today
                list.addView(text(activity, DownloadKind.dayLabel(d.createdAt, locale), 15f, p.inkMuted, bold = true).apply {
                    setPadding(activity.dp(16), activity.dp(20), activity.dp(16), activity.dp(6))
                    isFocusable = true
                    if (Build.VERSION.SDK_INT >= 28) isAccessibilityHeading = true
                })
            }
            list.addView(if (pictured(d)) card(d) else row(d))
        }
    }

    /** "581 MB used of 496 GB": the finished files against the phone's storage. */
    private fun storageLine() {
        val used = items.filter { it.status == DownloadState.Done }.sumOf { it.total ?: 0L }
        val total = runCatching { StatFs(Environment.getDataDirectory().path).totalBytes }.getOrDefault(0L)
        storage.visibility = if (items.isEmpty() || total <= 0) View.GONE else View.VISIBLE
        if (total > 0) storage.text = t(R.string.x_used_of_x, size(used), size(total))
    }

    private fun renderChips(kinds: Set<DownloadKind>) {
        chips.removeAllViews()
        chipScroll.visibility = if (items.isEmpty()) View.GONE else View.VISIBLE
        chips.addView(chip(null, t(R.string.all), R.drawable.ic_check))
        for ((k, label, res) in CHIPS) if (k in kinds) chips.addView(chip(k, t(label), res))
    }

    private fun chip(k: DownloadKind?, label: String, res: Int): View = LinearLayout(activity).apply {
        val on = k == kind
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = activity.dp(48)
        // 36 dp to the eye, 48 dp to the finger. The inset brings its own padding, so the
        // background goes first and the padding after it.
        val outline = (p.inkMuted and 0x00FFFFFF) or (0x59 shl 24)
        background = InsetDrawable(rounded(if (on) p.accentPill else Color.TRANSPARENT, activity.dpf(10f), if (on) 0 else 1, outline), 0, activity.dp(6), 0, activity.dp(6))
        setPadding(activity.dp(if (on || k != null) 12 else 16), 0, activity.dp(16), 0)
        if (on || k != null) addView(ImageView(activity).apply {
            setImageDrawable(icon(activity, if (on) R.drawable.ic_check else res, if (on) p.accent else p.inkMuted))
        }, LinearLayout.LayoutParams(activity.dp(18), activity.dp(18)).apply { marginEnd = activity.dp(8) })
        addView(text(activity, label, 14f, p.ink, bold = on))
        isSelected = on
        contentDescription = label
        whenTapped {
            kind = k
            render()
        }
    }.also { it.layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginEnd = activity.dp(8) } }

    private fun size(bytes: Long) = Formatter.formatShortFileSize(activity, bytes)

    private fun status(d: Download): String {
        val got = d.systemId?.let { gateway.received[it] } ?: 0L
        return when (d.status) {
            DownloadState.Pending -> t(R.string.waiting_to_start)
            DownloadState.Running -> if (d.total != null && d.total > 0) t(R.string.x_of_x, size(got), size(d.total)) else t(R.string.downloading_x_2, size(got))
            DownloadState.Paused -> t(R.string.paused_waiting_for_the_network)
            DownloadState.Done -> listOfNotNull(d.total?.let { size(it) }, site(d).ifEmpty { null }).joinToString(" • ")
            DownloadState.Failed -> t(R.string.failed)
            DownloadState.Cancelled -> t(R.string.cancelled)
        }
    }

    /** A finished picture or video whose thumbnail could be read (or is still being read). */
    private fun pictured(d: Download): Boolean {
        val k = kindOf(d)
        if (d.status != DownloadState.Done || (k != DownloadKind.IMAGE && k != DownloadKind.VIDEO)) return false
        if (thumbs.containsKey(d.id)) return thumbs[d.id] != null
        // A card while its thumbnail is read; a plain row if it cannot be.
        load(d, k == DownloadKind.VIDEO)
        return true
    }

    private val loading = HashSet<Long>()

    private fun load(d: Download, video: Boolean) {
        if (!loading.add(d.id)) return
        val w = activity.resources.displayMetrics.widthPixels
        reader.execute {
            val bitmap = runCatching { gateway.thumbnail(d, video, w, w * 9 / 16) }.getOrNull()
            main.post {
                if (closed) return@post
                loading.remove(d.id)
                thumbs[d.id] = bitmap
                render()
            }
        }
    }

    private fun row(d: Download): View = LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = activity.dp(64)
        setPadding(activity.dp(16), activity.dp(8), activity.dp(4), activity.dp(8))
        background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
        addView(ImageView(activity).apply {
            setImageDrawable(icon(activity, if (d.active) R.drawable.ic_download else iconOf(kindOf(d)), if (d.status == DownloadState.Done) p.accent else p.inkMuted))
            background = oval(p.field)
            scaleType = ImageView.ScaleType.CENTER
        }, LinearLayout.LayoutParams(activity.dp(40), activity.dp(40)))
        addView(words(d, this), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(16) })
        addView(trailing(d))
        if (d.status == DownloadState.Done) whenTapped { open(d) }
    }

    /** A picture or video: its thumbnail across the width, then the name and "size • site". */
    private fun card(d: Download): View = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        clipToOutline = true
        val thumb = thumbs[d.id]
        addView(FrameLayout(activity).apply {
            setBackgroundColor(p.line)
            addView(ImageView(activity).apply {
                tag = "thumb:${d.fileName}"
                scaleType = ImageView.ScaleType.CENTER_CROP
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                if (thumb != null) setImageBitmap(thumb)
            }, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            if (kindOf(d) == DownloadKind.VIDEO) addView(ImageView(activity).apply {
                setImageDrawable(icon(activity, R.drawable.ic_play_arrow, Palette.LIGHT.ink))
                background = oval(Color.WHITE)
                scaleType = ImageView.ScaleType.CENTER
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, FrameLayout.LayoutParams(activity.dp(56), activity.dp(56), Gravity.CENTER))
        }, LinearLayout.LayoutParams(MATCH_PARENT, (activity.resources.displayMetrics.widthPixels - activity.dp(32)) * 9 / 16))
        addView(LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(activity.dp(16), activity.dp(10), activity.dp(4), activity.dp(10))
            addView(words(d, this@apply), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(trailing(d))
        })
        background = rounded(p.field, activity.dpf(20f))
        foreground = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
        whenTapped { open(d) }
        layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(activity.dp(16), activity.dp(6), activity.dp(16), activity.dp(6)) }
    }

    /** The name and its state; [owner] is the view read out as one item. */
    private fun words(d: Download, owner: View): View = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        val state = status(d)
        addView(text(activity, d.fileName, 16f, if (d.status == DownloadState.Done || d.active) p.ink else p.inkMuted).apply {
            setSingleLine(); ellipsize = TextUtils.TruncateAt.MIDDLE
        })
        val statusText = text(activity, state, 13f, if (d.status == DownloadState.Failed) p.alert else p.inkMuted).apply {
            setSingleLine(); ellipsize = TextUtils.TruncateAt.END; setPadding(0, activity.dp(2), 0, 0)
            fontFeatureSettings = "tnum"
        }
        addView(statusText)
        rows[d.id] = Row(owner, statusText)
        owner.contentDescription = "${d.fileName}, $state"
    }

    private fun trailing(d: Download): View =
        if (d.active) iconButton(activity, p, R.drawable.ic_close, t(R.string.cancel_download_of_x, d.fileName), iconDp = 20, color = p.inkMuted) {
            gateway.cancel(d) { refresh() }
        } else iconButton(activity, p, R.drawable.ic_more_vert, t(R.string.more_options_for_x, d.fileName), iconDp = 20, color = p.inkMuted) { menu(d) }

    private fun open(d: Download) {
        if (!gateway.open(browser, d)) browser.snack(t(R.string.no_app_on_this_phone_can_4, d.fileName))
    }

    private fun menu(d: Download) {
        val sheet = Sheet(activity, p)
        sheet.title(d.fileName)
        if (d.status == DownloadState.Done) {
            sheet.row(R.drawable.ic_open_in_browser, t(R.string.open)) { open(d) }
            sheet.row(R.drawable.ic_delete, t(R.string.delete_file)) {
                gateway.remove(d, withFile = true) { refresh(); browser.snack(t(R.string.deleted_x_2, d.fileName)) }
            }
        }
        sheet.row(R.drawable.ic_close, t(R.string.remove_from_list)) { gateway.remove(d, withFile = false) { refresh() } }
        sheet.show()
    }

    private companion object {
        /** The tabs after All, in order: kind, label, icon. */
        val CHIPS = listOf(
            Triple(DownloadKind.IMAGE, R.string.images, R.drawable.ic_image),
            Triple(DownloadKind.VIDEO, R.string.videos, R.drawable.ic_movie),
            Triple(DownloadKind.AUDIO, R.string.audio, R.drawable.ic_music_note),
            Triple(DownloadKind.DOCUMENT, R.string.documents, R.drawable.ic_description),
            Triple(DownloadKind.APK, R.string.apk, R.drawable.ic_android),
            Triple(DownloadKind.ARCHIVE, R.string.archives, R.drawable.ic_folder_zip),
            Triple(DownloadKind.PAGE, R.string.pages, R.drawable.ic_article),
            Triple(DownloadKind.OTHER, R.string.other, R.drawable.ic_draft),
        )

        fun iconOf(k: DownloadKind) = CHIPS.first { it.first == k }.third
    }
}
