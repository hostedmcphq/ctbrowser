package com.ctbrowser.browser

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Build
import android.text.Editable
import android.text.InputType
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextUtils
import android.text.TextWatcher
import android.text.style.ForegroundColorSpan
import android.text.style.TypefaceSpan
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputConnectionWrapper
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.core.Format
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.ui.EASE_OUT
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Theme
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.haptic
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.tp

/**
 * Domain-first URL (DESIGN.md §2): registrable domain in ink and weight 600, the rest muted,
 * no scheme. Anti-phishing: `paypa1-login.com/paypal` reads as paypa1-login.com.
 */
fun domainText(context: Context, url: String, palette: Palette, showRest: Boolean = true): CharSequence {
    val d = DisplayUrl.of(url)
    val out = SpannableStringBuilder()
    fun add(s: String, color: Int, bold: Boolean) {
        if (s.isEmpty()) return
        val start = out.length
        out.append(s)
        out.setSpan(ForegroundColorSpan(color), start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        if (Build.VERSION.SDK_INT >= 28) {
            out.setSpan(TypefaceSpan(Theme.font(context, bold)), start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
    }
    add(d.sub, palette.inkMuted, false)
    add(d.domain.ifEmpty { url }, palette.ink, true)
    if (showRest) add(d.rest, palette.inkMuted, false)
    return out
}

/** 2 dp load progress on the chrome's edge; fades at 100 % (DESIGN.md §6). */
class ProgressLine(context: Context) : View(context) {
    private val paint = Paint()
    private var shown = 0f
    private var anim: ValueAnimator? = null

    fun setColor(color: Int) {
        paint.color = color
        invalidate()
    }

    fun set(progress: Int, loading: Boolean) {
        val target = progress.coerceIn(5, 100) / 100f
        anim?.cancel()
        if (!Theme.animate()) shown = target else {
            anim = ValueAnimator.ofFloat(shown, target).setDuration(160).apply {
                addUpdateListener { shown = it.animatedValue as Float; invalidate() }
                start()
            }
        }
        val visible = loading && progress < 100
        animate().alpha(if (visible) 1f else 0f).setDuration(Theme.ms(120)).start()
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawRect(0f, 0f, width * shown, height.toFloat(), paint)
    }
}

/**
 * The omnibox's one site button (docs/decisions/2026-12-07-omnibox-satu-tombol.md): the tune icon
 * on a secure page, the warning icon on any other, and the blocked count as a small accent badge
 * in its corner, the one bold element of DESIGN.md. The badge slides up when the count grows
 * (180 ms, at most every 250 ms). Opens the site sheet.
 */
@SuppressLint("ViewConstructor")
class SiteButton(context: Context, private var palette: Palette) : FrameLayout(context) {
    private val glyph = ImageView(context)
    private val badge = TextView(context)
    /** The icon in view: `R.drawable.ic_tune` on a secure page, else `R.drawable.ic_gpp_maybe`. */
    var iconRes = 0
        private set
    var count = 0
        private set
    private var secure = true
    private var enabled = true
    private var lastRoll = 0L

    /** The badge's text, or null while it is hidden. */
    val badgeText: String? get() = if (badge.visibility == VISIBLE) badge.text.toString() else null

    init {
        glyph.scaleType = ImageView.ScaleType.CENTER
        addView(glyph, LayoutParams(MATCH_PARENT, MATCH_PARENT))
        badge.gravity = Gravity.CENTER
        badge.includeFontPadding = false
        badge.fontFeatureSettings = "tnum"
        badge.minWidth = context.dp(14)
        badge.setPadding(context.dp(3), 0, context.dp(3), 0)
        badge.importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        addView(badge, LayoutParams(WRAP_CONTENT, context.dp(14), Gravity.TOP or Gravity.END).apply {
            topMargin = context.dp(2)
            marginEnd = context.dp(1)
        })
        apply(palette)
    }

    fun apply(p: Palette) {
        palette = p
        badge.style(9f, p.onAccent, bold = true)
        badge.background = rounded(p.accent, context.dpf(7f))
        background = ripple(p, null, oval(Color.WHITE))
        render()
    }

    fun setSecure(secure: Boolean) {
        if (this.secure == secure && iconRes != 0) return
        this.secure = secure
        render()
    }

    fun set(count: Int, enabled: Boolean) {
        val grew = count > this.count
        this.count = count
        this.enabled = enabled
        render()
        val now = System.currentTimeMillis()
        if (grew && badge.visibility == VISIBLE && Theme.animate() && now - lastRoll > 250) {
            lastRoll = now
            badge.translationY = context.dp(6).toFloat()
            badge.animate().translationY(0f).setDuration(180).setInterpolator(EASE_OUT).start()
        }
    }

    private fun render() {
        iconRes = if (secure) R.drawable.ic_tune else R.drawable.ic_gpp_maybe
        glyph.setImageDrawable(icon(context, iconRes, if (secure) palette.inkMuted else palette.alert).apply {
            setBounds(0, 0, context.dp(18), context.dp(18))
        })
        val show = count > 0 && enabled
        badge.visibility = if (show) VISIBLE else GONE
        badge.text = if (count > 99) "99+" else Format.digits(count)
        val site = if (secure) t(R.string.connection_is_secure_site_information) else t(R.string.not_secure_site_information)
        contentDescription = when {
            !enabled -> "$site. ${t(R.string.ad_blocking_is_off_for_this)}"
            count == 0 -> site
            else -> "$site. ${tp(R.plurals.ads_blocked_on_page, count, Format.digits(count))}"
        }
    }
}

/**
 * The omnibox (DESIGN.md §5): a 40 dp field, radius 12. At rest: the site button and the host.
 * Editing: white field with a thin accent ring, the full address selected, inline host completion
 * shown as selected text (docs/09 §4.2).
 */
@SuppressLint("ViewConstructor")
/**
 * The omnibox's text field. Each keyboard edit first takes the inline completion out (Chrome does
 * the same): keyboards that compose a word, such as Xiaomi's, send the next key as new composing
 * text before they have seen the completion, which then stayed behind the typed text
 * ("bishare" + "ishare.app"). Backspace over a completion removes only the completion.
 */
class OmniboxField(context: Context) : EditText(context) {
    /** Takes the inline completion out; true when there was one. Set by [OmniboxView]. */
    var dropInline: () -> Boolean = { false }

    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection? {
        val ic = super.onCreateInputConnection(outAttrs) ?: return null
        return object : InputConnectionWrapper(ic, false) {
            override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean {
                dropInline()
                return super.commitText(text, newCursorPosition)
            }

            override fun setComposingText(text: CharSequence?, newCursorPosition: Int): Boolean {
                dropInline()
                return super.setComposingText(text, newCursorPosition)
            }

            override fun setComposingRegion(start: Int, end: Int): Boolean {
                dropInline()
                return super.setComposingRegion(start, end)
            }

            override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean =
                dropInline() || super.deleteSurroundingText(beforeLength, afterLength)

            override fun deleteSurroundingTextInCodePoints(beforeLength: Int, afterLength: Int): Boolean =
                dropInline() || super.deleteSurroundingTextInCodePoints(beforeLength, afterLength)
        }
    }
}

class OmniboxView(context: Context, private var palette: Palette) : FrameLayout(context) {
    interface Listener {
        fun onEditStart()
        fun onQuery(text: String, allowInline: Boolean)
        fun onSubmit(text: String)
        /** The site button: the site sheet. */
        fun onSite()
        fun onVoice()
    }

    var listener: Listener? = null
    private val resting = LinearLayout(context)
    /** Connection state, blocked count and the site sheet in one (docs/decisions/2026-12-07-omnibox-satu-tombol.md). */
    val site = SiteButton(context, palette)
    private val label = TextView(context)
    private val editing = LinearLayout(context)
    private val searchIcon = ImageView(context)
    val field = OmniboxField(context)
    private val clear: View
    private val mic: View
    private var url: String? = null

    /** A speech recognizer is installed (docs/09 §11.2); the mic shows while the field is empty. */
    var voiceAvailable = false
        set(v) { field = v; ends() }

    /** What the person typed; the field may hold typed + an inline completion. */
    private var typed = ""
    private var applying = false
    private var certificateBypassed = false
    var isEditing = false
        private set

    init {
        // At rest.
        resting.orientation = LinearLayout.HORIZONTAL
        resting.gravity = Gravity.CENTER_VERTICAL
        site.whenTapped { listener?.onSite() }
        resting.addView(site, LinearLayout.LayoutParams(dp(40), MATCH_PARENT))
        label.setSingleLine()
        label.ellipsize = TextUtils.TruncateAt.END
        label.gravity = Gravity.CENTER_VERTICAL
        label.whenTapped { startEditing() }
        resting.addView(label, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f))
        addView(resting, LayoutParams(MATCH_PARENT, MATCH_PARENT))

        // Editing field.
        editing.orientation = LinearLayout.HORIZONTAL
        editing.gravity = Gravity.CENTER_VERTICAL
        editing.visibility = GONE
        editing.addView(searchIcon, LinearLayout.LayoutParams(dp(22), dp(22)).apply { marginStart = dp(12); marginEnd = dp(10) })
        field.setSingleLine()
        field.background = null
        field.setPadding(0, 0, 0, 0)
        field.dropInline = ::dropInline
        field.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        // Chrome's own omnibox flags, so keyboards treat both address fields alike.
        field.imeOptions = EditorInfo.IME_ACTION_GO or EditorInfo.IME_FLAG_NO_EXTRACT_UI or EditorInfo.IME_FLAG_NO_FULLSCREEN
        field.hint = t(R.string.search_or_type_a_web_address)
        field.setOnEditorActionListener { _, id, ev ->
            if (id == EditorInfo.IME_ACTION_GO || ev?.keyCode == KeyEvent.KEYCODE_ENTER) {
                listener?.onSubmit(field.text.toString()); true
            } else false
        }
        field.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun afterTextChanged(s: Editable?) = changed()
        })
        editing.addView(field, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f))
        clear = iconButton(context, palette, R.drawable.ic_cancel, t(R.string.clear_text), iconDp = 20, color = palette.inkMuted) {
            typed = ""
            applying = true
            field.text.clear()
            applying = false
            ends()
            listener?.onQuery("", false)
        }
        editing.addView(clear, LinearLayout.LayoutParams(dp(44), dp(44)))
        mic = iconButton(context, palette, R.drawable.ic_mic, t(R.string.search_by_voice), iconDp = 22, color = palette.inkMuted) { listener?.onVoice() }
        editing.addView(mic, LinearLayout.LayoutParams(dp(44), dp(44)))
        addView(editing, LayoutParams(MATCH_PARENT, MATCH_PARENT))
        apply(palette)
    }

    fun apply(p: Palette) {
        palette = p
        resting.background = ripple(p, rounded(p.field, dpf(12f)), rounded(Color.WHITE, dpf(12f)))
        editing.background = rounded(p.editField, dpf(12f), dp(1), p.accent)
        label.style(16f, p.inkMuted)
        field.style(16f, p.ink)
        field.setHintTextColor(p.inkMuted)
        if (Build.VERSION.SDK_INT >= 29) field.textCursorDrawable = rounded(p.accent, 0f).apply { setSize(dp(2), dp(20)) }
        field.highlightColor = (p.accent and 0x00FFFFFF) or 0x40000000
        searchIcon.setImageDrawable(icon(context, R.drawable.ic_search, p.inkMuted))
        site.apply(p)
        showUrl(url, certificateBypassed)
    }


    /** This page's blocked count on the site button; no badge while blocking is off for the site. */
    fun setBlocked(count: Int, enabled: Boolean) = site.set(count, enabled)

    /** The tab's page; null on the new tab page. */
    fun showUrl(url: String?, certificateBypassed: Boolean) {
        this.url = url
        this.certificateBypassed = certificateBypassed
        val web = url != null && url.startsWith("http")
        site.visibility = if (web) VISIBLE else GONE
        label.setPadding(if (web) 0 else dp(14), 0, dp(14), 0)
        if (web) {
            val secure = DisplayUrl.of(url!!).secure && !certificateBypassed
            site.setSecure(secure)
            label.text = domainText(context, url, palette, showRest = false)
            label.contentDescription = t(R.string.address_x_double_tap_to_edit, url)
        } else if (com.ctbrowser.downloads.DownloadGateway.isOfflineCopy(context, url)) {
            // A page from Download page (docs/09 §11.4): its private path means nothing to people.
            label.text = t(R.string.offline_copy)
            label.setTextColor(palette.ink)
            label.contentDescription = t(R.string.offline_copy)
        } else {
            label.text = url ?: t(R.string.search_or_type_a_web_address)
            label.setTextColor(palette.inkMuted)
            label.contentDescription = t(R.string.search_or_type_a_web_address)
        }
    }

    fun startEditing() {
        if (isEditing) return
        isEditing = true
        resting.visibility = GONE
        editing.visibility = VISIBLE
        val text = url ?: ""
        typed = text
        applying = true
        field.setText(text)
        field.selectAll()
        applying = false
        ends()
        field.requestFocus()
        field.post { field.context.getSystemService(android.view.inputmethod.InputMethodManager::class.java)?.showSoftInput(field, 0) }
        listener?.onEditStart()
    }

    fun stopEditing() {
        if (!isEditing) return
        isEditing = false
        field.context.getSystemService(android.view.inputmethod.InputMethodManager::class.java)?.hideSoftInputFromWindow(field.windowToken, 0)
        field.clearFocus()
        editing.visibility = GONE
        resting.visibility = VISIBLE
    }

    /** Puts a suggestion into the field to keep typing. */
    fun fill(text: String) {
        applying = true
        typed = text
        field.text.replace(0, field.text.length, text)
        field.setSelection(text.length)
        applying = false
        ends()
        listener?.onQuery(text, false)
    }

    /**
     * [text] at the cursor, over the selection (an inline completion goes, as with a typed key);
     * the change then runs like typing.
     */
    fun insert(text: String) {
        val start = minOf(field.selectionStart, field.selectionEnd).coerceAtLeast(0)
        val end = maxOf(field.selectionStart, field.selectionEnd).coerceAtLeast(0)
        field.text.replace(start, end, text)
        field.setSelection(start + text.length)
    }

    /**
     * Shows `inline` after the typed text, selected, so typing replaces it. The text is changed in
     * place: setText would restart the keyboard's connection and drop the keys typed meanwhile.
     */
    fun applyInline(query: String, inline: String?) {
        if (query != typed || inline.isNullOrEmpty() || field.text.toString() != typed) return
        applying = true
        field.text.append(inline)
        field.setSelection(typed.length, typed.length + inline.length)
        applying = false
    }

    /** Clear when there is text, the mic when there is none. */
    private fun ends() {
        val empty = field.text.isEmpty()
        clear.visibility = if (empty) GONE else VISIBLE
        mic.visibility = if (empty && voiceAvailable) VISIBLE else GONE
    }

    /** Text Enter would open: typed plus the inline completion. */
    val submitText get() = field.text.toString()

    /** The field holds the typed text followed by a selected inline completion. */
    private fun hasInline(): Boolean {
        val text = field.text.toString()
        val selStart = field.selectionStart
        val selEnd = field.selectionEnd
        return selStart != selEnd && selEnd == text.length && selStart == typed.length && text.startsWith(typed)
    }

    /** The inline completion out of the field, before a keyboard edit; true when there was one. */
    private fun dropInline(): Boolean {
        if (!hasInline()) return false
        applying = true
        field.text.delete(typed.length, field.text.length)
        applying = false
        return true
    }

    private fun changed() {
        if (applying) return
        val text = field.text.toString()
        if (hasInline() || text == typed) return
        val deleted = text.length < typed.length || typed.startsWith(text)
        typed = text
        ends()
        listener?.onQuery(text, !deleted)
    }
}

