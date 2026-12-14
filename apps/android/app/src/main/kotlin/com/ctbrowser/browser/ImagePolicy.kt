package com.ctbrowser.browser

import com.ctbrowser.settings.PermissionState

/** Images (docs/decisions/2026-12-07-setelan-via.md §5.5). */
object ImagePolicy {
    /**
     * The site's state from the core (`SitePermission.Images`): Allow or Block decide; Default
     * means "Only on Wi-Fi", which blocks on a [metered] network.
     */
    fun blocks(state: PermissionState, metered: Boolean): Boolean =
        state == PermissionState.Block || (state == PermissionState.Default && metered)
}
