package com.ctbrowser.adblock

import android.graphics.Typeface
import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.EditText
import android.widget.LinearLayout
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.primaryButton
import com.ctbrowser.browser.textButton
import com.ctbrowser.core.CoreException
import com.ctbrowser.core.Format
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import org.json.JSONObject

/**
 * Rules the browser writes into My filters (docs/decisions/2026-12-07-setelan-via.md §5.1, §6):
 * a domain from a long press, a link, an element from the picker.
 */
object MyFilterRules {
    /** `||host^`: requests to the host and its subdomains, and pages there. */
    fun domain(host: String): String = "||${host.lowercase().removePrefix("www.")}^"

    /**
     * The exact address as a page or a frame: adblock applies a plain `|url|` only to what a page
     * loads, not to the page itself. Null for an address a rule cannot hold (`$` starts the
     * options, `|` ends the pattern).
     */
    fun link(url: String): String? {
        if (!url.startsWith("http://") && !url.startsWith("https://")) return null
        if ('$' in url || '|' in url) return null
        return "|$url|\$document,subdocument"
    }

    /** `host##selector` for the page's host without `www.`; null outside web pages. */
    fun element(pageUrl: String, selector: String): String? {
        val host = host(pageUrl)?.removePrefix("www.") ?: return null
        val s = selector.trim().takeIf { it.isNotEmpty() && '\n' !in it } ?: return null
        return "$host##$s"
    }

    /** "Block domain" is offered for another site only, never the page's own. */
    fun offersDomain(pageSite: String, targetSite: String): Boolean = targetSite.isNotEmpty() && targetSite != pageSite

    /** The host of an http(s) address, lower case; null for anything else. */
    fun host(url: String): String? = runCatching {
        val u = java.net.URI(url)
        u.host?.lowercase()?.takeIf { u.scheme == "http" || u.scheme == "https" }
    }.getOrNull()
}

/**
 * Adds [rule] to My filters off the main thread, then shows [message] with Undo, which takes
 * exactly that line out again (§5.1).
 */
fun addMyFilter(browser: BrowserActivity, rule: String, message: String, afterUndo: (() -> Unit)? = null) {
    val core = browser.graph.core
    core.executor.run({ core.call("adblock.addMyFilter", JSONObject().put("rule", rule)) }) { r ->
        if (r.isFailure) return@run
        browser.myFiltersChanged()
        browser.snack(message, t(R.string.undo)) {
            core.executor.run({ core.call("adblock.removeMyFilter", JSONObject().put("rule", rule)) }) {
                browser.myFiltersChanged()
                afterUndo?.invoke()
            }
        }
    }
}

/** Settings → Ad blocking → My filters: the user's own rules as text (§5.1). */
class MyFiltersScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.my_filters), { browser.navigator.pop() }) {
    private val core = browser.graph.core
    private var saved: String? = null
    private val count = text(activity, "", 13f, p.inkMuted)
    private val problems = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
    private val editor = EditText(activity).apply {
        typeface = Typeface.MONOSPACE
        style(14f, p.ink)
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        gravity = Gravity.TOP or Gravity.START
        minLines = 10
        setHorizontallyScrolling(false)
        background = rounded(p.field, activity.dpf(12f))
        setPadding(activity.dp(12), activity.dp(12), activity.dp(12), activity.dp(12))
        hint = "||ads.example^\nnews.example##.promo"
        setHintTextColor(p.inkMuted)
        contentDescription = t(R.string.my_filters)
        tag = "my_filters_text"
    }

    init {
        note(t(R.string.my_filters_note))
        body.addView(editor, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
            marginStart = activity.dp(16); marginEnd = activity.dp(16)
        })
        body.addView(LinearLayout(activity).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(activity.dp(16), activity.dp(8), activity.dp(16), 0)
            addView(count, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(primaryButton(activity, p, t(R.string.save)) { save(close = false) }.apply { tag = "my_filters_save" })
        })
        body.addView(problems.apply { setPadding(activity.dp(16), activity.dp(8), activity.dp(16), 0) })
        body.addView(textButton(activity, p, t(R.string.how_to_write_rules)) {
            browser.navigator.pop()
            browser.openInNewTab(SYNTAX)
        }.apply { gravity = Gravity.START or Gravity.CENTER_VERTICAL; setPadding(activity.dp(16), 0, activity.dp(16), 0) })
        core.executor.run({ core.call("adblock.myFilters") as JSONObject }) { r ->
            val mine = r.getOrNull() ?: return@run
            val text = mine.optString("text")
            saved = text
            editor.setText(text)
            count.text = t(R.string.rules_x, Format.digits(mine.optInt("rules")))
        }
    }

    /** Leaving keeps what was typed: nothing is lost to a Back press. */
    override fun onClosed() {
        if (saved != null && editor.text.toString() != saved) save(close = true)
    }

    private fun save(close: Boolean) {
        val text = editor.text.toString()
        core.executor.run({ core.call("adblock.setMyFilters", JSONObject().put("text", text)) as JSONObject }) { r ->
            val e = r.exceptionOrNull()
            if (e is CoreException && e.kind == "InvalidInput") {
                browser.snack(t(R.string.my_filters_too_long, Format.digits(10_000)))
                return@run
            }
            val result = r.getOrNull() ?: return@run
            saved = text
            browser.myFiltersChanged()
            if (close) return@run
            count.text = t(R.string.rules_x, Format.digits(result.optInt("rules")))
            problems.removeAllViews()
            val invalid = result.optJSONArray("invalid")
            for (i in 0 until (invalid?.length() ?: 0)) {
                val line = invalid!!.getJSONObject(i)
                problems.addView(text(activity, t(R.string.line_x_not_a_rule, Format.digits(line.optInt("line")), line.optString("text")), 13f, p.alert).apply {
                    setPadding(0, activity.dp(4), 0, activity.dp(4))
                })
            }
            browser.snack(t(R.string.saved))
        }
    }

    companion object {
        /** uBlock Origin's own page on rule syntax; AdGuard's rules follow the same base. */
        const val SYNTAX = "https://github.com/gorhill/uBlock/wiki/Static-filter-syntax"
    }
}