/** Tab count in an outlined box (DESIGN.md §5: a box, not a capsule). */
@SuppressLint("ViewConstructor")
class TabCountButton(context: Context, private var palette: Palette) : View(context) {
    private val box = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val digits = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    var count = 1
        set(v) {
            field = v
            contentDescription = "${tp(R.plurals.tabs_count, v)}. ${t(R.string.show_tabs)}"
            invalidate()
        }

    init {
        apply(palette)
        if (Build.VERSION.SDK_INT >= 26) tooltipText = t(R.string.show_tabs)
    }

    fun apply(p: Palette) {
        palette = p
        box.color = p.ink
        box.strokeWidth = context.dpf(2f)
        digits.color = p.ink
        digits.typeface = Theme.font(context, bold = true)
        background = ripple(p, null, oval(Color.WHITE))
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val s = context.dpf(20f)
        val cx = width / 2f
        val cy = height / 2f
        canvas.drawRoundRect(cx - s / 2, cy - s / 2, cx + s / 2, cy + s / 2, context.dpf(5f), context.dpf(5f), box)
        val text = if (count > 99) "99+" else count.toString()
        digits.textSize = context.dpf(if (count > 99) 8f else if (count > 9) 10f else 12f)
        canvas.drawText(text, cx, cy - (digits.descent() + digits.ascent()) / 2, digits)
    }
}

