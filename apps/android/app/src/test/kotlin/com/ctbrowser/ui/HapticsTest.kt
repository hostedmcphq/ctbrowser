package com.ctbrowser.ui

import android.view.HapticFeedbackConstants as H
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Haptics on every tap (owner, 7 December 2026: "di semua ada haptic kalo bisa"). */
class HapticsTest {
    @Test
    fun eachKindHasItsOwnFeelWhereTheSystemKnowsIt() {
        assertEquals(H.VIRTUAL_KEY, Haptic.TAP.constant(36))
        assertEquals(H.SEGMENT_TICK, Haptic.SELECT.constant(34))
        assertEquals(H.TOGGLE_ON, Haptic.TOGGLE_ON.constant(34))
        assertEquals(H.TOGGLE_OFF, Haptic.TOGGLE_OFF.constant(34))
        assertEquals(H.CONFIRM, Haptic.CONFIRM.constant(30))
        assertEquals(H.GESTURE_THRESHOLD_ACTIVATE, Haptic.THRESHOLD.constant(34))
    }

    @Test
    fun olderSystemsGetTheNearestOlderFeel() {
        assertEquals(H.VIRTUAL_KEY, Haptic.TAP.constant(24))
        assertEquals(H.CONTEXT_CLICK, Haptic.SELECT.constant(33))
        assertEquals(H.VIRTUAL_KEY, Haptic.TOGGLE_ON.constant(33))
        assertEquals(H.VIRTUAL_KEY, Haptic.TOGGLE_OFF.constant(33))
        assertEquals(H.VIRTUAL_KEY, Haptic.CONFIRM.constant(29))
        assertEquals(H.CONTEXT_CLICK, Haptic.THRESHOLD.constant(33))
    }

    @Test
    fun oneTouchPlaysOneHaptic() {
        val gate = HapticGate(windowMs = 60)
        assertTrue(gate.pass(1_000))
        assertFalse("the switch inside a tapped row", gate.pass(1_030))
        assertTrue("the next tap", gate.pass(1_100))
    }

    /** Settings › Accessibility › Haptic feedback off: no touch plays one. */
    @Test
    fun switchedOffNothingPlays() {
        var on = false
        val gate = HapticGate(windowMs = 60) { on }
        assertFalse(gate.pass(1_000))
        on = true
        assertTrue("on again", gate.pass(2_000))
    }

    /** A plain click listener would be a tap without a haptic; [whenTapped] is the one way in. */
    @Test
    fun everyTapGoesThroughWhenTapped() {
        val raw = File("src/main/kotlin").walk()
            .filter { it.extension == "kt" && it.name != "Haptics.kt" }
            .flatMap { f ->
                f.readLines().withIndex()
                    .filter { (_, line) -> "setOnClickListener" in line && "setOnClickListener(null)" !in line }
                    .map { (i, _) -> "${f.name}:${i + 1}" }
            }
            .toList()
        assertEquals("taps without a haptic", emptyList<String>(), raw)
    }
}
