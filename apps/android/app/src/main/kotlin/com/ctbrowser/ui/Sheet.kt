package com.ctbrowser.ui

import android.app.Activity
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import com.ctbrowser.R

/** A floating sheet's distance from the window's bottom edge, and the room its content keeps inside. */
data class SheetRest(val gap: Int, val pad: Int)

/**
 * A thin gesture bar (at most [gestures]) lies over the card, whose content keeps clear of it; the
 * card stands above a three-button bar and above the keyboard.
 */
fun sheetRest(nav: Int, ime: Int, gap: Int, gestures: Int): SheetRest = when {
    ime > nav -> SheetRest(ime + gap, 0)
    nav > gestures -> SheetRest(nav + gap, 0)
    else -> SheetRest(gap, (nav - gap).coerceAtLeast(0))
}

/** Whether two buttons of these [widths] stand on each other instead of sharing a line. */
fun sheetStacks(widths: List<Int>, width: Int, gap: Int): Boolean = widths.max() > (width - gap) / 2

/**
 * The app's one sheet, without AppCompat or Material (ADR-24): a panel over the activity's own
 * window, not a Dialog, so there is no second window, no system bar colours and no keyboard
 * panning. It slides up in 200 ms and down in 150 ms (docs/10 §7); pull it down, tap outside or
 * press back to close. Content scrolls when taller than 90% of the window.
 *
 * It floats 8 dp from the window's edges with a radius of 30 (DESIGN.md §5, owner, 19 December
 * 2026: "lebih modern lagi jangan polos"). Every bottom sheet is built from its parts, [title] or
 * [ask], [message], [field], [row], [divider], [button] and [actions], so they look the same.
 *
 * With an [anchor] (the address bar), the panel grows out of the bar's edge instead, so it reads
 * as part of the omnibox: below the bar when the bar is at the top (rounded bottom, pushed up to
 * close), above it when the bar is at the bottom. The bar stays undimmed; a tap on it closes the
 * sheet like any tap outside the panel.
 */
