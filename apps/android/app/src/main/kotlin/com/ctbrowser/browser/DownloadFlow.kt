package com.ctbrowser.browser

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.text.TextUtils
import android.text.format.Formatter
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout
import com.ctbrowser.R
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.downloads.Download
import com.ctbrowser.downloads.DownloadState
import com.ctbrowser.tabs.Tab
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.text
import org.json.JSONObject
import java.util.UUID
import com.ctbrowser.ui.t

/**
 * From a page's download to a file (docs/06 §9, docs/09 §6): a sheet with the file name (editable)
 * and size, the storage permission on Android 7–9, then `DownloadManager`, or for `blob:`/`data:`
 * files the bytes read back from the page.
 */
class DownloadFlow(private val activity: BrowserActivity) {
    private val gateway get() = activity.graph.downloads
    private var pendingStorage: (() -> Unit)? = null
    private var pageRequest: PageRequest? = null

    private class PageRequest(val token: String, val tabId: String, val url: String, val name: String, val mime: String?)

    /** A transfer ended while the browser is open. */
    val onCompleted: (Download) -> Unit = { d ->
        when (d.status) {
            DownloadState.Done -> activity.snack(t(R.string.downloaded_x, d.fileName), t(R.string.open)) { open(d) }
            DownloadState.Failed -> activity.snack(t(R.string.x_could_not_be_downloaded, d.fileName), t(R.string.show)) { activity.openScreen("downloads") }
            else -> {}
        }
    }

    fun start(tab: Tab, url: String, userAgent: String, disposition: String, mime: String, length: Long) {
        val fromPage = url.startsWith("blob:") || url.startsWith("data:")
        if (!fromPage && !url.startsWith("http")) return activity.snack(t(R.string.this_kind_of_link_can_t))
        if (!fromPage) return ask(tab, url, userAgent, disposition, mime, length, fromPage = false)
        // A page-made file has no name in its URL: the link's download attribute, else its type decides.
        val web = tab.web ?: return
        web.evaluateJavascript("(function(u){var f=window.__ctDownloadName;return f?f(u):''})(${JSONObject.quote(url)})") { r ->
            val named = runCatching { org.json.JSONArray("[$r]").optString(0) }.getOrNull().orEmpty()
            val header = if (named.isBlank()) disposition
            else "attachment; filename*=UTF-8''" + java.net.URLEncoder.encode(named, "UTF-8").replace("+", "%20")
            ask(tab, url, userAgent, header, mime, length, fromPage = true)
        }
    }

    private fun ask(tab: Tab, url: String, userAgent: String, disposition: String, mime: String, length: Long, fromPage: Boolean) {
        gateway.suggestName(if (fromPage) "" else url, disposition, mime) { suggested ->
            confirm(tab, url, suggested, length) { name ->
                withStorage {
                    if (fromPage) readFromPage(tab, url, name, mime.ifEmpty { null })
                    else gateway.enqueue(url, name, mime.ifEmpty { null }, userAgent, tab.url, tab.incognito, waitsForWifi(length)) { r ->
                        val waiting = waitsForWifi(length) && activity.getSystemService(android.net.ConnectivityManager::class.java)?.isActiveNetworkMetered != false
                        r.fold(
                            { activity.snack(t(if (waiting) R.string.x_downloads_on_wi_fi else R.string.downloading_x, it.fileName), t(R.string.show)) { activity.openScreen("downloads") } },
                            { activity.snack(t(R.string.the_download_could_not_start)) },
                        )
                    }
                }
            }
        }
    }

    /** Settings → Downloads: large files of known size wait for an unmetered network. */
    private fun waitsForWifi(length: Long): Boolean {
        val mb = activity.graph.settings.downloadWifiOnlyMb
        return mb > 0 && length >= mb * 1_000_000L
    }

