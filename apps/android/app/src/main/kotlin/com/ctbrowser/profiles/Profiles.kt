package com.ctbrowser.profiles

import android.content.Context
import android.webkit.CookieManager
import android.webkit.WebStorage
import android.webkit.WebView
import androidx.webkit.ProfileStore
import androidx.webkit.WebStorageCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import com.ctbrowser.core.Core
import com.ctbrowser.core.DeviceInfo
import com.ctbrowser.downloads.DownloadGateway
import org.json.JSONObject
import java.io.File
import java.text.BreakIterator
import java.util.UUID

/** One row of `profiles.list` (docs/03 §6.12); [tabs] is the count of its last saved session. */
class Profile(val id: String, val name: String, val color: Int, val tabs: Int) {
    val main get() = id == Profiles.MAIN

    /** The name; Main carries [mainName], the translated one, until the person names it. */
    fun label(mainName: String): String = name.ifEmpty { mainName }

    /** The avatar's letter: the first character as a person sees it, so a flag or an emoji with a skin tone stays whole. */
    fun letter(mainName: String): String = label(mainName).let { name ->
        val ends = BreakIterator.getCharacterInstance().apply { setText(name) }
        name.substring(0, ends.next().coerceAtLeast(0))
    }.uppercase()
}

/**
 * Profiles as in Chrome (docs/superpowers/specs/2026-12-19-profiles-design.md): the core keeps
 * history, bookmarks, tabs, downloads and site settings per profile, and WebView keeps logins,
 * site storage and cache per profile. Main is WebView's default profile and today's folder, so
 * it needs no move. Main thread only.
 */