/**
 * The browser bar (DESIGN.md §5): home, omnibox, new tab, tab count, menu in one 52 dp row. While
 * editing the side buttons slide out and the field takes the row (200 ms).
 */
@SuppressLint("ViewConstructor")
class TopBar(context: Context, palette: Palette, val omnibox: OmniboxView) : LinearLayout(context) {
    val home = iconButton(context, palette, R.drawable.ic_home, t(R.string.new_tab_page), iconDp = 26) {}
    /** The button beside the address: new tab unless Settings → Toolbar button says otherwise. */
    val newTab = iconButton(context, palette, R.drawable.ic_add, t(R.string.new_tab), iconDp = 26) {}
    val tabs = TabCountButton(context, palette)
    var shortcutKind = "new_tab"
        private set
    private var rightWidth = dp(144)
    private var saved = false
    val menu = iconButton(context, palette, R.drawable.ic_more_vert, t(R.string.menu), iconDp = 26) {}
    private val left = FrameLayout(context)
    private val right = LinearLayout(context)
    private val slot = FrameLayout(context)
    private var showOmnibox = true

    /** Toolbar swipe (docs/09 §11.1): sideways = next/previous tab, away from the edge = tab switcher. */
    var onSwipe: ((step: Int) -> Unit)? = null
    var onPull: (() -> Unit)? = null

