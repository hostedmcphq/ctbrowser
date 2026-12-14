package com.ctbrowser.core

/**
 * JNI into `libct_core.so` (ADR-25, docs/03 §10.2). Typed functions are the hot path and may run
 * on any thread; [call] is the JSON door to every other core function and never runs on the
 * UI thread ([Core] enforces that).
 */
object CtCore {
    init {
        System.loadLibrary("ct_core")
    }

    @JvmStatic external fun initCore(configJson: String): String

    @JvmStatic external fun call(method: String, argsJson: String): String

    /** Null to allow, "" to block with an empty body, or a `data:` URL to serve instead. */
    @JvmStatic external fun check(url: String, sourceUrl: String, isMainFrame: Boolean, accept: String?, tabId: Int): String?

    /**
     * A main-frame navigation through the filters (docs/09 §3.7): null to go ahead, "" when a rule
     * blocks the page itself, or the address without its tracking parameters (`removeparam`).
     */
    @JvmStatic external fun checkNavigation(url: String): String?

    /**
     * A page ([opener], tab [tabId]) opened [url] in a new tab (docs/09 §3.7): true for a pop-up
     * ad to close, named by a `$popup` rule or blocked as a page. Counts on the opener's shield.
     */
    @JvmStatic external fun checkPopup(url: String, opener: String, tabId: Int): Boolean

    @JvmStatic external fun hostScript(url: String): String?

    @JvmStatic external fun cosmeticJson(url: String): String?

    /** `blocked << 32 | trackers` for the tab since its last main-frame navigation. */
    @JvmStatic external fun tabStats(tabId: Int): Long

    @JvmStatic external fun resetTab(tabId: Int)

    @JvmStatic external fun displayUrl(url: String): String

    /** `InputKind` JSON (docs/09 §4.1): pure string rules, safe on the UI thread. */
    @JvmStatic external fun classifyInput(text: String): String

    @JvmStatic external fun isBookmarked(url: String): Boolean

    @JvmStatic external fun isSiteEnabled(url: String): Boolean

    /** The site setting for [url]: [permission] is the `SitePermission` ordinal; 0 default/ask, 1 allow, 2 block. */
    @JvmStatic external fun sitePermission(url: String, permission: Int): Int

    @JvmStatic external fun applyList(id: String, status: Int, body: ByteArray?, etag: String?, lastModified: String?): String

    @JvmStatic external fun applyInclude(id: String, url: String, body: ByteArray?): String
}
