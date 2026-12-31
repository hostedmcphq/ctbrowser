package com.ctbrowser.browser

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.net.http.SslError
import android.os.Message
import android.webkit.CookieManager
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import com.ctbrowser.BuildConfig
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.Core
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.core.Http
import com.ctbrowser.tabs.Tab
import com.ctbrowser.tabs.TabStore
import org.json.JSONObject
import com.ctbrowser.R
import com.ctbrowser.settings.PermissionState
import com.ctbrowser.settings.SitePermission
import com.ctbrowser.settings.SettingsStore
import com.ctbrowser.settings.SitePolicy
import com.ctbrowser.ui.t

/**
 * Makes and wires one WebView per live tab (docs/06 §8.1, §8.4): ad blocking on the IO thread,
 * cosmetic scripts before each navigation, page state for the chrome, history, favicons,
 * certificate warnings, windows opened by pages.
 */
/**
 * The name a page gives a file it builds in memory (`<a download="notes.txt" href="blob:…">`).
 * WebView's download callback drops that name, so the last 20 such links clicked are kept here,
 * also when the link is never added to the page (FileSaver.js and most export buttons).
 */
private const val DOWNLOAD_NAMES_JS = """(function(){if(window.__ctDownloadName)return;var k=[],v=[];
function note(a){try{var h=a.href,n=a.getAttribute('download');if(n&&(h.indexOf('blob:')===0||h.indexOf('data:')===0)){k.push(h);v.push(n);if(k.length>20){k.shift();v.shift();}}}catch(e){}}
addEventListener('click',function(e){var t=e.target,a=t&&t.closest?t.closest('a[download]'):null;if(a)note(a);},true);
var c=HTMLAnchorElement.prototype.click;HTMLAnchorElement.prototype.click=function(){note(this);return c.apply(this,arguments);};
var d=EventTarget.prototype.dispatchEvent;EventTarget.prototype.dispatchEvent=function(e){if(e&&e.type==='click'&&this instanceof HTMLAnchorElement)note(this);return d.apply(this,arguments);};
Object.defineProperty(window,'__ctDownloadName',{value:function(u){var i=k.lastIndexOf(u);return i<0?'':v[i];}});
})();"""

/** Desktop site: every viewport tag says 1024 px wide, also ones the page adds while it loads. */
private const val DESKTOP_VIEWPORT_JS = """(function(){
var C='width=1024,initial-scale='+(Math.round(screen.width/1024*100)/100);
function fix(m){if(m.getAttribute('content')!==C)m.setAttribute('content',C);}
var o=new MutationObserver(function(rs){rs.forEach(function(r){r.addedNodes.forEach(function(n){if(n.tagName==='META'&&(n.name||'').toLowerCase()==='viewport')fix(n);});});});
o.observe(document,{childList:true,subtree:true});
document.addEventListener('DOMContentLoaded',function(){o.disconnect();var m=document.querySelector('meta[name=viewport]');if(m)fix(m);else{m=document.createElement('meta');m.name='viewport';m.content=C;document.head&&document.head.appendChild(m);}});
})();"""

