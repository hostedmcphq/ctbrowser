package com.ctbrowser.profiles

import android.content.Context
import android.webkit.CookieManager
import android.webkit.WebStorage
import android.webkit.WebView
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewCompat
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

    /** Puts a new [web] in the active profile, before anything else is done with it. */
    fun apply(web: WebView, id: String = active.id) {
        // Not caught: a page in the wrong profile would use the other account.
        webName(id)?.let { WebViewCompat.setProfile(web, it) }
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

    /**
     * Clears [cookies] (with site storage) and [cache] of the profiles [ids]; [done] runs when
     * all cookies are gone.
     */
    fun clearWeb(context: Context, ids: List<String>, cookies: Boolean, cache: Boolean, done: () -> Unit = {}) {
        val reach = reachable(ids)
        if (cache) for (id in reach) WebView(context).apply { apply(this, id); clearCache(true); destroy() }
        if (!cookies || reach.isEmpty()) return done()
        var left = reach.size
        for (id in reach) {
            (if (id == MAIN) WebStorage.getInstance() else web(id)?.webStorage)?.deleteAllData()
            val jar = jar(id)
            val one = { jar?.flush(); if (--left == 0) done() }
            if (jar == null) one() else jar.removeAllCookies { one() }
        }
    }

    /**
     * The WebView profile of a deleted [id]. WebView deletes one only before its first use in a
     * run; one that was open is emptied now and deleted by [sweep] at the next start.
     */
    private fun forgetWeb(context: Context, id: String) {
        val name = webName(id) ?: return
        if (!supported) return
        runCatching { ProfileStore.getInstance().deleteProfile(name) }
            .onFailure { clearWeb(context, listOf(id), cookies = true, cache = true) }
    }

    /** At start: WebView profiles that outlived their row go. */
    fun sweep() {
        if (!supported) return
        runCatching {
            val store = ProfileStore.getInstance()
            for (name in orphans(store.allProfileNames)) runCatching { store.deleteProfile(name) }
        }
    }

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
        const val COLORS = 6
        const val MAX_NAME = 30
        private const val WEB = "ct_p_"

        /** WebView's name for profile [id]; null is its default profile, which is Main's. */
        fun webName(id: String): String? = if (id == MAIN) null else WEB + id
    }
}