    /** Bar at the bottom: pulling up opens the switcher instead of pulling down. */
    var pullUp = false
    private var x0 = 0f
    private var y0 = 0f
    private var swiping = false

    override fun onInterceptTouchEvent(e: android.view.MotionEvent): Boolean {
        if (omnibox.isEditing) return false
        when (e.actionMasked) {
            android.view.MotionEvent.ACTION_DOWN -> { x0 = e.rawX; y0 = e.rawY; swiping = false }
            android.view.MotionEvent.ACTION_MOVE -> {
                val dx = kotlin.math.abs(e.rawX - x0)
                val dy = kotlin.math.abs(e.rawY - y0)
                if (dx > dp(24) || dy > dp(24)) swiping = true
            }
        }
        return swiping
    }

    /** No tab that way: the bar nudges toward the swipe and settles back (250 ms). */
    fun bounce(step: Int) {
        if (!Theme.animate()) return
        animate().cancel()
        translationX = -step * dp(16).toFloat()
        animate().translationX(0f).setDuration(250).setInterpolator(EASE_OUT).start()
    }

    @android.annotation.SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: android.view.MotionEvent): Boolean {
        if (e.actionMasked == android.view.MotionEvent.ACTION_UP && swiping) {
            val dx = e.rawX - x0
            val dy = e.rawY - y0
            if (kotlin.math.abs(dx) > dp(48) && kotlin.math.abs(dx) > 2 * kotlin.math.abs(dy)) {
                haptic(Haptic.THRESHOLD)
                onSwipe?.invoke(if (dx < 0) 1 else -1)
            } else if ((if (pullUp) -dy else dy) > dp(48) && kotlin.math.abs(dy) > 2 * kotlin.math.abs(dx)) {
                haptic(Haptic.THRESHOLD)
                onPull?.invoke()
            }
            swiping = false
        }
        return true
    }

    init {
        orientation = HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        left.addView(home)
        addView(left, LayoutParams(dp(48), MATCH_PARENT))
        slot.addView(omnibox, FrameLayout.LayoutParams(MATCH_PARENT, dp(40), Gravity.CENTER_VERTICAL))
        addView(slot, LayoutParams(0, MATCH_PARENT, 1f))
        right.orientation = HORIZONTAL
        right.gravity = Gravity.CENTER_VERTICAL
        right.addView(newTab)
        right.addView(tabs, LayoutParams(dp(48), dp(48)))
        right.addView(menu)
        addView(right, LayoutParams(dp(144), MATCH_PARENT))
    }

    /** Settings → Toolbar button (docs/09 §11.5): new_tab | share | bookmark | voice | none. */
    fun shortcut(kind: String, p: Palette) {
        shortcutKind = kind
        newTab.visibility = if (kind == "none") GONE else VISIBLE
        rightWidth = dp(if (kind == "none") 96 else 144)
        if (right.alpha > 0f) right.layoutParams = right.layoutParams.apply { width = rightWidth }
        shortcutIcon(p)
    }

    /** The bookmark button shows whether the page is saved. */
    fun bookmarked(on: Boolean, p: Palette) {
        if (on == saved) return
        saved = on
        if (shortcutKind == "bookmark") shortcutIcon(p)
    }

    /** Share and Bookmark need a page; off on the new tab page. */
    fun shortcutEnabled(on: Boolean) {
        newTab.isEnabled = on
        newTab.alpha = if (on) 1f else 0.38f
    }

    private fun shortcutIcon(p: Palette) {
        val (res, label) = when (shortcutKind) {
            "share" -> R.drawable.ic_share to R.string.share
            "bookmark" -> if (saved) R.drawable.ic_star_fill to R.string.edit_bookmark else R.drawable.ic_star to R.string.bookmark_this_page
            "voice" -> R.drawable.ic_mic to R.string.search_by_voice
            else -> R.drawable.ic_add to R.string.new_tab
        }
        newTab.setImageDrawable(icon(context, res, p.ink))
        newTab.contentDescription = t(label)
        if (android.os.Build.VERSION.SDK_INT >= 26) newTab.tooltipText = t(label)
    }

    fun apply(p: Palette) {
        shortcutIcon(p)
        listOf(home, newTab, menu).forEach {
            (it as android.widget.ImageButton).drawable.setTint(p.ink)
            it.background = ripple(p, null, oval(Color.WHITE))
        }
        tabs.apply(p)
        omnibox.apply(p)
    }

    /** False on the new tab page while its own search field is visible. */
    fun showOmnibox(show: Boolean) {
        if (show == showOmnibox) return
        showOmnibox = show
        omnibox.animate().cancel()
        if (show) {
            omnibox.visibility = VISIBLE
            omnibox.alpha = 0f
            omnibox.animate().alpha(1f).setDuration(Theme.ms(150)).start()
        } else {
            omnibox.animate().alpha(0f).setDuration(Theme.ms(150)).withEndAction { omnibox.visibility = INVISIBLE }.start()
        }
    }

    /** Side buttons out while editing, back after (DESIGN.md §6). */
    fun editing(on: Boolean) {
        if (on && !showOmnibox) showOmnibox(true)
        val l = if (on) dp(8) else dp(48)
        val r = if (on) dp(8) else rightWidth
        animateWidth(left, l)
        animateWidth(right, r)
        left.animate().alpha(if (on) 0f else 1f).setDuration(Theme.ms(200)).start()
        right.animate().alpha(if (on) 0f else 1f).setDuration(Theme.ms(200)).start()
        left.isEnabled = !on
        right.isEnabled = !on
        listOf(home, newTab, tabs, menu).forEach { it.isClickable = !on }
    }

    private fun animateWidth(v: View, to: Int) {
        val from = v.layoutParams.width
        if (from == to) return
        if (!Theme.animate()) {
            v.layoutParams = v.layoutParams.apply { width = to }
            return
        }
        ValueAnimator.ofInt(from, to).setDuration(200).apply {
            interpolator = EASE_OUT
            addUpdateListener { v.layoutParams = v.layoutParams.apply { width = it.animatedValue as Int } }
            start()
        }
    }
}
