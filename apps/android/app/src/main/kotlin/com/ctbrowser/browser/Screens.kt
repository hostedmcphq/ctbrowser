package com.ctbrowser.browser

import com.ctbrowser.adblock.AdblockSettingsScreen
import com.ctbrowser.adblock.FilterListsScreen
import com.ctbrowser.bookmarks.BookmarksScreen
import com.ctbrowser.history.ClearDataScreen
import com.ctbrowser.history.HistoryScreen
import com.ctbrowser.history.RecentTabsScreen
import com.ctbrowser.settings.SettingsScreen
import com.ctbrowser.tabs.TabSwitcherScreen

/** Screens over the browser by name (docs/06 §6). */
object Screens {
    fun open(activity: BrowserActivity, name: String, animate: Boolean = true) {
        val p = activity.palette
        val screen = when (name) {
            "tabs" -> TabSwitcherScreen(activity, p)
            "settings" -> SettingsScreen(activity)
            "adblock" -> AdblockSettingsScreen(activity)
            "filters" -> FilterListsScreen(activity)
            "my_filters" -> com.ctbrowser.adblock.MyFiltersScreen(activity)
            "my_scripts" -> com.ctbrowser.adblock.MyScriptsScreen(activity)
            "bookmarks" -> BookmarksScreen(activity)
            "reading_list" -> com.ctbrowser.bookmarks.ReadingListScreen(activity)
            "history" -> HistoryScreen(activity)
            "clear" -> ClearDataScreen(activity)
            "recent" -> RecentTabsScreen(activity)
            "downloads" -> com.ctbrowser.downloads.DownloadsScreen(activity)
            "profiles" -> com.ctbrowser.profiles.ProfilesScreen(activity)
            "site_settings" -> com.ctbrowser.settings.SiteSettingsScreen(activity)
            "about" -> com.ctbrowser.settings.AboutScreen(activity)
            "licences" -> com.ctbrowser.settings.LicencesScreen(activity)
            "list_credits" -> com.ctbrowser.settings.ListCreditsScreen(activity)
            "diagnostics" -> com.ctbrowser.settings.DiagnosticsScreen(activity)
            // About the page of the active tab (⋮ › Report a broken site).
            "report" -> com.ctbrowser.settings.DiagnosticsScreen(activity, com.ctbrowser.settings.Diagnostics.Page.of(activity))
            else -> when {
                name.startsWith("site:") -> com.ctbrowser.settings.SiteDetailScreen(activity, name.removePrefix("site:"))
                name.startsWith("settings:") -> SettingsScreen(activity, name.removePrefix("settings:"))
                // licence:<group>:<index> in assets/licenses.json
                name.startsWith("licence:") -> name.split(':').let { com.ctbrowser.settings.LicenceScreen(activity, it[1].toInt(), it[2].toInt()) }
                else -> return
            }
        }
        activity.navigator.push(screen, name, animate)
    }

    /** The menu star: saves the page at once, or edits the saved bookmark (docs/09 §2.5). */
    fun bookmarkStar(activity: BrowserActivity, url: String, title: String) =
        com.ctbrowser.bookmarks.bookmarkStar(activity, url, title)
}