class TabWebViews(
    private val activity: Activity,
    private val core: Core,
    private val http: Http,
    private val store: TabStore,
    private val scripts: HostScripts,
    /** Hosts whose certificate error the person accepted, this session, in every tab. */
    val certBypass: MutableSet<String>,
    private val prefs: SettingsStore,
    private val profiles: com.ctbrowser.profiles.Profiles,
    /** The app shows its dark palette: pages get their dark style (docs/09 §11.3). */
    private val dark: () -> Boolean,
) {
    /** A page scrolled by dy px, down positive (the toolbar hides with it, §5.6). */
    var onPageScroll: ((Tab, Int) -> Unit)? = null

    /** The network costs money (mobile data, a metered Wi-Fi): "Only on Wi-Fi" holds images. */
    var metered: () -> Boolean = { false }

    /** Sites (registrable domains) the person let load over http this session, despite HTTPS-first. */
    val httpAllowed = HashSet<String>()

    /** Sites (registrable domains) the person opened this session although a filter rule blocks them. */
    val documentAllowed = HashSet<String>()

    /**
     * [url] through the filters as a page (docs/09 §3.7): null when a rule blocks the page itself,
     * else the address without its tracking parameters (`removeparam`).
     */
    private fun throughFilters(url: String): String? {
        if (!url.startsWith("http://", ignoreCase = true) && !url.startsWith("https://", ignoreCase = true)) return url
        val answer = CtCore.checkNavigation(url) ?: return url
        if (answer.isEmpty()) return if (siteOf(url) in documentAllowed) url else null
        return answer
    }

    /** A rule blocks [url] itself: the tab shows "This page is blocked" over what it had. */
    private fun blocked(tab: Tab, url: String) {
        tab.blockedPage = url
        tab.loading = false
        store.pageChanged(tab)
    }

    /** The key [httpAllowed] keeps for [url]: its registrable domain, so subdomains go along. */
    fun siteOf(url: String) = DisplayUrl.of(url).domain.lowercase()

    /** Selected text to search for (the "Search" item of the selection bar). */
    var onSearchText: ((Tab, String) -> Unit)? = null

    /** A page asked for a new window (target=_blank, window.open): open it as a tab. */
    var onCreateWindow: ((opener: Tab, message: Message) -> Unit)? = null

    /** Long press on a link or image (docs/09 §11.3); false lets WebView select text. */
    var onLongPress: ((Tab, WebView) -> Boolean)? = null

    /** Video full screen (docs/06 §8.7). */
    var onShowCustomView: ((android.view.View, WebChromeClient.CustomViewCallback) -> Unit)? = null
    var onHideCustomView: (() -> Unit)? = null

    /** Downloads (docs/06 §9). */
    var onDownload: ((tab: Tab, url: String, userAgent: String, disposition: String, mime: String, length: Long) -> Unit)? = null

    /** A page answered a `blob:`/`data:` download request (JSON with the request's token). */
    var onPageFile: ((tab: Tab, json: String) -> Unit)? = null
    /** A message of the element picker (ElementPicker); the picker checks its token. */
    var onPickerMessage: ((web: WebView, data: String, mainFrame: Boolean) -> Unit)? = null

    /** File chooser (docs/06 §8.7). */
    var onFileChooser: ((android.webkit.ValueCallback<Array<Uri>>, WebChromeClient.FileChooserParams) -> Boolean)? = null

    /** Camera, microphone, location (docs/06 §8.7). */
    var onPermission: ((tab: Tab, request: android.webkit.PermissionRequest) -> Unit)? = null
    var onGeolocation: ((tab: Tab, origin: String, callback: android.webkit.GeolocationPermissions.Callback) -> Unit)? = null
    var onPermissionCanceled: ((android.webkit.PermissionRequest) -> Unit)? = null
    /** Secure DNS answers its own proxy's 407 here; null means the request is not the proxy's. */
    var proxyCredentials: ((host: String?, realm: String?, incognito: Boolean) -> Pair<String, String>?)? = null
    /** True when Secure DNS's proxy failed the tunnel to this host because the name does not exist. */
    var nameMissing: ((host: String) -> Boolean)? = null
    /** A pop-up tab is done: an ad ([ad]) or one that only opened an app. Main thread. */
    var onPopupClosed: ((tab: Tab, ad: Boolean) -> Unit)? = null
    /** A request of some tab was blocked. WebView's IO thread. */
    @Volatile var onBlocked: (() -> Unit)? = null
    /** A page wants another app without a tap: [open] runs if the user agrees. */
    var onExternalAppAsked: ((tab: Tab, open: () -> Unit) -> Unit)? = null

    /** A site asks for a user name and password (HTTP Basic or Digest). */
    var onHttpAuth: ((tab: Tab, handler: android.webkit.HttpAuthHandler, host: String, realm: String) -> Unit)? = null

    @SuppressLint("SetJavaScriptEnabled")
    fun create(tab: Tab): WebView {
        val themed = android.view.ContextThemeWrapper(activity, if (dark()) R.style.Theme_Ct_WebDark else R.style.Theme_Ct_WebLight)
        val web = CtWebView(themed) { view -> selectedText(view) { onSearchText?.invoke(tab, it) } }
        // Before the WebView is used: its profile, for incognito one of its own (ADR-23).
        profiles.apply(web, tab.incognito)
        web.isVerticalScrollBarEnabled = false
        web.isHorizontalScrollBarEnabled = false
        if (android.os.Build.VERSION.SDK_INT >= 26) web.importantForAutofill = android.view.View.IMPORTANT_FOR_AUTOFILL_YES
        with(web.settings) {
            javaScriptEnabled = prefs.javascript
            domStorageEnabled = true
            databaseEnabled = true
            mediaPlaybackRequiresUserGesture = true
            javaScriptCanOpenWindowsAutomatically = false
            setSupportMultipleWindows(true)
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            allowFileAccess = false
            allowContentAccess = false
            if (WebViewFeature.isFeatureSupported(WebViewFeature.SAFE_BROWSING_ENABLE)) WebSettingsCompat.setSafeBrowsingEnabled(this, true)
            // Passkeys for any site: WebView refuses WebAuthn unless told (androidx.webkit 1.12).
            if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_AUTHENTICATION))
                WebSettingsCompat.setWebAuthenticationSupport(this, WebSettingsCompat.WEB_AUTHENTICATION_SUPPORT_FOR_BROWSER)
            offscreenPreRaster = true
            loadWithOverviewMode = true
            useWideViewPort = true
            builtInZoomControls = true
            displayZoomControls = false
            setSupportZoom(true)
            cacheMode = if (tab.incognito) WebSettings.LOAD_NO_CACHE else WebSettings.LOAD_DEFAULT
            // The selection bar's own "Search" uses the person's engine; WebView's would hand the
            // text to another app.
            disabledActionModeMenuItems = WebSettings.MENU_ITEM_WEB_SEARCH
        }
        applyDesktop(web, tab.desktop)
        applyPrefs(web)
        CookieManager.getInstance().setAcceptThirdPartyCookies(web, false)
        FastInterceptor.attach(web, tab.runtimeId)
        scripts.attach(web)
        web.webViewClient = Client(tab)
        web.webChromeClient = Chrome(tab)
        web.setOnScrollChangeListener { _, _, y, _, oldY -> if (y != oldY) onPageScroll?.invoke(tab, y - oldY) }
        web.setOnLongClickListener { onLongPress?.invoke(tab, web) ?: false }
        web.setDownloadListener { url, ua, disposition, mime, length -> onDownload?.invoke(tab, url, ua, disposition, mime, length) }
        // Files built in page memory come back through this channel; only answers carrying the
        // one-time token of a download the person confirmed are used (BrowserActivity).
        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            WebViewCompat.addWebMessageListener(web, "ctDownload", setOf("*")) { _, message, _, _, _ ->
                message.data?.let { onPageFile?.invoke(tab, it) }
            }
            WebViewCompat.addWebMessageListener(web, "ctPicker", setOf("*")) { view, message, _, mainFrame, _ ->
                message.data?.let { onPickerMessage?.invoke(view, it, mainFrame) }
            }
            // From the data saver's script in the core: a tap on the box of a held image, with its
            // address, or how many things more were held (`+3`, for the week's summary).
            WebViewCompat.addWebMessageListener(web, "ctImage", setOf("*")) { _, message, _, mainFrame, _ ->
                val said = message.data?.takeIf { mainFrame && it.length <= 4096 } ?: return@addWebMessageListener
                val more = if (said.startsWith("+")) said.drop(1).toIntOrNull() ?: 0 else 0
                when {
                    more > 0 -> CtCore.call("adblock.countHeld", "{\"count\":$more}")
                    said.startsWith("http") -> showImage(tab, said)
                }
            }
        }
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            runCatching { WebViewCompat.addDocumentStartJavaScript(web, DOWNLOAD_NAMES_JS, setOf("*")) }
        }
        tab.web = web
        return web
    }

    /**
     * The browser's user agent (docs/09 §11.4): WebView's own, without the `; wv` and `Version/4.0`
     * that mark a WebView inside an app. Sites treat those as an embedded view: Google refuses to
     * sign in there, other sites serve an "open in app" page.
     */
    private val browserUa by lazy {
        WebSettings.getDefaultUserAgent(activity).replace("; wv)", ")").replace(" Version/4.0", "")
    }

    private val desktopUa by lazy {
        browserUa.replace(Regex("\\(Linux; Android[^)]*\\)"), "(X11; Linux x86_64)").replace(" Mobile", "")
    }

    /** Desktop site: a desktop user agent and the wide viewport (docs/09 §11.3). */
    fun applyDesktop(web: WebView, on: Boolean) {
        applyUa(web, UserAgentChoice.userAgentFor("", browserUa, desktopUa, emptyMap(), desktopChosen = true, tabDesktop = on))
    }

    /**
     * The user agent for [url] in [tab]: the site's choice, the tab's Desktop site switch
     * (docs/decisions/2026-12-07-setelan-via.md §5.2). True when it changed.
     */
    private fun applyUa(tab: Tab, web: WebView, url: String): Boolean = applyUa(web,
        UserAgentChoice.userAgentFor(SitePolicy.userAgent(url), browserUa, desktopUa, SitePolicy.presets, tab.desktopChosen, tab.desktop))

    private fun applyUa(web: WebView, page: PageUa): Boolean {
        if (web.settings.userAgentString == page.ua && (web in desktopViewport) == page.desktop) return false
        web.settings.userAgentString = page.ua
        // The client hints (`Sec-CH-UA*`) say the same: no "Android WebView" brand, and the
        // platform of the user agent.
        if (WebViewFeature.isFeatureSupported(WebViewFeature.USER_AGENT_METADATA)) runCatching {
            val m = WebSettingsCompat.getUserAgentMetadata(web.settings)
            WebSettingsCompat.setUserAgentMetadata(web.settings, androidx.webkit.UserAgentMetadata.Builder(m)
                .setBrandVersionList(m.brandVersionList.filterNot { it.brand == "Android WebView" })
                .setMobile(page.mobile)
                .setPlatform(page.platform)
                .build())
        }
        // A desktop layout, zoomed out to fit, as Chrome does: the page's own viewport tag would
        // keep it phone wide.
        // The key stays without the feature too: it marks the desktop layout, so the next page
        // does not see a change where there is none.
        desktopViewport.remove(web)?.remove()
        if (page.desktop) desktopViewport[web] = if (!WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) null
            else runCatching { WebViewCompat.addDocumentStartJavaScript(web, DESKTOP_VIEWPORT_JS, setOf("*")) }.getOrNull()
        return true
    }

    private val desktopViewport = java.util.WeakHashMap<WebView, androidx.webkit.ScriptHandler?>()
    private val forceZoom = java.util.WeakHashMap<WebView, androidx.webkit.ScriptHandler?>()
    private val doNotTrack = java.util.WeakHashMap<WebView, androidx.webkit.ScriptHandler?>()
    private val gpc = java.util.WeakHashMap<WebView, androidx.webkit.ScriptHandler?>()
    private val noWebrtc = java.util.WeakHashMap<WebView, androidx.webkit.ScriptHandler?>()
    private val heldVideo = java.util.WeakHashMap<WebView, androidx.webkit.ScriptHandler?>()
    private val heldVideoJs = java.util.WeakHashMap<WebView, String>()

    /**
     * Settings for every page (docs/09 §11.3, §11.4): text size, zoom on sites that turn it off,
     * darkening of pages without a dark style, and Do Not Track. For new and live WebViews.
     */
    fun applyPrefs(web: WebView) {
        web.settings.textZoom = prefs.textZoom.coerceIn(50, 300)
        // Haptic feedback off: no buzz on a long press in the page either.
        web.isHapticFeedbackEnabled = prefs.haptics
        if (WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING)) {
            // Only acts while the WebView's theme is dark (Theme.Ct.WebDark).
            WebSettingsCompat.setAlgorithmicDarkeningAllowed(web.settings, prefs.darkSites)
        }
        startScript(forceZoom, web, FORCE_ZOOM_JS, prefs.forceZoom)
        startScript(doNotTrack, web, DO_NOT_TRACK_JS, prefs.doNotTrack)
        // In every frame (§5.4): the GPC signal, and no WebRTC when the person chose so.
        startScript(gpc, web, GPC_JS, prefs.gpc)
        startScript(noWebrtc, web, noWebrtcJs, prefs.blockWebrtc)
        holdVideos(web)
    }

    /**
     * Videos wait for a tap from the next page on (WebView alone lets muted ones start), or start
     * as always. The core's script names the sites let through, so it changes with them.
     */
    private fun holdVideos(web: WebView) {
        val js = if (savesData()) ask("settings.videoScript") as? String ?: "" else ""
        if (js == heldVideoJs[web].orEmpty()) return
        heldVideoJs[web] = js
        startScript(heldVideo, web, "", on = false)
        startScript(heldVideo, web, js, on = js.isNotEmpty())
    }

    /**
     * The data saver holds things back now, on the page at [url] when given: a site can be let
     * through (menu › Show everything on this site). The rule is the core's, and off costs nothing.
     */
    fun savesData(url: String? = null): Boolean = prefs.dataSaver != "off" &&
        ask("settings.savesData", JSONObject().put("metered", metered()).put("url", url ?: JSONObject.NULL)) == true

    /** Answered from the core's memory, no I/O. */
    private fun ask(method: String, args: JSONObject = JSONObject()): Any? =
        runCatching { Core.unwrap(CtCore.call(method, args.toString())) }.getOrNull()

    private val noWebrtcJs by lazy { activity.assets.open("js/no_webrtc.js").bufferedReader().use { it.readText() } }

    /** Headers of a load the browser starts: `DNT` and `Sec-GPC`, the only loads that can carry them. */
    private fun privacyHeaders(): Map<String, String> = buildMap {
        if (prefs.doNotTrack) put("DNT", "1")
        if (prefs.gpc) put("Sec-GPC", "1")
    }

    private fun startScript(handles: java.util.WeakHashMap<WebView, androidx.webkit.ScriptHandler?>, web: WebView, js: String, on: Boolean) {
        if (on == handles.containsKey(web)) return
        handles.remove(web)?.remove()
        if (on && WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            handles[web] = runCatching { WebViewCompat.addDocumentStartJavaScript(web, js, setOf("*")) }.getOrNull()
        }
    }

    /** Loads [url] in [tab]'s WebView with its cosmetic scripts prepared first. */
    /**
     * A link for another app (docs/07 §4.2), as Chrome handles it: after a tap it opens at once;
     * without one (a redirect or a script, often an ad sending to the Play Store) the user is
     * asked first, or an `intent:` link's `browser_fallback_url` loads in the tab instead. When
     * no app takes an `intent:` link, its fallback page loads, else its app's store page opens.
     */
    private fun externalApp(tab: Tab, url: String, gesture: Boolean) {
        val intent = if (url.startsWith("intent:", ignoreCase = true)) {
            runCatching {
                Intent.parseUri(url, Intent.URI_INTENT_SCHEME).apply {
                    addCategory(Intent.CATEGORY_BROWSABLE); component = null; selector = null
                }
            }.getOrNull() ?: return
        } else Intent(Intent.ACTION_VIEW, Uri.parse(url))
        val fallback = intent.getStringExtra("browser_fallback_url")
            ?.takeIf { it.startsWith("https://", ignoreCase = true) || it.startsWith("http://", ignoreCase = true) }
        fun open() {
            try {
                activity.startActivity(intent)
            } catch (_: android.content.ActivityNotFoundException) {
                when {
                    fallback != null -> loadLater(tab, fallback)
                    intent.`package` != null -> runCatching {
                        activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=${intent.`package`}")))
                    }
                }
            } catch (_: SecurityException) {
            }
        }
        when {
            gesture -> open()
            fallback != null -> loadLater(tab, fallback)
            else -> onExternalAppAsked?.invoke(tab, ::open)
        }
    }

    /**
     * [load] after the WebView callback that asked for it has returned. `loadUrl` inside
     * shouldOverrideUrlLoading stops WebView 158 with a CHECK failure when the navigation is a new
     * window's first one (a `target="_blank"` link whose address the filters cleaned).
     */
    private fun loadLater(tab: Tab, url: String) {
        tab.web?.post { load(tab, url) }
    }

    fun load(tab: Tab, url: String) {
        val web = tab.web ?: return
        val clean = throughFilters(url) ?: return blocked(tab, url)
        val target = upgrade(clean)
        tab.httpsTry = if (target != clean) clean else null
        applySite(tab, web, target)
        // The browser's own offline copies are the one non-web address it loads.
        if (!offlineAccess(web, target) && scripts.beforeNavigate(web, target, tab.incognito)) return
        val headers = privacyHeaders()
        if (headers.isEmpty()) web.loadUrl(target) else web.loadUrl(target, headers)
    }

    /**
     * File access only while the WebView shows one of the browser's own offline copies
     * (`cache/offline/`, docs/09 §11.4); web pages never get it.
     */
    private fun offlineAccess(web: WebView, url: String): Boolean {
        val on = com.ctbrowser.downloads.DownloadGateway.isOfflineCopy(activity, url)
        if (web.settings.allowFileAccess != on) web.settings.allowFileAccess = on
        return on
    }

    /**
     * HTTPS-first (docs/09 §11.4): the https:// form of an http:// address on the default port,
     * else [url] itself. Local names, IP addresses and hosts the person let through stay on http.
     */
    fun upgrade(url: String): String {
        if (!prefs.httpsFirst || !url.startsWith("http://", ignoreCase = true)) return url
        val uri = Uri.parse(url)
        val host = uri.host?.lowercase() ?: return url
        if (uri.port != -1 || !publicHost(host) || siteOf(url) in httpAllowed) return url
        return "https://" + url.substring(7)
    }

    private fun publicHost(host: String): Boolean =
        '.' in host && !host.all { it.isDigit() || it == '.' } && ':' !in host &&
            LOCAL_SUFFIXES.none { host.endsWith(it) }

    private fun sameHost(a: String, b: String) = Uri.parse(a).host.equals(Uri.parse(b).host, ignoreCase = true)

    /** The https try of [tab] failed: the page waits behind the "not secure" warning. */
    private fun httpsFailed(tab: Tab, view: WebView) {
        tab.httpWarning = tab.httpsTry
        tab.httpsTry = null
        tab.loading = false
        view.stopLoading()
        store.pageChanged(tab)
    }

    /** What the page has selected, also inside a text field; "" when nothing. */
    private fun selectedText(web: WebView, then: (String) -> Unit) {
        web.evaluateJavascript(SELECTION_JS) { r ->
            val text = runCatching { org.json.JSONArray("[$r]").optString(0) }.getOrNull()?.trim().orEmpty()
            if (text.isNotEmpty()) then(text)
        }
    }

    /** A frozen or reopened tab with its history; false when WebView could not take it. */
    fun restore(tab: Tab, url: String, state: android.os.Bundle): Boolean {
        val web = tab.web ?: return false
        applySite(tab, web, url)
        if (scripts.beforeNavigate(web, url, tab.incognito)) return false
        return runCatching { web.restoreState(state) }.getOrNull() != null
    }

    fun reload(tab: Tab) {
        val web = tab.web ?: return
        tab.url?.let { applySite(tab, web, it); scripts.beforeNavigate(web, it, tab.incognito) }
        web.reload()
    }

    /**
     * Site settings for the page about to load in [web] (docs/03 §6.9): JavaScript, pop-ups,
     * third-party cookies, sound, images and the user agent. Set before the main frame commits, so they
     * hold from its first script; reads from the core's memory. True when the user agent changed.
     */
    fun applySite(tab: Tab, web: WebView, url: String): Boolean {
        if (!url.startsWith("http")) return false
        val uaChanged = applyUa(tab, web, url)
        val js = SitePolicy.state(url, SitePermission.Javascript) != PermissionState.Block
        if (web.settings.javaScriptEnabled != js) web.settings.javaScriptEnabled = js
        web.settings.javaScriptCanOpenWindowsAutomatically = SitePolicy.state(url, SitePermission.Popups) == PermissionState.Allow
        CookieManager.getInstance().setAcceptThirdPartyCookies(web, SitePolicy.state(url, SitePermission.ThirdPartyCookies) == PermissionState.Allow)
        if (WebViewFeature.isFeatureSupported(WebViewFeature.MUTE_AUDIO)) {
            WebViewCompat.setAudioMuted(web, SitePolicy.state(url, SitePermission.Sound) == PermissionState.Block)
        }
        holdVideos(web)
        applyImages(web, url)
        return uaChanged
    }

    /**
     * Images for the page (docs/decisions/2026-12-07-setelan-via.md §5.5). `data:` images use no
     * network and stay; held images load by themselves once allowed again.
     *
     * The data saver holds each image on its own, for its script gives each a box that a tap opens
     * (docs/superpowers/specs/2026-12-31-image-boxes-design.md). WebView's switch, all or none, is
     * for what has no such script: scripts off, the simplified view, no data saver, and a page that
     * was [open] before it.
     */
    fun applyImages(web: WebView, url: String, open: Boolean = false) {
        val block = ImagePolicy.blocks(SitePolicy.state(url, SitePermission.Images), metered())
        val was = FastInterceptor.holds(web)
        val boxes = block && if (open) was
            else heldVideo[web] != null && web.settings.javaScriptEnabled && savesData(url) &&
                WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)
        if (boxes && !was) watchWorkers(web)
        FastInterceptor.hold(web, boxes)
        val all = block && !boxes
        if (web.settings.blockNetworkImage != all) web.settings.blockNetworkImage = all
        if (open && was && !boxes) showImages(web, "*")
    }

    /** The held image at [url] on the page of [tab] loads: a tap on its box, or Load image. */
    fun showImage(tab: Tab, url: String) {
        val web = tab.web ?: return
        FastInterceptor.show(web, url)
        showImages(web, url)
    }

    /** The page's script asks for the image at [url] again, or with `*` for all that wait. */
    private fun showImages(web: WebView, url: String) =
        web.evaluateJavascript("dispatchEvent(new CustomEvent('ct-image',{detail:${JSONObject.quote(url)}}))", null)

    /** What a site's service worker fetches for its pages never comes to their WebView. */
    private fun watchWorkers(web: WebView) {
        runCatching {
            val workers = if (WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) WebViewCompat.getProfile(web).serviceWorkerController
                else android.webkit.ServiceWorkerController.getInstance()
            workers.setServiceWorkerClient(object : android.webkit.ServiceWorkerClient() {
                override fun shouldInterceptRequest(request: WebResourceRequest) = FastInterceptor.interceptWorker(request)
            })
        }
    }

    /** The network changed: images follow at once, videos from the next page on. */
    fun networkChanged() {
        if (prefs.dataSaver != "off") for (tab in store.tabs) tab.web?.let { applyPrefs(it) }
        imagesChanged()
    }

    /** The open simplified view and the address of its page: its images follow too. */
    var reader: Pair<WebView, String>? = null

    /** The network or the images setting changed: open pages follow without loading again. */
    fun imagesChanged() {
        reader?.let { (web, url) -> applyImages(web, url, open = true) }
        for (tab in store.tabs) {
            val web = tab.web ?: continue
            val url = web.url ?: tab.url ?: continue
            if (url.startsWith("http")) applyImages(web, url, open = true)
        }
    }

    /** History keeps the page's title; queued after the visit it belongs to. */
    private fun updateTitle(url: String, title: String) {
        if (title.isBlank() || title.startsWith("http")) return
        core.executor.serial {
            runCatching { core.call("history.updateTitle", JSONObject().put("url", url).put("title", title)) }
        }
    }

    private inner class Client(private val tab: Tab) : WebViewClient() {
        /** The main frame failed in the current load: the error page is not history. */
        private var failed = false
        /** The main frame's address and error status (400 and up); WebView reports it before onPageStarted. */
        private var httpError: Pair<String, Int>? = null

        override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
            if (!com.ctbrowser.core.Bench.ON) return intercept(view, request)
            com.ctbrowser.core.Bench.enter()
            val start = android.os.SystemClock.elapsedRealtimeNanos()
            val cpu = android.os.Debug.threadCpuTimeNanos()
            try {
                return intercept(view, request)
            } finally {
                com.ctbrowser.core.Bench.leave()
                val wall = android.os.SystemClock.elapsedRealtimeNanos() - start
                com.ctbrowser.core.Bench.interceptWall.add(wall)
                com.ctbrowser.core.Bench.interceptCpu.add(android.os.Debug.threadCpuTimeNanos() - cpu)
                com.ctbrowser.core.Bench.byCluster(wall)
            }
        }

        private fun intercept(view: WebView, request: WebResourceRequest): WebResourceResponse? {
            // A pop-up's first address never reaches shouldOverrideUrlLoading: it is checked here.
            if (request.isForMainFrame && popupAd(request.url.toString())) {
                view.post { onPopupClosed?.invoke(tab, true) }
                return WebResourceResponse("text/plain", "utf-8", 204, "No Content", emptyMap(), java.io.ByteArrayInputStream(ByteArray(0)))
            }
            return FastInterceptor.intercept(view, request)?.also { onBlocked?.invoke() }
        }

        /**
         * True when [url] in this fresh pop-up is an ad (docs/09 §3.7); the first true also ends
         * the checks, so the tab closes once. Any thread.
         */
        private fun popupAd(url: String, fresh: Boolean = true): Boolean {
            val from = tab.opener ?: return false
            if (fresh && tab.showedPage) return false
            if (!url.startsWith("http://", true) && !url.startsWith("https://", true)) return false
            if (!CtCore.checkPopup(url, from.url, from.runtimeId)) return false
            tab.opener = null
            return true
        }

        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            if (!request.isForMainFrame) return false
            val url = request.url.toString()
            val tried = tab.httpsTry
            // The https page sent the browser back to http: the site has no working https.
            if (tried != null && request.isRedirect && url.startsWith("http://") && sameHost(url, tried)) {
                httpsFailed(tab, view)
                return true
            }
            // A pop-up's first address, or a page a site opened moving on by itself to an ad:
            // the tab closes instead.
            if ((!tab.showedPage || !request.hasGesture()) && popupAd(url, fresh = false)) {
                onPopupClosed?.invoke(tab, true)
                return true
            }
            if (request.method.equals("GET", ignoreCase = true)) {
                // Links and redirects pass the filters as pages too; loading the cleaned address
                // again also drops the Referer of the page that linked here.
                val clean = throughFilters(url)
                if (clean == null) {
                    blocked(tab, url)
                    return true
                }
                if (clean != url || upgrade(url) != url) {
                    loadLater(tab, clean)
                    return true
                }
            }
            // Another user agent for this site: the navigation starts again with it (a request
            // already on its way keeps the old one). GET only; a form keeps the user agent it has.
            if (applySite(tab, view, url) && request.method.equals("GET", ignoreCase = true)) {
                loadLater(tab, url)
                return true
            }
            if (scripts.beforeNavigate(view, url, tab.incognito)) {
                // intent:, tel:, mailto:, market: go to the system (docs/07 §4.2).
                externalApp(tab, url, request.hasGesture())
                // A pop-up that only handed its address to an app would stay as an empty tab.
                if (tab.opener != null && !tab.showedPage) onPopupClosed?.invoke(tab, false)
                return true
            }
            return false
        }

        override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
            // Redirects of a pop-up's first load are only seen here, at their final address.
            if (popupAd(url)) {
                view.stopLoading()
                onPopupClosed?.invoke(tab, true)
                return
            }
            if (url.startsWith("http", ignoreCase = true)) tab.showedPage = true
            failed = false
            if (httpError?.first != url) httpError = null
            tab.httpWarning = null
            tab.blockedPage = null
            tab.httpsTry?.let { if (!sameHost(it, url)) tab.httpsTry = null }
            applySite(tab, view, url) // back, forward and redirects do not pass shouldOverrideUrlLoading
            offlineAccess(view, url)
            if (!FastInterceptor.pageStarted(view, url)) CtCore.resetTab(tab.runtimeId)
            tab.url = url
            tab.loading = true
            tab.progress = 0
            tab.blocked = 0
            tab.error = null
            tab.certHost = null
            tab.readerable = false
            store.pageChanged(tab)
        }

        override fun onPageCommitVisible(view: WebView, url: String) {
            if (com.ctbrowser.core.Bench.ON) com.ctbrowser.core.Bench.pageVisible(url, tab.id)
        }

        override fun onPageFinished(view: WebView, url: String) {
            if (com.ctbrowser.core.Bench.ON) com.ctbrowser.core.Bench.pageFinished(url, tab.id, (CtCore.tabStats(tab.runtimeId) ushr 32).toInt())
            if (url.startsWith("http")) Reader.check(activity, view) { ok ->
                if (tab.web === view && tab.url == url && tab.readerable != ok) {
                    tab.readerable = ok
                    store.pageChanged(tab)
                }
            }
            tab.loading = false
            tab.progress = 100
            tab.url = url
            tab.canGoBack = view.canGoBack()
            tab.canGoForward = view.canGoForward()
            if (tab.scrollY > 0) {
                val y = tab.scrollY
                tab.scrollY = 0
                view.postDelayed({ view.scrollTo(0, y) }, 100)
            }
            store.pageChanged(tab)
            store.changed()
            if (failed) return // WebView's own error page: no title, icon or history
            tab.httpsTry = null // the https page loaded
            val title = view.title ?: ""
            tab.title = title
            store.pageChanged(tab)
            if (!tab.incognito && url.startsWith("http")) {
                saveFavicon(view, url)
                updateTitle(url, title)
            }
            httpError?.takeIf { it.first == url }?.let { (_, status) -> statusPageIfEmpty(view, url, status) }
            httpError = null
        }

        override fun onReceivedHttpError(view: WebView, request: WebResourceRequest, response: WebResourceResponse) {
            if (request.isForMainFrame && response.statusCode >= 400) httpError = request.url.toString() to response.statusCode
        }

        /**
         * An error status whose page shows nothing gets the status page; a site's own error page,
         * with its menu and search, stays (docs/decisions/2026-12-05-halaman-status.md §2).
         */
        private fun statusPageIfEmpty(view: WebView, url: String, status: Int) {
            view.evaluateJavascript(EMPTY_PAGE_JS) { empty ->
                if (empty != "true" || tab.web !== view || tab.url != url || tab.loading || tab.error != null) return@evaluateJavascript
                tab.error = PageProblem.http(status)
                store.pageChanged(tab)
            }
        }

        /**
         * Every committed navigation, also same-page ones (pushState) that never reach
         * onPageStarted: one visit each, except reloads, restored tabs and error pages
         * (onReceivedError comes before the commit).
         */
        override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
            tab.canGoBack = view.canGoBack()
            tab.canGoForward = view.canGoForward()
            tab.url = url
            store.pageChanged(tab)
            val restoring = tab.restoring
            val typed = tab.typed
            tab.restoring = false
            tab.typed = false
            if (isReload || restoring || failed || tab.incognito || !url.startsWith("http")) return
            core.executor.serial {
                runCatching {
                    core.call("history.recordVisit", JSONObject().put("url", url).put("title", "")
                        .put("transition", if (typed) "Typed" else "Link").put("incognito", false))
                }
            }
        }

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (!request.isForMainFrame) return
            failed = true
            val tried = tab.httpsTry
            // Through Secure DNS every failure is a failed tunnel; a missing name is not a site without https.
            val missing = "TUNNEL_CONNECTION_FAILED" in error.description.toString() && nameMissing?.invoke(request.url.host ?: "") == true
            val offline = missing || error.errorCode == ERROR_HOST_LOOKUP || "INTERNET_DISCONNECTED" in error.description.toString()
            if (tried != null && request.url.scheme == "https" && sameHost(tried, request.url.toString()) && !offline) {
                return httpsFailed(tab, view)
            }
            tab.error = if (missing) "net::ERR_NAME_NOT_RESOLVED" else error.description?.toString() ?: t(R.string.unknown_error)
            tab.loading = false
            store.pageChanged(tab)
        }

        @SuppressLint("WebViewClientOnReceivedSslError")
        override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
            val host = Uri.parse(error.url).host ?: ""
            if (host in certBypass) return handler.proceed()
            handler.cancel()
            // The warning is for the page itself. Something a page on screen asks for (a tracker with
            // a wrong certificate) only fails; WebView does not say which of the two it is.
            if (!FastInterceptor.navigating(view)) return
            failed = true
            // A certificate that does not fit on an https try: the site does not really do https.
            tab.httpsTry?.let { if (sameHost(it, error.url)) return httpsFailed(tab, view) }
            tab.certHost = host
            tab.certReason = when (error.primaryError) {
                SslError.SSL_EXPIRED -> t(R.string.has_expired)
                SslError.SSL_IDMISMATCH -> t(R.string.belongs_to_a_different_site)
                SslError.SSL_UNTRUSTED -> t(R.string.is_not_from_a_trusted_authority)
                SslError.SSL_NOTYETVALID -> t(R.string.is_not_valid_yet)
                SslError.SSL_DATE_INVALID -> t(R.string.has_an_invalid_date)
                else -> t(R.string.could_not_be_verified)
            }
            tab.loading = false
            store.pageChanged(tab)
        }

        override fun onReceivedHttpAuthRequest(view: WebView, handler: android.webkit.HttpAuthHandler, host: String?, realm: String?) {
            proxyCredentials?.invoke(host, realm, tab.incognito)?.let { (user, pass) -> return handler.proceed(user, pass) }
            val ask = onHttpAuth ?: return handler.cancel()
            ask(tab, handler, host.orEmpty(), realm.orEmpty())
        }

        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            // The page's renderer died: drop the WebView, keep the tab (docs/09 §2.2).
            tab.error = PageProblem.CRASH
            if (tab.url != null) { tab.pending = tab.url; tab.restoring = true }
            store.host?.destroyWebView(tab)
            tab.web = null
            store.pageChanged(tab)
            return true
        }
    }

    private inner class Chrome(private val tab: Tab) : WebChromeClient() {
        override fun onProgressChanged(view: WebView, newProgress: Int) {
            tab.progress = newProgress
            store.pageChanged(tab)
        }

        override fun onReceivedTitle(view: WebView, title: String?) {
            if (title != null && !title.startsWith("http")) {
                tab.title = title
                store.pageChanged(tab)
            }
            // A same-page navigation's new title (single-page apps).
            if (title != null && !tab.loading && !tab.incognito) view.url?.let { if (it.startsWith("http")) updateTitle(it, title) }
        }

        override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message): Boolean {
            // Pop-ups without a tap stay blocked unless the site is allowed them (Site settings).
            if (!isUserGesture && SitePolicy.state(tab.url, SitePermission.Popups) != PermissionState.Allow) return false
            onCreateWindow?.invoke(tab, resultMsg)
            return true
        }

        override fun onCloseWindow(window: WebView) {
            store.close(tab.id)
        }

        override fun onShowCustomView(view: android.view.View, callback: CustomViewCallback) {
            onShowCustomView?.invoke(view, callback) ?: callback.onCustomViewHidden()
        }

        override fun onHideCustomView() {
            onHideCustomView?.invoke()
        }

        override fun onShowFileChooser(webView: WebView, filePathCallback: android.webkit.ValueCallback<Array<Uri>>, fileChooserParams: FileChooserParams): Boolean =
            onFileChooser?.invoke(filePathCallback, fileChooserParams) ?: false

        override fun onPermissionRequest(request: android.webkit.PermissionRequest) {
            onPermission?.invoke(tab, request) ?: request.deny()
        }

        override fun onPermissionRequestCanceled(request: android.webkit.PermissionRequest) {
            onPermissionCanceled?.invoke(request)
        }

        override fun onGeolocationPermissionsShowPrompt(origin: String, callback: android.webkit.GeolocationPermissions.Callback) {
            onGeolocation?.invoke(tab, origin, callback) ?: callback.invoke(origin, false, false)
        }
    }

    /**
     * The page's best icon for the new tab page: a large touch icon, else its icon link, else
     * /favicon.ico; fetched from the site itself, without cookies, at most weekly per registrable
     * domain (docs/06 §8.6). Not for incognito.
     */
    private fun saveFavicon(view: WebView, url: String) {
        val domain = DisplayUrl.of(url).domain
        if (!store.wantsFavicon(domain)) return
        view.evaluateJavascript(ICON_JS) { raw ->
            val href = raw?.trim('"')?.takeIf { it.startsWith("http") } ?: return@evaluateJavascript
            val f = store.faviconFile(domain) ?: return@evaluateJavascript // the active profile's, now
            core.executor.execute {
                runCatching {
                    val res = http.get(href, timeoutMs = 8000, maxBytes = 256 * 1024)
                    if (res.status == 200 && res.body.size >= 64) {
                        f.parentFile?.mkdirs()
                        f.writeBytes(res.body)
                    }
                }
            }
        }
    }

    /**
     * A WebView whose text selection bar also offers "Search" (docs/09 §11.3), and that tells pull
     * to refresh whether a drag started where the page cannot scroll up (docs/09 §2.5).
     */
    @SuppressLint("ViewConstructor")
    class CtWebView internal constructor(context: android.content.Context, private val onSearch: (WebView) -> Unit) : WebView(context) {
        private val decideWithin = context.resources.displayMetrics.density * 96
        private var touching = false
        private var downY = 0f
        private var lastY = 0f
        /** The drag has shown what it is: a pull from the top, or a scroll of the page. */
        private var decided = false
        private var pullFromTop = false

        /**
         * True while a drag scrolls the page, so pull to refresh keeps out. A page that scrolls
         * inside an element leaves the WebView at scrollY 0, so scrollY cannot tell; WebView's
         * overscroll at the top can: it comes only when nothing on the page took the drag (an
         * element scrolled back to its top mid-drag gives none). It counts only within the first
         * 96 dp, about twice the latest one measured; a drag that scrolled the document itself
         * never counts. False before a drag, so the refresh layout sees the finger go down.
         */
        val scrollsPage: Boolean get() = touching && !pullFromTop

        /** The page's whole height in px: shorter than the screen and the bar, the bar stays (§5.6). */
        val scrollRange: Int get() = computeVerticalScrollRange()

        override fun dispatchTouchEvent(e: android.view.MotionEvent): Boolean {
            when (e.actionMasked) {
                android.view.MotionEvent.ACTION_DOWN -> {
                    touching = true
                    decided = false
                    pullFromTop = false
                    downY = e.y
                    lastY = e.y
                }
                android.view.MotionEvent.ACTION_MOVE -> {
                    lastY = e.y
                    if (kotlin.math.abs(e.y - downY) > decideWithin) decided = true
                }
                android.view.MotionEvent.ACTION_POINTER_DOWN -> decided = true
                android.view.MotionEvent.ACTION_UP, android.view.MotionEvent.ACTION_CANCEL -> touching = false
            }
            return super.dispatchTouchEvent(e)
        }

        override fun onScrollChanged(l: Int, t: Int, oldl: Int, oldt: Int) {
            super.onScrollChanged(l, t, oldl, oldt)
            if (touching && t != oldt) decided = true
        }

        override fun onOverScrolled(scrollX: Int, scrollY: Int, clampedX: Boolean, clampedY: Boolean) {
            if (touching && !decided && clampedY && scrollY == 0 && lastY > downY) {
                pullFromTop = true
                decided = true
            }
            super.onOverScrolled(scrollX, scrollY, clampedX, clampedY)
        }

        override fun startActionMode(callback: android.view.ActionMode.Callback, type: Int): android.view.ActionMode? =
            super.startActionMode(SearchItem(callback), type)

        override fun startActionMode(callback: android.view.ActionMode.Callback): android.view.ActionMode? =
            super.startActionMode(SearchItem(callback))

        private inner class SearchItem(private val inner: android.view.ActionMode.Callback) : android.view.ActionMode.Callback2() {
            private fun add(menu: android.view.Menu): Boolean {
                if (menu.findItem(R.id.ct_search_selection) != null) return false
                menu.add(android.view.Menu.NONE, R.id.ct_search_selection, 3, t(R.string.search))
                    .setShowAsAction(android.view.MenuItem.SHOW_AS_ACTION_IF_ROOM)
                return true
            }

            override fun onCreateActionMode(mode: android.view.ActionMode, menu: android.view.Menu): Boolean =
                inner.onCreateActionMode(mode, menu).also { if (it) add(menu) }

            override fun onPrepareActionMode(mode: android.view.ActionMode, menu: android.view.Menu): Boolean =
                inner.onPrepareActionMode(mode, menu) or add(menu)

            override fun onActionItemClicked(mode: android.view.ActionMode, item: android.view.MenuItem): Boolean {
                if (item.itemId != R.id.ct_search_selection) return inner.onActionItemClicked(mode, item)
                onSearch(this@CtWebView)
                mode.finish()
                return true
            }

            override fun onDestroyActionMode(mode: android.view.ActionMode) = inner.onDestroyActionMode(mode)

            override fun onGetContentRect(mode: android.view.ActionMode, view: android.view.View, outRect: android.graphics.Rect) {
                if (inner is android.view.ActionMode.Callback2) inner.onGetContentRect(mode, view, outRect)
                else super.onGetContentRect(mode, view, outRect)
            }
        }
    }

    companion object {
        /**
         * True when the page has no text and nothing else to see or use, or when it is WebView's own
         * "Webpage not available" page, which replaces an empty error response (`chrome-error:`).
         */
        private const val EMPTY_PAGE_JS = """(function(){if(location.protocol==='chrome-error:')return true;
var b=document.body;if(!b)return true;if((b.innerText||'').trim())return false;
return !document.querySelector('img,video,audio,iframe,frame,canvas,svg,object,embed,picture,input,textarea,select,button');})()"""
        /** Names that only mean something on this network: never moved to https. */
        private val LOCAL_SUFFIXES = listOf(".local", ".localhost", ".internal", ".lan", ".home.arpa", ".test")

        /** Viewport tags lose `user-scalable=no` and their zoom limit, also ones added later. */
        private const val FORCE_ZOOM_JS = """(function(){
function fix(m){var c=m.getAttribute('content')||'',n=c.replace(/user-scalable\s*=\s*(no|0)/ig,'user-scalable=yes').replace(/maximum-scale\s*=\s*[0-9.]+/ig,'maximum-scale=10');if(n!==c)m.setAttribute('content',n);}
function all(){document.querySelectorAll('meta[name=viewport]').forEach(fix);}
new MutationObserver(all).observe(document,{childList:true,subtree:true,attributes:true,attributeFilter:['content']});
})();"""

        /** Pages that read the setting from script see it too. */
        /** `navigator.globalPrivacyControl` (§5.4). */
        private const val GPC_JS = """try{Object.defineProperty(Navigator.prototype,'globalPrivacyControl',{get:function(){return true;},configurable:true,enumerable:true});}catch(e){}"""
        private const val DO_NOT_TRACK_JS = """try{Object.defineProperty(Navigator.prototype,'doNotTrack',{get:function(){return '1';},configurable:true});}catch(e){}"""

        /** Selected text, also inside a text field. */
        private const val SELECTION_JS = """(function(){var e=document.activeElement;
if(e&&(e.tagName==='TEXTAREA'||e.tagName==='INPUT')){try{var a=e.selectionStart,b=e.selectionEnd;if(typeof a==='number'&&b>a)return e.value.substring(a,b);}catch(x){}}
return String(window.getSelection()||'');})()"""

        private const val ICON_JS = """(function(){
var best=null,size=-1;
document.querySelectorAll('link[rel~="icon"],link[rel="apple-touch-icon"],link[rel="apple-touch-icon-precomposed"]').forEach(function(e){
  if(!e.href||/\.svg(\?|#|$)/i.test(e.href)||/svg/.test(e.type||''))return;
  var n=parseInt(((e.sizes&&e.sizes.value)||'').split('x')[0])||(/apple/.test(e.rel)?180:16);
  if(n>size){size=n;best=e.href;}
});
return best||(location.origin+'/favicon.ico');})()"""

        init {
            if (BuildConfig.DEBUG) WebView.setWebContentsDebuggingEnabled(true)
        }
    }
}
