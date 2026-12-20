package com.ctbrowser.core

import org.json.JSONObject
import com.ctbrowser.R
import com.ctbrowser.ui.t

/** Domain-first parts of a URL (DESIGN.md §2): `sub` and `rest` muted, `domain` bold. */
data class DisplayUrl(val sub: String, val domain: String, val rest: String, val secure: Boolean) {
    companion object {
        /** Typed JNI, safe on the UI thread (docs/03 §10.2). */
        fun of(url: String): DisplayUrl = runCatching {
            val j = JSONObject(CtCore.displayUrl(url))
            DisplayUrl(j.optString("sub"), j.optString("domain"), j.optString("rest"), j.optBoolean("secure"))
        }.getOrElse { DisplayUrl("", url, "", false) }
    }
}

/** Engine state from `EngineStatus` JSON (docs/03 §6.2). */
data class EngineStatus(val kind: String, val rules: Int, val lists: Int, val builtAtMs: Long, val message: String?) {
    val ready get() = kind == "Ready"

    val title get() = when (kind) {
        "Ready" -> t(R.string.ad_blocking_is_on)
        "Starter" -> t(R.string.basic_blocking_until_the_lists_download)
        "Loading" -> t(R.string.loading_ad_blocking)
        "Failed" -> t(R.string.ad_blocking_could_not_start)
        else -> t(R.string.ad_blocking_is_starting)
    }

    val detail get() = when (kind) {
        "Ready" -> t(R.string.x_rules_from_x_lists_updated, Format.digits(rules), lists, Format.ago(builtAtMs))
        "Starter" -> t(R.string.x_built_in_rules_for_the, rules)
        "Failed" -> message ?: ""
        else -> ""
    }

    companion object {
        val EMPTY = EngineStatus("Empty", 0, 0, 0, null)

        fun of(v: Any?): EngineStatus = when (v) {
            is JSONObject -> {
                val kind = v.keys().asSequence().firstOrNull() ?: "Empty"
                val body = v.optJSONObject(kind)
                EngineStatus(kind, body?.optInt("rules") ?: 0, body?.optInt("lists") ?: 0, body?.optLong("built_at_ms") ?: 0, body?.optString("message"))
            }
            is String -> EngineStatus(v, 0, 0, 0, null)
            else -> EMPTY
        }
    }
}

object Format {
    /** 352536 → 352,536 (locale grouping). */
    fun digits(n: Number): String = java.text.NumberFormat.getIntegerInstance().format(n)

    fun ago(ms: Long): String {
        val d = System.currentTimeMillis() - ms
        val min = d / 60_000
        return when {
            min < 1 -> t(R.string.just_now)
            min < 60 -> t(R.string.x_min_ago, min)
            min < 1440 -> t(R.string.x_h_ago, min / 60)
            min < 2880 -> t(R.string.yesterday_lower)
            else -> t(R.string.x_days_ago, min / 1440)
        }
    }
}

/** [link] as it is copied or shared: without `utm_…`, `fbclid` and the like. String rules only, safe on the UI thread. */
fun cleanLink(link: String): String =
    runCatching { Core.unwrap(CtCore.call("omnibox.cleanLink", JSONObject().put("link", link).toString())) as String }.getOrDefault(link)
