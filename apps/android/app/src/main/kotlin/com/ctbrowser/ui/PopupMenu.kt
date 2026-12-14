package com.ctbrowser.ui

import android.app.Activity
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView

/**
 * A menu anchored to the button that opened it (docs/10 §4 `PopupMenu`): a `field` card, radius
 * 20, soft shadow, rows of 52 dp with 24 dp icons, growing out of the button in 150 ms. A tap
 * outside or Back closes it. Like [Sheet] it is a view over the activity's own window, not a
 * `PopupWindow`, so Back, TalkBack and the theme work the same way everywhere.
 */
class PopupMenu(private val activity: Activity, private val palette: Palette, private val anchor: View, private val rowDp: Int = 52) {
    private val list = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(0, activity.dp(8), 0, activity.dp(8))
    }
    private val card = ScrollView(activity).apply {
        isVerticalScrollBarEnabled = false
        overScrollMode = View.OVER_SCROLL_NEVER
        background = rounded(palette.field, activity.dpf(20f))
        clipToOutline = true
        elevation = activity.dpf(8f)
        if (Build.VERSION.SDK_INT >= 28) {
            // Softer than the default: a light lift, not a hard edge.
            outlineSpotShadowColor = Color.argb(70, 0, 0, 0)
            outlineAmbientShadowColor = Color.argb(40, 0, 0, 0)
        }
        addView(list, MATCH_PARENT, WRAP_CONTENT)
    }
    private val host: FrameLayout = activity.findViewById(android.R.id.content)
    private val scrim = FrameLayout(activity).apply {
        isClickable = true
        whenTapped(null) { dismiss() }
    }
    private val hidden = ArrayList<Pair<View, Int>>()
    private var closing = false
    /** Icon buttons across the top, as Chrome's page menu has (Back, Forward, Reload, …). */
    private var actions: LinearLayout? = null

    /** An icon button in the row across the top; a tap closes the menu, then runs [onTap]. */
    fun action(res: Int, label: String, enabled: Boolean = true, onTap: () -> Unit) {
        val row = actions ?: LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(activity.dp(8), 0, activity.dp(8), 0)
            actions = this
            list.addView(this, 0, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
        row.addView(iconButton(activity, palette, res, label, color = if (enabled) palette.ink else palette.disabled) {
            dismiss()
            onTap()
        }.apply { isEnabled = enabled }, LinearLayout.LayoutParams(0, activity.dp(48), 1f))
    }

    /** A row: icon, title, [end] (a switch, say); a tap closes the menu, then runs [onTap]. */
    fun item(res: Int?, title: String, enabled: Boolean = true, end: View? = null, onTap: () -> Unit): View = LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = activity.dp(rowDp)
        setPadding(activity.dp(20), 0, activity.dp(if (end == null) 24 else 16), 0)
        background = ripple(palette, null, ColorDrawable(Color.WHITE))
        isEnabled = enabled
        alpha = if (enabled) 1f else 0.38f
        if (res != null) addView(ImageView(activity).apply { setImageDrawable(icon(activity, res, palette.ink)) },
            LinearLayout.LayoutParams(activity.dp(24), activity.dp(24)).apply { marginEnd = activity.dp(16) })
        addView(text(activity, title, 16f, palette.ink).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END },
            LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        if (end != null) addView(end, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(16) })
        whenTapped {
            dismiss()
            onTap()
        }
        list.addView(this, MATCH_PARENT, WRAP_CONTENT)
    }

    fun divider() = list.addView(View(activity).apply { setBackgroundColor(palette.line) },
        LinearLayout.LayoutParams(MATCH_PARENT, 1).apply { topMargin = activity.dp(8); bottomMargin = activity.dp(8) })

    fun show() {
        val margin = activity.dp(8)
        val insets = systemInsets()
        val room = host.width - 2 * margin
        // As wide as the longest row, between 232 dp and the window.
        list.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
        val w = list.measuredWidth.coerceIn(activity.dp(232).coerceAtMost(room), room)
        list.measure(View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.EXACTLY), View.MeasureSpec.UNSPECIFIED)
        val maxH = host.height - insets.second - insets.first - 2 * margin
        val h = list.measuredHeight.coerceAtMost(maxH)

        val a = IntArray(2).also { anchor.getLocationInWindow(it) }
        val o = IntArray(2).also { host.getLocationInWindow(it) }
        val ax = a[0] - o[0]
        val ay = a[1] - o[1]
        // Over the button, its end edge on the button's end edge; kept inside the window.
        val rtl = anchor.layoutDirection == View.LAYOUT_DIRECTION_RTL
        val x = (if (rtl) ax else ax + anchor.width - w).coerceIn(margin, host.width - w - margin)
        val y = ay.coerceIn(insets.first + margin, (host.height - insets.second - h - margin).coerceAtLeast(insets.first + margin))
        host.addView(scrim, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        scrim.addView(card, FrameLayout.LayoutParams(w, h).apply { leftMargin = x; topMargin = y })

        for (i in 0 until host.childCount) {
            val v = host.getChildAt(i)
            if (v === scrim) continue
            hidden += v to v.importantForAccessibility
            v.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        }
        scrim.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) {}
            override fun onViewDetachedFromWindow(v: View) { open.remove(this@PopupMenu) }
        })
        open += this
        card.pivotX = (ax + anchor.width / 2f - x).coerceIn(0f, w.toFloat())
        card.pivotY = (ay + anchor.height / 2f - y).coerceIn(0f, h.toFloat())
        card.scaleX = 0.85f
        card.scaleY = 0.85f
        card.alpha = 0f
        card.animate().scaleX(1f).scaleY(1f).alpha(1f).setDuration(Theme.ms(150)).setInterpolator(EASE_OUT).start()
        card.post { list.getChildAt(0)?.sendAccessibilityEvent(android.view.accessibility.AccessibilityEvent.TYPE_VIEW_FOCUSED) }
    }

    fun dismiss() {
        if (closing) return
        closing = true
        open.remove(this)
        card.animate().alpha(0f).setDuration(Theme.ms(100)).withEndAction {
            host.removeView(scrim)
            for ((v, mode) in hidden) v.importantForAccessibility = mode
        }.start()
    }

    /** Status bar and navigation bar heights: the menu stays between them. */
    private fun systemInsets(): Pair<Int, Int> {
        val w = host.rootWindowInsets ?: return 0 to 0
        return if (Build.VERSION.SDK_INT >= 30) {
            val i = w.getInsets(android.view.WindowInsets.Type.systemBars())
            i.top to i.bottom
        } else @Suppress("DEPRECATION") (w.systemWindowInsetTop to w.systemWindowInsetBottom)
    }

    companion object {
        private val open = ArrayList<PopupMenu>()

        /** Back closes the open menu first; false when none is open. */
        fun dismissTop(): Boolean {
            val m = open.lastOrNull() ?: return false
            m.dismiss()
            return true
        }
    }
}