class Sheet(private val activity: Activity, private val palette: Palette, private val anchor: View? = null) {
    val content = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(0, 0, 0, activity.dp(12))
    }
    private var maxScroll = 0
    private val scroll = object : ScrollView(activity) {
        override fun onMeasure(widthSpec: Int, heightSpec: Int) =
            super.onMeasure(widthSpec, if (maxScroll > 0) MeasureSpec.makeMeasureSpec(maxScroll, MeasureSpec.AT_MOST) else heightSpec)
    }.apply {
        isVerticalScrollBarEnabled = false
        overScrollMode = View.OVER_SCROLL_NEVER
        addView(content, MATCH_PARENT, WRAP_CONTENT)
    }
    /** Hangs below a top bar: opens downwards and closes upwards. */
    private var below = false
    /** Distance from the host edge the panel grows from to the bar's far edge; 0 without a bar. */
    private var edge = 0
    private val panel = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        isClickable = true
        clipToOutline = true
    }
    private val handle = View(activity).apply { background = rounded(palette.line, activity.dpf(2f)) }
    private val dim = ColorDrawable(Color.BLACK).apply { alpha = 0 }
    private val host: FrameLayout = activity.findViewById(android.R.id.content)
    /** Clips the panel at the bar's edge while it slides, and carries the dim. */
    private val frame = FrameLayout(activity)
    private val scrim = object : FrameLayout(activity) {
        private val slop = android.view.ViewConfiguration.get(activity).scaledTouchSlop
        private var downY = 0f
        private var inPanel = false
        private var dragging = false
        private var velocity: android.view.VelocityTracker? = null
        /** +1 when pulling down closes the sheet, -1 when pushing up does. */
        private val away get() = if (below) -1 else 1

        /** The window turned or was resized: the card's width and height follow, from the insets listener. */
        override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
            super.onSizeChanged(w, h, oldw, oldh)
            if (oldw > 0) requestApplyInsets()
        }

        override fun onInterceptTouchEvent(e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downY = e.rawY
                    dragging = false
                    val top = frame.top + panel.top + panel.translationY
                    inPanel = e.y >= top && e.y <= top + panel.height
                }
                MotionEvent.ACTION_MOVE -> if (inPanel && !dragging && (e.rawY - downY) * away > slop && !scroll.canScrollVertically(-away)) {
                    dragging = true
                    downY = e.rawY
                }
            }
            return dragging
        }

        override fun onTouchEvent(e: MotionEvent): Boolean {
            if (!dragging) {
                // Outside the panel: a tap there closes the sheet.
                if (e.actionMasked == MotionEvent.ACTION_UP && !inPanel) performClick()
                return true
            }
            val v = velocity ?: android.view.VelocityTracker.obtain().also { velocity = it }
            v.addMovement(e)
            when (e.actionMasked) {
                MotionEvent.ACTION_MOVE -> panel.translationY = ((e.rawY - downY) * away).coerceAtLeast(0f) * away
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    v.computeCurrentVelocity(1000)
                    val fling = v.yVelocity * away > activity.dp(800)
                    v.recycle(); velocity = null
                    dragging = false
                    if (fling || panel.translationY * away > panel.height / 4f) {
                        panel.haptic(Haptic.THRESHOLD)
                        dismiss()
                    } else panel.animate().translationY(0f).setDuration(Theme.ms(150)).setInterpolator(EASE_OUT).start()
                }
            }
            return true
        }

        override fun performClick(): Boolean {
            super.performClick()
            dismiss()
            return true
        }
    }
    /** Without an anchor the sheet is a card of its own; on the address bar it stays part of the bar. */
    private val floating = anchor == null
    var onDismiss: (() -> Unit)? = null
    /** Back on a second level (the site sheet's details) returns to the first; true when it did. */
    var onBack: (() -> Boolean)? = null
    private var closing = false
    private val hidden = ArrayList<Pair<View, Int>>()

    /** Where the bar is now: [below] and [edge]; a bar that is not on screen leaves the sheet at the bottom. */
    private fun place() {
        val a = anchor?.takeIf { it.isShown && it.height > 0 } ?: return
        val h = host.height.takeIf { it > 0 } ?: return
        val hostAt = IntArray(2).also { host.getLocationInWindow(it) }
        val at = IntArray(2).also { a.getLocationInWindow(it) }
        val top = at[1] - hostAt[1]
        below = top + a.height / 2 < h / 2
        edge = if (below) top + a.height else h - top
    }

    fun show() {
        place()
        val r = activity.dpf(20f)
        panel.tag = TAG
        // A dark card on a dimmed dark page shows its edge by a line.
        panel.background = if (floating) rounded(palette.paper, activity.dpf(30f), if (palette.dark) 1 else 0, palette.line)
        else GradientDrawable().apply {
            setColor(palette.paper)
            cornerRadii = if (below) floatArrayOf(0f, 0f, 0f, 0f, r, r, r, r) else floatArrayOf(r, r, r, r, 0f, 0f, 0f, 0f)
        }
        // Drag handle: shows which way the sheet goes away; it sits on the side away from the bar.
        val handleLp = LinearLayout.LayoutParams(activity.dp(32), activity.dp(4)).apply {
            gravity = Gravity.CENTER_HORIZONTAL
            topMargin = activity.dp(if (below) 4 else 10); bottomMargin = activity.dp(if (below) 10 else 8)
        }
        if (below) {
            // Breathing room under the bar, where a bottom sheet has its handle.
            content.setPadding(0, activity.dp(16), 0, content.paddingBottom)
            panel.addView(scroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            panel.addView(handle, handleLp)
        } else {
            panel.addView(handle, handleLp)
            panel.addView(scroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
        frame.background = dim
        val panelLp = FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, if (below) Gravity.TOP else Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL)
        frame.addView(panel, panelLp)
        scrim.addView(frame, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT).apply {
            if (below) topMargin = edge else bottomMargin = edge
        })
        val basePad = content.paddingBottom
        // The window draws under the system bars: pad for the navigation bar and the keyboard. A
        // sheet on the bar keeps clear of the system bar on its open side instead.
        ViewCompat.setOnApplyWindowInsetsListener(scrim) { _, insets ->
            val top = insets.getInsets(WindowInsetsCompat.Type.statusBars()).top
            val bottom = insets.getInsets(WindowInsetsCompat.Type.navigationBars() or WindowInsetsCompat.Type.ime()).bottom
            val h = if (host.height > 0) host.height else activity.resources.displayMetrics.heightPixels
            if (floating) {
                val nav = insets.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom
                val rest = sheetRest(nav, insets.getInsets(WindowInsetsCompat.Type.ime()).bottom, activity.dp(GAP), activity.dp(32))
                val w = if (host.width > 0) host.width else activity.resources.displayMetrics.widthPixels
                panelLp.width = minOf(w - 2 * activity.dp(GAP), activity.dp(MAX_WIDTH))
                panelLp.bottomMargin = rest.gap
                panel.layoutParams = panelLp
                content.setPadding(0, 0, 0, basePad + rest.pad)
                maxScroll = ((h - top - rest.gap) * 0.9f).toInt() - activity.dp(22)
            } else if (edge == 0) {
                content.setPadding(0, 0, 0, basePad + bottom)
                maxScroll = ((h - top) * 0.9f).toInt() - activity.dp(22)
            } else {
                maxScroll = ((h - edge - if (below) bottom else top) * 0.9f).toInt() - activity.dp(22)
            }
            scroll.requestLayout()
            insets
        }
        // TalkBack reads only the sheet while it is open.
        for (i in 0 until host.childCount) {
            val v = host.getChildAt(i)
            hidden += v to v.importantForAccessibility
            v.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        }
        scrim.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) {}
            override fun onViewDetachedFromWindow(v: View) { open.remove(this@Sheet) }
        })
        host.addView(scrim, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        open += this
        scrim.requestApplyInsets()
        if (edge == 0) {
            panel.translationY = host.height.toFloat().coerceAtLeast(1f)
            panel.animate().translationY(0f).setDuration(Theme.ms(200)).setInterpolator(EASE_OUT).start()
        } else {
            // Out of the bar: start one panel height behind it, once that height is known.
            panel.translationY = (if (below) -host.height else host.height).toFloat()
            panel.viewTreeObserver.addOnPreDrawListener(object : android.view.ViewTreeObserver.OnPreDrawListener {
                override fun onPreDraw(): Boolean {
                    panel.viewTreeObserver.removeOnPreDrawListener(this)
                    panel.translationY = (if (below) -panel.height else panel.height).toFloat()
                    panel.animate().translationY(0f).setDuration(Theme.ms(200)).setInterpolator(EASE_OUT).start()
                    return true
                }
            })
        }
        android.animation.ObjectAnimator.ofInt(dim, "alpha", 0, if (floating) 107 else 82).setDuration(Theme.ms(200)).start()
    }

    /**
     * Shows [show] in place of [hide], both children of [content]: the old level fades out, the new
     * one in, and the panel's free edge follows the new height (180 ms, none when animations are
     * off). The new level starts at its top, and TalkBack moves to [focus].
     */
    fun swap(hide: View, show: View, focus: View? = null) {
        android.transition.TransitionManager.beginDelayedTransition(frame, android.transition.TransitionSet().apply {
            ordering = android.transition.TransitionSet.ORDERING_TOGETHER
            addTransition(android.transition.ChangeBounds())
            addTransition(android.transition.Fade())
            duration = Theme.ms(180)
            interpolator = EASE_OUT
        })
        hide.visibility = View.GONE
        show.visibility = View.VISIBLE
        scroll.scrollTo(0, 0)
        focus?.post { focus.performAccessibilityAction(android.view.accessibility.AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null) }
    }

    /** Puts the cursor in [field] and opens the keyboard once the sheet is up. */
    fun focus(field: EditText) {
        field.requestFocus()
        field.setSelection(field.text.length)
        field.postDelayed({
            val imm = activity.getSystemService(android.view.inputmethod.InputMethodManager::class.java)
            imm?.showSoftInput(field, android.view.inputmethod.InputMethodManager.SHOW_IMPLICIT)
        }, Theme.ms(200))
    }

    fun dismiss() {
        if (closing) return
        closing = true
        open.remove(this)
        silence(panel)
        // Now, not after the exit: a sheet that opens meanwhile would take the page for hidden, and keep it so.
        for ((v, mode) in hidden) v.importantForAccessibility = mode
        activity.getSystemService(android.view.inputmethod.InputMethodManager::class.java)
            ?.hideSoftInputFromWindow(scrim.windowToken, 0)
        android.animation.ObjectAnimator.ofInt(dim, "alpha", dim.alpha, 0).setDuration(Theme.ms(150)).start()
        panel.animate().translationY((if (below) -panel.height else frame.height - panel.top).toFloat()).setDuration(Theme.ms(150)).withEndAction {
            host.removeView(scrim)
            onDismiss?.invoke()
        }.start()
    }

    /** A sheet answers once: whatever is tapped in [v] while it goes away does nothing, nor does the keyboard's Done. */
    private fun silence(v: View) {
        if (v.hasOnClickListeners()) v.setOnClickListener(null)
        if (v is EditText) v.setOnEditorActionListener(null)
        if (v is ViewGroup) for (i in 0 until v.childCount) silence(v.getChildAt(i))
    }

    companion object {
        /** The panel, for the tests. */
        const val TAG = "ct_sheet"
        private const val GAP = 8
        private const val MAX_WIDTH = 560
        private val open = ArrayList<Sheet>()

        /** Closes the top sheet whatever level it shows; false when none is open. */
        fun dismissTop(): Boolean {
            val s = open.lastOrNull() ?: return false
            s.dismiss()
            return true
        }

        /** Back: the top sheet's second level returns to its first, else the sheet closes; false when none is open. */
        fun backTop(): Boolean {
            val s = open.lastOrNull() ?: return false
            if (s.onBack?.invoke() != true) s.dismiss()
            return true
        }
    }

    /**
     * A row in [into]: icon [res] or a view of its own ([lead], [leadDp] square), title, optional
     * [end] view; [oneLine] cuts a long title; [selected] fills it as the current choice. Taps run [onTap] and close the sheet.
     */
    fun row(
        res: Int?, title: String, end: View? = null, enabled: Boolean = true, close: Boolean = true, into: LinearLayout = content,
        lead: View? = null, leadDp: Int = 24, oneLine: Boolean = false, selected: Boolean = false, haptic: Haptic = Haptic.TAP, onTap: () -> Unit,
    ): View {
        val ctx = activity
        // On the floating card a row is a rounded field of its own, 8 dp inside the card's edge.
        val inset = if (floating) 8 else 0
        val shape = rounded(Color.WHITE, ctx.dpf(18f))
        return LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = ctx.dp(if (floating) 56 else 52)
            setPadding(ctx.dp(20 - inset), 0, ctx.dp(16 - inset), 0)
            background = if (floating) ripple(palette, if (selected) rounded(palette.field, ctx.dpf(18f)) else null, shape)
            else ripple(palette, null, ColorDrawable(Color.WHITE))
            isEnabled = enabled
            isSelected = selected
            alpha = if (enabled) 1f else 0.38f
            val start = lead ?: res?.let { ImageView(ctx).apply { setImageDrawable(icon(ctx, it, palette.ink)) } }
            if (start != null) addView(start, LinearLayout.LayoutParams(ctx.dp(leadDp), ctx.dp(leadDp)).apply { marginEnd = ctx.dp(if (leadDp > 24) 14 else 20) })
            val label = text(ctx, title, 16f, palette.ink, bold = selected)
            if (oneLine) { label.setSingleLine(); label.ellipsize = TextUtils.TruncateAt.END }
            addView(label, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            if (end != null) addView(end)
            else if (selected) addView(check(), LinearLayout.LayoutParams(ctx.dp(24), ctx.dp(24)).apply { marginStart = ctx.dp(12); marginEnd = ctx.dp(4) })
            whenTapped(haptic) {
                if (close) dismiss()
                onTap()
            }
            into.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { marginStart = ctx.dp(inset); marginEnd = ctx.dp(inset) })
        }
    }

    /** The current choice's mark: a tick on an accent disc. */
    private fun check() = ImageView(activity).apply {
        setImageDrawable(icon(activity, R.drawable.ic_check, palette.onAccent))
        background = oval(palette.accent)
        val pad = activity.dp(4)
        setPadding(pad, pad, pad, pad)
    }

    fun divider(into: LinearLayout = content) = into.addView(View(activity).apply { setBackgroundColor(palette.line) },
        LinearLayout.LayoutParams(MATCH_PARENT, 1).apply {
            topMargin = activity.dp(if (floating) 8 else 4); bottomMargin = topMargin
            if (floating) { marginStart = activity.dp(20); marginEnd = marginStart }
        })

    fun title(value: String) = content.addView(text(activity, value, 20f, palette.ink, bold = true).apply {
        if (android.os.Build.VERSION.SDK_INT >= 28) isAccessibilityHeading = true
        setPadding(activity.dp(20), activity.dp(4), activity.dp(20), activity.dp(12))
    })

    /** A question's head, centred: [res] on a tinted disc, the question, and what follows from it. */
    fun ask(res: Int, title: String, message: String?, danger: Boolean) {
        val tint = if (danger) palette.alert else palette.ink
        val disc = ImageView(activity).apply {
            setImageDrawable(icon(activity, res, tint))
            scaleType = ImageView.ScaleType.CENTER
            background = oval(if (danger) (tint and 0x00FFFFFF) or 0x24000000 else palette.field)
        }
        content.addView(disc, LinearLayout.LayoutParams(activity.dp(64), activity.dp(64)).apply {
            gravity = Gravity.CENTER_HORIZONTAL; topMargin = activity.dp(8); bottomMargin = activity.dp(12)
        })
        title(title)
        (content.getChildAt(content.childCount - 1) as android.widget.TextView).gravity = Gravity.CENTER_HORIZONTAL
        if (message != null) message(message).gravity = Gravity.CENTER_HORIZONTAL
    }

    /** Text under the title, up to the sheet's side margins. */
    fun message(value: CharSequence, color: Int = palette.inkMuted): android.widget.TextView = text(activity, value, 15f, color).apply {
        setPadding(activity.dp(20), 0, activity.dp(20), activity.dp(12))
        content.addView(this, MATCH_PARENT, WRAP_CONTENT)
    }

    /** A text field across the sheet, after [lead] (48 dp) when there is one. */
    fun field(input: EditText, lead: View? = null) {
        content.addView(LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            if (lead != null) addView(lead, LinearLayout.LayoutParams(activity.dp(48), activity.dp(48)).apply { marginEnd = activity.dp(16) })
            addView(input, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(activity.dp(16), 0, activity.dp(16), activity.dp(10)) })
    }

    private fun pill(label: String, fill: Int, ink: Int, haptic: Haptic, onTap: () -> Unit): Button = Button(activity).apply {
        text = label
        isAllCaps = false
        style(16f, ink, bold = true)
        maxLines = 2
        ellipsize = TextUtils.TruncateAt.END
        background = ripple(palette, rounded(fill, activity.dpf(26f)), rounded(Color.WHITE, activity.dpf(26f)))
        stateListAnimator = null
        minHeight = activity.dp(52)
        minimumHeight = minHeight
        setPadding(activity.dp(16), 0, activity.dp(16), 0)
        whenTapped(haptic) { onTap() }
    }

    /** One quiet button across the sheet; it closes the sheet. */
    fun button(label: String, onTap: () -> Unit) = content.addView(pill(label, palette.field, palette.ink, Haptic.TAP) { dismiss(); onTap() },
        LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(activity.dp(16), activity.dp(8), activity.dp(16), activity.dp(4)) })

    /**
     * The end of every asking sheet: [cancel] and the filled [action], equally wide on one line, or
     * on each other with the action first when [stacked] or when a label needs the room. Both close
     * the sheet; without [dismiss] the action closes it itself, once its answer is complete.
     */
    fun actions(
        action: String, danger: Boolean = false, cancel: String = t(R.string.cancel), cancelDanger: Boolean = false,
        stacked: Boolean = false, dismiss: Boolean = true, onCancel: () -> Unit = {}, onAction: () -> Unit,
    ) {
        val no = pill(cancel, palette.field, if (cancelDanger) palette.alert else palette.ink, Haptic.TAP) { onCancel(); dismiss() }
        val yes = pill(action, if (danger) palette.alert else palette.accent, if (danger) palette.paper else palette.onAccent, Haptic.CONFIRM) {
            if (dismiss) dismiss()
            onAction()
        }
        val any = View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED)
        val widths = listOf(no, yes).map { it.measure(any, any); it.measuredWidth }
        val w = host.width.takeIf { it > 0 } ?: activity.resources.displayMetrics.widthPixels
        val line = minOf(w - 2 * activity.dp(GAP), activity.dp(MAX_WIDTH)) - 2 * activity.dp(16)
        val column = stacked || sheetStacks(widths, line, activity.dp(8))
        content.addView(LinearLayout(activity).apply {
            orientation = if (column) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
            setPadding(activity.dp(16), activity.dp(8), activity.dp(16), activity.dp(4))
            if (column) {
                addView(yes, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = activity.dp(8) })
                addView(no, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            } else {
                addView(no, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f).apply { marginEnd = activity.dp(8) })
                addView(yes, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f))
            }
        }, MATCH_PARENT, WRAP_CONTENT)
    }
}
