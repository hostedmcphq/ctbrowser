package com.ctbrowser.browser

import android.content.Context
import android.telephony.TelephonyManager
import com.ctbrowser.core.Http
import org.json.JSONObject
import java.util.Locale

/**
 * Trending searches of the person's country in the empty omnibox
 * (docs/decisions/2026-12-07-trending.md). Only the two-letter country goes to ctbrowser.com; the
 * list is kept on the phone and asked for again at most every three hours.
 */
object Trending {
    const val MAX = 6
    private const val TTL_MS = 3 * 3_600_000L
    private const val PREFS = "ct_trending"

    /** The terms of `/api/trending`'s answer: trimmed, no empty, repeated or control-character ones. */
    fun parse(json: String, max: Int = MAX): List<String> {
        val terms = runCatching { JSONObject(json).getJSONArray("terms") }.getOrNull() ?: return emptyList()
        val out = LinkedHashSet<String>()
        for (i in 0 until terms.length()) {
            val term = (terms.opt(i) as? String)?.trim() ?: continue
            if (term.isEmpty() || term.length > 100 || term.any { it.isISOControl() }) continue
            out += term
            if (out.size >= max) break
        }
        return out.toList()
    }

    /**
     * A list asked for in [cachedGeo] at [fetchedAt] needs asking again for [geo] at [now]; an
     * [empty] one always does (the server had nothing that moment).
     */
    fun stale(fetchedAt: Long, now: Long, cachedGeo: String, geo: String, empty: Boolean = false): Boolean =
        empty || cachedGeo != geo || fetchedAt <= 0 || now - fetchedAt > TTL_MS

    /** The country: the mobile network's (where the phone is), the SIM's, then the region; "" lets the server use the IP's. */
    fun country(network: String?, sim: String?, region: String?): String =
        listOf(network, sim, region).firstOrNull { it != null && it.length == 2 && it.all(Char::isLetter) }?.uppercase() ?: ""

    fun country(context: Context): String {
        val tm = context.getSystemService(Context.TELEPHONY_SERVICE) as? TelephonyManager
        return country(tm?.networkCountryIso, tm?.simCountryIso, Locale.getDefault().country)
    }

    /** The kept list for [geo], whether or not it is stale. */
    fun cached(context: Context, geo: String): List<String> {
        val p = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        if (p.getString("geo", "") != geo) return emptyList()
        return parse(p.getString("json", "") ?: "")
    }

    fun needsFetch(context: Context, geo: String, now: Long = System.currentTimeMillis()): Boolean {
        val p = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        return stale(p.getLong("at", 0), now, p.getString("geo", "") ?: "", geo, empty = cached(context, geo).isEmpty())
    }

    /** Asks ctbrowser.com (blocking: call off the main thread); keeps the answer, or the old list on failure. */
    fun fetch(context: Context, http: Http, geo: String): List<String> {
        val res = runCatching {
            http.get("https://ctbrowser.com/api/trending" + (if (geo.isEmpty()) "" else "?geo=$geo"), timeoutMs = 4000, maxBytes = 16 * 1024)
        }.getOrNull()
        if (res == null || res.status != 200) return cached(context, geo)
        val json = String(res.body)
        val terms = parse(json)
        // An empty answer is not kept: the next time the field opens asks again.
        if (terms.isEmpty()) return cached(context, geo)
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putString("geo", geo).putString("json", json).putLong("at", System.currentTimeMillis()).apply()
        return terms
    }
}
