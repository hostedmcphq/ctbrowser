package com.ctbrowser.browser

import android.content.ClipData
import android.content.ClipboardManager
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Build
import android.text.Editable
import android.text.InputType
import android.text.SpannableString
import android.text.Spanned
import android.text.TextUtils
import android.text.TextWatcher
import android.text.style.BackgroundColorSpan
import android.text.style.ForegroundColorSpan
import android.text.style.StyleSpan
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.ctbrowser.R
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.core.Http
import com.ctbrowser.ui.PopupMenu
import com.ctbrowser.ui.Screen
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import java.util.Locale
import kotlin.concurrent.thread

/**
 * Colours for view source (docs/decisions/2026-12-05-laporan-privasi.md §5.4): tags, attribute
 * names, quoted values and comments, per line. One pass over the whole source, since a comment,
 * a tag or a string can run over lines; `<script>` and `<style>` bodies are left plain.
 */
object SourceHighlighter {
    enum class Kind { TAG, ATTR, STRING, COMMENT }

    data class Span(val start: Int, val end: Int, val kind: Kind)

    /** Spans per line of [source] (lines split at `\n`), offsets within the line. */
    fun lines(source: String): List<List<Span>> {
        val kinds = kinds(source)
        val out = ArrayList<List<Span>>()
        var lineStart = 0
        while (true) {
            val nl = source.indexOf('\n', lineStart)
            val end = if (nl < 0) source.length else nl
            val spans = ArrayList<Span>(0)
            var i = lineStart
            while (i < end) {
                val k = kinds[i]
                if (k == NONE) { i++; continue }
                var j = i + 1
                while (j < end && kinds[j] == k) j++
                spans += Span(i - lineStart, j - lineStart, Kind.entries[k - 1])
                i = j
            }
            out += spans
            if (nl < 0) break
            lineStart = nl + 1
        }
        return out
    }

    private const val NONE: Byte = 0

    private fun kinds(s: String): ByteArray {
        val n = s.length
        val k = ByteArray(n)
        fun fill(from: Int, to: Int, kind: Kind) = java.util.Arrays.fill(k, from, minOf(to, n), (kind.ordinal + 1).toByte())
        fun through(c: Char, from: Int) = s.indexOf(c, from).let { if (it < 0) n else it + 1 }
        var i = 0
        while (i < n) {
            if (s[i] != '<') { i++; continue }
            if (s.startsWith("<!--", i)) {
                val e = s.indexOf("-->", i + 4).let { if (it < 0) n else it + 3 }
                fill(i, e, Kind.COMMENT)
                i = e
                continue
            }
            val next = if (i + 1 < n) s[i + 1] else ' '
            if (next == '!' || next == '?' || (next == '/' && i + 2 < n && s[i + 2].isLetter())) {
                val e = through('>', i)
                fill(i, e, Kind.TAG)
                i = e
                continue
            }
            if (!next.isLetter()) { i++; continue }
            // An opening tag: its name, then attributes up to '>' or '/>'.
            var j = i + 1
            while (j < n && !s[j].isWhitespace() && s[j] != '>' && s[j] != '/') j++
            val name = s.substring(i + 1, j).lowercase(Locale.ROOT)
            fill(i, j, Kind.TAG)
            var selfClosing = false
            var value = false
            while (j < n) {
                val c = s[j]
                when {
                    c == '>' -> { fill(j, j + 1, Kind.TAG); j++; break }
                    c == '/' && j + 1 < n && s[j + 1] == '>' -> { fill(j, j + 2, Kind.TAG); j += 2; selfClosing = true; break }
                    c.isWhitespace() -> j++
                    c == '=' -> { value = true; j++ }
                    c == '"' || c == '\'' -> {
                        val e = through(c, j + 1)
                        fill(j, e, Kind.STRING)
                        j = e
                        value = false
                    }
                    value -> {
                        var e = j
                        while (e < n && !s[e].isWhitespace() && s[e] != '>') e++
                        fill(j, e, Kind.STRING)
                        j = e
                        value = false
                    }
                    else -> {
                        var e = j + 1
                        while (e < n && !s[e].isWhitespace() && s[e] != '=' && s[e] != '>' && !(s[e] == '/' && e + 1 < n && s[e + 1] == '>')) e++
                        fill(j, e, Kind.ATTR)
                        j = e
                    }
                }
            }
            i = j
            if (!selfClosing && (name == "script" || name == "style")) {
                val close = s.indexOf("</$name", i, ignoreCase = true)
                i = if (close < 0) n else close
            }
        }
        return k
    }
}