    private fun confirm(tab: Tab, url: String, suggested: String, length: Long, go: (String) -> Unit) {
        // "Ask before downloading" off: the suggested name, no sheet. Incognito always asks,
        // because the sheet says the file stays after incognito ends.
        if (!activity.graph.settings.downloadAsk && !tab.incognito) return go(suggested)
        val p = activity.palette
        val sheet = Sheet(activity, p)
        sheet.title(t(R.string.download_file))
        val host = (if (url.startsWith("http")) url else tab.url)?.let { DisplayUrl.of(it).domain }.orEmpty()
        val detail = listOfNotNull(length.takeIf { it > 0 }?.let { Formatter.formatShortFileSize(activity, it) }, host.ifEmpty { null }).joinToString(", ")
        val field = inputField(activity, p, suggested, t(R.string.file_name))
        sheet.content.addView(LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(activity.dp(20), 0, activity.dp(20), activity.dp(8))
            addView(ImageView(activity).apply {
                setImageDrawable(icon(activity, R.drawable.ic_draft, p.inkMuted))
                background = oval(p.field)
                scaleType = ImageView.ScaleType.CENTER
            }, LinearLayout.LayoutParams(activity.dp(40), activity.dp(40)))
            addView(text(activity, detail.ifEmpty { t(R.string.size_unknown) }, 14f, p.inkMuted).apply {
                setSingleLine(); ellipsize = TextUtils.TruncateAt.END
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(16) })
        })
        sheet.field(field)
        if (tab.incognito) sheet.message(t(R.string.files_downloaded_in_incognito_are_saved))
        sheet.actions(t(R.string.download)) { go(clean(field.text.toString(), suggested)) }
        sheet.show()
    }

    /** The same rules as the core (docs/04 §8): no path or reserved characters, ≤ 120 characters. */
    private fun clean(typed: String, fallback: String): String {
        val name = typed.trim().replace(Regex("[/\\\\:*?\"<>|\\x00-\\x1f]"), "_").take(120).trim('.', ' ')
        return name.ifEmpty { fallback }
    }

    /** Android 7–9 need the storage permission to write to the Downloads folder. */
    private fun withStorage(run: () -> Unit) {
        if (Build.VERSION.SDK_INT >= 29 ||
            activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED
        ) return run()
        pendingStorage = run
        activity.requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), REQUEST_STORAGE)
    }

    fun onStoragePermission(granted: Boolean) {
        val run = pendingStorage
        pendingStorage = null
        if (granted) run?.invoke() else activity.snack(t(R.string.downloads_need_access_to_the_downloads))
    }

    /**
     * Asks the page for the file's bytes (it alone can read its `blob:` URL). The answer comes
     * through the `ctDownload` channel with a one-time token, so no page can write files unasked.
     */
    private fun readFromPage(tab: Tab, url: String, name: String, mime: String?) {
        val web = tab.web ?: return
        val token = UUID.randomUUID().toString()
        pageRequest = PageRequest(token, tab.id, url, name, mime)
        val js = "(function(u,t){var s=function(m){if(window.ctDownload)ctDownload.postMessage(JSON.stringify(m))};" +
            "fetch(u).then(function(r){return r.blob()}).then(function(b){" +
            "if(b.size>$MAX_PAGE_FILE){s({token:t,error:'too_big'});return}" +
            "var f=new FileReader();f.onload=function(){s({token:t,type:b.type,data:f.result})};" +
            "f.onerror=function(){s({token:t,error:'read'})};f.readAsDataURL(b)})" +
            ".catch(function(e){s({token:t,error:String(e)})})})(${JSONObject.quote(url)},${JSONObject.quote(token)})"
        web.evaluateJavascript(js, null)
    }

    /**
     * Save page offline (docs/09 §11.4): the page as one MHTML file (`saveWebArchive`) in the
     * Downloads folder, listed in Downloads like any other file.
     */
    fun savePage(tab: Tab) {
        val web = tab.web ?: return
        val url = tab.url?.takeIf { it.startsWith("http") } ?: return
        val name = pageName(tab, url) + ".mht"
        withStorage {
            val tmp = java.io.File(activity.cacheDir, "offline-${UUID.randomUUID()}.mhtml")
            web.saveWebArchive(tmp.path, false) { path ->
                if (path == null) {
                    tmp.delete()
                    return@saveWebArchive activity.snack(t(R.string.x_could_not_be_saved, name))
                }
                activity.graph.executor.run({
                    try {
                        check(tmp.length() in 1..MAX_PAGE_FILE) { "page too large" }
                        tmp.readBytes()
                    } finally {
                        tmp.delete()
                    }
                }) { bytes ->
                    bytes.fold(
                        { gateway.saveBytes(url, name, "multipart/related", it, tab.incognito) { r -> r.fold(onCompleted, { activity.snack(t(R.string.x_could_not_be_saved, name)) }) } },
                        { activity.snack(t(R.string.x_could_not_be_saved, name)) },
                    )
                }
            }
        }
    }

    /** The whole page as one JPEG in Downloads ([PageShot]). */
    fun saveShot(tab: Tab) {
        val url = tab.url?.takeIf { it.startsWith("http") && !tab.incognito } ?: return
        val name = pageName(tab, url) + ".jpg"
        val failed = { activity.snack(t(R.string.x_could_not_be_saved, name)) }
        withStorage {
            activity.pageShot.start(tab, failed = failed, done = { picture, cut ->
                activity.graph.executor.run({
                    try {
                        java.io.ByteArrayOutputStream().also { check(picture.compress(android.graphics.Bitmap.CompressFormat.JPEG, 90, it)) }.toByteArray()
                    } finally {
                        picture.recycle()
                    }
                }) { bytes ->
                    bytes.fold({ gateway.saveBytes(url, name, "image/jpeg", it, false) { r -> r.fold({ d -> shotSaved(d, cut) }, { failed() }) } }, { failed() })
                }
            })
        }
    }

    private fun shotSaved(d: Download, cut: Boolean) {
        if (!cut) return onCompleted(d)
        activity.snack(t(R.string.downloaded_x_without_its_end, d.fileName), t(R.string.open)) { open(d) }
    }

    /** A page's file is named after its title, else its site. */
    private fun pageName(tab: Tab, url: String) = clean(tab.title.take(100), DisplayUrl.of(url).domain.ifEmpty { "page" })

    fun pageFile(tab: Tab, json: String) {
        val req = pageRequest ?: return
        val answer = runCatching { JSONObject(json) }.getOrNull() ?: return
        if (answer.optString("token") != req.token || tab.id != req.tabId) return
        pageRequest = null
        if (answer.has("error")) {
            return activity.snack(if (answer.optString("error") == "too_big") t(R.string.files_over_50_mb_made_by) else t(R.string.x_could_not_be_saved, req.name))
        }
        val data = answer.optString("data")
        val mime = req.mime ?: answer.optString("type").ifEmpty { null }
        activity.graph.executor.run({ android.util.Base64.decode(data.substring(data.indexOf(',') + 1), android.util.Base64.DEFAULT) }) { bytes ->
            bytes.fold(
                { gateway.saveBytes(req.url, req.name, mime, it, tab.incognito) { r -> r.fold(onCompleted, { activity.snack(t(R.string.x_could_not_be_saved, req.name)) }) } },
                { activity.snack(t(R.string.x_could_not_be_saved, req.name)) },
            )
        }
    }

    private fun open(d: Download) {
        if (!gateway.open(activity, d)) activity.snack(t(R.string.no_app_on_this_phone_can_4, d.fileName))
    }

    companion object {
        const val REQUEST_STORAGE = 41
        const val MAX_PAGE_FILE = 50L * 1024 * 1024
    }
}
