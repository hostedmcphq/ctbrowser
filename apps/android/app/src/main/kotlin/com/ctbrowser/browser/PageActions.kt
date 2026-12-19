package com.ctbrowser.browser

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.print.PrintAttributes
import android.print.PrintManager
import android.text.Editable
import android.text.InputType
import android.text.TextUtils
import android.text.TextWatcher
import android.view.Gravity
import android.view.KeyEvent
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.webkit.WebView
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.adblock.MyFilterRules
import com.ctbrowser.adblock.addMyFilter
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.tabs.Tab
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import java.io.File
import java.net.URLEncoder

/**
 * What a page offers beyond loading it (docs/09 §11): the long-press menu for links and images,
 * Print, and Add to Home screen. Find in page is [FindBar].
 */
class PageActions(private val activity: BrowserActivity) {
    private val main = Handler(Looper.getMainLooper())

    // ---------- long press ----------

    /** Long press in [web]: a menu for a link or an image; false lets WebView select text. */
    fun onLongPress(tab: Tab, web: WebView): Boolean {
        val hit = web.hitTestResult
        val extra = hit.extra?.takeIf { it.isNotEmpty() } ?: return false
        when (hit.type) {
            WebView.HitTestResult.SRC_ANCHOR_TYPE -> details(web) { href, text, _ -> menu(tab, href ?: extra, text, null) }
            WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE -> details(web) { href, _, src -> menu(tab, href, null, src ?: extra) }
            WebView.HitTestResult.IMAGE_TYPE -> menu(tab, null, null, extra)
            else -> return false
        }
        return true
    }

    /** The link, its text and the image under the finger, which `HitTestResult` alone lacks. */
    private fun details(web: WebView, then: (href: String?, text: String?, src: String?) -> Unit) {
        val handler = Handler(Looper.getMainLooper()) { m ->
            val d = m.data
            then(
                d.getString("url")?.takeIf { it.isNotEmpty() },
                d.getString("title")?.trim()?.takeIf { it.isNotEmpty() },
                d.getString("src")?.takeIf { it.isNotEmpty() },
            )
            true
        }
        web.requestFocusNodeHref(handler.obtainMessage())
    }

