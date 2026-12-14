package com.ctbrowser.browser

import android.view.View
import android.view.ViewGroup

/**
 * Hides the toolbar while the page scrolls (docs/decisions/2026-12-07-setelan-via.md §5.6).
 * While the page moves, the bar (with the group strip) and, for a top bar, the page move
 * together by `translationY`: no layout per frame. When scrolling stops the bar rests shown or
 * hidden, and a margin on [bar] makes the column lay the page out once in the room it left; the
 * page then stands where it was drawn, so nothing under the finger jumps.
 */
class BarHider(
    private val bar: View,
    private val strip: View,
    private val content: View,
    private val atBottom: () -> Boolean,
    /** What decides now; null when no page is in view. */
    private val state: () -> BarState?,
) {
    private val threshold = (8 * bar.resources.displayMetrics.density).toInt()
    private var motion = BarMotion()
    /** How much of the chrome the layout keeps out: 0, or all of it after resting hidden. */
    private var laid = 0
    private val rest = Runnable { settle() }

    /** The bar, and the group strip when it shows. */
    private val height: Int
        get() = bar.layoutParams.height + if (strip.visibility == View.VISIBLE) strip.layoutParams.height else 0

    /** The page in view scrolled by [dy] px, down positive. */
    fun scrolled(dy: Int) {
        val s = state() ?: return
        if (BarVisibility.pinned(s)) return show()
        motion = BarVisibility.step(motion, dy, height, threshold)
        place()
        bar.removeCallbacks(rest)
        bar.postDelayed(rest, REST_MS)
    }

    /** The bar back in full at once: a page starts, a tab switches, the omnibox opens. */
    fun show() {
        bar.removeCallbacks(rest)
        if (motion.offset == 0 && laid == 0) return
        motion = BarMotion()
        if (laid != 0) {
            laid = 0
            margin(0)
        }
        place()
    }

    /** The column was laid out anew with fresh params: the bar shows. */
    fun reset() {
        bar.removeCallbacks(rest)
        motion = BarMotion()
        laid = 0
        place()
    }

    private fun settle() {
        val s = state()
        if (s == null || BarVisibility.pinned(s)) return show()
        val to = BarVisibility.settle(motion.offset, height)
        motion = motion.copy(offset = to)
        if (to != laid) {
            laid = to
            margin(-to)
        }
        place()
    }

    /** What the layout does not do yet, done by moving the views. */
    private fun place() {
        val shift = (motion.offset - laid).toFloat()
        val bottom = atBottom()
        bar.translationY = if (bottom) shift else -shift
        strip.translationY = if (bottom) shift else -shift
        // A bottom bar slides off below the page; a top bar takes the page up with it.
        content.translationY = if (bottom) 0f else -shift
    }

    private fun margin(px: Int) {
        val lp = bar.layoutParams as ViewGroup.MarginLayoutParams
        if (atBottom()) lp.bottomMargin = px else lp.topMargin = px
        bar.layoutParams = lp
    }

    private companion object {
        /** No scroll for this long: scrolling stopped. */
        const val REST_MS = 150L
    }
}
