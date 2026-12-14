package com.ctbrowser.tabs

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.animation.ValueAnimator
import android.graphics.Bitmap
import android.graphics.Outline
import android.graphics.Rect
import android.view.View
import android.view.ViewOutlineProvider
import android.widget.FrameLayout
import android.widget.ImageView
import com.ctbrowser.ui.EASE_OUT

/**
 * The tab switcher's zoom (docs/10 §7): a picture of the page moves between the page area and the
 * picture of a tab card, so opening the switcher shrinks the page into its card and tapping a
 * card grows it back into the page, instead of a screen sliding in.
 */
object TabZoom {
    const val MS = 240L

    /** [v]'s box in [layer]'s coordinates. */
    fun rectIn(layer: View, v: View): Rect {
        val a = IntArray(2).also { layer.getLocationInWindow(it) }
        val b = IntArray(2).also { v.getLocationInWindow(it) }
        val x = b[0] - a[0]
        val y = b[1] - a[1]
        return Rect(x, y, x + v.width, y + v.height)
    }

    /**
     * Moves [bmp] between [page] and [card] in [layer]: from the page into the card when [shrink],
     * the other way otherwise. The card shows the top of the page at its width, as the switcher's
     * thumbnails do, so the picture is cut to the card's height on the way and gets its corners.
     */
    fun run(layer: FrameLayout, bmp: Bitmap, page: Rect, card: Rect, cornerPx: Float, shrink: Boolean, done: () -> Unit) {
        if (page.isEmpty || card.isEmpty) return done()
        val s = card.width().toFloat() / page.width()
        val cutEnd = (card.height() / s).coerceAtMost(page.height().toFloat())
        var cut = page.height().toFloat()
        var corner = 0f
        val img = ImageView(layer.context).apply {
            setImageBitmap(bmp)
            scaleType = ImageView.ScaleType.FIT_XY
            pivotX = 0f
            pivotY = 0f
            clipToOutline = true
            outlineProvider = object : ViewOutlineProvider() {
                override fun getOutline(v: View, o: Outline) = o.setRoundRect(0, 0, v.width, cut.toInt(), corner)
            }
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        layer.addView(img, FrameLayout.LayoutParams(page.width(), page.height()))
        fun at(t: Float) {
            val k = 1f + (s - 1f) * t
            img.scaleX = k
            img.scaleY = k
            img.translationX = page.left + (card.left - page.left) * t
            img.translationY = page.top + (card.top - page.top) * t
            cut = page.height() + (cutEnd - page.height()) * t
            corner = cornerPx / s * t
            img.invalidateOutline()
        }
        at(if (shrink) 0f else 1f)
        ValueAnimator.ofFloat(0f, 1f).apply {
            duration = MS
            interpolator = EASE_OUT
            addUpdateListener { a -> (a.animatedValue as Float).let { at(if (shrink) it else 1f - it) } }
            addListener(object : AnimatorListenerAdapter() {
                override fun onAnimationEnd(animation: Animator) {
                    done()
                    if (shrink) layer.removeView(img)
                    // Grown into the page: the live page is under it now; let it show through.
                    else img.animate().alpha(0f).setDuration(100).withEndAction { layer.removeView(img) }.start()
                }
            })
            start()
        }
    }
}