    private fun menu(tab: Tab, link: String?, linkText: String?, image: String?) {
        if (link == null && image == null) return
        // Script links do nothing outside their page.
        val href = link?.takeUnless { it.startsWith("javascript:", ignoreCase = true) }
        if (href == null && image == null) return
        val p = activity.palette
        val sheet = Sheet(activity, p)
        header(sheet, p, href ?: image!!, linkText)
        val web = href?.takeIf { it.startsWith("http") }
        if (href != null) {
            if (web != null) {
                sheet.row(R.drawable.ic_open_in_new, t(if (tab.incognito) R.string.open_in_new_incognito_tab else R.string.open_in_new_tab)) {
                    openBehind(tab, web)
                }
                sheet.row(R.drawable.ic_tab, t(R.string.open_in_new_tab_in_group)) { openInGroup(tab, web) }
                if (!tab.incognito) sheet.row(R.drawable.ic_eyeglasses, t(R.string.read_later)) {
                    com.ctbrowser.bookmarks.addToReadingList(activity, web, linkText?.trim()?.take(300).orEmpty().ifEmpty { web })
                }
                if (!tab.incognito && DeviceInfo.multiProfile) sheet.row(R.drawable.ic_visibility_off, t(R.string.open_in_incognito_tab)) {
                    activity.openInNewTab(web, incognito = true)
                }
            }
            sheet.row(R.drawable.ic_link, t(R.string.copy_link_address)) { copy(href.removePrefix("mailto:").removePrefix("tel:"), R.string.link_copied) }
            if (linkText != null && image == null) sheet.row(R.drawable.ic_content_copy, t(R.string.copy_link_text)) { copy(linkText, R.string.text_copied) }
            if (web != null) {
                sheet.row(R.drawable.ic_download, t(R.string.download_link)) { activity.download(tab, web) }
                sheet.row(R.drawable.ic_share, t(R.string.share_link)) { DeviceInfo.share(activity, web, linkText) }
            }
        }
        if (image != null) {
            if (href != null) sheet.divider()
            val fetchable = image.startsWith("http")
            if (fetchable) sheet.row(R.drawable.ic_image, t(R.string.open_image_in_new_tab)) { openBehind(tab, image) }
            if (fetchable || image.startsWith("data:")) sheet.row(R.drawable.ic_download, t(R.string.download_image)) { activity.download(tab, image) }
            if (fetchable) {
                sheet.row(R.drawable.ic_content_copy, t(R.string.copy_image)) {
                    imageFile(tab, image) { uri, _ ->
                        activity.getSystemService(ClipboardManager::class.java)
                            ?.setPrimaryClip(ClipData.newUri(activity.contentResolver, t(R.string.image), uri))
                        if (Build.VERSION.SDK_INT < 33) activity.snack(t(R.string.image_copied))
                    }
                }
                sheet.row(R.drawable.ic_share, t(R.string.share_image)) {
                    imageFile(tab, image) { uri, mime ->
                        val send = Intent(Intent.ACTION_SEND).setType(mime).putExtra(Intent.EXTRA_STREAM, uri)
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        send.clipData = ClipData.newRawUri("", uri)
                        runCatching { activity.startActivity(Intent.createChooser(send, null)) }
                    }
                }
                imageSearch(image)?.let { (engine, url) ->
                    sheet.row(R.drawable.ic_image_search, t(R.string.search_image_with_x, engine)) { openBehind(tab, url) }
                }
            }
        }
        blockRows(sheet, tab, web, image?.takeIf { it.startsWith("http") })
        sheet.show()
    }

    /**
     * "Block domain" for a link or image of another site, "Block link" for a link
     * (docs/decisions/2026-12-07-setelan-via.md §5.1). The page's own site is never offered.
     */
    private fun blockRows(sheet: Sheet, tab: Tab, link: String?, image: String?) {
        val page = tab.url?.takeIf { it.startsWith("http") } ?: return
        val site = { url: String -> DisplayUrl.of(url).domain.lowercase() }
        val pageSite = site(page)
        val hosts = listOfNotNull(link, image).mapNotNull { MyFilterRules.host(it) }.distinct()
            .filter { MyFilterRules.offersDomain(pageSite, site("https://$it/")) }
        val linkRule = link?.let { MyFilterRules.link(it) }
        if (hosts.isEmpty() && linkRule == null) return
        sheet.divider()
        for (h in hosts) sheet.row(R.drawable.ic_gpp_bad, t(R.string.block_domain_x, h.removePrefix("www."))) {
            addMyFilter(activity, MyFilterRules.domain(h), t(R.string.added_to_my_filters))
        }
        if (linkRule != null) sheet.row(R.drawable.ic_gpp_bad, t(R.string.block_link)) {
            addMyFilter(activity, linkRule, t(R.string.added_to_my_filters))
        }
    }

