package com.ctbrowser

import android.app.job.JobInfo
import android.app.job.JobScheduler
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.adblock.FilterUpdateJob
import com.ctbrowser.browser.BrowserActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** The daily filter update while the app is closed (docs/superpowers/specs/2026-12-19-five-features-design.md §2). */
@RunWith(AndroidJUnit4::class)
class FilterUpdateJobTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()
    private val jobs get() = app.getSystemService(JobScheduler::class.java)!!

    @Before
    fun pastWelcome() {
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", true) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)
    }

    @Test
    fun theAppSchedulesADailyJobOnAnyNetwork() {
        jobs.cancel(FilterUpdateJob.JOB_ID)
        ActivityScenario.launch(BrowserActivity::class.java).use {
            val deadline = SystemClock.uptimeMillis() + 10_000
            while (jobs.getPendingJob(FilterUpdateJob.JOB_ID) == null && SystemClock.uptimeMillis() < deadline) SystemClock.sleep(200)
            val job = jobs.getPendingJob(FilterUpdateJob.JOB_ID)
            assertNotNull("scheduled after the first frame", job)
            assertEquals(24L * 60 * 60 * 1000, job!!.intervalMillis)
            assertEquals(JobInfo.NETWORK_TYPE_ANY, job.networkType)
            assertTrue(job.isRequireBatteryNotLow)
            assertTrue("no boot permission needed", !job.isPersisted)
        }
    }

    @Test
    fun theJobRunsAndFinishes() {
        FilterUpdateJob.schedule(app)
        val pkg = app.packageName
        shell("cmd jobscheduler run -f $pkg ${FilterUpdateJob.JOB_ID}")
        // "active" while onStartJob's update runs; it ends with jobFinished, and the process lives on.
        val deadline = SystemClock.uptimeMillis() + 60_000
        var state = shell("cmd jobscheduler get-job-state $pkg ${FilterUpdateJob.JOB_ID}")
        while ("active" in state && SystemClock.uptimeMillis() < deadline) {
            SystemClock.sleep(500)
            state = shell("cmd jobscheduler get-job-state $pkg ${FilterUpdateJob.JOB_ID}")
        }
        assertTrue("the job finished: $state", "active" !in state)
        assertNotNull("still scheduled for the next day", jobs.getPendingJob(FilterUpdateJob.JOB_ID))
    }

    private fun shell(command: String): String {
        val fd = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)
        return ParcelFileDescriptor.AutoCloseInputStream(fd).bufferedReader().use { it.readText() }.trim()
    }
}
