package com.ctbrowser.settings

import android.webkit.CookieManager
import android.webkit.WebStorage
import android.webkit.WebView
import com.ctbrowser.browser.BrowserActivity
import org.json.JSONObject
import java.io.File

/**
 * Clear data on exit (docs/decisions/2026-12-07-setelan-via.md §5.3): Exit in the menu clears at
 * once, and every cold start clears before tabs come back and before any page loads.
 */
object ClearOnExit {
    /** The kinds, in the core's order (`CLEAR_ON_EXIT_TYPES`). */
    val ALL = listOf("tabs", "history", "cookies", "cache")

    /** `clear_on_exit_types` as a set; unknown kinds are dropped. */
    fun types(csv: String): Set<String> = csv.split(',').map { it.trim() }.filter { it in ALL }.toSet()

    /** [csv] with [kind] added or taken out, in the core's order. */
    fun with(csv: String, kind: String, on: Boolean): String {
        val now = types(csv).let { if (on) it + kind else it - kind }
        return ALL.filter { it in now }.joinToString(",")
    }

    /**
     * Clears [types] as Clear browsing data does with "All time"; "tabs" also empties the closed
     * list and the saved session. [done] runs on the main thread when all of it is gone.
     */
    fun clear(browser: BrowserActivity, types: Set<String>, done: () -> Unit) {
        val g = browser.graph
        if ("tabs" in types) g.tabs.forgetAll()
        g.core.executor.run({
            if ("history" in types) {
                g.core.call("history.clearHistory", JSONObject().put("range", "All"))
                File(g.tabs.iconDir.path).deleteRecursively()
            }
            if ("tabs" in types) g.core.call("settings.saveSession", JSONObject().put("session", JSONObject()))
        }) {
            if ("cache" in types) WebView(browser).apply { clearCache(true); destroy() }
            if ("cookies" in types) {
                WebStorage.getInstance().deleteAllData()
                CookieManager.getInstance().removeAllCookies { CookieManager.getInstance().flush(); done() }
            } else {
                done()
            }
        }
    }
}