    /** The link's text above its address, as the person saw them on the page. */
    private fun header(sheet: Sheet, p: Palette, url: String, title: String?) {
        val box = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(activity.dp(20), activity.dp(4), activity.dp(20), activity.dp(10))
        }
        if (title != null) box.addView(text(activity, title, 16f, p.ink, bold = true).apply {
            maxLines = 2; ellipsize = TextUtils.TruncateAt.END
        })
        val shown: CharSequence = if (url.startsWith("http")) domainText(activity, url, p) else url.take(120)
        box.addView(TextView(activity).apply {
            text = shown
            style(14f, p.inkMuted)
            maxLines = 2; ellipsize = TextUtils.TruncateAt.END
        })
        sheet.content.addView(box)
        sheet.divider()
    }

    /** A new tab behind this one, as Chrome does; the snack switches to it. */
    private fun openBehind(tab: Tab, url: String) {
        activity.stopEditing()
        val opened = activity.graph.tabs.open(url = url, parentId = tab.id, incognito = tab.incognito, background = true)
        activity.snack(t(if (tab.incognito) R.string.opened_in_new_incognito_tab else R.string.opened_in_new_tab), t(R.string.switch_to_tab)) {
            activity.captureActive()
            activity.graph.tabs.activate(opened.id)
        }
    }

    /** "Open in new tab in group" (docs/09 §11.3): this tab's group, made for it when it has none. */
    private fun openInGroup(tab: Tab, url: String) {
        activity.stopEditing()
        val opened = activity.graph.tabs.openInGroup(url, tab)
        activity.snack(t(R.string.opened_in_group), t(R.string.switch_to_tab)) {
            activity.captureActive()
            activity.graph.tabs.activate(opened.id)
        }
    }

    private fun copy(text: String, done: Int) {
        activity.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("", text))
        // Android 13+ shows its own copy notice.
        if (Build.VERSION.SDK_INT < 33) activity.snack(t(done))
    }

    /** Reverse image search for the engines that take an image address. */
    private fun imageSearch(src: String): Pair<String, String>? {
        val q = URLEncoder.encode(src, "UTF-8")
        return when (activity.graph.settings.searchEngine) {
            "google" -> "Google" to "https://lens.google.com/uploadbyurl?url=$q"
            "bing" -> "Bing" to "https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:$q"
            else -> null
        }
    }

    /**
     * The image as a file other apps may read: fetched again (without cookies, with the page as
     * referrer, at most 10 MB) into `cache/share`, which the browser empties of files older than
     * a day when it starts (docs/07 §13). Only images: the type comes from the bytes.
     */
    private fun imageFile(tab: Tab, src: String, then: (Uri, String) -> Unit) {
        val referer = tab.url
        val dir = File(activity.cacheDir, "share")
        activity.graph.executor.execute {
            val result = runCatching {
                dir.mkdirs()
                val res = activity.graph.http.get(src, headers = referer?.let { mapOf("Referer" to it) } ?: emptyMap(), timeoutMs = 15_000, maxBytes = MAX_IMAGE_BYTES)
                check(res.status == 200 && res.body.isNotEmpty())
                val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeByteArray(res.body, 0, res.body.size, bounds)
                val mime = bounds.outMimeType ?: error("not an image")
                val ext = mime.substringAfter('/').replace("jpeg", "jpg").substringBefore('+')
                val file = File(dir, "image-${System.currentTimeMillis()}.$ext")
                file.writeBytes(res.body)
                androidx.core.content.FileProvider.getUriForFile(activity, "${activity.packageName}.files", file) to mime
            }
            main.post {
                if (activity.isFinishing) return@post
                result.fold({ (uri, mime) -> then(uri, mime) }, { activity.snack(t(R.string.the_image_could_not_be_loaded)) })
            }
        }
    }

    // ---------- print ----------

    /** Print, or save as PDF through the system's print screen. */
    fun print(tab: Tab) {
        val web = tab.web ?: return
        val pm = activity.getSystemService(PrintManager::class.java) ?: return
        val name = tab.title.ifBlank { tab.url?.let { DisplayUrl.of(it).domain }.orEmpty() }.ifBlank { "CTBrowser" }.take(80)
        runCatching { pm.print(name, web.createPrintDocumentAdapter(name), PrintAttributes.Builder().build()) }
            .onFailure { activity.snack(t(R.string.this_page_could_not_be_printed)) }
    }

    // ---------- add to home screen ----------

    /** A launcher icon that opens the page (name editable), with the site's icon or letter. */
    fun addToHomeScreen(tab: Tab) {
        val url = tab.url?.takeIf { it.startsWith("http") } ?: return
        val p = activity.palette
        val domain = DisplayUrl.of(url).domain
        val sheet = Sheet(activity, p)
        sheet.title(t(R.string.add_to_home_screen))
        val icon = launcherIcon(domain, adaptive = false, size = activity.dp(48))
        val field = inputField(activity, p, tab.title.ifBlank { domain }, t(R.string.name))
        sheet.content.addView(LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(activity.dp(20), 0, activity.dp(20), activity.dp(4))
            addView(ImageView(activity).apply { setImageBitmap(icon) }, LinearLayout.LayoutParams(activity.dp(48), activity.dp(48)))
            addView(field, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(16) })
        })
        sheet.content.addView(sheetActions(activity, p, sheet, t(R.string.add)) {
            val name = field.text.toString().trim().ifEmpty { domain }
            pin(url, name, domain)
        })
        sheet.show()
    }

    private fun pin(url: String, name: String, domain: String) {
        val open = Intent(Intent.ACTION_VIEW, Uri.parse(url)).setClass(activity, BrowserActivity::class.java)
        if (Build.VERSION.SDK_INT >= 26) {
            val sm = activity.getSystemService(ShortcutManager::class.java)
            if (sm == null || !sm.isRequestPinShortcutSupported) return activity.snack(t(R.string.your_home_screen_can_t_add_shortcuts))
            val id = "page-" + Integer.toHexString(url.hashCode()) + "-" + url.length
            val info = ShortcutInfo.Builder(activity, id)
                .setShortLabel(name.take(25))
                .setLongLabel(name.take(80))
                .setIcon(Icon.createWithAdaptiveBitmap(launcherIcon(domain, adaptive = true, size = activity.dp(108))))
                .setIntent(open)
                .build()
            // ShortcutManager talks to the launcher: off the main thread (@WorkerThread since API 37).
            Thread({
                if (runCatching { sm.requestPinShortcut(info, null) }.isFailure) {
                    activity.runOnUiThread { activity.snack(t(R.string.your_home_screen_can_t_add_shortcuts)) }
                }
            }, "ct-pin").start()
        } else {
            @Suppress("DEPRECATION")
            val add = Intent("com.android.launcher.action.INSTALL_SHORTCUT")
                .putExtra(Intent.EXTRA_SHORTCUT_INTENT, open)
                .putExtra(Intent.EXTRA_SHORTCUT_NAME, name)
                .putExtra(Intent.EXTRA_SHORTCUT_ICON, launcherIcon(domain, adaptive = false, size = activity.dp(48)))
            activity.sendBroadcast(add)
            activity.snack(t(R.string.added_to_home_screen))
        }
    }

    /**
     * The site's saved icon on white when it is sharp enough (≥ 48 px), else its first letter on
     * its tint, as on the new tab page. [adaptive]: full bleed, the mark within the safe zone.
     */
    private fun launcherIcon(domain: String, adaptive: Boolean, size: Int): Bitmap {
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val fav = activity.graph.tabs.faviconFile(domain)?.takeIf { it.exists() }
            ?.let { runCatching { BitmapFactory.decodeFile(it.path) }.getOrNull() }
            ?.takeIf { it.width >= 48 }
        val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = if (fav != null) Color.WHITE else tintFor(domain) }
        if (adaptive) c.drawRect(0f, 0f, size.toFloat(), size.toFloat(), fill)
        else c.drawOval(RectF(0f, 0f, size.toFloat(), size.toFloat()), fill)
        // Adaptive icons show the middle 72 of 108 dp; the mark takes about half of what shows.
        val mark = size * (if (adaptive) 0.36f else 0.56f)
        val left = (size - mark) / 2
        if (fav != null) {
            c.drawBitmap(fav, null, RectF(left, left, left + mark, left + mark), Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG))
        } else {
            val letter = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = Color.WHITE
                textAlign = Paint.Align.CENTER
                typeface = Typeface.DEFAULT_BOLD
                textSize = mark * 0.8f
            }
            val ch = domain.firstOrNull()?.uppercase() ?: "?"
            c.drawText(ch, size / 2f, size / 2f - (letter.descent() + letter.ascent()) / 2, letter)
        }
        return bmp
    }

    companion object {
        private const val MAX_IMAGE_BYTES = 10 shl 20

        /** Copied and shared images, and upload photos, older than a day (docs/07 §13). */
        fun cleanShared(cacheDir: File) {
            val dayAgo = System.currentTimeMillis() - 24 * 3600_000L
            for (name in listOf("share", "capture")) {
                File(cacheDir, name).listFiles()?.filter { it.lastModified() < dayAgo }?.forEach { it.delete() }
            }
        }
    }
}


