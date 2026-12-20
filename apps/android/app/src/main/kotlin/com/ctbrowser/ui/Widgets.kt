package com.ctbrowser.ui

import android.content.Context
import android.graphics.Color
import android.os.Build
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.animation.PathInterpolator
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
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
 * A short message for 4 seconds with at most one action (docs/10 §4): a capsule as wide as its
 * words, centred above the bar. [replaces] is a control in the same spot, the switcher's New tab
 * button: it waits under the message, and the message leaves with that control's screen. Work that
 * ends by itself gives its longest time as [ms], and clears the message when it ends.
 */
object Snack {
    const val TAG = "ct_snack"

    fun show(
        host: ViewGroup, palette: Palette, message: String, action: String? = null, bottomDp: Int = 16,
        replaces: View? = null, ms: Long = 4000, onAction: (() -> Unit)? = null,
    ) {
        val ctx = host.context
        clear(host)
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
        val inset = ViewCompat.getRootWindowInsets(host)
            ?.getInsets(WindowInsetsCompat.Type.navigationBars() or WindowInsetsCompat.Type.ime())?.bottom ?: 0
        val lp = FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply {
            setMargins(ctx.dp(16), 0, ctx.dp(16), ctx.dp(bottomDp) + inset)
        }
        replaces?.let { swap(host, bar, it) }
        host.addView(bar, lp)
        bar.alpha = 0f
        bar.translationY = ctx.dpf(8f)
        bar.animate().alpha(1f).translationY(0f).setDuration(Theme.ms(150)).start()
        bar.postDelayed({ if (bar.parent != null) bar.animate().alpha(0f).setDuration(Theme.ms(150)).withEndAction { host.removeView(bar) }.start() }, ms)
    }

    fun clear(host: ViewGroup) {
        host.findViewWithTag<View>(TAG)?.let { host.removeView(it) }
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
