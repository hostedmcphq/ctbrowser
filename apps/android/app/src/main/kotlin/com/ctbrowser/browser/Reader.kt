package com.ctbrowser.browser

import android.annotation.SuppressLint
import android.content.Context
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.webkit.HttpAuthHandler
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.LinearLayout
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewFeature
import com.ctbrowser.R
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Screen
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import com.ctbrowser.ui.whenTapped
import org.json.JSONArray
import org.json.JSONObject

/** What Readability found on a page. */
class Article(val title: String, val byline: String, val site: String, val html: String, val lang: String, val rtl: Boolean)

/**
 * Simplified view (docs/09 §11.4): Mozilla Readability 0.6.0 (Apache 2.0, `assets/js/readability`)
 * runs in the page on demand. Each script is wrapped in a function so it leaves no globals behind
 * and a page's own `module` cannot catch its export.
 */
object Reader {
    private var readerableJs: String? = null
    private var parseJs: String? = null

    private fun asset(context: Context, name: String) =
        context.assets.open("js/readability/$name").bufferedReader().use { it.readText() }

    /** Readability's quick check after each page: is there an article worth offering? */
    fun check(context: Context, web: WebView, done: (Boolean) -> Unit) {
        val js = readerableJs ?: ("(function(){var module;" + asset(context, "Readability-readerable.js") +
            "\ntry{return isProbablyReaderable(document)}catch(e){return false}})()").also { readerableJs = it }
        web.evaluateJavascript(js) { r -> done(r == "true") }
    }

    /** The article on [web]'s page, or null when Readability finds none. */
    fun parse(context: Context, web: WebView, done: (Article?) -> Unit) {
        val js = parseJs ?: ("(function(){var module;" + asset(context, "Readability.js") +
            "\ntry{var d=document.cloneNode(true);" +
            // Nothing plays or loads ahead by itself here, and each can be started without the page's script.
            "d.querySelectorAll('video,audio').forEach(function(m){m.removeAttribute('autoplay');" +
            "m.setAttribute('preload','none');m.setAttribute('controls','')});" +
            "var a=new Readability(d).parse();" +
            "return a&&a.content?JSON.stringify({title:a.title||'',byline:a.byline||'',site:a.siteName||''," +
            "content:a.content,lang:a.lang||'',dir:a.dir||''}):null}catch(e){return null}})()").also { parseJs = it }
        web.evaluateJavascript(js) { r ->
            val o = runCatching { JSONObject(JSONArray("[$r]").getString(0)) }.getOrNull()
            done(o?.let {
                Article(it.optString("title"), it.optString("byline"), it.optString("site"), it.optString("content"),
                    it.optString("lang"), it.optString("dir").equals("rtl", ignoreCase = true))
            })
        }
    }

    private fun hex(c: Int) = String.format("#%06X", c and 0xFFFFFF)
    private fun esc(s: String) = TextUtils.htmlEncode(s)

    /**
     * The article as a page of its own: the app's paper and ink, one readable column. The CSP
     * lets images and styles in and nothing else; the reader WebView runs no script anyway.
     */
    fun page(a: Article, p: Palette, url: String): String {
        val site = a.site.ifBlank { DisplayUrl.of(url).domain }
        val meta = listOf(site, a.byline).filter { it.isNotBlank() }.distinct().joinToString(" · ")
        val lang = a.lang.takeIf { Regex("^[A-Za-z]{2,3}(-[A-Za-z0-9]{1,8})*$").matches(it) }?.let { " lang=\"$it\"" } ?: ""
        return """<!doctype html><html$lang dir="${if (a.rtl) "rtl" else "ltr"}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src http: https: data:; media-src http: https:; style-src 'unsafe-inline'">
<style>
:root{color-scheme:${if (p.dark) "dark" else "light"}}
body{margin:0;padding:20px 20px 72px;background:${hex(p.paper)};color:${hex(p.ink)};font:18px/1.55 sans-serif;overflow-wrap:break-word}
main{max-width:38em;margin:0 auto}
h1{font-size:1.55em;line-height:1.25;margin:.2em 0 .35em}
.meta{color:${hex(p.inkMuted)};font-size:.85em;margin-bottom:1.8em}
h2,h3,h4{line-height:1.3;margin:1.6em 0 .5em}
img,video,svg,figure,iframe{max-width:100%;height:auto}
figure{margin:1.4em 0}figcaption{color:${hex(p.inkMuted)};font-size:.85em;margin-top:.4em}
a{color:${hex(p.accent)}}
pre{white-space:pre-wrap;font-size:.85em}code{font-size:.9em}
blockquote{margin:1.2em 0;padding-left:1em;border-left:3px solid ${hex(p.line)};color:${hex(p.inkMuted)}}
table{border-collapse:collapse;display:block;overflow-x:auto;max-width:100%}td,th{border:1px solid ${hex(p.line)};padding:.3em .5em}
hr{border:0;border-top:1px solid ${hex(p.line)}}
</style></head><body><main><h1>${esc(a.title)}</h1>${if (meta.isNotEmpty()) "<div class=\"meta\">${esc(meta)}</div>" else ""}
${a.html}</main></body></html>"""
    }
}

/**
 * The simplified view screen: close, the site, smaller and larger text. Links open in the tab
 * behind it, which the screen hands back to.
 */