/**
 * Find in page (docs/09 §11): a field over the bar with the match count, previous, next and
 * close. Matches are found by WebView as the person types.
 */
@SuppressLint("ViewConstructor")
class FindBar(context: Context, private val p: Palette, private val onClose: () -> Unit) : LinearLayout(context) {
    val field = EditText(context)
    private val count = TextView(context)
    private var web: WebView? = null

    init {
        orientation = HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setBackgroundColor(p.paper)
        setPadding(dp(8), 0, dp(2), 0)
        isClickable = true
        val capsule = LinearLayout(context).apply {
            orientation = HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = rounded(p.editField, dpf(20f), dp(2), p.accent)
            setPadding(dp(14), 0, dp(12), 0)
        }
        field.setSingleLine()
        field.background = null
        field.setPadding(0, 0, 0, 0)
        field.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        field.imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        field.hint = t(R.string.find_in_page)
        field.style(16f, p.ink)
        field.setHintTextColor(p.inkMuted)
        if (Build.VERSION.SDK_INT >= 29) field.textCursorDrawable = rounded(p.accent, 0f).apply { setSize(dp(2), dp(20)) }
        field.setOnEditorActionListener { _, id, ev ->
            if (id == EditorInfo.IME_ACTION_SEARCH || ev?.keyCode == KeyEvent.KEYCODE_ENTER) { web?.findNext(true); true } else false
        }
        field.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun afterTextChanged(s: Editable?) = search()
        })
        capsule.addView(field, LayoutParams(0, MATCH_PARENT, 1f))
        count.style(14f, p.inkMuted)
        capsule.addView(count, LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(8) })
        addView(capsule, LayoutParams(0, dp(40), 1f))
        addView(iconButton(context, p, R.drawable.ic_keyboard_arrow_up, t(R.string.previous_match)) { web?.findNext(false) }, LayoutParams(dp(44), dp(48)))
        addView(iconButton(context, p, R.drawable.ic_keyboard_arrow_down, t(R.string.next_match)) { web?.findNext(true) }, LayoutParams(dp(44), dp(48)))
        addView(iconButton(context, p, R.drawable.ic_close, t(R.string.close_find_in_page)) { onClose() }, LayoutParams(dp(44), dp(48)))
    }

    fun attach(target: WebView) {
        web = target
        target.setFindListener { active, total, done ->
            if (!done) return@setFindListener
            val empty = field.text.isEmpty()
            count.text = if (empty) "" else t(R.string.x_of_y, if (total == 0) 0 else active + 1, total)
            count.setTextColor(if (!empty && total == 0) p.alert else p.inkMuted)
            count.contentDescription = if (empty) null else t(R.string.match_x_of_y, if (total == 0) 0 else active + 1, total)
        }
        field.requestFocus()
        field.postDelayed({ context.getSystemService(InputMethodManager::class.java)?.showSoftInput(field, 0) }, 100)
    }

    private fun search() {
        val q = field.text.toString()
        if (q.isEmpty()) {
            web?.clearMatches()
            count.text = ""
        } else web?.findAllAsync(q)
    }

    fun detach() {
        context.getSystemService(InputMethodManager::class.java)?.hideSoftInputFromWindow(field.windowToken, 0)
        web?.clearMatches()
        web?.setFindListener(null)
        web = null
    }
}
