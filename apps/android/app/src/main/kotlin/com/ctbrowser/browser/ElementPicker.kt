package com.ctbrowser.browser

import android.graphics.Typeface
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.webkit.WebView
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.adblock.MyFilterRules
import com.ctbrowser.adblock.addMyFilter
import com.ctbrowser.core.Format
import com.ctbrowser.tabs.Tab
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import org.json.JSONObject
import java.util.UUID

/**
 * "Block element" (docs/decisions/2026-12-07-setelan-via.md §5.1): `assets/js/picker.js` in the
 * page and a panel at the bottom with the selector, its matches, Larger, Smaller, Cancel and
 * Block. WebView has no separate script world, so the picker runs in the page's; the panel takes
 * only messages that carry this session's token and come from the main frame.
 */
class ElementPicker(private val activity: BrowserActivity) {
    private class Session(val tab: Tab, val web: WebView, val page: String, val token: String, val panel: View) {
        var selector: String? = null
    }

    private var session: Session? = null
    private val source by lazy { activity.assets.open("js/picker.js").bufferedReader().use { it.readText() } }
    private val p get() = activity.palette

    val active get() = session != null

    fun start(tab: Tab) {
        val web = tab.web ?: return
        val page = tab.url?.takeIf { it.startsWith("http") } ?: return
        stop()
        val token = UUID.randomUUID().toString()
        web.evaluateJavascript("($source)(function(m){ctPicker.postMessage(JSON.stringify(m))},${JSONObject.quote(token)});", null)
        val panel = panel()
        activity.overlay(panel, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM))
        session = Session(tab, web, page, token, panel)
        render()
    }

    /** A `ctPicker` message from [web]; anything but this session's main frame is dropped. */
    fun onMessage(web: WebView, data: String, mainFrame: Boolean) {
        val s = session ?: return
        if (web !== s.web || !mainFrame) return
        val m = runCatching { JSONObject(data) }.getOrNull() ?: return
        if (m.optString("token") != s.token) return
        s.selector = m.optString("selector").takeIf { it.isNotBlank() }
        render(m.optInt("count"))
    }

    /** Back closes the panel without saving. */
    fun back(): Boolean {
        if (session == null) return false
        stop()
        return true
    }

    fun stop() {
        val s = session ?: return
        session = null
        s.web.evaluateJavascript("window.__ctPicker&&window.__ctPicker.stop()", null)
        activity.removeOverlay(s.panel)
    }

    private fun block() {
        val s = session ?: return
        val rule = s.selector?.let { MyFilterRules.element(s.page, it) }
        if (rule == null || s.tab.url != s.page) return stop()
        session = null
        s.web.evaluateJavascript("window.__ctPicker&&window.__ctPicker.hide()", null)
        activity.removeOverlay(s.panel)
        addMyFilter(activity, rule, t(R.string.element_blocked)) {
            s.web.evaluateJavascript("window.__ctPicker&&window.__ctPicker.undo()", null)
        }
    }

    private lateinit var selectorView: TextView
    private lateinit var countView: TextView
    private lateinit var picked: List<View>

    private fun panel(): View {
        val a = activity
        selectorView = text(a, "", 14f, p.ink).apply {
            maxLines = 2
            ellipsize = TextUtils.TruncateAt.END
            tag = "picker_selector"
        }
        countView = text(a, "", 13f, p.inkMuted)
        val smaller = textButton(a, p, t(R.string.smaller), p.ink) { js("smaller") }
        val larger = textButton(a, p, t(R.string.larger), p.ink) { js("larger") }
        val block = primaryButton(a, p, t(R.string.block)) { block() }.apply { tag = "picker_block" }
        picked = listOf(smaller, larger, block)
        return LinearLayout(a).apply {
            orientation = LinearLayout.VERTICAL
            isClickable = true
            background = rounded(p.paper, a.dpf(20f))
            elevation = a.dpf(8f)
            setPadding(a.dp(20), a.dp(16), a.dp(16), a.dp(12))
            addView(selectorView)
            addView(countView.apply { setPadding(0, a.dp(4), 0, a.dp(8)) })
            addView(LinearLayout(a).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(smaller)
                addView(larger, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = a.dp(16) })
                addView(View(a), LinearLayout.LayoutParams(0, 1, 1f))
                addView(textButton(a, p, t(R.string.cancel)) { stop() })
                addView(block, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = a.dp(12) })
            })
        }
    }

    private fun render(count: Int = 0) {
        val s = session ?: return
        val sel = s.selector
        selectorView.typeface = if (sel == null) Typeface.DEFAULT else Typeface.MONOSPACE
        selectorView.text = sel ?: t(R.string.tap_the_part_to_block)
        countView.text = if (sel == null) "" else t(R.string.matches_x, Format.digits(count))
        countView.visibility = if (sel == null) View.GONE else View.VISIBLE
        for (v in picked) {
            v.isEnabled = sel != null
            v.alpha = if (sel != null) 1f else 0.38f
        }
    }

    private fun js(call: String) {
        session?.web?.evaluateJavascript("window.__ctPicker&&window.__ctPicker.$call()", null)
    }
}
