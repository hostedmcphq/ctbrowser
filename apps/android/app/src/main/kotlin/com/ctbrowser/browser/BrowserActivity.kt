package com.ctbrowser.browser

import com.ctbrowser.core.Bench
import android.annotation.SuppressLint
import android.content.ComponentCallbacks2
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.WindowManager
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.widget.FrameLayout
import android.widget.LinearLayout
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout
import com.ctbrowser.CtApp
import com.ctbrowser.R
import com.ctbrowser.settings.ClearOnExit
import com.ctbrowser.settings.PermissionState
import com.ctbrowser.settings.SitePermission
import com.ctbrowser.settings.SitePolicy
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.onboarding.WelcomeScreen
import com.ctbrowser.tabs.GroupStrip
import com.ctbrowser.tabs.Opener
import com.ctbrowser.tabs.Tab
import com.ctbrowser.tabs.TabStore
import com.ctbrowser.tabs.addToGroupSheet
import com.ctbrowser.tabs.groupSheet
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.Navigator
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.PopupMenu
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.Snack
import com.ctbrowser.ui.Theme
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.haptic
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.text
import org.json.JSONObject
import com.ctbrowser.profiles.Profiles
import com.ctbrowser.profiles.profileSheet
import com.ctbrowser.ui.t

/** `pauseTimers` is global and outlives an activity: the next one resumes what this one paused. */
private var timersPaused = false
/** When [BrowserActivity.trimWebCache] last counted the WebView cache (elapsed realtime). */
private var cacheCheckedAt = 0L

/**
 * The browser shell (docs/06 §6, §8): the bar (top or bottom), every live tab's WebView with only
 * the active one shown, the new tab page, warnings, suggestions, and screens stacked on top by
 * [Navigator]. WebViews sit directly in the View hierarchy (ADR-24); the chrome stays fixed
 * while scrolling (ADR-21).
 */
class BrowserActivity : ComponentActivity(), TabStore.Host {
    val graph by lazy { (application as CtApp).graph }
    private val downloads by lazy { DownloadFlow(this) }
    private val permissions by lazy { PermissionBroker(this) }
    private val pageActions by lazy { PageActions(this) }
    internal val picker by lazy { ElementPicker(this) }
    internal val pageShot by lazy { PageShot(this) }
    private var findBar: FindBar? = null
    private var findTabId: String? = null
    private val tabs get() = graph.tabs
    lateinit var palette: Palette
        private set
    private lateinit var root: FrameLayout
    private lateinit var column: LinearLayout
    private lateinit var barBox: FrameLayout
    private lateinit var bar: TopBar
    private lateinit var omnibox: OmniboxView
    private lateinit var progress: ProgressLine
    private lateinit var groupStrip: GroupStrip
    private lateinit var content: FrameLayout
    private lateinit var refresh: SwipeRefreshLayout
    private lateinit var webHost: FrameLayout
    private lateinit var ntp: NewTabView
    private var incognitoIntro: IncognitoIntroView? = null
    private lateinit var overlay: FrameLayout
    private lateinit var suggestions: SuggestionsView
    lateinit var navigator: Navigator
        private set
    private lateinit var scripts: HostScripts
    lateinit var webviews: TabWebViews
        private set
    private lateinit var omniboxStore: OmniboxStore
    private val main = Handler(Looper.getMainLooper())
    private var barAtBottom = false
    private var shownIncognito: Boolean? = null
    private var pageSearchVisible = true
    private var overlayKey: String? = null
    /** Hides the toolbar while the page scrolls (§5.6); made with the views. */
    private var barHider: BarHider? = null
    /** The tab and load the bar was last shown for: a new one shows it again. */
    private var barFor: String? = null
    private var barLoading = false
    /** The keyboard is up (edge to edge insets). */
    private var imeShown = false
    /** Watches for the network while the active tab shows the offline page. */
    private var onlineWatch: OnlineWatch? = null
    private var meteredWatch: MeteredWatch? = null
    private var ntpShownFor: String? = ""
    private var customView: View? = null
    private var customCallback: WebChromeClient.CustomViewCallback? = null
    private var engineGeneration = -1

    private val onTabs = { render() }
    private val onPage = { t: Tab -> if (t.id == tabs.activeId) pageChanged(t) }
    private val onSettings = { s: JSONObject -> settingsChanged(s) }
    private val onAdblock = { adblockChanged() }

    // ---------- lifecycle ----------

    override fun attachBaseContext(newBase: android.content.Context) = super.attachBaseContext(com.ctbrowser.settings.Language.wrap(newBase))

    override fun onCreate(savedInstanceState: Bundle?) {
        if (Bench.ON) Bench.mark("activity_create")
        super.onCreate(savedInstanceState)
        com.ctbrowser.ui.Strings.res = resources
        palette = Theme.palette(this)
        com.ctbrowser.ui.HapticSwitch.on = graph.settings.haptics
        barAtBottom = graph.settings.addressBarBottom
        scripts = HostScripts(graph.core, graph.genericScript)
        // Before any WebView loads: WebView's proxy decides how pages look up names (ADR-22).
        graph.secureDns.apply(graph.settings.secureDns, graph.settings.secureDnsStrict)
        if (Bench.ON) Bench.mark("secure_dns")
        webviews = TabWebViews(this, graph.core, graph.http, tabs, scripts, certBypass, graph.settings, graph.profiles) { palette.dark }
        val metered = MeteredWatch(this) { webviews.networkChanged() }
        meteredWatch = metered
        webviews.metered = { metered.metered }
        wirePageCallbacks()
        omniboxStore = OmniboxStore(graph.core, graph.http, this)
        if (Bench.ON) Bench.mark("before_ui")
        // Edge to edge on every Android version; edgeToEdge() pads for the bars.
        enableEdgeToEdge()
        setContentView(buildUi())
        watchFirstFrame()
        edgeToEdge()
        if (Bench.ON) {
            Bench.mark("ui_built")
            window.decorView.viewTreeObserver.addOnDrawListener(object : android.view.ViewTreeObserver.OnDrawListener {
                var first = true
                override fun onDraw() {
                    if (first) { first = false; Bench.mark("first_draw") }
                }
            })
        }
        KeyboardFocus(window.decorView as ViewGroup) { (if (navigator.isEmpty) chromePalette() else palette).accent }.install()
        tabs.host = this
        tabs.addTabsListener(onTabs)
        tabs.addPageListener(onPage)
        graph.settings.addListener(onSettings)
        graph.adblock.addListener(onAdblock)
        graph.downloads.addListener(downloads.onCompleted)
        engineGeneration = graph.adblock.generation
        backCallback()

        // A recreated Activity (theme change) keeps its intent: its link is already open.
        val link = if (savedInstanceState != null) null else intent?.takeIf { it.action == Intent.ACTION_VIEW }?.dataString
        val shortcut = if (savedInstanceState != null) null else intent?.action?.takeIf { it in SHORTCUT_ACTIONS }
        // A link from another app, timed in dev builds (docs/09 §8): to its tab's first paint and load.
        if (Bench.ON && link != null) { Bench.mark("link"); Bench.loadBegin(link) }
        if (tabs.tabs.isEmpty()) {
            // Clear data on exit: on a cold start the data goes before tabs come back (§5.3).
            if (graph.settings.clearOnExit) {
                ClearOnExit.clear(this, ClearOnExit.types(graph.settings.clearOnExitTypes)) { startTabs(link, shortcut) }
            } else {
                startTabs(link, shortcut)
            }
        } else {
            tabs.reattach()
            link?.let {
                openInNewTab(it, incognito = false)
                if (Bench.ON) Bench.loadTab = tabs.activeId
            }
            render()
            shortcut?.let { launcherShortcut(it) }
            tabsStarted()
        }
        if (!graph.settings.onboardingDone) {
            navigator.push(WelcomeScreen(this, palette, graph.core, graph.settings, graph.adblock) {
                navigator.pop()
                // Then the system's own "default browser" dialog (owner, 19 December 2026).
                DeviceInfo.browserRoleIntent(this)?.let { askForRole(it) {} }
            })
        }
        // The screens that were open before a recreate (theme change) come back, without sliding in.
        savedInstanceState?.getStringArrayList(STATE_SCREENS)?.forEach { Screens.open(this, it, animate = false) }
        if (Bench.ON) Bench.mark("activity_created")
        // After the first frame: the engine and list updates.
        root.post {
            graph.adblock.start(firstRun = (application as CtApp).init.optBoolean("first_run"))
            com.ctbrowser.adblock.FilterUpdateJob.schedule(this)
            graph.executor.execute { PageActions.cleanShared(cacheDir) }
        }
    }

    /** Tabs from the saved session, then the link or shortcut that started the app. */
    private fun startTabs(link: String?, shortcut: String?) {
        tabs.restore(graph.settings.restoreTabs) {
            // Pages wait until WebView uses the Secure DNS proxy, so no name leaks at start.
            graph.secureDns.whenReady {
                if (Bench.ON) Bench.mark("secure_dns_ready")
                link?.let {
                    openInNewTab(it, incognito = false)
                    if (Bench.ON) Bench.loadTab = tabs.activeId
                }
                render()
                shortcut?.let { launcherShortcut(it) }
                tabsStarted()
            }
        }
    }

    /**
     * False until the saved tabs are back and WebView uses the Secure DNS proxy. A link or
     * shortcut that comes sooner waits for it: when the system restarts the app for a link, the
     * link arrives through [onNewIntent] while the session still loads, and the restored tabs
     * would otherwise take the front back from it.
     */
    private var started = false
    private val afterStart = ArrayList<() -> Unit>()

    private fun whenStarted(action: () -> Unit) {
        if (started) action() else afterStart += action
    }

    private fun tabsStarted() {
        started = true
        afterStart.toList().also { afterStart.clear() }.forEach { it() }
    }

    // ---------- profiles (docs/superpowers/specs/2026-12-19-profiles-design.md) ----------

    /** The new tab page's avatar after a change of profile, its name or its colour. */
    fun showProfile() = ntp.showProfile(graph.profiles.active.takeIf { graph.profiles.supported })

    /**
     * The whole browser in profile [id], its tabs as they were left; [done] runs there. Incognito
     * tabs belong to no profile and close, so with one open the person is asked first.
     */
    fun switchProfile(id: String, done: () -> Unit = {}) {
        if (id == graph.profiles.active.id) return done()
        if (tabs.tabs.none { it.incognito }) return enterProfile(id, done)
        confirmSheet(this, palette, t(R.string.switch_profile), t(R.string.switching_closes_incognito), t(R.string.switch_profile), destructive = false, res = R.drawable.ic_visibility_off) {
            enterProfile(id, done)
        }
    }

    private fun enterProfile(id: String, done: () -> Unit) {
        if (!started) return whenStarted { enterProfile(id, done) }
        started = false // a link from another app waits for the new profile's tabs
        stopEditing()
        closeFind()
        navigator.popAll()
        captureActive()
        // No tap reaches the old tabs while the core changes over (a few milliseconds).
        window.addFlags(WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE)
        val session = tabs.leaveProfile()
        graph.profiles.switch(id, session) { r ->
            window.clearFlags(WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE)
            if (r.isFailure) {
                tabs.stay()
                tabsStarted()
                snack(t(R.string.could_not_change_profile))
                return@switch
            }
            // What this run learned about sites belongs to the old profile.
            certBypass.clear()
            webviews.httpAllowed.clear()
            webviews.documentAllowed.clear()
            scripts.reset()
            incognitoLocked = false
            val reopen = !graph.profiles.firstOpen(id) || graph.settings.restoreTabs
            tabs.enterProfile(id, graph.profiles.dir(id), r.getOrNull(), reopen) {
                ntpShownFor = "" // read the new tab page again, even for the same kind of page
                showProfile()
                render()
                tabsStarted()
                done()
            }
        }
    }

