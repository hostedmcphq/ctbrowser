package com.ctbrowser.ui

import android.app.Activity
import android.content.Context
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.animation.PathInterpolator
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.ctbrowser.R

/** `easeOutCubic` (DESIGN.md §6). */
val EASE_OUT = PathInterpolator(0.33f, 1f, 0.68f, 1f)

/** A 48 dp icon button with a round ripple, a label for TalkBack and a tooltip (docs/10 §10). */
fun iconButton(
    context: Context,
    palette: Palette,
    res: Int,
    label: String,
    iconDp: Int = 24,
    color: Int = palette.ink,
    onClick: (View) -> Unit,
): ImageButton = ImageButton(context).apply {
    setImageDrawable(icon(context, res, color))
    scaleType = ImageView.ScaleType.CENTER
    val pad = (context.dp(48) - context.dp(iconDp)) / 2
    setPadding(pad, pad, pad, pad)
    background = ripple(palette, null, oval(Color.WHITE))
    contentDescription = label
    if (Build.VERSION.SDK_INT >= 26) tooltipText = label
    whenTapped(action = onClick)
    layoutParams = LinearLayout.LayoutParams(context.dp(48), context.dp(48))
}

fun text(context: Context, value: CharSequence, sizeSp: Float, color: Int, bold: Boolean = false): TextView =
    TextView(context).apply {
        text = value
        style(sizeSp, color, bold)
    }

/**
 * Bottom sheet without AppCompat or Material (ADR-24): a panel over the activity's own window, not
 * a Dialog, so there is no second window, no system bar colours and no keyboard panning. Rounded
 * top, slides up in 200 ms and down in 150 ms (docs/10 §7); pull it down, tap outside or press
 * back to close. Content scrolls when taller than 90% of the window.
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
        panel.background = android.graphics.drawable.GradientDrawable().apply {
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
        frame.addView(panel, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, if (below) Gravity.TOP else Gravity.BOTTOM))
        scrim.addView(frame, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT).apply {
            if (below) topMargin = edge else bottomMargin = edge
        })
        val basePad = content.paddingBottom
        // The window draws under the system bars: pad for the navigation bar and the keyboard. A
        // sheet on the bar keeps clear of the system bar on its open side instead.
        scrim.setOnApplyWindowInsetsListener { _, insets ->
            val top: Int
            val bottom: Int
            if (Build.VERSION.SDK_INT >= 30) {
                top = insets.getInsets(android.view.WindowInsets.Type.statusBars()).top
                bottom = insets.getInsets(android.view.WindowInsets.Type.navigationBars() or android.view.WindowInsets.Type.ime()).bottom
            } else @Suppress("DEPRECATION") {
                top = insets.systemWindowInsetTop
                bottom = insets.systemWindowInsetBottom
            }
            val h = if (host.height > 0) host.height else activity.resources.displayMetrics.heightPixels
            if (edge == 0) {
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
        android.animation.ObjectAnimator.ofInt(dim, "alpha", 0, 82).setDuration(Theme.ms(200)).start()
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
    fun focus(field: android.widget.EditText) {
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
        activity.getSystemService(android.view.inputmethod.InputMethodManager::class.java)
            ?.hideSoftInputFromWindow(scrim.windowToken, 0)
        android.animation.ObjectAnimator.ofInt(dim, "alpha", dim.alpha, 0).setDuration(Theme.ms(150)).start()
        panel.animate().translationY((if (below) -panel.height else panel.height).toFloat()).setDuration(Theme.ms(150)).withEndAction {
            host.removeView(scrim)
            for ((v, mode) in hidden) v.importantForAccessibility = mode
            onDismiss?.invoke()
        }.start()
    }

    companion object {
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

    /** A plain row in [into]: icon, title, optional end view; taps run [onTap] and close the sheet. */
    fun row(res: Int?, title: String, end: View? = null, enabled: Boolean = true, close: Boolean = true, into: LinearLayout = content, onTap: () -> Unit): View {
        val ctx = activity
        return LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = ctx.dp(52)
            setPadding(ctx.dp(20), 0, ctx.dp(16), 0)
            background = ripple(palette, null, ColorDrawable(Color.WHITE))
            isEnabled = enabled
            alpha = if (enabled) 1f else 0.38f
            if (res != null) addView(ImageView(ctx).apply { setImageDrawable(icon(ctx, res, palette.ink)) },
                LinearLayout.LayoutParams(ctx.dp(24), ctx.dp(24)).apply { marginEnd = ctx.dp(20) })
            addView(text(ctx, title, 16f, palette.ink), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            if (end != null) addView(end)
            whenTapped {
                if (close) dismiss()
                onTap()
            }
            into.addView(this, MATCH_PARENT, WRAP_CONTENT)
        }
    }

    fun divider(into: LinearLayout = content) = into.addView(View(activity).apply { setBackgroundColor(palette.line) },
        LinearLayout.LayoutParams(MATCH_PARENT, 1).apply { topMargin = activity.dp(4); bottomMargin = activity.dp(4) })

    fun title(value: String) = content.addView(text(activity, value, 22f, palette.ink, bold = true).apply {
        setPadding(activity.dp(20), activity.dp(4), activity.dp(20), activity.dp(12))
    })
}

