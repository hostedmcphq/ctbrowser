package com.ctbrowser.adblock

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.os.Build
import com.ctbrowser.CtApp

/**
 * The filter lists update about once a day while the app is closed (docs/superpowers/specs/
 * 2026-12-19-five-features-design.md §2). The same path as app start: Rust decides what is due
 * and checks what arrives (ADR-26). Not persisted, so no boot permission: after a reboot the
 * next app start schedules it again.
 */
class FilterUpdateJob : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        val graph = (application as CtApp).graph
        // No page has started in this process: the lists still come through Secure DNS (docs/09 §10.4).
        graph.secureDns.prepareForApp(graph.settings.secureDns, graph.settings.secureDnsStrict)
        graph.filters.update(force = false) { jobFinished(params, false) }
        return true
    }

    /** The system wants the job gone (network lost): the next period tries again. */
    override fun onStopJob(params: JobParameters): Boolean = false

    companion object {
        const val JOB_ID = 4201
        const val PERIOD_MS = 24L * 60 * 60 * 1000

        /** Once per app start; a job already waiting with the same period is left alone. */
        fun schedule(context: Context) {
            val jobs = context.getSystemService(JobScheduler::class.java) ?: return
            val pending = jobs.getPendingJob(JOB_ID)
            if (pending != null && pending.intervalMillis == PERIOD_MS) return
            val builder = JobInfo.Builder(JOB_ID, ComponentName(context, FilterUpdateJob::class.java))
                .setPeriodic(PERIOD_MS)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPersisted(false)
            // API 26+; on Android 7 the job runs whatever the battery level.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) builder.setRequiresBatteryNotLow(true)
            val job = builder.build()
            runCatching { jobs.schedule(job) }
        }
    }
}
