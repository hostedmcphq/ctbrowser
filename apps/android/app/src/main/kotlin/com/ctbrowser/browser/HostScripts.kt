package com.ctbrowser.browser

import android.annotation.SuppressLint
import android.net.Uri
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.Core
import org.json.JSONArray
import org.json.JSONObject
import java.util.WeakHashMap

/**
 * Cosmetic filtering (docs/06 §8.3): per-host scripts added on the main thread right before each
 * main-frame navigation, a fallback for documents reached by a server redirect, and the generic
 * script that sends class and id names to `ctGeneric`.
 *
 * A script added during a navigation does not reach that navigation's document, so a redirect to
 * a new origin (www.tribunnews.com → m.tribunnews.com) would arrive bare. The fallback script for
 * every origin, kept after all host scripts, asks [NativeCosmetic] for the payload when no host
 * script ran.
 */
class HostScripts(private val core: Core, private val genericSource: String) {
    /** Origins already prepared per WebView, with the host script added there. */
    private val added = WeakHashMap<WebView, MutableMap<String, List<ScriptHandler>>>()

    /**
     * My scripts per normal tab's WebView, for every origin: each checks the address itself, and
     * one added during a navigation to a new origin would miss that origin's first document.
     */
    private val users = WeakHashMap<WebView, List<ScriptHandler>>()

    /** The fallback script per WebView, re-added after each host script so it runs last. */
    private val fallbacks = WeakHashMap<WebView, ScriptHandler>()

    // Lazy: the question loads WebView, which must not happen before the first frame (09 §8.1).
    private val supported by lazy { WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT) }

    /** Called once per new WebView: the generic script and its message channel. */
    @SuppressLint("RequiresFeature")
    fun attach(view: WebView) {
        if (!supported || !WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return
        WebViewCompat.addWebMessageListener(view, "ctGeneric", setOf("*")) { _, message, _, isMainFrame, reply ->
            if (!isMainFrame) return@addWebMessageListener
            val req = runCatching { JSONObject(message.data ?: return@addWebMessageListener) }.getOrNull()
                ?: return@addWebMessageListener
            val href = req.optString("href").take(2048)
            val args = JSONObject()
                .put("url", href)
                .put("classes", names(req.optJSONArray("classes")))
                .put("ids", names(req.optJSONArray("ids")))
            core.executor.run({ core.call("adblock.hiddenSelectors", args) as? String }) { r ->
                r.getOrNull()?.takeIf { it.isNotEmpty() }?.let { reply.postMessage(it) }
            }
        }
        WebViewCompat.addDocumentStartJavaScript(view, genericSource, setOf("*"))
    }

    /**
     * Prepares a main-frame navigation to [url]. Returns true when the URL is not for the
     * WebView (other schemes go to the system, docs/07 §4.2).
     */
    fun beforeNavigate(view: WebView, url: String, incognito: Boolean): Boolean {
        val uri = Uri.parse(url)
        val scheme = uri.scheme?.lowercase() ?: return false
        if (scheme !in webSchemes) return true
        if (scheme == "http" || scheme == "https") prepare(view, uri, url, incognito)
        return false
    }

    /**
     * A new engine, a changed switch or My filters: host scripts are rebuilt on the next
     * navigation. My scripts stay; they change only through [userScriptsChanged].
     */
    fun reset() {
        added.values.forEach { origins -> origins.values.forEach { list -> list.forEach { it.remove() } } }
        added.keys.forEach { it.removeJavascriptInterface("__ctNative") }
        added.clear()
        fallbacks.values.forEach { it.remove() }
        fallbacks.clear()
    }

    /**
     * My scripts changed: every normal tab gets the new set now, not during its next navigation,
     * whose document a script added then would miss.
     */
    @SuppressLint("RequiresFeature")
    fun userScriptsChanged() {
        if (!supported) return
        val sources = userScripts()
        for (view in users.keys.toList()) {
            users[view]?.forEach { it.remove() }
            users[view] = sources.map { WebViewCompat.addDocumentStartJavaScript(view, it, setOf("*")) }
        }
    }

    @SuppressLint("RequiresFeature", "JavascriptInterface")
    private fun prepare(view: WebView, uri: Uri, url: String, incognito: Boolean) {
        val host = uri.host ?: return
        if (!supported) return
        val port = if (uri.port != -1) ":${uri.port}" else ""
        val origin = "${uri.scheme}://$host$port"
        val origins = added.getOrPut(view) {
            view.addJavascriptInterface(NativeCosmetic, "__ctNative")
            mutableMapOf()
        }
        // User scripts never run in incognito tabs (docs/superpowers/specs/2026-12-19-five-features-design.md §5).
        if (!incognito && view !in users) users[view] = userScripts().map { WebViewCompat.addDocumentStartJavaScript(view, it, setOf("*")) }
        if (origin in origins) return
        val source = CtCore.hostScript(url)
        val other = (if (uri.scheme == "https") "http" else "https") + "://$host$port"
        val rules = setOf(origin, other)
        origins[origin] = listOfNotNull(source).map { WebViewCompat.addDocumentStartJavaScript(view, it, rules) }
        if (source != null || view !in fallbacks) {
            fallbacks.remove(view)?.remove()
            fallbacks[view] = WebViewCompat.addDocumentStartJavaScript(view, fallback, setOf("*"))
        }
    }

    /** [FALLBACK] with the core's procedural runner, built once after the core started. */
    private val fallback by lazy {
        val runner = runCatching { Core.unwrap(CtCore.call("adblock.proceduralRunner", "{}")) as? String }.getOrNull()
        FALLBACK.replace("__CT_RUNNER__", runner ?: "function(){}")
    }

    /** One guarded source per switched-on user script; the core keeps them in memory. */
    private fun userScripts(): List<String> {
        val list = runCatching {
            Core.unwrap(CtCore.call("scripts.allEnabled", "{}")) as? JSONArray
        }.getOrNull() ?: return emptyList()
        return (0 until list.length()).map { list.getString(it) }
    }

    /** Synchronous, read-only lookup for the fallback script (docs/07 §4.1). */
    object NativeCosmetic {
        @JavascriptInterface
        fun cosmetic(url: String): String? = if (url.length > 2048) null else CtCore.cosmeticJson(url)
    }

    private companion object {
        val webSchemes = setOf("http", "https", "about", "data", "blob", "javascript")

        /** At most 500 names of at most 256 characters (docs/07 §4.1). */
        fun names(a: JSONArray?): JSONArray {
            val out = JSONArray()
            if (a == null) return out
            for (i in 0 until minOf(a.length(), 500)) {
                val s = a.optString(i)
                if (s.isNotEmpty() && s.length <= 256) out.put(s)
            }
            return out
        }

        const val FALLBACK = "(function(){" +
            "if(window.top!==window||window.__ctHost||!window.__ctNative)return;window.__ctHost=1;" +
            "var p;try{p=JSON.parse(window.__ctNative.cosmetic(location.href)||'null')}catch(e){return}" +
            "if(!p)return;if(p.generichide)window.__ctGenericHide=true;" +
            "if(p.css){var s=document.createElement('style');s.textContent=p.css;" +
            "(document.head||document.documentElement).appendChild(s)}" +
            "if(p.procedural&&p.procedural.length)(__CT_RUNNER__)(p.procedural);" +
            // Scriptlets need eval here; a page whose CSP forbids it keeps the CSS only.
            "if(p.script){try{(0,eval)('(function(){\\nconst scriptletGlobals = {};\\n'+p.script+'\\n})();')}catch(e){}}" +
            "})();"
    }
}