/**
 * View page source (§5.4): the page fetched again with the tab's cookies, User-Agent and
 * language, through the app's Secure DNS path; numbered monospace lines with colours, wrapped by
 * default, a search with count and steps, and Copy all.
 */
class ViewSourceScreen(
    private val browser: BrowserActivity,
    private val url: String,
    private val incognito: Boolean,
    private val userAgent: String,
) : Screen {
    private val p = browser.palette
    private var closed = false
    private var source = ""
    private var lower = ""
    private var lineStarts = IntArray(1)
    private var spans: List<List<SourceHighlighter.Span>> = emptyList()
    private var rowLine = IntArray(0)
    private var rowFrom = IntArray(0)
    private var rowTo = IntArray(0)
    private var matches = IntArray(0)
    private var current = -1
    private var query = ""
    private var wrap = true

    private val textSp = 12f
    private val mono = Paint().apply {
        typeface = Typeface.MONOSPACE
        textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, textSp, browser.resources.displayMetrics)
    }
    private var gutterPx = 0

    private val title = text(browser, DisplayUrl.of(url).domain, 20f, p.ink, bold = true).apply {
        setSingleLine()
        ellipsize = TextUtils.TruncateAt.END
    }
    private val findField = EditText(browser).apply {
        tag = "source-find"
        setSingleLine()
        background = null
        setPadding(0, 0, 0, 0)
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        hint = t(R.string.find_in_page)
        style(16f, p.ink)
        setHintTextColor(p.inkMuted)
    }
    private val findCount = text(browser, "", 14f, p.inkMuted).apply { tag = "source-count" }
    private val bar = LinearLayout(browser).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        addView(iconButton(browser, p, R.drawable.ic_arrow_back, t(R.string.back)) { browser.navigator.pop() })
        addView(title, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = browser.dp(4) })
        addView(iconButton(browser, p, R.drawable.ic_search, t(R.string.find_in_page)) { openFind() })
        addView(iconButton(browser, p, R.drawable.ic_more_vert, t(R.string.menu)) { v -> menu(v) })
    }
    private val findBar = LinearLayout(browser).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        visibility = View.GONE
        setPadding(browser.dp(8), 0, browser.dp(2), 0)
        addView(LinearLayout(browser).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = rounded(p.editField, browser.dpf(20f), browser.dp(2), p.accent)
            setPadding(browser.dp(14), 0, browser.dp(12), 0)
            addView(findField, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f))
            addView(findCount, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = browser.dp(8) })
        }, LinearLayout.LayoutParams(0, browser.dp(40), 1f))
        addView(iconButton(browser, p, R.drawable.ic_keyboard_arrow_up, t(R.string.previous_match)) { step(-1) }, LinearLayout.LayoutParams(browser.dp(44), browser.dp(48)))
        addView(iconButton(browser, p, R.drawable.ic_keyboard_arrow_down, t(R.string.next_match)) { step(1) }, LinearLayout.LayoutParams(browser.dp(44), browser.dp(48)))
        addView(iconButton(browser, p, R.drawable.ic_close, t(R.string.close_find_in_page)) { closeFind() }, LinearLayout.LayoutParams(browser.dp(44), browser.dp(48)))
    }
    private val note = text(browser, t(R.string.this_is_what_the_site_sends), 13f, p.inkMuted).apply {
        setPadding(browser.dp(16), 0, browser.dp(16), browser.dp(8))
        setLineSpacing(0f, 1.2f)
    }
    private val cut = text(browser, t(R.string.showing_the_first_2_mb), 13f, p.alert).apply {
        setPadding(browser.dp(16), 0, browser.dp(16), browser.dp(8))
        visibility = View.GONE
    }
    private val message = text(browser, "", 15f, p.inkMuted).apply {
        gravity = Gravity.CENTER
        setPadding(browser.dp(32), browser.dp(64), browser.dp(32), 0)
        visibility = View.GONE
    }
    private val list = RecyclerView(browser).apply {
        layoutManager = LinearLayoutManager(browser)
        itemAnimator = null
        clipToPadding = false
        setPadding(0, 0, 0, browser.dp(24))
    }
    private val sideways = HorizontalScrollView(browser).apply { isHorizontalScrollBarEnabled = false }
    private val content = FrameLayout(browser)

    override val view: View = FrameLayout(browser).apply {
        tag = "source"
        setBackgroundColor(p.paper)
        addView(LinearLayout(browser).apply {
            orientation = LinearLayout.VERTICAL
            addView(FrameLayout(browser).apply {
                addView(bar, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
                addView(findBar, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            }, LinearLayout.LayoutParams(MATCH_PARENT, browser.dp(56)))
            addView(note)
            addView(cut)
            addView(message, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(content, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        }, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
    }

    init {
        findField.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun afterTextChanged(s: Editable?) = search(s?.toString().orEmpty())
        })
        findField.setOnEditorActionListener { _, id, ev ->
            if (id == EditorInfo.IME_ACTION_SEARCH || ev?.keyCode == KeyEvent.KEYCODE_ENTER) { step(1); true } else false
        }
        content.addView(list, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        list.adapter = Lines()
        load()
    }

    override fun onBack(): Boolean {
        if (findBar.visibility == View.VISIBLE) { closeFind(); return true }
        return false
    }

    override fun onClosed() {
        closed = true
        hideKeyboard()
    }

    private fun load() {
        val jar = browser.graph.profiles.cookies(incognito)
        val language = android.os.LocaleList.getDefault().toLanguageTags()
        val http = browser.graph.http
        thread(name = "view-source") {
            val answer = runCatching {
                http.fetchText(url, mapOf("User-Agent" to userAgent, "Accept-Language" to language,
                    "Accept" to "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"),
                    cookieFor = { runCatching { jar?.getCookie(it) }.getOrNull() })
            }.getOrNull()
            val ok = answer != null && answer.status == 200 && answer.textual
            val text = if (ok) answer!!.body.replace("\r\n", "\n") else ""
            val lit = if (ok) SourceHighlighter.lines(text) else emptyList()
            browser.runOnUiThread { if (!closed) show(if (ok) text else null, lit, answer?.truncated == true) }
        }
    }

    private fun show(text: String?, lit: List<List<SourceHighlighter.Span>>, truncated: Boolean) {
        if (text == null) {
            message.text = t(R.string.source_isn_t_available)
            message.visibility = View.VISIBLE
            content.visibility = View.GONE
            return
        }
        source = text
        lower = text.lowercase(Locale.ROOT).takeIf { it.length == text.length } ?: ""
        spans = lit
        val starts = ArrayList<Int>(lit.size)
        starts += 0
        var at = text.indexOf('\n')
        while (at >= 0) { starts += at + 1; at = text.indexOf('\n', at + 1) }
        lineStarts = starts.toIntArray()
        // Long lines (minified pages) go in rows of at most CHUNK characters, so no TextView ever
        // lays out a whole megabyte.
        val line = ArrayList<Int>(); val from = ArrayList<Int>(); val to = ArrayList<Int>()
        for (l in lineStarts.indices) {
            val end = lineEnd(l)
            var f = lineStarts[l]
            do {
                val e = minOf(end, f + CHUNK)
                line += l; from += f; to += e
                f = e
            } while (f < end)
        }
        rowLine = line.toIntArray(); rowFrom = from.toIntArray(); rowTo = to.toIntArray()
        gutterPx = (mono.measureText("0") * lineStarts.size.toString().length).toInt() + browser.dp(20)
        cut.visibility = if (truncated) View.VISIBLE else View.GONE
        list.adapter?.notifyDataSetChanged()
    }

    private fun lineEnd(l: Int) = if (l + 1 < lineStarts.size) lineStarts[l + 1] - 1 else source.length

    private fun menu(anchor: View) {
        val menu = PopupMenu(browser, p, anchor, rowDp = 48)
        val wrapSwitch = themedSwitch(browser, p).apply { isChecked = wrap; isClickable = false; isFocusable = false }
        menu.item(R.drawable.ic_article, t(R.string.wrap_lines), end = wrapSwitch) { setWrap(!wrap) }
        // Binder carries about 1 MB: bigger sources are copied line by line by selection.
        menu.item(R.drawable.ic_content_copy, t(R.string.copy_all), enabled = source.isNotEmpty() && source.length <= COPY_LIMIT) {
            browser.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText(title.text, source))
            // Android 13+ shows its own copy notice.
            if (Build.VERSION.SDK_INT < 33) browser.snack(t(R.string.copied))
        }
        menu.show()
    }

    private fun setWrap(on: Boolean) {
        wrap = on
        (list.parent as? ViewGroup)?.removeView(list)
        content.removeAllViews()
        if (on) content.addView(list, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        else {
            sideways.removeAllViews()
            val widest = rowFrom.indices.maxOfOrNull { rowTo[it] - rowFrom[it] } ?: 0
            val width = gutterPx + (mono.measureText("0") * widest).toInt() + browser.dp(32)
            sideways.addView(list, FrameLayout.LayoutParams(maxOf(width, content.width), MATCH_PARENT))
            content.addView(sideways, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        }
        list.adapter?.notifyDataSetChanged()
    }

    private fun openFind() {
        findBar.visibility = View.VISIBLE
        bar.visibility = View.INVISIBLE
        findField.requestFocus()
        findField.postDelayed({ browser.getSystemService(InputMethodManager::class.java)?.showSoftInput(findField, 0) }, 100)
    }

    private fun closeFind() {
        hideKeyboard()
        findField.setText("")
        findBar.visibility = View.GONE
        bar.visibility = View.VISIBLE
    }

    private fun hideKeyboard() {
        browser.getSystemService(InputMethodManager::class.java)?.hideSoftInputFromWindow(findField.windowToken, 0)
    }

    private fun search(q: String) {
        query = q
        if (q.isEmpty()) {
            matches = IntArray(0)
            current = -1
            findCount.text = ""
        } else {
            val found = ArrayList<Int>()
            val needle = q.lowercase(Locale.ROOT)
            var at = if (lower.isNotEmpty()) lower.indexOf(needle) else source.indexOf(q, ignoreCase = true)
            while (at >= 0 && found.size < MAX_MATCHES) {
                found += at
                at = if (lower.isNotEmpty()) lower.indexOf(needle, at + 1) else source.indexOf(q, at + 1, ignoreCase = true)
            }
            matches = found.toIntArray()
            current = if (matches.isEmpty()) -1 else 0
            reveal()
        }
        list.adapter?.notifyDataSetChanged()
    }

    private fun step(by: Int) {
        if (matches.isEmpty()) return
        current = (current + by + matches.size) % matches.size
        reveal()
        list.adapter?.notifyDataSetChanged()
    }

    private fun reveal() {
        val total = matches.size
        findCount.text = t(R.string.x_of_y, if (total == 0) 0 else current + 1, total)
        findCount.setTextColor(if (total == 0) p.alert else p.inkMuted)
        findCount.contentDescription = t(R.string.match_x_of_y, if (total == 0) 0 else current + 1, total)
        if (current < 0) return
        val row = rowOf(matches[current])
        (list.layoutManager as LinearLayoutManager).scrollToPositionWithOffset(row, list.height / 3)
    }

    /** The row holding offset [at]: the last row starting at or before it. */
    private fun rowOf(at: Int): Int {
        var lo = 0
        var hi = rowFrom.size - 1
        while (lo < hi) {
            val mid = (lo + hi + 1) / 2
            if (rowFrom[mid] <= at) lo = mid else hi = mid - 1
        }
        return lo
    }

    private inner class Row(val box: LinearLayout, val number: TextView, val code: TextView) : RecyclerView.ViewHolder(box)

    private inner class Lines : RecyclerView.Adapter<Row>() {
        override fun getItemCount() = rowFrom.size

        override fun onCreateViewHolder(parent: ViewGroup, type: Int): Row {
            val number = TextView(browser).apply {
                typeface = Typeface.MONOSPACE
                setTextSize(TypedValue.COMPLEX_UNIT_SP, textSp)
                setTextColor(p.inkMuted)
                gravity = Gravity.END
                setPadding(0, 0, browser.dp(12), 0)
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
            val code = TextView(browser).apply {
                typeface = Typeface.MONOSPACE
                setTextSize(TypedValue.COMPLEX_UNIT_SP, textSp)
                setTextColor(p.ink)
                setTextIsSelectable(true)
            }
            val box = LinearLayout(browser).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(0, browser.dp(1), browser.dp(12), browser.dp(1))
                addView(number, LinearLayout.LayoutParams(gutterPx, WRAP_CONTENT))
                addView(code, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                layoutParams = RecyclerView.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
            }
            return Row(box, number, code)
        }

        override fun onBindViewHolder(holder: Row, position: Int) {
            val line = rowLine[position]
            val from = rowFrom[position]
            val to = rowTo[position]
            val lineStart = lineStarts[line]
            val first = from == lineStart
            holder.box.tag = if (first) "line:${line + 1}" else null
            holder.number.layoutParams.width = gutterPx
            holder.number.text = if (first) (line + 1).toString() else ""
            val shown = SpannableString(source.substring(from, to))
            val rel = from - lineStart
            val lineSpans = spans.getOrNull(line).orEmpty()
            var i = firstSpan(lineSpans, rel)
            while (i < lineSpans.size && lineSpans[i].start < rel + (to - from)) {
                val sp = lineSpans[i]
                val s = maxOf(sp.start, rel) - rel
                val e = minOf(sp.end, rel + (to - from)) - rel
                if (e > s) {
                    shown.setSpan(ForegroundColorSpan(color(sp.kind)), s, e, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                    if (sp.kind == SourceHighlighter.Kind.COMMENT) shown.setSpan(StyleSpan(Typeface.ITALIC), s, e, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                }
                i++
            }
            if (query.isNotEmpty()) {
                var m = firstMatch(from - query.length + 1)
                while (m < matches.size && matches[m] < to) {
                    val s = maxOf(matches[m], from) - from
                    val e = minOf(matches[m] + query.length, to) - from
                    val bg = if (m == current) (p.accent and 0x00FFFFFF) or 0x66000000 else p.accentPill
                    if (e > s) shown.setSpan(BackgroundColorSpan(bg), s, e, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                    m++
                }
            }
            holder.code.text = shown
            holder.code.setHorizontallyScrolling(false)
        }

        /** The first span of a line ending after [rel] (spans are sorted and do not overlap). */
        private fun firstSpan(list: List<SourceHighlighter.Span>, rel: Int): Int {
            var lo = 0
            var hi = list.size
            while (lo < hi) {
                val mid = (lo + hi) / 2
                if (list[mid].end <= rel) lo = mid + 1 else hi = mid
            }
            return lo
        }

        private fun firstMatch(at: Int): Int {
            var lo = 0
            var hi = matches.size
            while (lo < hi) {
                val mid = (lo + hi) / 2
                if (matches[mid] < at) lo = mid + 1 else hi = mid
            }
            return lo
        }
    }

    private fun color(kind: SourceHighlighter.Kind) = when (kind) {
        SourceHighlighter.Kind.TAG -> p.accent
        SourceHighlighter.Kind.ATTR -> p.alert
        SourceHighlighter.Kind.STRING, SourceHighlighter.Kind.COMMENT -> p.inkMuted
    }

    private companion object {
        const val CHUNK = 2000
        const val MAX_MATCHES = 10_000
        const val COPY_LIMIT = 200_000
    }
}
