package com.ctbrowser.ui

import android.annotation.SuppressLint
import android.os.Build
import android.os.SystemClock
import android.view.HapticFeedbackConstants as H
import android.view.View

/**
 * What a touch felt like (owner, 7 December 2026: haptics on every tap, "di semua ada haptic kalo
 * bisa"). Each kind uses the system's own constant where the phone knows it and the nearest older
 * one before that; the phone's Touch feedback setting still decides whether anything plays.
 * Long presses get theirs from the framework (View.performLongClick), switches from [Toggle].
 */
enum class Haptic {
    /** A button, a row, an icon. */
    TAP,
    /** One choice among several: a level, a search engine. */
    SELECT,
    TOGGLE_ON,
    TOGGLE_OFF,
    /** The screen's main action: Start browsing, Save, Sign in. */
    CONFIRM,
    /** A swipe that did what it was for: next tab, close a tab, refresh, back. */
    THRESHOLD;

    @SuppressLint("InlinedApi")
    fun constant(sdk: Int = Build.VERSION.SDK_INT): Int = when (this) {
        TAP -> H.VIRTUAL_KEY
        SELECT -> if (sdk >= 34) H.SEGMENT_TICK else H.CONTEXT_CLICK
        TOGGLE_ON -> if (sdk >= 34) H.TOGGLE_ON else H.VIRTUAL_KEY
        TOGGLE_OFF -> if (sdk >= 34) H.TOGGLE_OFF else H.VIRTUAL_KEY
        CONFIRM -> if (sdk >= 30) H.CONFIRM else H.VIRTUAL_KEY
        THRESHOLD -> if (sdk >= 34) H.GESTURE_THRESHOLD_ACTIVATE else H.CONTEXT_CLICK
    }

    companion object {
        fun toggle(on: Boolean) = if (on) TOGGLE_ON else TOGGLE_OFF
    }
}

/**
 * One haptic per touch: a row and the switch it flips play once, the first one asked. None while
 * [enabled] is false (Settings › Accessibility › Haptic feedback).
 */
class HapticGate(private val windowMs: Long, private val enabled: () -> Boolean = { true }) {
    private var last = Long.MIN_VALUE / 2

    fun pass(now: Long): Boolean {
        if (!enabled()) return false
        if (now - last < windowMs) return false
        last = now
        return true
    }
}

/** Settings › Accessibility › Haptic feedback, set from the settings at start and on change. */
object HapticSwitch {
    @Volatile var on = true
}

private val gate = HapticGate(windowMs = 60) { HapticSwitch.on }

/** Plays [kind] from this view, once per touch. */
fun View.haptic(kind: Haptic = Haptic.TAP) {
    if (gate.pass(SystemClock.uptimeMillis())) performHapticFeedback(kind.constant())
}

/**
 * The app's click listener: every tap answers with [kind] before [action] runs, while the view is
 * still on screen. Null leaves the haptic to [action], for a row whose feel depends on what it did.
 */
fun View.whenTapped(kind: Haptic? = Haptic.TAP, action: (View) -> Unit) = setOnClickListener { v ->
    if (kind != null) v.haptic(kind)
    action(v)
}
