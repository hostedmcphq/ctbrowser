package com.ctbrowser.browser

import android.app.Activity
import android.content.Context
import com.google.android.play.core.review.ReviewManagerFactory

/**
 * Google Play's own rating dialog (docs/06 §18): stars inside the app, on the new tab page. Asked
 * when the app is [AFTER_DAYS] days old, has blocked [AFTER_BLOCKED] requests in a year, has been
 * open [AFTER_FOREGROUND_MS] this time (not at launch), and at most every [EVERY_DAYS] days. Play
 * keeps its own quota and may show nothing; outside Google Play nothing shows.
 */
object ReviewPrompt {
    const val AFTER_DAYS = 3L
    const val AFTER_BLOCKED = 100
    const val EVERY_DAYS = 30L
    const val AFTER_FOREGROUND_MS = 120_000L
    private const val DAY = 86_400_000L
    private const val PREFS = "review"
    private const val ASKED_AT = "asked_at"

    fun due(installedAt: Long, now: Long, askedAt: Long, foregroundMs: Long, blocked: Int): Boolean =
        installedAt != Long.MAX_VALUE && now - installedAt >= AFTER_DAYS * DAY && blocked >= AFTER_BLOCKED &&
            foregroundMs >= AFTER_FOREGROUND_MS && (askedAt == 0L || now - askedAt >= EVERY_DAYS * DAY)

    fun askedAt(context: Context): Long = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getLong(ASKED_AT, 0L)

    fun ask(activity: Activity) {
        activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putLong(ASKED_AT, System.currentTimeMillis()).apply()
        val manager = ReviewManagerFactory.create(activity)
        manager.requestReviewFlow().addOnCompleteListener { task ->
            if (task.isSuccessful && !activity.isFinishing) manager.launchReviewFlow(activity, task.result)
        }
    }
}