class Profiles(
    private val core: Core,
    private val filesDir: File,
    first: JSONObject,
    private val webProfiles: () -> Boolean = { DeviceInfo.multiProfile },
) {
    var all: List<Profile> = emptyList()
        private set
    lateinit var active: Profile
        private set
    var max = 5
        private set
    private val opened = HashSet<String>()
    /** The WebView profiles this run gave a WebView since it last emptied them. */
    private val live = HashSet<String>()
    /** The core gave its list at least once; until then [all] is a stand-in. */
    private var listed = false

    init {
        read(first)
        opened += active.id
    }

    /**
     * True the first time [id] opens in this run: its tabs then follow "Reopen tabs on start".
     * Later its tabs always come back as they were left.
     */
    fun firstOpen(id: String): Boolean = opened.add(id)

    /** Offered only where WebView can keep logins apart, the rule incognito follows (ADR-23). */
    val supported: Boolean get() = webProfiles()

    /** No more profiles can be added. */
    val full: Boolean get() = all.size >= max

    private fun read(list: JSONObject) {
        val rows = list.optJSONArray("profiles")
        if (rows != null && rows.length() > 0) listed = true
        all = (0 until (rows?.length() ?: 0)).map { rows!!.getJSONObject(it) }.map(::profile)
            .ifEmpty { listOf(Profile(MAIN, "", 0, 0)) }
        active = all.firstOrNull { it.id == list.optString("active") } ?: all.first { it.main }
        max = list.optInt("max", max)
    }

    private fun profile(o: JSONObject) = Profile(o.getString("id"), o.optString("name"), o.optInt("color"), o.optInt("tabs"))

    /** Thumbnails and site icons of [id]; Main keeps today's place. */
    fun dir(id: String): File = if (id == MAIN) filesDir else File(filesDir, "profiles/$id")

    /** The first colour no profile has. */
    fun freeColor(): Int = (0 until COLORS).firstOrNull { c -> all.none { it.color == c } } ?: 0

    // ---------- changes ----------

    /** The list again, for the tab counts. */
    fun refresh(done: () -> Unit) = change({ }) { done() }

    fun create(name: String, color: Int, done: (Result<Profile>) -> Unit) {
        val id = UUID.randomUUID().toString()
        change({ core.call("profiles.create", row(id, name, color)) }) { r -> done(r.map { all.first { it.id == id } }) }
    }

    fun update(id: String, name: String, color: Int, done: (Result<Unit>) -> Unit) =
        change({ core.call("profiles.update", row(id, name, color)) }) { r -> done(r.map { }) }

    /**
     * Saves [session] of the active profile, then makes [id] the active one. In the lane of the
     * history writes, so a visit of the old profile's last page is never written to the new one.
     * The caller has taken the old profile's WebViews down.
     *
     * [done] gets the new profile's saved session, read in the same lane: the pool may be busy
     * with favicons for seconds. One that cannot be read stops the change, for an empty list in
     * its place would be saved over it.
     */
    fun switch(id: String, session: JSONObject, done: (Result<JSONObject?>) -> Unit) {
        val old = active.id
        change({
            core.call("settings.saveSession", JSONObject().put("session", session).put("profile", old))
            core.call("profiles.switch", JSONObject().put("id", id))
            try {
                core.call("settings.loadSession")
            } catch (e: Exception) {
                core.call("profiles.switch", JSONObject().put("id", old))
                throw e
            }
        }) { r -> done(r.map { it as? JSONObject }) }
    }

    /** Deletes [id], not Main and not the active one, with all its data. */
    fun delete(context: Context, id: String, done: (Result<Unit>) -> Unit) =
        change({
            core.call("profiles.delete", JSONObject().put("id", id))
            DownloadGateway.forgetOffline(context.cacheDir, id)
        }) { r ->
            r.onSuccess { forgetWeb(context, id) }
            done(r.map { })
        }

    private fun row(id: String, name: String, color: Int) = JSONObject().put("id", id).put("name", name).put("color", color)

    private fun change(work: () -> Any?, done: (Result<Any?>) -> Unit) = core.executor.serial {
        val result = runCatching(work)
        val list = runCatching { core.call("profiles.list") as JSONObject }
        core.executor.post {
            list.onSuccess(::read)
            done(result)
        }
    }

    // ---------- WebView data ----------

    /** Puts the new [web] of a tab in its profile: the active one, or the one the incognito tabs share. */
    fun apply(web: WebView, incognito: Boolean) = apply(web, if (incognito && supported) INCOGNITO else active.id)

    /** Puts a new [web] in profile [id], before anything else is done with it. */
    fun apply(web: WebView, id: String) {
        val name = webName(id) ?: return
        if (live.add(name)) {
            runCatching { used(name).createNewFile() }
            emptied(name).delete()
        }
        // Not caught: a page in the wrong profile would use the other account.
        WebViewCompat.setProfile(web, name)
    }

    /** The cookie jar of the active profile, or of the incognito tabs. */
    fun cookies(incognito: Boolean = false): CookieManager? = if (!incognito) jar(active.id) else web(incognito = true)?.cookieManager

    /** Site storage of the active profile, or of the incognito tabs. */
    fun storage(incognito: Boolean = false): WebStorage? = when {
        incognito -> web(incognito = true)?.webStorage
        active.main -> WebStorage.getInstance()
        else -> web(active.id)?.webStorage
    }

    private fun jar(id: String): CookieManager? = if (id == MAIN) CookieManager.getInstance() else web(id)?.cookieManager

    private fun web(id: String = active.id, incognito: Boolean = false): androidx.webkit.Profile? {
        if (!supported) return null
        val store = ProfileStore.getInstance()
        return if (incognito) runCatching { store.getProfile(DeviceInfo.INCOGNITO_PROFILE) }.getOrNull()
        else webName(id)?.let { store.getOrCreateProfile(it) }
    }

    /** This WebView can delete all that sites stored. An older one leaves their service workers, stored answers and sign-ins. */
    private val fullDelete by lazy { WebViewFeature.isFeatureSupported(WebViewFeature.DELETE_BROWSING_DATA) }

    /**
     * Clears what sites stored ([cookies]: their storage, service workers and sign-ins go along)
     * and the [cache] of the profiles [ids]; [done] runs when it is gone. WebView's full delete
     * makes the cache unusable too, but may leave its files on the disk: [cache] takes those.
     */
    fun clearWeb(context: Context, ids: List<String>, cookies: Boolean, cache: Boolean, done: () -> Unit = {}) {
        val reach = reachable(ids)
        // First, for WebView clears one thing after another: [done] then waits for the files too.
        if (cache) for (id in reach) WebView(context).apply { apply(this, id); clearCache(true); destroy() }
        if (!cookies || reach.isEmpty()) return done()
        var left = reach.size
        for (id in reach) {
            val storage = if (id == MAIN) WebStorage.getInstance() else web(id)?.webStorage
            val jar = jar(id)
            val one = { jar?.flush(); if (--left == 0) done() }
            if (storage != null && fullDelete) {
                jar?.removeAllCookies(null) // at once; a large cache holds the rest up for a second
                WebStorageCompat.deleteBrowsingData(storage) { one() }
            } else {
                storage?.deleteAllData()
                if (jar == null) one() else jar.removeAllCookies { one() }
            }
        }
    }

    /** The last incognito tab is gone, and all it left goes: its disk cache too. */
    fun endIncognito(context: Context) {
        // In a later task: WebView ends a destroyed page in the next one, and until then it may write.
        core.executor.post { forgetWeb(context.applicationContext, INCOGNITO) }
    }

    /**
     * Empties the WebView profile of [id], a deleted one or the incognito tabs'; [sweep] deletes it
     * at the next start. WebView refuses to delete one it has loaded, and the folder of a full one
     * goes file by file on the main thread, which stops the app for as long as that takes.
     */
    private fun forgetWeb(context: Context, id: String) {
        val name = webName(id) ?: return
        if (!supported) return
        if (!fullDelete && runCatching { ProfileStore.getInstance().deleteProfile(name) }.getOrDefault(false)) {
            used(name).delete()
            return
        }
        clearWeb(context, listOf(id), cookies = true, cache = true) {
            if (name !in live) {
                runCatching { emptied(name).createNewFile() }
                used(name).delete()
            }
        }
        live -= name
    }

    /** There from when the WebView profile [name] was emptied until it is used again or deleted. */
    fun emptied(name: String) = File(filesDir, "emptied.$name")

    /**
     * There from the first use of the WebView profile [name] until it is emptied. WebView writes the
     * name of a new profile down seconds after its files: a run killed in between leaves files that
     * only this mark knows of, and WebView would give their folder to the next new profile.
     */
    private fun used(name: String) = File(filesDir, USED + name)

    /** The profiles WebView lists, and those it forgot. */
    fun known(listed: List<String>): List<String> =
        (listed + filesDir.list().orEmpty().filter { it.startsWith(USED) }.map { it.removePrefix(USED) }).distinct()

    /**
     * Soon after the start: the WebView profiles nothing needs any more. One that was not emptied
     * (the app was killed with an incognito tab open) is emptied now and goes at the next start.
     */
    fun sweep(context: Context) {
        if (!supported) return
        runCatching {
            val store = ProfileStore.getInstance()
            val listed = store.allProfileNames
            for (name in unneeded(known(listed))) runCatching {
                if (name !in listed || fullDelete && !emptied(name).exists()) forgetWeb(context.applicationContext, idOf(name))
                else if (store.deleteProfile(name)) {
                    emptied(name).delete()
                    used(name).delete()
                }
            }
        }
    }

    /** Those of WebView's profiles [names] that are to go: no row owns them, or no incognito tab is open. */
    fun unneeded(names: List<String>): List<String> =
        (orphans(names) + names.filter { it == DeviceInfo.INCOGNITO_PROFILE }).filter { it !in live }

    /**
     * Our WebView profiles among [names] that no row owns. None while the core's list was never
     * read (it failed to open): every profile's logins would go.
     */
    fun orphans(names: List<String>): List<String> =
        if (!listed) emptyList() else names.filter { n -> n.startsWith(WEB) && all.none { webName(it.id) == n } }

    /** Those of [ids] whose web data this WebView can reach: asking one without profiles for another than Main throws. */
    fun reachable(ids: List<String>): List<String> = if (supported) ids else ids.filter { it == MAIN }

    companion object {
        const val MAIN = "main"
        /** Not a row: the incognito tabs, which share one WebView profile (ADR-23). */
        const val INCOGNITO = "incognito"
        const val COLORS = 6
        const val MAX_NAME = 30
        private const val WEB = "ct_p_"
        private const val USED = "used."

        /** WebView's name for profile [id]; null is its default profile, which is Main's. */
        fun webName(id: String): String? = when (id) {
            MAIN -> null
            INCOGNITO -> DeviceInfo.INCOGNITO_PROFILE
            else -> WEB + id
        }

        /** The other way round, for one of ours. */
        private fun idOf(webName: String) = if (webName == DeviceInfo.INCOGNITO_PROFILE) INCOGNITO else webName.removePrefix(WEB)
    }
}