@SuppressLint("SetJavaScriptEnabled", "ViewConstructor")
class ReaderScreen(
    private val browser: BrowserActivity,
    private val p: Palette,
    baseZoom: Int,
    private val url: String,
    article: Article,
    /** The page's tab is an incognito one. */
    private val incognito: Boolean,
) : Screen {
    // In the profile of the page: its images come with that profile's sign-ins and stay in its cache.
    private val web = WebView(browser).also { browser.graph.profiles.apply(it, incognito) }
    private var zoom = (baseZoom * scale / 100).coerceIn(50, 300)

    /** Read aloud: hidden until the system's speech engine answers (spec §1). */
    val speech = ReadAloud(browser) { showSpeech() }
    private val speedButton = text(browser, ReadAloud.label(1f), 15f, p.ink, bold = true).apply {
        gravity = Gravity.CENTER
        minWidth = browser.dp(48)
        visibility = View.GONE
        contentDescription = t(R.string.reading_speed)
        tag = "reader_speed"
        whenTapped { speech.nextSpeed() }
    }
    private val playButton = iconButton(browser, p, R.drawable.ic_volume_up, t(R.string.read_aloud)) { speech.toggle() }.apply {
        visibility = View.GONE
        tag = "reader_read_aloud"
    }

    override val view: View = LinearLayout(browser).apply {
        orientation = LinearLayout.VERTICAL
        setBackgroundColor(p.paper)
        val bar = LinearLayout(browser).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(iconButton(browser, p, R.drawable.ic_close, t(R.string.close_simplified_view)) { browser.navigator.pop() })
            addView(text(browser, article.site.ifBlank { DisplayUrl.of(url).domain }, 16f, p.inkMuted).apply {
                setSingleLine(); ellipsize = TextUtils.TruncateAt.END; gravity = Gravity.CENTER_VERTICAL
            }, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f).apply { marginStart = browser.dp(4) })
            addView(speedButton, LinearLayout.LayoutParams(WRAP_CONTENT, browser.dp(48)))
            addView(playButton)
            addView(iconButton(browser, p, R.drawable.ic_text_decrease, t(R.string.smaller_text)) { step(-10) })
            addView(iconButton(browser, p, R.drawable.ic_text_increase, t(R.string.larger_text)) { step(10) })
        }
        addView(bar, LinearLayout.LayoutParams(MATCH_PARENT, browser.dp(56)))
        addView(FrameLayout(browser).apply { addView(web, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT)) },
            LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
    }

    init {
        web.setBackgroundColor(p.paper)
        web.settings.apply {
            javaScriptEnabled = false
            allowFileAccess = false
            allowContentAccess = false
            textZoom = zoom
        }
        // Images wait here as on the page itself: the site's choice, the images setting, the data saver.
        browser.webviews.applyImages(web, url)
        browser.webviews.reader = web to url
        // The page is styled in the app's own colours: no algorithmic darkening on top.
        if (WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING)) {
            WebSettingsCompat.setAlgorithmicDarkeningAllowed(web.settings, false)
        }
        web.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val target = request.url.toString()
                if (request.isForMainFrame && (target.startsWith("http://") || target.startsWith("https://"))) {
                    browser.navigator.pop()
                    browser.navigate(target, typed = false)
                }
                return true
            }

            /** Secure DNS asks again after the browsing data was cleared. */
            override fun onReceivedHttpAuthRequest(view: WebView, handler: HttpAuthHandler, host: String?, realm: String?) {
                val proxy = browser.webviews.proxyCredentials?.invoke(host, realm, incognito) ?: return handler.cancel()
                handler.proceed(proxy.first, proxy.second)
            }
        }
        web.loadDataWithBaseURL(url, Reader.page(article, p, url), "text/html", "utf-8", null)
        browser.readAloud = speech
        val core = browser.graph.core
        core.executor.run({ core.call("reader.speechChunks", JSONObject().put("html", article.html)) as JSONArray }) { r ->
            val parts = r.getOrNull() ?: return@run
            speech.load(listOf(article.title) + (0 until parts.length()).map { parts.getString(it) }, article.lang)
        }
    }

    private fun showSpeech() {
        val shown = if (speech.available) View.VISIBLE else View.GONE
        playButton.visibility = shown
        speedButton.visibility = shown
        playButton.setImageDrawable(icon(browser, if (speech.speaking) R.drawable.ic_pause else R.drawable.ic_volume_up, p.ink))
        playButton.contentDescription = t(if (speech.speaking) R.string.pause_reading else R.string.read_aloud)
        speedButton.text = ReadAloud.label(speech.speed)
    }

    private fun step(by: Int) {
        zoom = (zoom + by).coerceIn(50, 300)
        scale = zoom * 100 / maxOf(1, browser.graph.settings.textZoom)
        web.settings.textZoom = zoom
    }

    override fun onClosed() {
        if (browser.readAloud === speech) browser.readAloud = null
        if (browser.webviews.reader?.first === web) browser.webviews.reader = null
        speech.shutdown()
        web.stopLoading()
        web.destroy()
    }

    private companion object {
        /** The reader's own text size on top of Settings → Text size, kept while the app runs. */
        var scale = 100
    }
}