/**
 * A short message for 4 seconds with at most one action (docs/10 §4): a capsule as wide as its
 * words, centred above the bar. [replaces] is a control in the same spot, the switcher's New tab
 * button: it waits under the message, and the message leaves with that control's screen.
 */
object Snack {
    const val TAG = "ct_snack"

    fun show(
        host: ViewGroup, palette: Palette, message: String, action: String? = null, bottomDp: Int = 16,
        replaces: View? = null, onAction: (() -> Unit)? = null,
    ) {
        val ctx = host.context
        host.findViewWithTag<View>(TAG)?.let { host.removeView(it) }
        val inv = if (palette.dark) Palette.LIGHT else Palette.DARK
        val bar = LinearLayout(ctx).apply {
            tag = TAG
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = rounded(inv.paper, ctx.dpf(24f))
            elevation = ctx.dpf(4f)
            minimumHeight = ctx.dp(48)
            setPaddingRelative(ctx.dp(20), 0, ctx.dp(if (action == null) 20 else 4), 0)
            // Weighted, so a long message wraps and leaves the action its room.
            addView(text(ctx, message, 15f, inv.ink).apply {
                setPadding(0, ctx.dp(12), 0, ctx.dp(12))
                maxLines = 2
                ellipsize = android.text.TextUtils.TruncateAt.END
                maxWidth = ctx.dp(440)
                accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            if (action != null) addView(text(ctx, action, 15f, inv.accent, bold = true).apply {
                gravity = Gravity.CENTER
                minHeight = ctx.dp(48)
                setPadding(ctx.dp(16), 0, ctx.dp(16), 0)
                background = ripple(inv, null, rounded(Color.WHITE, ctx.dpf(24f)))
                whenTapped { host.removeView(this@apply.parent as View); onAction?.invoke() }
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = ctx.dp(8) })
        }
        // Above the navigation bar and the keyboard, which the host draws under.
        val inset = host.rootWindowInsets?.let {
            if (Build.VERSION.SDK_INT >= 30) it.getInsets(android.view.WindowInsets.Type.navigationBars() or android.view.WindowInsets.Type.ime()).bottom
            else @Suppress("DEPRECATION") it.systemWindowInsetBottom
        } ?: 0
        val lp = FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply {
            setMargins(ctx.dp(16), 0, ctx.dp(16), ctx.dp(bottomDp) + inset)
        }
        replaces?.let { swap(host, bar, it) }
        host.addView(bar, lp)
        bar.alpha = 0f
        bar.translationY = ctx.dpf(8f)
        bar.animate().alpha(1f).translationY(0f).setDuration(Theme.ms(150)).start()
        bar.postDelayed({ if (bar.parent != null) bar.animate().alpha(0f).setDuration(Theme.ms(150)).withEndAction { host.removeView(bar) }.start() }, 4000)
    }

    /** [under] fades out and stops taking taps while [bar] shows; [bar] goes when [under] leaves the screen. */
    private fun swap(host: ViewGroup, bar: View, under: View) {
        // Posted: [under] may be leaving through `host.removeView`, which a second removal would upset.
        val leaving = object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) = Unit
            override fun onViewDetachedFromWindow(v: View) { host.post { host.removeView(bar) } }
        }
        under.addOnAttachStateChangeListener(leaving)
        under.isEnabled = false
        under.animate().alpha(0f).setDuration(Theme.ms(150)).start()
        bar.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) = Unit
            override fun onViewDetachedFromWindow(v: View) {
                under.removeOnAttachStateChangeListener(leaving)
                under.isEnabled = true
                under.animate().alpha(1f).setDuration(Theme.ms(150)).start()
            }
        })
    }
}

/**
 * The CTBrowser wordmark (docs/decisions/2026-12-07-rebrand-ctbrowser.md §4.2): the vector from
 * tool/make_wordmark.py in `ink`, 22 dp tall, read out as the name. [lp] places it in its parent.
 */
fun wordmark(context: Context, p: Palette, lp: LinearLayout.LayoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, context.dp(22))): ImageView =
    ImageView(context).apply {
        setImageResource(R.drawable.wordmark)
        imageTintList = android.content.res.ColorStateList.valueOf(p.ink)
        scaleType = ImageView.ScaleType.FIT_START
        contentDescription = "CTBrowser"
        if (Build.VERSION.SDK_INT >= 28) isAccessibilityHeading = true
        layoutParams = lp
    }
