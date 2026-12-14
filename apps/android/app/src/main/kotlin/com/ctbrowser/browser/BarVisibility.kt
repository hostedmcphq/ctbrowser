package com.ctbrowser.browser

/** What keeps the toolbar on screen whatever the scroll (docs/decisions/2026-12-07-setelan-via.md §5.6). */
data class BarState(
    val atTop: Boolean,
    val error: Boolean,
    /** The omnibox or find in page is open. */
    val editing: Boolean,
    val keyboard: Boolean,
    /** The page is no taller than the screen plus the bar. */
    val shortPage: Boolean,
    /** TalkBack or another touch exploration service. */
    val accessibility: Boolean,
    /** Settings › Appearance › Hide the toolbar when scrolling. */
    val enabled: Boolean,
    val newTab: Boolean,
)

/** How far the bar is out ([offset], px, 0 = shown) and the downward scroll not yet past the threshold. */
data class BarMotion(val offset: Int = 0, val pending: Int = 0)

object BarVisibility {
    fun pinned(s: BarState): Boolean =
        !s.enabled || s.atTop || s.error || s.editing || s.keyboard || s.shortPage || s.accessibility || s.newTab

    /**
     * The page scrolled by [dy] px (down positive): the bar moves with it once the page went
     * [threshold] px down since the last upward scroll, between shown and [height] out.
     */
    fun step(m: BarMotion, dy: Int, height: Int, threshold: Int): BarMotion {
        if (dy < 0) return BarMotion((m.offset + dy).coerceAtLeast(0), 0)
        val pending = m.pending + dy
        if (pending <= threshold) return m.copy(pending = pending)
        val moved = if (m.pending >= threshold) dy else pending - threshold
        return BarMotion((m.offset + moved).coerceAtMost(height), pending)
    }

    /** Where the bar rests when scrolling stops: out when more than half of it is. */
    fun settle(offset: Int, height: Int): Int = if (offset * 2 > height) height else 0
}