    /**
     * Exit in the menu (docs/decisions/2026-12-07-setelan-via.md §5.3): "Clearing…" while the
     * chosen data goes, then the app closes and leaves the recent apps.
     */
    fun exitAndClear() {
        if (isFinishing) return
        stopEditing()
        navigator.popAll()
        snack(t(R.string.clearing))
        ClearOnExit.clear(this, ClearOnExit.types(graph.settings.clearOnExitTypes)) { finishAndRemoveTask() }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putStringArrayList(STATE_SCREENS, ArrayList(navigator.routes))
    }

    @Deprecated("ComponentActivity prefers the Activity Result API; requestPermissions still works")
    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == DownloadFlow.REQUEST_STORAGE) {
            downloads.onStoragePermission(grantResults.firstOrNull() == android.content.pm.PackageManager.PERMISSION_GRANTED)
        }
        permissionWaits.remove(requestCode)?.invoke()
    }

    private val permissionWaits = HashMap<Int, () -> Unit>()

    /** Android runtime permissions: asks for the missing ones, then [then] with each one's state. */
    fun withPermissions(perms: List<String>, then: (Map<String, Boolean>) -> Unit) {
        fun state() = perms.associateWith { checkSelfPermission(it) == android.content.pm.PackageManager.PERMISSION_GRANTED }
        val missing = perms.filter { checkSelfPermission(it) != android.content.pm.PackageManager.PERMISSION_GRANTED }
        if (missing.isEmpty()) return then(state())
        val code = nextRequest++
        permissionWaits[code] = { then(state()) }
        requestPermissions(missing.toTypedArray(), code)
    }

    /** This app's page in Android settings, where a refused permission can be turned on. */
    fun openAppSettings() {
        runCatching { startActivity(Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, android.net.Uri.fromParts("package", packageName, null))) }
    }

    private val results = HashMap<Int, (Int, Intent?) -> Unit>()
    private var nextRequest = 100

    /** Starts a system screen (file picker, save dialog) and hands its answer to [onResult]. */
    fun startForResult(intent: Intent, onResult: (resultCode: Int, data: Intent?) -> Unit): Boolean {
        val code = nextRequest++
        results[code] = onResult
        return try {
            @Suppress("DEPRECATION") startActivityForResult(intent, code)
            true
        } catch (_: android.content.ActivityNotFoundException) {
            results.remove(code)
            false
        }
    }

    @Deprecated("Platform API; no AndroidX Activity (ADR-24)")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION") super.onActivityResult(requestCode, resultCode, data)
        results.remove(requestCode)?.invoke(resultCode, data)
    }

    /**
     * `<input type=file>`: the system picker, several files when the page allows it. Pages that
     * take images also get the camera: straight away with `capture`, else next to the picker.
     */
    private fun chooseFiles(callback: android.webkit.ValueCallback<Array<android.net.Uri>>, params: WebChromeClient.FileChooserParams): Boolean {
        val accept = params.acceptTypes.orEmpty().map { it.trim().lowercase() }.filter { it.isNotEmpty() }
        val images = accept.isEmpty() || accept.any { it.startsWith("image/") || it == "*/*" || it in IMAGE_EXTENSIONS }
        val cameraWanted = images && packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_CAMERA_ANY)
        // The app declares CAMERA (pages' getUserMedia), so the camera app needs it granted too.
        if (cameraWanted) withPermissions(listOf(android.Manifest.permission.CAMERA)) { granted ->
            openChooser(callback, params, camera = granted.values.all { it })
        } else openChooser(callback, params, camera = false)
        return true
    }

    private fun openChooser(callback: android.webkit.ValueCallback<Array<android.net.Uri>>, params: WebChromeClient.FileChooserParams, camera: Boolean) {
        val pick = params.createIntent().addCategory(Intent.CATEGORY_OPENABLE)
        if (params.mode == WebChromeClient.FileChooserParams.MODE_OPEN_MULTIPLE) pick.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        val photo = if (camera) photoTarget() else null
        val cameraIntent = photo?.let { (_, uri) ->
            Intent(android.provider.MediaStore.ACTION_IMAGE_CAPTURE).putExtra(android.provider.MediaStore.EXTRA_OUTPUT, uri)
                .addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_READ_URI_PERMISSION)
                .also { it.clipData = android.content.ClipData.newRawUri("", uri) }
        }
        val intent = when {
            cameraIntent != null && params.isCaptureEnabled -> cameraIntent
            cameraIntent != null -> Intent.createChooser(pick, null).putExtra(Intent.EXTRA_INITIAL_INTENTS, arrayOf(cameraIntent))
            else -> pick
        }
        val started = startForResult(intent) { code, data ->
            val clip = data?.clipData?.takeIf { it.itemCount > 0 && it.getItemAt(0).uri != photo?.second }
            callback.onReceiveValue(when {
                code != RESULT_OK -> null
                clip != null -> Array(clip.itemCount) { clip.getItemAt(it).uri }
                data?.data != null -> arrayOf(data.data!!)
                photo != null && photo.first.length() > 0 -> arrayOf(photo.second)
                else -> null
            })
        }
        if (!started) {
            callback.onReceiveValue(null)
            snack(t(R.string.no_app_on_this_phone_can_3))
        }
    }

    /** A new file for the camera app in `cache/capture`; photos older than a day go. */
    private fun photoTarget(): Pair<java.io.File, android.net.Uri>? = runCatching {
        val dir = java.io.File(cacheDir, "capture").apply { mkdirs() }
        val file = java.io.File(dir, "IMG_${System.currentTimeMillis()}.jpg")
        file to androidx.core.content.FileProvider.getUriForFile(this, "$packageName.files", file)
    }.getOrNull()

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (Bench.ON) intent.getStringExtra("bench")?.let { bench(it, intent); return }
        if (intent.action == Intent.ACTION_VIEW) intent.dataString?.let { url ->
            navigator.popAll()
            closeFind()
            if (Bench.ON) { Bench.mark("link"); Bench.loadBegin(url) }
            // Links from other apps and Home screen shortcuts open in a normal tab, as in Chrome.
            whenStarted {
                openInNewTab(url, incognito = false)
                if (Bench.ON) Bench.loadTab = tabs.activeId
            }
        }
        intent.action?.takeIf { it in SHORTCUT_ACTIONS }?.let { action -> whenStarted { launcherShortcut(action) } }
    }

    /**
     * Phone measurements of docs/09 §8, dev builds only (`tool/bench/phone.sh`):
     * `am start -n <pkg>/<activity> --es bench <load|scroll|switch|report|securedns> [--es url <url>] [--es value <v>]`.
     * `scroll` flings the page instead of injecting touches, which HyperOS refuses to adb.
     */
    private fun bench(command: String, intent: Intent) {
        when (command) {
            "load" -> intent.getStringExtra("url")?.let { url ->
                // `cold`: WebView's HTTP cache goes first (one cache for every tab), so the page
                // comes from the network as on a first visit.
                if (intent.hasExtra("cold")) {
                    val web = tabs.tabs.firstNotNullOfOrNull { it.web }
                    if (web != null) web.clearCache(true) else android.webkit.WebView(this).apply { clearCache(true); destroy() }
                }
                Bench.loadBegin(url)
                navigator.popAll()
                // A fresh tab per load; the earlier ones close, so none is still loading.
                val earlier = tabs.tabs.map { it.id }
                Bench.loadTab = tabs.open(url = url).id
                tabs.closeTabs(earlier)
            }
            "adblock" -> {
                val on = intent.getStringExtra("value") != "off"
                graph.settings.set("adblock", on) { Bench.log("adblock ${if (on) "on" else "off"}") }
            }
            "securedns" -> {
                // Cold starts with and without Secure DNS; the earlier choice goes to the log first.
                val value = intent.getStringExtra("value") ?: return Bench.log("securedns: no value")
                Bench.log("securedns was ${graph.settings.secureDns}")
                graph.settings.set("secure_dns", value) { Bench.log("securedns $value") }
            }
            "report" -> Bench.interceptReport(intent.getStringExtra("label") ?: "")
            "replay" -> Thread({ Bench.replay() }, "ct-bench").start()
            "scroll" -> {
                val web = tabs.active?.web ?: return Bench.log("scroll: no page")
                val velocity = resources.displayMetrics.heightPixels * 3
                // 12 flings, 8 down and 4 up, as the swipes of ADR-21.
                val flings = List(8) { 1 } + List(4) { -1 }
                flings.forEachIndexed { i, dir -> root.postDelayed({ web.flingScroll(0, dir * velocity) }, i * 900L) }
                root.postDelayed({ Bench.log("scroll done") }, flings.size * 900L + 600)
            }
            "switch" -> {
                val live = tabs.tabs.filter { !it.incognito && it.web != null }.map { it.id }.takeLast(2)
                if (live.size < 2) return Bench.log("switch: needs two live tabs")
                val times = ArrayList<Long>()
                fun step(i: Int) {
                    if (i == 10) return Bench.log("switch live ms=$times")
                    val start = System.nanoTime()
                    tabs.activate(live[i % 2])
                    // The second frame callback runs once the frame showing the tab is done.
                    val choreographer = android.view.Choreographer.getInstance()
                    choreographer.postFrameCallback {
                        choreographer.postFrameCallback {
                            times += (System.nanoTime() - start) / 1_000_000
                            root.postDelayed({ step(i + 1) }, 400)
                        }
                    }
                }
                step(0)
            }
        }
    }

    /** Long press on the launcher icon (docs/09 §11.8): a new tab, ready to type. */
    private fun launcherShortcut(action: String) {
        navigator.popAll()
        PopupMenu.dismissTop()
        Sheet.dismissTop()
        closeFind()
        val incognito = action == ACTION_NEW_INCOGNITO_TAB && DeviceInfo.multiProfile
        if (action == ACTION_NEW_INCOGNITO_TAB && !incognito) snack(t(R.string.incognito_needs_a_newer_webview))
        newTab(incognito)
        // The search widget's mic (docs/09 §11.8): the new tab listens at once.
        if (action == ACTION_VOICE_SEARCH) voiceSearch()
    }

    override fun onStart() {
        super.onStart()
        stopped = false
        foregroundSince = SystemClock.elapsedRealtime()
        if (timersPaused) tabs.tabs.firstNotNullOfOrNull { it.web }?.let { it.resumeTimers(); timersPaused = false }
        tabs.active?.web?.onResume()
        if (incognitoLocked) render()
    }

    /**
     * A swipe on the bar (docs/superpowers/specs/2026-12-19-five-features-design.md §4): the next or
     * previous tab of the same kind, its page sliding in from the side it came from (200 ms); past
     * the first or last tab only the bar gives a small bounce.
     */
    private fun swipeTab(step: Int) {
        val next = tabs.neighbour(step) ?: return bar.bounce(step)
        captureActive()
        tabs.activate(next.id)
        if (!Theme.animate()) return
        content.animate().cancel()
        content.translationX = content.width * 0.3f * step
        content.alpha = 0.6f
        content.animate().translationX(0f).alpha(1f).setDuration(200).setInterpolator(com.ctbrowser.ui.EASE_OUT).start()
    }

    override fun onStop() {
        super.onStop()
        stopped = true
        // Read aloud never goes on in the background (docs/superpowers/specs/2026-12-19-five-features-design.md §1);
        // paused, so Play after the return goes on from the paragraph that was reading.
        readAloud?.pause()
        pageShot.interrupt()
        // Away, pages run no timers or animations (docs/09 §2.3 rule 4); pauseTimers holds for every WebView.
        tabs.active?.web?.onPause()
        tabs.tabs.firstNotNullOfOrNull { it.web }?.let { it.pauseTimers(); timersPaused = true }
        trimWebCache()
        // Incognito tabs lock while the app is away (docs/09 §11.4).
        if (graph.settings.incognitoLock && tabs.tabs.any { it.incognito } && IncognitoLock.available(this)) incognitoLocked = true
        // The picture-in-picture window was closed: the video stops with it.
        if (inPip) tabs.active?.web?.evaluateJavascript(PAUSE_MEDIA_JS, null)
        tabs.changed()
        tabs.saveSession()
        graph.executor.execute { runCatching { graph.core.call("init.flush") } }
    }

    /**
     * The WebView's disk cache back under [WebCache.LIMIT], cleared in every profile while the app
     * is away. At most every six hours: counting the cache reads thousands of files.
     */
    private fun trimWebCache() {
        val now = SystemClock.elapsedRealtime()
        if (cacheCheckedAt != 0L && now - cacheCheckedAt < 6 * 3_600_000L) return
        cacheCheckedAt = now
        val dir = cacheDir
        Thread({
            if (WebCache.over(dir)) main.post {
                val incognito = if (tabs.tabs.any { it.incognito }) listOf(Profiles.INCOGNITO) else emptyList()
                if (stopped) graph.profiles.clearWeb(this, graph.profiles.all.map { it.id } + incognito, cookies = false, cache = true)
            }
        }, "web-cache").apply { priority = Thread.MIN_PRIORITY }.start()
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        @Suppress("DEPRECATION")
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW) tabs.freezeBackground()
    }

    override fun onDestroy() {
        main.removeCallbacksAndMessages(null)
        onlineWatch?.stop()
        meteredWatch?.stop()
        graph.downloads.removeListener(downloads.onCompleted)
        tabs.removeTabsListener(onTabs)
        tabs.removePageListener(onPage)
        graph.settings.removeListener(onSettings)
        graph.adblock.removeListener(onAdblock)
        for (t in tabs.tabs) t.web?.let { destroyWebView(t) }
        tabs.detachAll()
        if (tabs.host === this) tabs.host = null
        super.onDestroy()
    }

    // ---------- layout ----------

    private fun buildUi(): View {
        root = FrameLayout(this).apply { setBackgroundColor(palette.paper) }
        column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        omnibox = OmniboxView(this, palette)
        bar = TopBar(this, palette, omnibox)
        bar.home.whenTapped { goHome() }
        bar.newTab.whenTapped { toolbarShortcut() }
        bar.tabs.whenTapped { openSwitcher() }
        bar.tabs.setOnLongClickListener { tabButtonMenu(); true }
        bar.menu.whenTapped { menu() }
        progress = ProgressLine(this).apply { setColor(palette.accent); alpha = 0f }
        barBox = FrameLayout(this)
        barBox.addView(bar, FrameLayout.LayoutParams(MATCH_PARENT, dp(52)))
        barBox.addView(progress, FrameLayout.LayoutParams(MATCH_PARENT, dp(2), Gravity.BOTTOM))
        bar.onSwipe = { step -> swipeTab(step) }
        bar.onPull = { openSwitcher() }
        groupStrip = GroupStrip(this, { tabs.faviconFile(it) },
            onTab = { if (it.id != tabs.activeId) { captureActive(); tabs.activate(it.id) } },
            onTabMenu = { addToGroupSheet(this, chromePalette(), tabs, it) },
            onGroup = { tabs.active?.groupId?.let { openGroup(it) } },
            onAdd = { tabs.active?.let { a -> tabs.openInGroup(null, a, background = false) } },
        ).apply { visibility = View.GONE }

        content = FrameLayout(this)
        webHost = FrameLayout(this)
        refresh = PageRefreshLayout(this).apply {
            setColorSchemeColors(palette.accent)
            setProgressBackgroundColorSchemeColor(palette.paper)
            setOnRefreshListener {
                haptic(Haptic.THRESHOLD)
                tabs.active?.let { webviews.reload(it) } ?: run { isRefreshing = false }
            }
            setOnChildScrollUpCallback { _, _ -> (tabs.active?.web as? TabWebViews.CtWebView)?.scrollsPage ?: ((tabs.active?.web?.scrollY ?: 0) > 0) }
            addView(webHost, MATCH_PARENT, MATCH_PARENT)
        }
        content.addView(refresh, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        ntp = NewTabView(
            this,
            palette,
            graph.core,
            { tabs.faviconFile(it) },
            { navigate(it, typed = false) },
            { omnibox.startEditing() },
            { addHomeShortcut() },
            { anchor, title, url -> homeShortcutMenu(anchor, title, url) },
            { anchor, url, host -> homeSiteHistoryMenu(anchor, url, host) },
        ) { visible ->
            pageSearchVisible = visible
            if (tabs.active?.isNewTab == true && !omnibox.isEditing) bar.showOmnibox(!visible)
        }
        ntp.rating = NewTabView.Rating(
            due = { blocked ->
                val installed = runCatching { packageManager.getPackageInfo(packageName, 0).firstInstallTime }.getOrDefault(Long.MAX_VALUE)
                !stopped && ReviewPrompt.due(installed, System.currentTimeMillis(), ReviewPrompt.askedAt(this),
                    SystemClock.elapsedRealtime() - foregroundSince, blocked)
            },
            ask = { ReviewPrompt.ask(this) },
        )
        content.addView(ntp, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        overlay = FrameLayout(this)
        content.addView(overlay, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        suggestions = SuggestionsView(this, palette).apply { visibility = View.GONE }
        content.addView(suggestions, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        layoutColumn()
        barHider = BarHider(barBox, groupStrip, content, { barAtBottom }) { barState() }
        webviews.onPageScroll = { tab, dy -> if (tab.id == tabs.activeId && !pageShot.running) barHider?.scrolled(dy) }
        root.addView(column, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        navigator = Navigator(root, column)

        omnibox.listener = object : OmniboxView.Listener {
            override fun onEditStart() = startEditing()
            override fun onQuery(text: String, allowInline: Boolean) =
                omniboxStore.query(text, allowInline, tabs.active?.incognito == true, graph.settings.suggestions, graph.settings.trending)
            override fun onSubmit(text: String) = submit(text)
            override fun onSite() = siteSheet()
            override fun onVoice() = voiceSearch()
        }
        omnibox.voiceAvailable = packageManager.queryIntentActivities(Intent(android.speech.RecognizerIntent.ACTION_RECOGNIZE_SPEECH), 0).isNotEmpty()
        // The new tab page: voice in its field, the week card's level and its way to Ad blocking.
        ntp.onVoice = if (omnibox.voiceAvailable) ({ voiceSearch() }) else null
        ntp.level = { graph.settings.filterPreset }
        ntp.onProtection = { openScreen("adblock") }
        ntp.onProfile = { profileSheet(this) }
        // After the first frame: asking WebView for profiles loads it.
        afterFirstFrame += {
            showProfile()
            // Once the page in front is on its way.
            Looper.myQueue().addIdleHandler { graph.profiles.sweep(this); false }
        }
        toolbarPrefs()
        omniboxStore.onChange = { s ->
            omnibox.applyInline(s.query, s.inline)
            val t = tabs.active
            suggestions.show(s, t?.url, t?.title ?: "") { classifyNow(it) }
        }
        suggestions.listener = object : SuggestionsView.Listener {
            override fun openUrl(url: String) = navigate(url, typed = true)
            override fun submitText(text: String) = submit(text)
            override fun fill(text: String) = omnibox.fill(text)
            override fun dismiss() = stopEditing()
            override fun share(url: String, title: String) = DeviceInfo.share(this@BrowserActivity, url, title)
            override fun copied() = snack(t(R.string.link_copied))
            override fun pasteAndGo() = this@BrowserActivity.pasteAndGo()
            override fun insert(text: String) = omnibox.insert(text)
            override fun removeHistory(url: String) {
                graph.core.executor.run({
                    graph.core.call("history.deleteHistoryForUrl", JSONObject().put("url", url))
                }) { result ->
                    result.onFailure { snack(t(R.string.could_not_remove_history_x, it.message.orEmpty())) }
                    refreshSuggestions()
                }
            }
        }
        return root
    }

    private fun layoutColumn() {
        column.removeAllViews()
        (progress.layoutParams as FrameLayout.LayoutParams).gravity = if (barAtBottom) Gravity.TOP else Gravity.BOTTOM
        if (!barAtBottom) column.addView(barBox, LinearLayout.LayoutParams(MATCH_PARENT, dp(52)))
        // The group strip sits between the bar and the page, wherever the bar is.
        if (!barAtBottom) column.addView(groupStrip, LinearLayout.LayoutParams(MATCH_PARENT, dp(44)))
        column.addView(content, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        if (barAtBottom) column.addView(groupStrip, LinearLayout.LayoutParams(MATCH_PARENT, dp(44)))
        if (barAtBottom) column.addView(barBox, LinearLayout.LayoutParams(MATCH_PARENT, dp(52)))
        suggestions.fromBottom = barAtBottom
        bar.pullUp = barAtBottom
        barHider?.reset()
    }

    /** What keeps the toolbar on screen now (docs/decisions/2026-12-07-setelan-via.md §5.6); null without a page. */
    private fun barState(): BarState? {
        val tab = tabs.active ?: return null
        val web = tab.web as? TabWebViews.CtWebView ?: return null
        return BarState(
            atTop = web.scrollY <= 0,
            error = overlayKey != null,
            editing = omnibox.isEditing || findTabId != null,
            keyboard = imeShown,
            shortPage = web.scrollRange <= web.height + dp(52),
            accessibility = getSystemService(android.view.accessibility.AccessibilityManager::class.java)?.isTouchExplorationEnabled == true,
            enabled = graph.settings.hideToolbarOnScroll,
            newTab = tab.isNewTab,
        )
    }

    /**
     * Edge to edge on every Android version (`enableEdgeToEdge`, Play's edge-to-edge checks):
     * pad for the system bars and the keyboard ourselves.
     */
    private fun edgeToEdge() {
        ViewCompat.setOnApplyWindowInsetsListener(root) { _, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
            imeShown = insets.isVisible(WindowInsetsCompat.Type.ime())
            if (imeShown) barHider?.show()
            val bottom = maxOf(bars.bottom, ime.bottom)
            column.setPadding(bars.left, bars.top, bars.right, bottom)
            for (i in 0 until root.childCount) {
                val v = root.getChildAt(i)
                if (v !== column && customView !== v && v.tag != Snack.TAG) v.setPadding(bars.left, bars.top, bars.right, bottom)
            }
            insets
        }
        navigator.onChanged = { root.requestApplyInsets(); systemBars() }
        systemBars()
    }

    /** Status and navigation bar icons dark on light chrome, light on dark or incognito chrome. */
    private fun systemBars() {
        val dark = if (navigator.isEmpty) chromePalette().dark else palette.dark
        WindowCompat.getInsetsController(window, window.decorView).apply {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }
    }

    /** Incognito: the bar turns dark in both themes (DESIGN.md §3 `incognito`). */
    private fun chromePalette(): Palette = if (tabs.active?.incognito == true) Palette.INCOGNITO else palette

    // ---------- rendering ----------

    /** Tabs changed: which tab shows, which WebView, which chrome. */
    private fun render() {
        val tab = tabs.active ?: return
        if (findTabId != null && findTabId != tab.id) closeFind()
        val incognito = tab.incognito
        if (shownIncognito != incognito) {
            shownIncognito = incognito
            val p = chromePalette()
            barBox.setBackgroundColor(p.paper)
            // Behind the status and navigation bars, whose icons follow the chrome (systemBars).
            root.setBackgroundColor(p.paper)
            bar.apply(p)
            progress.setColor(p.accent)
            // No screenshots or recents preview while an incognito tab shows (docs/07 §3).
            if (incognito) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
            else window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
            systemBars()
        }
        bar.tabs.count = tabs.tabs.size
        showLock(incognito && incognitoLocked)
        for (i in 0 until webHost.childCount) {
            val v = webHost.getChildAt(i)
            // A page field of the tab going out of view would keep the keyboard up over the next.
            if (v !== tab.web && v.visibility == View.VISIBLE && v.hasFocus()) {
                getSystemService(android.view.inputmethod.InputMethodManager::class.java)?.hideSoftInputFromWindow(v.windowToken, 0)
            }
            v.visibility = if (v === tab.web) View.VISIBLE else View.INVISIBLE
        }
        pageChanged(tab)
    }

    /** True from leaving the app with incognito tabs and the lock on, until the person unlocks. */
    var incognitoLocked = false
        private set
    private var lockView: View? = null

    /** The lock over the whole browser while the incognito tab in view is locked. */
    private fun showLock(show: Boolean) {
        if (show == (lockView != null)) return
        // What the lock covers is out of TalkBack's reach too.
        column.importantForAccessibility = if (show) View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS else View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
        if (!show) {
            root.removeView(lockView)
            lockView = null
            return
        }
        stopEditing()
        closeFind()
        lockView = IncognitoLockView(this, Palette.INCOGNITO, onUnlock = { unlockIncognito {} }) {
            // Back to the newest normal tab, or a new one.
            val normal = tabs.tabs.filter { !it.incognito }.maxByOrNull { it.lastActiveAt }
            if (normal != null) tabs.activate(normal.id) else tabs.open(incognito = false)
        }.also { root.addView(it, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT)) }
        root.requestApplyInsets()
    }

    /** The system's unlock prompt; incognito tabs show again once it succeeds. */
    fun unlockIncognito(then: () -> Unit) {
        IncognitoLock.unlock(this) { ok ->
            if (!ok) return@unlock
            incognitoLocked = false
            render()
            then()
        }
    }

    /** Settings → Lock incognito tabs: only with a screen lock to unlock with. */
    fun canLockIncognito() = IncognitoLock.available(this)

    /** The active tab's page changed: chrome, counter polling, new tab page, warnings. */
    private fun pageChanged(tab: Tab) {
        pageShot.pageChanged()
        // Behind the HTTPS-first warning the address is the http:// one the person is asked about.
        // The bar shows for another tab, a page that starts, and whatever pins it (§5.6).
        val switched = barFor != tab.id
        val started = tab.loading && (switched || !barLoading)
        if (switched || started || barState()?.let(BarVisibility::pinned) == true) barHider?.show()
        barFor = tab.id
        barLoading = tab.loading
        if (!omnibox.isEditing) omnibox.showUrl(tab.blockedPage ?: tab.httpWarning ?: tab.url, bypassed(tab))
        omnibox.setBlocked(tab.blocked, tab.url == null || CtCore.isSiteEnabled(tab.url!!))
        progress.set(tab.progress, tab.loading)
        if (!tab.loading) refresh.isRefreshing = false
        val group = tabs.group(tab.groupId)
        groupStrip.show(group, group?.let { tabs.groupTabs(it.id) } ?: emptyList(), tab.id, chromePalette())
        if (tab.loading || switched) pollStats()
        val newTab = tab.isNewTab
        // The page is read again each time a tab lands on it (top sites and counts change).
        val ntpFor = if (newTab) tab.id else null
        val privateNtp = newTab && tab.incognito
        if (ntpFor != ntpShownFor) {
            ntpShownFor = ntpFor
            ntp.visibility = if (newTab && !privateNtp) View.VISIBLE else View.GONE
            if (privateNtp && incognitoIntro == null) {
                incognitoIntro = IncognitoIntroView(this).also { content.addView(it, 1, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT)) }
            }
            incognitoIntro?.visibility = if (privateNtp) View.VISIBLE else View.GONE
            // The page under the new tab page stops drawing and leaves the accessibility tree.
            webHost.visibility = if (newTab) View.INVISIBLE else View.VISIBLE
            refresh.isEnabled = !newTab
            if (newTab && !privateNtp) {
                pageSearchVisible = true
                ntp.refresh()
            }
        }
        if (!omnibox.isEditing) bar.showOmnibox(!newTab || privateNtp || !pageSearchVisible)
        if (bar.shortcutKind == "share" || bar.shortcutKind == "bookmark") bar.shortcutEnabled(!newTab && tab.url?.startsWith("http") == true)
        if (bar.shortcutKind == "bookmark") bar.bookmarked(!newTab && tab.url?.let { CtCore.isBookmarked(it) } == true, chromePalette())
        val key = when {
            newTab -> null
            tab.blockedPage != null -> "blocked:${tab.id}:${tab.blockedPage}"
            tab.httpWarning != null -> "http:${tab.id}:${tab.httpWarning}"
            tab.certHost != null -> "cert:${tab.id}:${tab.certHost}"
            tab.error != null -> "err:${tab.id}:${tab.error}"
            else -> null
        }
        if (key != overlayKey) {
            overlayKey = key
            overlay.removeAllViews()
            onlineWatch?.stop()
            onlineWatch = null
            // Behind a warning the page (or WebView's own error page) is out of TalkBack's reach.
            webHost.importantForAccessibility = if (key == null) View.IMPORTANT_FOR_ACCESSIBILITY_AUTO else View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            val spec = when {
                key == null -> null
                tab.blockedPage != null -> {
                    val page = tab.blockedPage!!
                    ProblemPage.blocked(palette, ProblemPage.host(page), back = { leaveBlockedPage(tab) }) {
                        webviews.documentAllowed.add(webviews.siteOf(page))
                        tab.blockedPage = null
                        navigate(page, typed = false)
                    }
                }
                tab.httpWarning != null -> {
                    val http = tab.httpWarning!!
                    ProblemPage.noHttps(palette, ProblemPage.host(http), back = { tab.httpWarning = null; back(); pageChanged(tab) }) {
                        webviews.httpAllowed.add(webviews.siteOf(http))
                        tab.httpWarning = null
                        navigate(http, typed = false)
                    }
                }
                tab.certHost != null -> ProblemPage.certificate(palette, tab.certHost!!, tab.certReason ?: t(R.string.could_not_be_verified),
                    back = { back() }) {
                    certBypass.add(tab.certHost!!)
                    val url = tab.url ?: "https://${tab.certHost}/"
                    tab.certHost = null
                    navigate(url, typed = false)
                }
                else -> {
                    val error = tab.error!!
                    val retry = { retry(tab) }
                    // Offline: the page loads again by itself once a working network is back.
                    val offline = ProblemPage.offline(error, OnlineWatch.anyNetwork(this))
                    if (offline) onlineWatch = OnlineWatch(this) { if (tabs.active === tab && tab.error == error) retry() }
                    ProblemPage.failure(palette, tab.url, error, offline, ProblemPage.Actions(
                        retry = retry,
                        back = { back() },
                        open = { url -> tab.error = null; navigate(url, typed = false) },
                        clearCookiesAndRetry = { tab.url?.let { u -> SiteData.delete(u, null, graph.profiles, tab.incognito) { retry() } } ?: retry() },
                        secureDns = secureDnsOffer(tab),
                    ))
                }
            }
            spec?.let { overlay.addView(StatusPage(this, palette, it)) }
        }
    }

    /** Loads the failed page again; a tab whose renderer died gets a new WebView. */
    private fun retry(tab: Tab) {
        tab.error = null
        tab.url?.let { u -> if (tab.web == null) { tab.pending = u; tabs.ensureWebView(tab) } else webviews.reload(tab) }
        pageChanged(tab)
    }

    /**
     * A secure page that failed the way a DNS block fails (ADR-20, ADR-22): while Secure DNS is
     * off, the error page offers to turn it on and tries again once WebView uses it.
     */
    private fun secureDnsOffer(tab: Tab): StatusPage.Action? {
        val error = tab.error ?: return null
        if (!graph.secureDns.supported || graph.settings.secureDns != "off" || tab.url?.startsWith("https://") != true) return null
        if (DNS_BLOCK_ERRORS.none { it in error }) return null
        return StatusPage.Action(t(R.string.turn_on_secure_dns)) {
            graph.settings.set("secure_dns", "cloudflare") {
                graph.secureDns.whenReady {
                    tab.error = null
                    webviews.reload(tab)
                    pageChanged(tab)
                }
            }
        }
    }

    private val statsPoll = Runnable { tabs.active?.let { readStats(it) } }

    /** True while a request blocked since the last look waits for the next one. */
    private val statsDue = java.util.concurrent.atomic.AtomicBoolean()

    /** The visible tab's block count, every 500 ms while it loads (docs/06 §4). */
    private fun pollStats() {
        main.removeCallbacks(statsPoll)
        main.postDelayed(statsPoll, 500)
    }

    /** Any thread: a page that has loaded goes on asking, so its count is read again, at most every 500 ms. */
    private fun blockedOne() {
        if (!statsDue.compareAndSet(false, true)) return
        main.postDelayed({
            statsDue.set(false)
            tabs.active?.let(::readStats)
        }, 500)
    }

    private fun readStats(tab: Tab) {
        val n = (CtCore.tabStats(tab.runtimeId) ushr 32).toInt()
        if (n != tab.blocked) {
            tab.blocked = n
            omnibox.setBlocked(n, tab.url == null || CtCore.isSiteEnabled(tab.url!!))
        }
        if (tab.loading) pollStats()
    }

    // ---------- WebViews (TabStore.Host) ----------

    /**
     * False until the first frame is on screen. Starting WebView (Chromium, then its first draw)
     * costs hundreds of ms on the main thread, so the restored or linked tab's WebView waits for
     * it and the browser shows its bar first (09 §8.1, catatan minggu 18 §4).
     */
    private var firstFrameShown = false
    private val afterFirstFrame = ArrayList<() -> Unit>()

    private fun watchFirstFrame() {
        val decor = window.decorView
        decor.viewTreeObserver.addOnDrawListener(object : android.view.ViewTreeObserver.OnDrawListener {
            var drawn = false
            override fun onDraw() {
                if (drawn) return
                drawn = true
                // Runs once this frame has gone to the render thread; a listener cannot remove itself in onDraw.
                decor.post {
                    decor.viewTreeObserver.removeOnDrawListener(this)
                    firstFrameShown = true
                    afterFirstFrame.toList().also { afterFirstFrame.clear() }.forEach { it() }
                }
            }
        })
    }

    override fun createWebView(tab: Tab) {
        // A window a page opened needs its WebView at once; before the first frame there is none.
        if (!firstFrameShown && tab.openerMessage == null) {
            // Only the tab still in front gets one: opening a link at start leaves the old tab without.
            afterFirstFrame += { if (tab.web == null && tab.id == tabs.activeId) createWebView(tab) }
            return
        }
        if (Bench.ON) Bench.mark("webview_create")
        val web = webviews.create(tab)
        if (Bench.ON) Bench.mark("webview_created")
        // Timers paused while no WebView was left to resume them on (onStart).
        if (timersPaused && !stopped) { web.resumeTimers(); timersPaused = false }
        web.visibility = if (tab.id == tabs.activeId) View.VISIBLE else View.INVISIBLE
        webHost.addView(web, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        val msg = tab.openerMessage
        if (msg != null) {
            tab.openerMessage = null
            (msg.obj as? WebView.WebViewTransport)?.webView = web
            msg.sendToTarget()
        } else tab.pending?.let { url ->
            tab.pending = null
            val state = tab.state
            tab.state = null
            if (state == null || !webviews.restore(tab, url, state)) webviews.load(tab, url)
        }
    }

    override fun destroyWebView(tab: Tab) {
        CtCore.resetTab(tab.runtimeId) // its request log for the privacy report goes with the page
        val web = tab.web ?: return
        webHost.removeView(web)
        web.stopLoading()
        web.destroy()
    }

    override fun incognitoEnded() {
        graph.profiles.endIncognito(this)
        graph.secureDns.clearIncognito()
    }

    private fun wirePageCallbacks() {
        webviews.onSearchText = { tab, text -> searchSelection(tab, text) }
        webviews.onCreateWindow = { opener, message ->
            // The new WebView gets its address after this task, so the opener is known by then.
            tabs.open(parentId = opener.id, incognito = opener.incognito, message = message)
                .opener = Opener(opener.url ?: "", opener.runtimeId)
        }
        webviews.onPopupClosed = { tab, ad -> closePopup(tab, ad) }
        webviews.onBlocked = ::blockedOne
        webviews.onExternalAppAsked = { tab, open ->
            if (tab.id == tabs.activeId) snack(t(R.string.this_page_wants_to_open_an_app), t(R.string.open)) { open() }
        }
        webviews.onShowCustomView = { view, callback -> enterFullscreen(view, callback) }
        webviews.onLongPress = { tab, web -> tab === tabs.active && !omnibox.isEditing && pageActions.onLongPress(tab, web) }
        webviews.onHideCustomView = { exitFullscreen() }
        webviews.onDownload = { tab, url, ua, disposition, mime, length -> downloads.start(tab, url, ua, disposition, mime, length) }
        webviews.onPageFile = { tab, json -> downloads.pageFile(tab, json) }
        webviews.onPickerMessage = { web, data, mainFrame -> picker.onMessage(web, data, mainFrame) }
        webviews.onFileChooser = { callback, params -> chooseFiles(callback, params) }
        webviews.onPermission = { tab, request -> permissions.onRequest(tab, request) }
        webviews.onPermissionCanceled = { request -> permissions.onCanceled(request) }
        webviews.onGeolocation = { tab, origin, callback -> permissions.onGeolocation(tab, origin, callback) }
        webviews.nameMissing = { host -> graph.secureDns.wasMissing(host) }
        webviews.proxyCredentials = { host, realm, incognito -> graph.secureDns.credentials(host, realm, incognito) }
        webviews.onHttpAuth = { tab, handler, host, _ ->
            // Only the tab in view may ask; a background tab gets the site's refusal page.
            if (tab !== tabs.active || isFinishing) handler.cancel()
            else signInSheet(this, palette, host, plainHttp = tab.url?.startsWith("http://") == true) { answer ->
                if (answer == null) handler.cancel() else handler.proceed(answer.first, answer.second)
            }
        }
    }

    // ---------- navigation ----------

    private val certBypass = HashSet<String>()

    private fun bypassed(tab: Tab): Boolean {
        val host = tab.url?.let { android.net.Uri.parse(it).host } ?: return false
        return host in certBypass || tab.certHost != null
    }

    /** What Enter opens for [text]: a URL, or null for a search (typed JNI, pure string rules). */
    private fun classifyNow(text: String): String? =
        runCatching { JSONObject(CtCore.classifyInput(text)).optJSONObject("Url")?.optString("url") }.getOrNull()

    private fun submit(text: String) {
        if (viewSource(text.trim())) return stopEditing()
        val kind = runCatching { JSONObject(CtCore.classifyInput(text)) }.getOrNull()
        val url = kind?.let { it.optJSONObject("Url") ?: it.optJSONObject("Search") }?.optString("url")
        stopEditing()
        if (url != null) navigate(url, typed = true)
    }

    /** Opens [url] in the active tab. */
    fun navigate(url: String, typed: Boolean) {
        if (viewSource(url)) return
        val tab = tabs.active ?: return
        stopEditing()
        closeFind()
        tab.typed = typed
        if (typed) tab.opener = null
        tab.error = null
        tab.certHost = null
        tab.httpWarning = null
        tab.blockedPage = null
        tab.url = url
        tab.restoring = false
        if (tab.web == null) {
            tab.pending = url
            tabs.ensureWebView(tab)
        } else webviews.load(tab, url)
        tabs.changed()
        render()
    }

    fun openInNewTab(url: String, incognito: Boolean = tabs.active?.incognito == true) {
        stopEditing()
        closeFind()
        tabs.open(url = url, incognito = incognito)
    }

    /** A link or image from the long-press menu, through the same flow as a page's download. */
    /** Simplified view of [tab]'s page (docs/09 §11.4): Readability's article in a plain screen. */
    fun openReader(tab: Tab) {
        val web = tab.web ?: return
        val url = tab.url?.takeIf { it.startsWith("http") } ?: return
        Reader.parse(this, web) { article ->
            if (article == null) return@parse snack(t(R.string.this_page_can_t_be_simplified))
            if (tabs.active !== tab) return@parse
            stopEditing()
            navigator.push(ReaderScreen(this, palette, graph.settings.textZoom, url, article, tab.incognito), null)
        }
    }

    /** "Download page" (docs/09 §11.4): the page as one `.mht` file in Downloads. */
    fun savePage(tab: Tab) = downloads.savePage(tab)

    /** Menu › Full-page screenshot: the whole page as one picture in Downloads. */
    fun saveShot(tab: Tab) {
        stopEditing()
        closeFind()
        downloads.saveShot(tab)
    }

    /** [view] over the page while a picture of all of it is taken ([PageShot]). */
    fun coverPage(view: View) = content.addView(view, 1, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))

    fun uncoverPage(view: View) = content.removeView(view)

    /** An offline page from Downloads, in a new tab (docs/09 §11.4). */
    fun openOffline(d: com.ctbrowser.downloads.Download) {
        graph.downloads.offlineCopy(d) { r ->
            r.onSuccess { file ->
                navigator.popAll()
                openInNewTab(android.net.Uri.fromFile(file).toString(), incognito = false)
            }.onFailure { snack(t(R.string.x_could_not_be_opened, d.fileName)) }
        }
    }

    fun download(tab: Tab, url: String) =
        downloads.start(tab, url, tab.web?.settings?.userAgentString.orEmpty(), "", "", -1)

    // ---------- find in page ----------

    fun findInPage() {
        val tab = tabs.active ?: return
        val web = tab.web ?: return
        if (tab.isNewTab) return
        stopEditing()
        closeFind()
        val bar = FindBar(this, chromePalette()) { closeFind() }
        barBox.addView(bar, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        // The bar under it is out of reach, also for TalkBack.
        this.bar.visibility = View.INVISIBLE
        findBar = bar
        findTabId = tab.id
        barHider?.show()
        bar.attach(web)
    }

    private fun closeFind() {
        val bar = findBar ?: return
        findBar = null
        findTabId = null
        bar.detach()
        barBox.removeView(bar)
        this.bar.visibility = View.VISIBLE
    }

    /** Speech to the omnibox through the system's recognizer (0 KB in the APK). */
    private fun voiceSearch() {
        val ask = Intent(android.speech.RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(android.speech.RecognizerIntent.EXTRA_LANGUAGE_MODEL, android.speech.RecognizerIntent.LANGUAGE_MODEL_WEB_SEARCH)
            .putExtra(android.speech.RecognizerIntent.EXTRA_MAX_RESULTS, 1)
        runCatching {
            startForResult(ask) { code, data ->
                val said = data?.getStringArrayListExtra(android.speech.RecognizerIntent.EXTRA_RESULTS)?.firstOrNull()?.trim()
                if (code == RESULT_OK && !said.isNullOrEmpty()) submit(said)
            }
        }.onFailure { snack(t(R.string.voice_search_is_not_available)) }
    }

    /**
     * A link on the clipboard, for the "Link you copied" row. Android 12+ shows a notice whenever
     * an app reads the clipboard, so there only the system's classification is looked at; the
     * text is read when the person taps the row.
     */
    private fun copiedLink(): String? {
        val cm = getSystemService(android.content.ClipboardManager::class.java) ?: return null
        val d = cm.primaryClipDescription ?: return null
        if (!d.hasMimeType("text/*")) return null
        if (Build.VERSION.SDK_INT >= 33 && d.extras?.getBoolean(android.content.ClipDescription.EXTRA_IS_SENSITIVE) == true) return null
        if (Build.VERSION.SDK_INT >= 31) {
            if (d.classificationStatus != android.content.ClipDescription.CLASSIFICATION_COMPLETE) return null
            return if (d.getConfidenceScore(android.view.textclassifier.TextClassifier.TYPE_URL) >= 0.5f) "" else null
        }
        val text = runCatching { cm.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString()?.trim() }.getOrNull() ?: return null
        if (text.isEmpty() || text.length > 2048 || text.any { it.isWhitespace() }) return null
        return classifyNow(text)
    }

    private fun pasteAndGo() {
        val cm = getSystemService(android.content.ClipboardManager::class.java)
        val text = cm?.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(this)?.toString()?.trim()
        if (text.isNullOrEmpty()) return stopEditing()
        submit(text)
    }

    private fun startEditing() {
        barHider?.show()
        suggestions.copiedLink = copiedLink()
        bar.editing(true)
        // Asked each time: the phone may be in another country since.
        suggestions.addressKeys = addressKeysFor(Trending.country(this))
        suggestions.visibility = View.VISIBLE
        suggestions.alpha = 0f
        suggestions.animate().alpha(1f).setDuration(Theme.ms(150)).start()
        // The empty field shows the country's trending searches (docs/decisions/2026-12-07-trending.md).
        omniboxStore.query("", false, tabs.active?.incognito == true, graph.settings.suggestions, graph.settings.trending)
        val t = tabs.active
        suggestions.show(omniboxStore.state, t?.url, t?.title ?: "") { classifyNow(it) }
    }

    fun stopEditing() {
        if (!omnibox.isEditing) return
        omnibox.stopEditing()
        omniboxStore.clear()
        bar.editing(false)
        suggestions.visibility = View.GONE
        tabs.active?.let { pageChanged(it) }
    }

    fun showNewTab() {
        stopEditing()
        val tab = tabs.active ?: return
        tab.web?.stopLoading()
        tab.url = null
        tab.loading = false
        tab.error = null
        tab.certHost = null
        tab.httpWarning = null
        tab.httpsTry = null
        tab.blockedPage = null
        pageChanged(tab)
    }

    /** "Go back" from a blocked page: the page the tab had, else the new tab page. */
    private fun leaveBlockedPage(tab: Tab) {
        tab.blockedPage = null
        val shown = tab.web?.url?.takeIf { it.startsWith("http") || it.startsWith("file:") }
        // A tab a page opened goes back to that page, not to an empty new tab page.
        if (shown == null) return if (tab.parentId != null && tabs.tabs.any { it.id == tab.parentId }) tabs.close(tab.id) else showNewTab()
        tab.url = shown
        pageChanged(tab)
    }

    /**
     * Closes a pop-up tab (docs/09 §3.7) and returns to the page that opened it: an ad, with a
     * short note and the opener's shield updated, or a tab that only opened an app.
     */
    private fun closePopup(tab: Tab, ad: Boolean) {
        if (tabs.tabs.none { it === tab }) return
        tab.opener = null
        tabs.close(tab.id)
        if (!ad) return
        tabs.active?.let { readStats(it) }
        snack(t(R.string.pop_up_ad_blocked))
    }

    /** Home: the homepage from Settings, else the new tab page (docs/09 §11.5). */
    fun goHome() {
        val home = graph.settings.homepage
        if (home.isEmpty()) showNewTab() else navigate(home, typed = false)
    }

    /** The button beside the address does what Settings → Toolbar button chose. */
    private fun toolbarShortcut() {
        val tab = tabs.active
        val page = tab?.url?.takeIf { !tab.isNewTab && it.startsWith("http") }
        when (bar.shortcutKind) {
            "share" -> page?.let { DeviceInfo.share(this, it, tab.title) }
            "bookmark" -> page?.let { Screens.bookmarkStar(this, it, tab.title) }
            "voice" -> voiceSearch()
            else -> newTab()
        }
    }

    /** A speech recognizer is installed (Voice as the toolbar button). */
    val omniboxVoice get() = omnibox.voiceAvailable

    /** Toolbar button and home button from Settings. */
    private fun toolbarPrefs() {
        val kind = graph.settings.toolbarShortcut.let { if (it == "voice" && !omnibox.voiceAvailable) "new_tab" else it }
        bar.shortcut(kind, chromePalette())
        bar.home.contentDescription = t(if (graph.settings.homepage.isEmpty()) R.string.new_tab_page else R.string.home)
        if (Build.VERSION.SDK_INT >= 26) bar.home.tooltipText = bar.home.contentDescription
    }

    /** "Search" on selected text: a new tab next to this one, with the person's engine. */
    private fun searchSelection(tab: Tab, text: String) {
        val core = graph.core
        core.executor.run({ core.call("omnibox.searchUrl", JSONObject().put("text", text)) as String }) { r ->
            r.getOrNull()?.let { url ->
                stopEditing()
                closeFind()
                tabs.open(url = url, parentId = tab.id, incognito = tab.incognito)
            }
        }
    }

    /** "+": a new tab of the same kind on the new tab page, the field ready to type. */
    fun newTab(incognito: Boolean = tabs.active?.incognito == true) {
        stopEditing()
        captureActive()
        tabs.open(incognito = incognito)
        omnibox.post { omnibox.startEditing() }
    }

    /** A thumbnail of the page being left, for the switcher (docs/06 §8.5). */
    fun captureActive() {
        val tab = tabs.active ?: return
        val web = tab.web ?: return
        if (tab.isNewTab || web.width == 0) return
        val w = dp(180)
        val scale = w.toFloat() / web.width
        val h = (web.height * scale).toInt().coerceAtLeast(1)
        runCatching {
            val bmp = android.graphics.Bitmap.createBitmap(w, h, android.graphics.Bitmap.Config.RGB_565)
            val canvas = android.graphics.Canvas(bmp)
            canvas.scale(scale, scale)
            canvas.translate(-web.scrollX.toFloat(), -web.scrollY.toFloat())
            web.draw(canvas)
            tabs.setThumbnail(tab, bmp)
        }
        tab.scrollY = web.scrollY
    }

    /** The group sheet for group [id] (docs/09 §11.1). */
    fun openGroup(id: String) {
        groupSheet(this, chromePalette(), tabs, id, onOpen = { t ->
            if (t.id != tabs.activeId) { captureActive(); tabs.activate(t.id) }
        }) { g ->
            val from = tabs.groupTabs(g.id).lastOrNull() ?: return@groupSheet
            tabs.openInGroup(null, from, background = false)
        }
    }

    fun openSwitcher() {
        if (switcherPending) return
        stopEditing()
        captureActive()
        if (!navigator.isEmpty || Build.VERSION.SDK_INT < 26 || !Theme.animate()) return openScreen("tabs")
        // The page shrinks into its card (docs/10 §7): a copy of what is on screen, taken by
        // the compositor (PixelCopy), so the WebView is not drawn again on the main thread.
        val area = pageRect()
        val at = IntArray(2).also { content.getLocationInWindow(it) }
        val bmp = runCatching { android.graphics.Bitmap.createBitmap(area.width(), area.height(), android.graphics.Bitmap.Config.ARGB_8888) }.getOrNull()
        if (bmp == null || area.isEmpty) return openScreen("tabs")
        switcherPending = true
        android.view.PixelCopy.request(window, android.graphics.Rect(at[0], at[1], at[0] + area.width(), at[1] + area.height()), bmp, { result ->
            switcherPending = false
            if (isFinishing || !navigator.isEmpty) return@request
            val screen = com.ctbrowser.tabs.TabSwitcherScreen(this, palette)
            if (result == android.view.PixelCopy.SUCCESS) screen.snapshot = bmp
            navigator.push(screen, "tabs")
        }, android.os.Handler(mainLooper))
    }

    /** A switcher is on its way (the page copy is being taken): a second tap does nothing. */
    private var switcherPending = false

    /** Where screens and the tab switcher's zoom draw (docs/10 §7). */
    val zoomLayer: FrameLayout get() = root

    /** While the switcher's zoom moves a picture of the page, the page itself stays out of view. */
    fun hidePage(hidden: Boolean) {
        content.alpha = if (hidden) 0f else 1f
    }

    /** The page area in [zoomLayer]'s coordinates. */
    fun pageRect(): android.graphics.Rect = com.ctbrowser.tabs.TabZoom.rectIn(root, content)

    /** Screens over the browser (docs/06 §6). */
    fun openScreen(name: String) {
        stopEditing()
        picker.stop()
        Screens.open(this, name)
    }

    /** A view over the browser, such as the element picker's panel. */
    fun overlay(view: View, params: FrameLayout.LayoutParams) = root.addView(view, params)

    fun removeOverlay(view: View) = root.removeView(view)

    fun snack(message: String, action: String? = null, bottomDp: Int? = null, replaces: View? = null, ms: Long = 4000, onAction: (() -> Unit)? = null) =
        Snack.show(root, palette, message, action, bottomDp = bottomDp ?: if (barAtBottom && navigator.isEmpty) 68 else 16, replaces = replaces, ms = ms, onAction = onAction)

    fun clearSnack() = Snack.clear(root)

    // ---------- back ----------

    /** Every back, on every Android version (gesture, button, predictive back), goes to [back]. */
    private fun backCallback() {
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() = back()
        })
    }

    /** Back, in order: screen, editing, full screen, page history, opener tab, new tab page, leave. */
    fun back() {
        if (PopupMenu.dismissTop()) return
        if (Sheet.backTop()) return
        if (picker.back()) return
        if (lockView != null) return moveTaskToBack(true).let {} // the locked tab is not touched
        if (navigator.back()) return
        if (pageShot.cancel()) return
        if (omnibox.isEditing) return stopEditing()
        if (findBar != null) return closeFind()
        if (customView != null) return exitFullscreen()
        val tab = tabs.active ?: return
        if (tab.blockedPage != null) return leaveBlockedPage(tab)
        val web = tab.web
        if (web != null && !tab.isNewTab && web.canGoBack()) return web.goBack()
        // A tab opened by another tab returns there (docs/09 §2.5).
        if (tab.parentId != null && tabs.get(tab.parentId) != null) return tabs.close(tab.id)
        if (!tab.isNewTab) return showNewTab()
        moveTaskToBack(true)
    }

    /** Escape leaves the omnibox like back does; browser shortcuts for physical keyboards. */
    // Activity.dispatchKeyEvent is public API; androidx.core marks its own override restricted.
    @SuppressLint("RestrictedApi")
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.keyCode == KeyEvent.KEYCODE_ESCAPE && event.action == KeyEvent.ACTION_UP && (omnibox.isEditing || findBar != null)) {
            if (omnibox.isEditing) stopEditing() else closeFind()
            return true
        }
        if (event.action == KeyEvent.ACTION_DOWN && navigator.isEmpty && customView == null && lockView == null && shortcutKey(event)) return true
        return super.dispatchKeyEvent(event)
    }

    /**
     * Chrome's keys (docs/09 §11.5): Ctrl+T, Ctrl+Shift+N, Ctrl+W, Ctrl+Shift+T, Ctrl+L, Ctrl+Tab,
     * Ctrl+Shift+Tab, Ctrl+F, Ctrl+R, F5, Ctrl+D, Alt+Left, Alt+Right. True when handled.
     */
    private fun shortcutKey(e: KeyEvent): Boolean {
        val ctrl = e.isCtrlPressed && !e.isAltPressed && !e.isMetaPressed
        val alt = e.isAltPressed && !e.isCtrlPressed && !e.isMetaPressed
        val shift = e.isShiftPressed
        val tab = tabs.active
        val repeat = e.repeatCount > 0
        when {
            ctrl && !shift && e.keyCode == KeyEvent.KEYCODE_T -> if (!repeat) newTab(false)
            ctrl && shift && e.keyCode == KeyEvent.KEYCODE_N -> if (!repeat && DeviceInfo.multiProfile) newTab(true)
            ctrl && !shift && e.keyCode == KeyEvent.KEYCODE_W -> if (!repeat) tab?.let { tabs.close(it.id) }
            ctrl && shift && e.keyCode == KeyEvent.KEYCODE_T -> if (!repeat) tabs.closed.firstOrNull()?.let { reopenClosed(it.url) }
            (ctrl && !shift && e.keyCode == KeyEvent.KEYCODE_L) || (alt && e.keyCode == KeyEvent.KEYCODE_D) ->
                if (!repeat) { closeFind(); bar.showOmnibox(true); omnibox.startEditing() }
            ctrl && (e.keyCode == KeyEvent.KEYCODE_TAB || e.keyCode == KeyEvent.KEYCODE_PAGE_DOWN || e.keyCode == KeyEvent.KEYCODE_PAGE_UP) -> {
                // Round the tabs of this kind, as Chrome does.
                val step = if (shift || e.keyCode == KeyEvent.KEYCODE_PAGE_UP) -1 else 1
                val same = tabs.tabs.filter { it.incognito == tab?.incognito }
                val next = same.getOrNull((same.indexOf(tab) + step + same.size) % same.size.coerceAtLeast(1))
                if (next != null && next !== tab) { stopEditing(); captureActive(); tabs.activate(next.id) }
            }
            ctrl && !shift && e.keyCode == KeyEvent.KEYCODE_F -> if (!repeat) findInPage()
            (ctrl && !shift && e.keyCode == KeyEvent.KEYCODE_R) || (e.keyCode == KeyEvent.KEYCODE_F5 && !e.isCtrlPressed && !e.isAltPressed) ->
                if (!repeat && tab != null && !tab.isNewTab) webviews.reload(tab)
            ctrl && !shift && e.keyCode == KeyEvent.KEYCODE_D -> {
                val page = tab?.url?.takeIf { !tab.isNewTab && it.startsWith("http") }
                if (!repeat && page != null) Screens.bookmarkStar(this, page, tab.title)
            }
            alt && e.keyCode == KeyEvent.KEYCODE_DPAD_LEFT -> if (!omnibox.isEditing) tab?.web?.takeIf { it.canGoBack() && !tab.isNewTab }?.goBack()
            alt && e.keyCode == KeyEvent.KEYCODE_DPAD_RIGHT -> if (!omnibox.isEditing) tab?.web?.takeIf { it.canGoForward() }?.goForward()
            else -> return false
        }
        return true
    }

    // ---------- full screen video ----------

    private var videoAspect: android.util.Rational? = null
    private var inPip = false
    private var stopped = false
    /** When the app last came to the front: the rating dialog never asks at launch (ReviewPrompt). */
    private var foregroundSince = 0L
    /** Starts the system's "default browser" dialog and hands on its answer; tests watch it instead. */
    internal var askForRole: (Intent, (resultCode: Int) -> Unit) -> Unit = { dialog, answer -> startForResult(dialog) { code, _ -> answer(code) } }

    /**
     * Settings › Make CTBrowser your default browser: the system's dialog, or its default apps
     * screen where there is none. Once someone chose "Don't ask again" the system says no at once
     * and shows nothing, so a no faster than a person gives it opens that screen too.
     */
    fun makeDefault(openDefaultApps: () -> Unit = { DeviceInfo.openDefaultApps(this) }) {
        val dialog = DeviceInfo.browserRoleIntent(this) ?: return openDefaultApps()
        val asked = SystemClock.elapsedRealtime()
        askForRole(dialog) { code ->
            if (code != RESULT_OK && SystemClock.elapsedRealtime() - asked < 1_000) openDefaultApps()
        }
    }

    private fun pipSupported() = Build.VERSION.SDK_INT >= 26 &&
        packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_PICTURE_IN_PICTURE)

    /** Picture-in-picture shaped like the video (docs/09 §11.3); on its own from API 31. */
    @androidx.annotation.RequiresApi(26)
    private fun pipParams(auto: Boolean): android.app.PictureInPictureParams {
        val b = android.app.PictureInPictureParams.Builder()
        videoAspect?.let { b.setAspectRatio(it) }
        if (Build.VERSION.SDK_INT >= 31) b.setAutoEnterEnabled(auto)
        return b.build()
    }

    private fun updatePip() {
        if (pipSupported()) runCatching { setPictureInPictureParams(pipParams(auto = customView != null)) }
    }

    /** Home or Recents during a full screen video: it goes on in a small window (API 26–30). */
    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        if (customView != null && pipSupported() && Build.VERSION.SDK_INT < 31) runCatching { enterPictureInPictureMode(pipParams(auto = false)) }
    }

    override fun onPictureInPictureModeChanged(isInPictureInPictureMode: Boolean, newConfig: android.content.res.Configuration) {
        super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
        inPip = isInPictureInPictureMode
        // Closed rather than expanded: back to the page.
        if (!isInPictureInPictureMode && stopped) exitFullscreen()
    }

    private fun enterFullscreen(view: View, callback: WebChromeClient.CustomViewCallback) {
        if (customView != null) return callback.onCustomViewHidden()
        customView = view
        customCallback = callback
        view.setBackgroundColor(Color.BLACK)
        root.addView(view, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        WindowCompat.getInsetsController(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR
        updatePip()
        videoShape(view, tabs.active?.web, attempt = 0)
        snack(t(R.string.swipe_from_the_edge_to_see))
    }

    /**
     * The screen turns with the video: a wide one holds landscape, a tall one portrait. WebView
     * calls before the page marks its full screen element, so the page is asked a few times.
     */
    private fun videoShape(view: View, web: WebView?, attempt: Int) {
        web?.evaluateJavascript(VIDEO_SHAPE_JS) { r ->
            if (customView !== view) return@evaluateJavascript
            val wh = r?.trim('"')?.split('x')?.mapNotNull { it.toIntOrNull() }
            if (wh == null || wh.size != 2 || wh[0] == 0 || wh[1] == 0) {
                if (attempt < 6) main.postDelayed({ videoShape(view, web, attempt + 1) }, 150)
                return@evaluateJavascript
            }
            requestedOrientation = if (wh[0] > wh[1]) android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            else android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
            // Android takes 1:2.39 to 2.39:1.
            val ratio = (wh[0].toDouble() / wh[1]).coerceIn(100.0 / 239, 2.39)
            videoAspect = android.util.Rational((ratio * 1000).toInt(), 1000)
            updatePip()
        }
    }

    private fun exitFullscreen() {
        val v = customView ?: return
        root.removeView(v)
        customView = null
        customCallback?.onCustomViewHidden()
        customCallback = null
        WindowCompat.getInsetsController(window, window.decorView).show(WindowInsetsCompat.Type.systemBars())
        requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        videoAspect = null
        updatePip()
    }

    // ---------- settings and engine ----------

    private fun settingsChanged(s: JSONObject) {
        tabs.desktopByDefault = graph.settings.desktopModeDefault
        com.ctbrowser.ui.HapticSwitch.on = graph.settings.haptics
        graph.secureDns.apply(graph.settings.secureDns, graph.settings.secureDnsStrict)
        if (Theme.palette(this) != palette) return recreate()
        val bottom = graph.settings.addressBarBottom
        if (bottom != barAtBottom) {
            barAtBottom = bottom
            layoutColumn()
        }
        scripts.reset() // adblock or cosmetic switches: host scripts rebuilt on next navigation
        for (t in tabs.tabs) t.web?.let { webviews.applyPrefs(it) }
        webviews.imagesChanged()
        if (!graph.settings.hideToolbarOnScroll) barHider?.show()
        toolbarPrefs()
    }

    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        if (Theme.palette(this) != palette) recreate()
    }

    private fun addHomeShortcut() {
        val p = palette
        val sheet = Sheet(this, p)
        sheet.title(t(R.string.add))
        val name = inputField(this, p, "", t(R.string.name))
        val address = inputField(this, p, "https://", t(R.string.address), url = true)
        for (field in listOf(name, address)) sheet.field(field)
        sheet.actions(t(R.string.add)) {
            val title = name.text.toString().trim()
            val url = normalizeShortcutUrl(address.text.toString())
            if (title.isEmpty() || title.length > 64 || url == null) {
                snack(t(if (url == null) R.string.invalid_website_address else R.string.invalid_shortcut_name))
                return@actions
            }
            val current = graph.settings.json.optJSONArray("home_shortcuts") ?: org.json.JSONArray()
            if (current.length() >= 32) {
                snack(t(R.string.too_many_shortcuts))
                return@actions
            }
            if ((0 until current.length()).any { current.optJSONObject(it)?.optString("url") == url }) {
                snack(t(R.string.shortcut_already_added))
                return@actions
            }
            val updated = org.json.JSONArray(current.toString())
                .put(JSONObject().put("title", title).put("url", url))
            saveHomeShortcuts(updated)
        }
        sheet.show()
    }

    private fun homeShortcutMenu(anchor: View, title: String, url: String) {
        val menu = PopupMenu(this, chromePalette(), anchor, rowDp = 48)
        menu.item(R.drawable.ic_tab, t(R.string.open_in_new_tab)) { openInNewTab(url, incognito = false) }
        if (DeviceInfo.multiProfile) {
            menu.item(R.drawable.ic_visibility_off, t(R.string.open_in_incognito_tab)) { openInNewTab(url, incognito = true) }
        }
        menu.divider()
        menu.item(R.drawable.ic_close, t(R.string.remove_from_list)) { removeHomeShortcut(title, url) }
        menu.show()
    }

    private fun homeSiteHistoryMenu(anchor: View, url: String, host: String) {
        val menu = PopupMenu(this, chromePalette(), anchor, rowDp = 48)
        menu.item(R.drawable.ic_tab, t(R.string.open_in_new_tab)) { openInNewTab(url, incognito = false) }
        if (DeviceInfo.multiProfile) {
            menu.item(R.drawable.ic_visibility_off, t(R.string.open_in_incognito_tab)) { openInNewTab(url, incognito = true) }
        }
        menu.divider()
        menu.item(R.drawable.ic_close, t(R.string.remove_from_history)) { removeSiteHistory(host) }
        menu.show()
    }

    private fun removeHomeShortcut(title: String, url: String) {
        val p = palette
        confirmSheet(this, p, t(R.string.delete), t(R.string.remove_shortcut_question, title), t(R.string.delete)) {
            val current = graph.settings.json.optJSONArray("home_shortcuts") ?: return@confirmSheet
            val updated = org.json.JSONArray()
            for (i in 0 until current.length()) {
                val item = current.optJSONObject(i) ?: continue
                if (item.optString("url") != url) updated.put(item)
            }
            saveHomeShortcuts(updated)
        }
    }

    private fun removeSiteHistory(host: String) {
        confirmSheet(
            this,
            palette,
            t(R.string.remove_from_history),
            t(R.string.delete_site_history_question, host),
            t(R.string.delete),
        ) {
            graph.core.executor.run({
                graph.core.call("history.deleteHistoryForHost", JSONObject().put("host", host))
            }) { result ->
                result.fold(
                    { ntp.refresh() },
                    { snack(t(R.string.could_not_remove_history_x, it.message.orEmpty())) },
                )
            }
        }
    }

    private fun refreshSuggestions() {
        val query = omniboxStore.state.query
        omniboxStore.query(
            query,
            allowInline = false,
            incognito = tabs.active?.incognito == true,
            suggestionsOn = graph.settings.suggestions,
            trendingOn = graph.settings.trending,
        )
    }

    private fun normalizeShortcutUrl(value: String): String? {
        val input = value.trim()
        if (input.isEmpty()) return null
        val candidate = if (input.contains("://")) input else "https://$input"
        val uri = android.net.Uri.parse(candidate)
        return candidate.takeIf {
            candidate.length <= 2048 && uri.scheme?.lowercase() in listOf("http", "https") && !uri.host.isNullOrBlank()
        }
    }

    private fun saveHomeShortcuts(shortcuts: org.json.JSONArray) {
        val settings = JSONObject(graph.settings.json.toString()).put("home_shortcuts", shortcuts)
        graph.core.executor.run({
            graph.core.call("settings.saveSettings", JSONObject().put("settings", settings))
        }) { result ->
            result.fold(
                { graph.settings.reload { ntp.refresh() } },
                { snack(t(R.string.could_not_save_settings)) },
            )
        }
    }

    /** My filters changed: host scripts carry the user's element rules from the next navigation. */
    fun myFiltersChanged() = scripts.reset()

    /** The open reader's voice, stopped when the app leaves the screen. */
    var readAloud: ReadAloud? = null

    /** My scripts changed: open normal tabs get the new set at once. */
    fun userScriptsChanged() = scripts.userScriptsChanged()

    private fun adblockChanged() {
        if (graph.adblock.generation != engineGeneration) {
            engineGeneration = graph.adblock.generation
            scripts.reset()
        }
    }

    // ---------- sheets ----------

    /**
     * The site sheet (docs/decisions/2026-12-07-omnibox-satu-tombol.md): connection, ad blocking,
     * privacy report, the simplified view on article pages, permissions and cookies.
     */
    fun siteSheet() {
        val tab = tabs.active ?: return
        val url = tab.url ?: return
        val reader = tab.readerable && tab.httpWarning == null && tab.blockedPage == null
        showSiteSheet(this, chromePalette(), graph.core, graph.profiles, url, tab.runtimeId, tab.web?.certificate, bypassed(tab), tab.incognito, barBox,
            onReader = if (reader) ({ openReader(tab) }) else null,
            onAdblockSettings = { openScreen("adblock") },
            onSiteSettings = { openScreen("site:${com.ctbrowser.settings.SiteDetailScreen.hostOf(url)}") },
            onReport = if (url.startsWith("http")) ({ openPrivacyReport() }) else null) { changed ->
            if (changed) rebuildScripts(tab)
        }
    }

    /**
     * `view-source:<address>` (docs/decisions/2026-12-05-laporan-privasi.md §5.2): WebView cannot
     * show it, so the source viewer opens for the address and the tab stays where it is.
     */
    private fun viewSource(text: String): Boolean {
        if (!text.startsWith("view-source:", ignoreCase = true)) return false
        val rest = text.substring("view-source:".length).trim()
        val target = if (rest.startsWith("http://", true) || rest.startsWith("https://", true)) rest else classifyNow(rest)
        if (target != null && (target.startsWith("http://", true) || target.startsWith("https://", true))) openViewSource(target)
        return true
    }

    /** The source of [url] as the site sends it, fetched with the active tab's cookies (§5.4). */
    fun openViewSource(url: String) {
        val tab = tabs.active
        stopEditing()
        val agent = tab?.web?.settings?.userAgentString ?: android.webkit.WebSettings.getDefaultUserAgent(this)
        navigator.push(ViewSourceScreen(this, url, tab?.incognito == true, agent))
    }

    /**
     * The privacy report of the page in view (docs/decisions/2026-12-05-laporan-privasi.md §5.3),
     * at its cookies when [cookies] is set; deleting all site data there loads the page again.
     */
    fun openPrivacyReport(cookies: Boolean = false) {
        val tab = tabs.active ?: return
        if (tab.url?.startsWith("http") != true) return
        stopEditing()
        navigator.push(PrivacyReportScreen(this, tab, cookies) { rebuildScripts(tab) })
    }

    /** Site settings changed for [host] (null: every site): the page in view loads again with them. */
    fun siteSettingsChanged(host: String?) {
        val tab = tabs.active ?: return
        val url = tab.url ?: return
        if (host == null || com.ctbrowser.settings.SiteDetailScreen.hostOf(url) == host) rebuildScripts(tab)
    }

    /** A site switch changed: host scripts are rebuilt and the page loads again. */
    private fun rebuildScripts(tab: Tab) {
        scripts.reset()
        webviews.reload(tab)
    }

    /** Long press on the tab button: a short menu over the button (docs/09 §11.1). */
    private fun tabButtonMenu() {
        val menu = PopupMenu(this, palette, bar.tabs, rowDp = 48)
        menu.item(R.drawable.ic_add, t(R.string.new_tab)) { newTab(false) }
        if (DeviceInfo.multiProfile) menu.item(R.drawable.ic_visibility_off, t(R.string.new_incognito_tab)) { newTab(true) }
        tabs.closed.firstOrNull()?.let { c -> menu.item(R.drawable.ic_restart_alt, t(R.string.reopen_closed_tab)) { reopenClosed(c.url) } }
        menu.item(R.drawable.ic_close, t(R.string.close_tab)) { tabs.active?.let { tabs.close(it.id) } }
        menu.show()
    }

    /** A recently closed tab comes back in a new tab, with its back and forward history. */
    fun reopenClosed(url: String) {
        stopEditing()
        closeFind()
        val c = tabs.forgetClosed(url)
        tabs.open(url = url, incognito = false, state = c?.state)
    }


    /** The page menu (DESIGN.md §5): a dropdown over ⋮, page actions and Settings across the top, rows of 48 dp. */
    private fun menu() {
        val tab = tabs.active ?: return
        val page = if (tab.isNewTab) null else tab.url
        val menu = PopupMenu(this, palette, bar.menu, rowDp = 48)
        menu.action(R.drawable.ic_arrow_back, t(R.string.back), tab.canGoBack || !tab.isNewTab) { back() }
        menu.action(R.drawable.ic_arrow_forward, t(R.string.forward), tab.canGoForward) { tab.web?.goForward() }
        if (tab.loading) menu.action(R.drawable.ic_close, t(R.string.stop_loading)) { tab.web?.stopLoading() }
        else menu.action(R.drawable.ic_refresh, t(R.string.reload), page != null) { webviews.reload(tab) }
        val saved = page != null && CtCore.isBookmarked(page)
        menu.action(if (saved) R.drawable.ic_star_fill else R.drawable.ic_star, if (saved) t(R.string.edit_bookmark) else t(R.string.bookmark_this_page), page != null) {
            Screens.bookmarkStar(this, page!!, tab.title)
        }
        menu.action(R.drawable.ic_share, t(R.string.share), page != null) { DeviceInfo.share(this, page!!, tab.title) }
        // Settings beside Share, in reach without scrolling (owner, 28 December 2026, after a review).
        menu.action(R.drawable.ic_settings, t(R.string.settings)) { openScreen("settings") }
        menu.divider()
        menu.item(R.drawable.ic_add, t(R.string.new_tab)) { newTab(false) }
        if (DeviceInfo.multiProfile) menu.item(R.drawable.ic_visibility_off, t(R.string.new_incognito_tab)) { newTab(true) }
        menu.item(R.drawable.ic_bookmarks, t(R.string.bookmarks)) { openScreen("bookmarks") }
        menu.item(R.drawable.ic_history, t(R.string.history)) { openScreen("history") }
        menu.item(R.drawable.ic_download, t(R.string.downloads)) { openScreen("downloads") }
        menu.item(R.drawable.ic_tab, t(R.string.recent_tabs), enabled = tabs.closed.isNotEmpty()) { openScreen("recent") }
        menu.divider()
        // Only while the data saver holds this page back (docs/superpowers/specs/2026-12-31-show-everything-design.md).
        if (page != null && page.startsWith("http") && webviews.savesData(page)) {
            menu.item(R.drawable.ic_image, t(R.string.show_everything_on_this_site)) { showEverything(tab, page) }
        }
        menu.item(R.drawable.ic_find_in_page, t(R.string.find_in_page), enabled = page != null) { findInPage() }
        menu.item(R.drawable.ic_code, t(R.string.view_page_source), enabled = page != null && page.startsWith("http")) { openViewSource(page!!) }
        // Incognito pages stay out of saved lists (docs/07 §3).
        if (!tab.incognito) menu.item(R.drawable.ic_eyeglasses, t(R.string.add_to_reading_list), enabled = page != null && page.startsWith("http")) {
            com.ctbrowser.bookmarks.addToReadingList(this, page!!, tab.title.ifEmpty { page })
        }
        menu.item(R.drawable.ic_chrome_reader_mode, t(R.string.simplified_view), enabled = page != null && page.startsWith("http") && !tab.loading) { openReader(tab) }
        menu.item(R.drawable.ic_download_for_offline, t(R.string.download_page), enabled = page != null && page.startsWith("http") && !tab.loading) { savePage(tab) }
        // Pictures of incognito pages stay off, as the system's own (docs/07 §3); no page shows under a warning.
        menu.item(R.drawable.ic_photo_camera, t(R.string.full_page_screenshot),
            enabled = page != null && page.startsWith("http") && !tab.loading && !tab.incognito && overlayKey == null) { saveShot(tab) }
        menu.item(R.drawable.ic_add_to_home_screen, t(R.string.add_to_home_screen), enabled = page != null && page.startsWith("http")) { pageActions.addToHomeScreen(tab) }
        menu.item(R.drawable.ic_print, t(R.string.print), enabled = page != null) { pageActions.print(tab) }
        val desktop = themedSwitch(this, palette).apply { isChecked = tab.desktop; isClickable = false; isFocusable = false }
        menu.item(R.drawable.ic_desktop_windows, t(R.string.desktop_site), end = desktop, enabled = page != null) {
            tabs.setDesktop(tab, !tab.desktop)
            // A fresh load, not reload(): a reload keeps the old zoom, so the desktop layout
            // would not fit the screen. Same page, so no new history visit.
            val url = tab.url
            // load() sets the user agent: the switch now wins over the site's (§5.2).
            tab.web?.let { web ->
                if (url != null) { tab.restoring = true; webviews.load(tab, url) } else { webviews.applyDesktop(web, tab.desktop); webviews.reload(tab) }
            }
        }
        menu.divider()
        // "Block element" (docs/decisions/2026-12-07-setelan-via.md §5.1).
        menu.item(R.drawable.ic_gpp_bad, t(R.string.block_element), enabled = page != null && page.startsWith("http") && !tab.loading) {
            stopEditing()
            closeFind()
            picker.start(tab)
        }
        menu.item(R.drawable.ic_shield, t(R.string.ad_blocking)) { openScreen("adblock") }
        // Also for a page that does not load (docs/superpowers/specs/2026-12-31-site-report-and-week-design.md).
        menu.item(R.drawable.ic_bug_report, t(R.string.report_a_broken_site), enabled = page != null && page.startsWith("http")) { openScreen("report") }
        // Clear data on exit (docs/decisions/2026-12-07-setelan-via.md §5.3).
        if (graph.settings.clearOnExit) menu.item(R.drawable.ic_delete_sweep, t(R.string.exit)) { exitAndClear() }
        menu.show()
    }

    /** Lets the site of [url] through the data saver for good, its images and videos, and loads the page again. */
    private fun showEverything(tab: Tab, url: String) {
        val site = SitePolicy.own(url) ?: return
        fun choose(state: PermissionState, then: () -> Unit) {
            val args = JSONObject().put("url_or_host", url).put("permission", SitePermission.Images.name).put("state", state.name)
            graph.core.executor.run({ graph.core.call("sites.setSitePermission", args) }) { r ->
                if (r.isFailure) return@run
                webviews.reload(tab)
                then()
            }
        }
        choose(PermissionState.Allow) {
            snack(t(R.string.x_shows_everything_now, site.host), t(R.string.undo)) {
                choose(site.states[SitePermission.Images] ?: PermissionState.Default) {}
            }
        }
    }

    companion object {
        /** Launcher shortcuts (`res/xml/shortcuts.xml` per flavor). */
        const val ACTION_NEW_TAB = "com.ctbrowser.action.NEW_TAB"
        const val ACTION_NEW_INCOGNITO_TAB = "com.ctbrowser.action.NEW_INCOGNITO_TAB"
        const val ACTION_VOICE_SEARCH = "com.ctbrowser.action.VOICE_SEARCH"
        private val SHORTCUT_ACTIONS = setOf(ACTION_NEW_TAB, ACTION_NEW_INCOGNITO_TAB, ACTION_VOICE_SEARCH)
        private const val STATE_SCREENS = "ct_screens"
        /** "1920x1080" of the video shown full screen, or "" when it is not a video. */
        private const val VIDEO_SHAPE_JS = """(function(){var e=document.fullscreenElement||document.webkitFullscreenElement;
var v=e&&(e.tagName==='VIDEO'?e:e.querySelector('video'));return v?v.videoWidth+'x'+v.videoHeight:'';})()"""
        private const val PAUSE_MEDIA_JS = "document.querySelectorAll('video,audio').forEach(function(m){m.pause();})"
        private val IMAGE_EXTENSIONS = setOf(".jpg", ".jpeg", ".png", ".webp", ".heic", ".heif", ".gif")
        /** How a page fails when the network's DNS sends it elsewhere or nowhere. */
        private val DNS_BLOCK_ERRORS = listOf("ERR_NAME_NOT_RESOLVED", "ERR_CONNECTION_REFUSED", "ERR_CONNECTION_RESET",
            "ERR_CONNECTION_CLOSED", "ERR_CONNECTION_TIMED_OUT", "ERR_ADDRESS_UNREACHABLE")
    }
}
