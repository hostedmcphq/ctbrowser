package com.ctbrowser.browser

import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.webkit.WebView
import android.widget.EditText
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf

/**
 * Visible keyboard focus (docs/06 §19.2, antislop R-32): while Tab or the arrows move focus, a
 * 2 dp ring in [color] surrounds the focused view; the next touch hides it. Fields show their own
 * cursor and pages draw their own focus, so text fields and the WebView get no ring.
 */
class KeyboardFocus(private val root: ViewGroup, private val color: () -> Int) {
    private val pad = root.dp(3)
    private val ring = Ring(root.dpf(2f))
    private val corner = root.dpf(14f)
    private var target: View? = null
    private var shown = false
    private val at = IntArray(2)
    private val origin = IntArray(2)
    private val next = Rect()

    fun install() {
        val vto = root.viewTreeObserver
        vto.addOnGlobalFocusChangeListener { _, now -> target = now; update() }
        vto.addOnTouchModeChangeListener { update() }
        // Follows the view through scrolling, sheets sliding and layout changes.
        vto.addOnPreDrawListener(ViewTreeObserver.OnPreDrawListener { if (target != null) update(); true })
    }

    private fun update() {
        val v = target
        if (v == null || root.isInTouchMode || !v.isFocused || !v.isShown || v is WebView || v is EditText) return hide()
        v.getLocationInWindow(at)
        root.getLocationInWindow(origin)
        val left = at[0] - origin[0]
        val top = at[1] - origin[1]
        next.set(left - pad, top - pad, left + v.width + pad, top + v.height + pad)
        ring.paint.color = color()
        // The ring follows the view's shape: round icon buttons, capsules and cards keep their curve.
        ring.radius = when {
            kotlin.math.abs(v.width - v.height) < pad -> v.width / 2f + pad
            else -> shapeCorner(v)?.let { it + pad } ?: corner
        }
        if (!shown) {
            root.overlay.add(ring)
            shown = true
        }
        if (ring.bounds != next) ring.bounds = next
    }

    /** The corner radius of a rounded background, also under a ripple. */
    private fun shapeCorner(v: View): Float? {
        val bg = v.background
        val shape = when (bg) {
            is GradientDrawable -> bg
            is RippleDrawable -> (0 until bg.numberOfLayers).map { bg.getDrawable(it) }.filterIsInstance<GradientDrawable>().firstOrNull()
            else -> null
        } ?: return null
        return shape.cornerRadius.takeIf { it > 0f }?.coerceAtMost(v.height / 2f)
    }

    private fun hide() {
        if (!shown) return
        root.overlay.remove(ring)
        shown = false
    }

    private class Ring(stroke: Float) : Drawable() {
        var radius = 0f
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = stroke }
        private val r = RectF()

        override fun draw(canvas: Canvas) {
            r.set(bounds)
            r.inset(paint.strokeWidth / 2, paint.strokeWidth / 2)
            canvas.drawRoundRect(r, radius, radius, paint)
        }

        override fun setAlpha(alpha: Int) { paint.alpha = alpha }
        override fun setColorFilter(colorFilter: ColorFilter?) { paint.colorFilter = colorFilter }
        @Deprecated("Drawable API") override fun getOpacity() = PixelFormat.TRANSLUCENT
    }
}
