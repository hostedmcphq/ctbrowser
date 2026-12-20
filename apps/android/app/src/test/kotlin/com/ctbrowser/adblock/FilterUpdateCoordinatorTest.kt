package com.ctbrowser.adblock

import com.ctbrowser.FakeCore
import com.ctbrowser.core.Http
import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** The core decides what the data saver holds back; it needs to know what the network costs. */
class FilterUpdateCoordinatorTest {
    private val fake = FakeCore().apply { on("filters.planUpdate") { JSONArray() } }
    private var metered = false
    private val updates = FilterUpdateCoordinator(fake.core, Http("test")) { metered }

    private fun update(force: Boolean) {
        val done = CountDownLatch(1)
        updates.update(force) { done.countDown() }
        assertTrue(done.await(10, TimeUnit.SECONDS))
    }

    @Test
    fun everyPlanNamesTheNetworkOfThatMoment() {
        update(force = false)
        metered = true
        update(force = false)
        update(force = true)
        assertEquals(
            listOf(false to false, false to true, true to true),
            fake.called("filters.planUpdate").map { it.getBoolean("force") to it.getBoolean("metered") },
        )
    }
}
