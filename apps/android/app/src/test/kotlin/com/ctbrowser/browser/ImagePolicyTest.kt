package com.ctbrowser.browser

import com.ctbrowser.settings.PermissionState
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** docs/decisions/2026-12-07-setelan-via.md §5.5: the site's choice wins, then the network. */
class ImagePolicyTest {
    @Test
    fun siteAllowLoadsImagesEvenOnMobileData() {
        assertFalse(ImagePolicy.blocks(PermissionState.Allow, metered = true))
    }

    @Test
    fun siteBlockBlocksImagesEvenOnWifi() {
        assertTrue(ImagePolicy.blocks(PermissionState.Block, metered = false))
    }

    @Test
    fun onlyOnWifiBlocksOnlyOnAMeteredNetwork() {
        assertTrue(ImagePolicy.blocks(PermissionState.Default, metered = true))
        assertFalse(ImagePolicy.blocks(PermissionState.Default, metered = false))
    }
}
