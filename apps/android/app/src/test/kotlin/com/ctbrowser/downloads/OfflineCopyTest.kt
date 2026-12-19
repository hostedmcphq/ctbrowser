package com.ctbrowser.downloads

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** Saved pages as the WebView opens them: download ids start at 1 in every profile. */
class OfflineCopyTest {
    @get:Rule val dir = TemporaryFolder()
    private val work = "0f8fad5b-d9cb-469f-a165-70867728950e"

    @Test
    fun everyProfileHasItsOwnCopy() {
        assertEquals("Main keeps the names it had", "3.mht", DownloadGateway.offlineName("main", 3))
        assertNotEquals(DownloadGateway.offlineName("main", 3), DownloadGateway.offlineName(work, 3))
    }

    @Test
    fun aDeletedProfileTakesItsCopies() {
        val offline = dir.newFolder(DownloadGateway.OFFLINE_DIR)
        val names = listOf(DownloadGateway.offlineName("main", 3), DownloadGateway.offlineName("other", 3),
            "$work-3.mht", "$work-12.mht")
        for (n in names) File(offline, n).writeText("x")
        DownloadGateway.forgetOffline(dir.root, work)
        assertEquals(names.take(2).toSet(), offline.list()!!.toSet())
        DownloadGateway.forgetOffline(File(dir.root, "none"), work)
    }
}
