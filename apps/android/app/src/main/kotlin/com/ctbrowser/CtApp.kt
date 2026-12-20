package com.ctbrowser

import android.app.Application
import android.util.Log
import com.ctbrowser.adblock.AdblockStatusStore
import com.ctbrowser.adblock.FilterUpdateCoordinator
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.Core
import com.ctbrowser.core.CoreExecutor
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.core.Http
import com.ctbrowser.settings.SettingsStore
import org.json.JSONObject
import java.util.Locale
import java.util.TimeZone

/** Opens the core before the first frame and holds the app graph (docs/01 §5.1, §6.1). */
class CtApp : Application() {
    lateinit var graph: AppGraph
        private set

    /** `InitResult` JSON; `first_run` decides whether the filter update is forced. */
    var init: JSONObject = JSONObject()
        private set

    companion object {
        /** The agent of the requests the app makes itself, not the pages': name, version and site. */
        fun userAgent(versionName: String): String = "CTBrowser/$versionName (+https://ctbrowser.com)"
    }

    override fun attachBaseContext(base: android.content.Context) = super.attachBaseContext(com.ctbrowser.settings.Language.wrap(base))

    override fun onCreate() {
        super.onCreate()
        com.ctbrowser.ui.Strings.res = resources
        val start = System.nanoTime()
        val ram = DeviceInfo.totalRamMb(this)
        val config = JSONObject()
            .put("data_dir", filesDir.path)
            .put("flavor", BuildConfig.FLAVOR_NAME)
            .put("locale", Locale.getDefault().toLanguageTag())
            .put("country", DeviceInfo.country(this))
            .put("total_ram_mb", ram)
            .put("utc_offset_minutes", TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60_000)
        init = runCatching { Core.unwrap(CtCore.initCore(config.toString())) as JSONObject }
            .getOrElse { Log.e("CT", "initCore failed", it); JSONObject() }
        // Settings decide the theme and bar of the first frame: one direct read, before any
        // other core work exists (the dispatcher otherwise never runs on the main thread).
        val settings = runCatching { Core.unwrap(CtCore.call("settings.getSettings", "{}")) as JSONObject }.getOrElse { JSONObject() }
        Log.i("CT_START", "initCore+settings ms=${(System.nanoTime() - start) / 1_000_000}")
        graph = AppGraph(this, settings, profiles(), ram)
        if (com.ctbrowser.core.Bench.ON) com.ctbrowser.core.Bench.mark("app_created")
    }

    /**
     * `profiles.list` for the first frame's tabs, icons and avatar. A WebView without profiles (an
     * older one put back) starts in Main: another profile's tabs would use Main's logins.
     */
    private fun profiles(): JSONObject = runCatching {
        fun list() = Core.unwrap(CtCore.call("profiles.list", "{}")) as JSONObject
        val now = list()
        val main = com.ctbrowser.profiles.Profiles.MAIN
        if (now.optString("active") == main || DeviceInfo.multiProfile) return@runCatching now
        Core.unwrap(CtCore.call("profiles.switch", JSONObject().put("id", main).toString()))
        list()
    }.getOrElse { JSONObject() }
}

/** Manual DI (docs/01 §6.1). */
class AppGraph(app: CtApp, settings: JSONObject, profiles: JSONObject, val totalRamMb: Int) {
    val executor = CoreExecutor()
    val core = Core(executor)
    val http = Http(CtApp.userAgent(BuildConfig.VERSION_NAME)).also { it.proxy = { secureDns.proxyForApp() } }
    val settings = SettingsStore(core, settings)
    val profiles = com.ctbrowser.profiles.Profiles(core, app.filesDir, profiles)
    val filters = FilterUpdateCoordinator(core, http) {
        app.getSystemService(android.net.ConnectivityManager::class.java)?.isActiveNetworkMetered ?: false
    }
    val adblock = AdblockStatusStore(core, filters)
    val downloads = com.ctbrowser.downloads.DownloadGateway(app, core, this.profiles)
    /** Process wide like WebView's proxy setting; applied by the browser before its first page. */
    val secureDns = com.ctbrowser.net.SecureDns { r -> android.os.Handler(android.os.Looper.getMainLooper()).post(r) }
    val genericScript: String = app.assets.open("js/generic_hide.js").bufferedReader().use { it.readText() }

    /** Process scope: tabs outlive a recreated Activity (theme change); WebViews do not. */
    val tabs = com.ctbrowser.tabs.TabStore(core, totalRamMb, this.settings.maxLiveTabs, app.filesDir,
        this.profiles.active.id, this.profiles.dir(this.profiles.active.id)).apply {
        desktopByDefault = this@AppGraph.settings.desktopModeDefault
    }
}
