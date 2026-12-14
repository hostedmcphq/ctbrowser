package com.ctbrowser.browser

import android.content.Context
import android.view.MotionEvent
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout

/**
 * Pull to refresh over the page (docs/09 §2.5). The page tells only some way into a drag whether
 * it is a pull from the top ([TabWebViews.CtWebView.scrollsPage]); the spinner then starts from
 * where the finger is, not from where it went down, so it does not jump.
 */
class PageRefreshLayout(context: Context) : SwipeRefreshLayout(context) {
    /** This drag was the page's for a while. */
    private var heldBack = false

    override fun onInterceptTouchEvent(ev: MotionEvent): Boolean {
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> heldBack = false
            MotionEvent.ACTION_MOVE -> if (canChildScrollUp()) heldBack = true else if (heldBack) {
                heldBack = false
                // A new start for the layout's drag, here.
                val start = MotionEvent.obtain(ev).apply { action = MotionEvent.ACTION_DOWN }
                super.onInterceptTouchEvent(start)
                start.recycle()
            }
        }
        return super.onInterceptTouchEvent(ev)
    }
}
