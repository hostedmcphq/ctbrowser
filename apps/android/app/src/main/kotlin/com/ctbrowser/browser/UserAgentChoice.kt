package com.ctbrowser.browser

/**
 * The user agent a page gets, with the client hints that go with it: [platform] and [mobile]
 * (`Sec-CH-UA-Platform`, `Sec-CH-UA-Mobile`), and [desktop] for the wide layout.
 */
data class PageUa(val ua: String, val desktop: Boolean, val platform: String, val mobile: Boolean)

/** User agent per site (docs/decisions/2026-12-07-setelan-via.md §5.2). */
object UserAgentChoice {
    /**
     * The site's [choice] (`""`, `desktop`, `iphone`, `android`, `custom:<text>`) against the tab's
     * Desktop site switch: the switch wins once the person flipped it on this tab
     * ([desktopChosen]); the site's choice wins over Desktop site by default ([tabDesktop]
     * without [desktopChosen]). [presets] are the core's (`sites.userAgentPresets`); on Android
     * the `android` choice is the device's own string.
     */
    fun userAgentFor(
        choice: String,
        deviceUa: String,
        desktopUa: String,
        presets: Map<String, String>,
        desktopChosen: Boolean,
        tabDesktop: Boolean,
    ): PageUa {
        val device = PageUa(deviceUa, desktop = false, platform = "Android", mobile = true)
        val desktop = PageUa(desktopUa, desktop = true, platform = "Linux", mobile = false)
        val byTab = if (tabDesktop) desktop else device
        if (desktopChosen) return byTab
        val custom = choice.removePrefix("custom:").trim()
        return when {
            choice == "desktop" -> desktop
            choice == "android" -> device
            choice == "iphone" -> presets["iphone"]?.let { PageUa(it, desktop = false, platform = "iOS", mobile = true) } ?: byTab
            choice.startsWith("custom:") && custom.isNotEmpty() ->
                PageUa(custom, desktop = false, platform = platformOf(custom), mobile = " Mobile" in custom || custom.contains("Mobile/"))
            else -> byTab
        }
    }

    /** The platform a written user agent names, for `Sec-CH-UA-Platform`. */
    private fun platformOf(ua: String) = when {
        "iPhone" in ua || "iPad" in ua -> "iOS"
        "Windows" in ua -> "Windows"
        "Macintosh" in ua -> "macOS"
        "CrOS" in ua -> "Chrome OS"
        "X11" in ua -> "Linux"
        else -> "Android"
    }
}
