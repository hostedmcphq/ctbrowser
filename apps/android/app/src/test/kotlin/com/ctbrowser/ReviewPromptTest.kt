package com.ctbrowser

import com.ctbrowser.browser.ReviewPrompt
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ReviewPromptTest {
    private val day = 86_400_000L
    private val installed = 1_000_000_000_000L
    private val now = installed + 10 * day

    private fun due(
        installedAt: Long = installed,
        at: Long = now,
        askedAt: Long = 0,
        foregroundMs: Long = 5 * 60_000,
        blocked: Int = 500,
    ) = ReviewPrompt.due(installedAt, at, askedAt, foregroundMs, blocked)

    @Test fun dueAfterThreeDaysAHundredBlockedAndTwoMinutesOfUse() {
        assertTrue(due(at = installed + 3 * day, foregroundMs = 120_000, blocked = 100))
    }

    @Test fun notInTheFirstThreeDays() = assertFalse(due(at = installed + 3 * day - 1))

    @Test fun notBeforeAHundredBlocked() = assertFalse(due(blocked = 99))

    @Test fun notInTheFirstTwoMinutesOfASession() = assertFalse(due(foregroundMs = 119_999))

    @Test fun onceInThirtyDays() {
        assertFalse(due(askedAt = now - 30 * day + 1))
        assertTrue(due(askedAt = now - 30 * day))
    }

    @Test fun anUnknownInstallTimeIsNeverDue() = assertFalse(due(installedAt = Long.MAX_VALUE))
}
