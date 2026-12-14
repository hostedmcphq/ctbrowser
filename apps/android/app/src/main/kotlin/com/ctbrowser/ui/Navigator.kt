package com.ctbrowser.ui

import android.view.View
import android.widget.FrameLayout

/** A screen over the browser (docs/06 §6): a View, plus what back does on it. */
interface Screen {
    val view: View

    /** True when the screen handled back itself (e.g. one folder up). */
    fun onBack(): Boolean = false

    /** The screen is on top again after the one above it closed. */
    fun onResume() {}

    /** The screen left the stack. */
    fun onClosed() {}

    /**
     * Its own way in instead of the slide (the tab switcher's zoom, docs/10 §7): true when it
     * plays one, calling [done] once it covers what is below.
     */
    fun enter(done: () -> Unit): Boolean = false

    /** Its own way out instead of the slide: true when it plays one, calling [done] at the end. */
    fun exit(done: () -> Unit): Boolean = false
}

/**
 * Screens stacked over the browser in one Activity. The browser stays underneath so its WebViews
 * keep running; screens slide in from the end (200 ms) and out (150 ms). Once a screen covers
 * them, [base] and the screens below stop drawing and leave the accessibility tree.
 */
class Navigator(private val host: FrameLayout, private val base: View) {
    private val stack = ArrayList<Screen>()
    private val names = HashMap<Screen, String>()
    var onChanged: (() -> Unit)? = null

    val top: Screen? get() = stack.lastOrNull()
    val isEmpty get() = stack.isEmpty()

    /** Names of the open screens that can be opened again by name, bottom first. */
    val routes: List<String> get() = stack.mapNotNull { names[it] }

    /** [route] names the screen so it comes back after the Activity is recreated. */
    fun push(screen: Screen, route: String? = null, animate: Boolean = true) {
        stack += screen
        if (route != null) names[screen] = route
        val v = screen.view
        v.isClickable = true
        host.addView(v, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        if (animate && Theme.animate() && screen.enter { if (top === screen) coverBelow() }) {
            // The screen animates itself.
        } else if (animate && Theme.animate()) {
            v.translationX = host.width * 0.15f
            v.alpha = 0f
            v.animate().translationX(0f).alpha(1f).setDuration(200).setInterpolator(EASE_OUT)
                .withEndAction { if (top === screen) coverBelow() }.start()
        } else coverBelow()
        onChanged?.invoke()
    }

    private fun coverBelow() {
        base.visibility = View.INVISIBLE
        for (i in 0 until stack.size - 1) stack[i].view.visibility = View.INVISIBLE
    }

    /** Back: the top screen first, then it closes. False when no screen is open. */
    fun back(): Boolean {
        val s = top ?: return false
        if (!s.onBack()) pop()
        return true
    }

    fun pop() {
        val s = stack.removeLastOrNull() ?: return
        names.remove(s)
        val v = s.view
        (top?.view ?: base).visibility = View.VISIBLE
        s.onClosed()
        if (Theme.animate() && s.exit { host.removeView(v) }) {
            // The screen animates itself out.
        } else if (Theme.animate()) {
            v.animate().translationX(host.width * 0.15f).alpha(0f).setDuration(150).withEndAction { host.removeView(v) }.start()
        } else host.removeView(v)
        top?.onResume()
        onChanged?.invoke()
    }

    fun popAll() {
        while (stack.isNotEmpty()) pop()
    }
}
