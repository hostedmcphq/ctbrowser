package com.ctbrowser.adblock

import com.ctbrowser.core.Bench
import android.os.SystemClock
import android.util.Log
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.Core
import com.ctbrowser.core.EngineStatus
import com.ctbrowser.core.Http
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import com.ctbrowser.R
import com.ctbrowser.ui.t

/**
 * Loads the engine, then downloads due filter lists and rebuilds once (docs/04 §4.5, docs/01 §5.2).
 * Rust decides what is due and validates; this class only moves bytes (ADR-26). [metered]: the
 * network costs money now, for the data saver.
 */
class FilterUpdateCoordinator(private val core: Core, private val http: Http, private val metered: () -> Boolean) {

    /** A status from the core; `installed` = a new engine is serving requests. Main thread. */
    var onEngine: ((status: EngineStatus, installed: Boolean) -> Unit)? = null

    /** An update started or ended, with the error to show when every list failed. Main thread. */
    var onRunning: ((running: Boolean, error: String?) -> Unit)? = null

    private val downloads = Executors.newFixedThreadPool(3) { r -> Thread(r, "ct-filters") }

    /** Updates wait on downloads for minutes; they get their own thread, not the core pool. */
    private val worker = Executors.newSingleThreadExecutor { r -> Thread(r, "ct-filter-update").apply { priority = Thread.MIN_PRIORITY } }
    private val started = AtomicBoolean(false)
    private val running = AtomicBoolean(false)

    /** Once per process: the engine from disk, then lists due for an update 2 s later. */
    fun start(force: Boolean) {
        if (!started.compareAndSet(false, true)) return
        val clock = System.currentTimeMillis()
        worker.execute {
            val rss = if (Bench.ON) Bench.rssKb() else 0
            val load = SystemClock.elapsedRealtime()
            val status = EngineStatus.of(runCatching { core.call("adblock.loadEngine") }.getOrNull())
            report(status, installed = true)
            if (Bench.ON) Bench.log("engine ready since_process_start=${Bench.sinceProcessStartMs()}ms load=${SystemClock.elapsedRealtime() - load}ms " +
                "rss_delta=${(Bench.rssKb() - rss) / 1024}MB status=${status.kind} rules=${status.rules} lists=${status.lists}")
            Thread.sleep(2000)
            run(force)
            Log.i("CT_FILTERS", "first_run=$force ready_after=${System.currentTimeMillis() - clock}ms")
        }
    }

    /** "Update lists now" and later checks; ignored while one is running. [done] runs after, off the main thread. */
    fun update(force: Boolean, done: (() -> Unit)? = null) = worker.execute {
        run(force)
        done?.invoke()
    }

    private fun run(force: Boolean) {
        if (!running.compareAndSet(false, true)) return
        core.executor.post { onRunning?.invoke(true, null) }
        var error: String? = null
        try {
            val plans = core.call("filters.planUpdate", JSONObject().put("force", force).put("metered", metered())) as? JSONArray ?: JSONArray()
            if (plans.length() > 0) {
                val jobs = (0 until plans.length()).map { i -> downloads.submit<Result<Boolean>> { runCatching { fetch(plans.getJSONObject(i)) } } }
                val results = jobs.map { it.get() }
                val updated = results.count { it.getOrNull() == true }
                if (results.all { it.isFailure }) error = t(R.string.could_not_download_the_lists_check)
                if (updated > 0) report(EngineStatus.of(core.call("filters.rebuildEngine")), installed = true)
                Log.i("CT_FILTERS", "lists=${plans.length()} updated=$updated")
            }
        } catch (e: Exception) {
            error = e.message
        } finally {
            running.set(false)
            core.executor.post { onRunning?.invoke(false, error) }
        }
    }

    /** One list and its `!#include` files. True when the list changed. */
    private fun fetch(plan: JSONObject): Boolean {
        val id = plan.getString("id")
        val headers = buildMap {
            plan.optString("if_none_match").takeIf { it.isNotEmpty() && it != "null" }?.let { put("If-None-Match", it) }
            plan.optString("if_modified_since").takeIf { it.isNotEmpty() && it != "null" }?.let { put("If-Modified-Since", it) }
        }
        val res = http.get(plan.getString("url"), headers)
        var outcome = Core.unwrap(CtCore.applyList(id, res.status, res.body, res.etag, res.lastModified))
        while (outcome is JSONObject && outcome.has("NeedsIncludes")) {
            val urls = outcome.getJSONObject("NeedsIncludes").getJSONArray("urls")
            for (i in 0 until urls.length()) {
                val url = urls.getString(i)
                outcome = Core.unwrap(CtCore.applyInclude(id, url, http.get(url).body))
            }
        }
        return outcome is JSONObject && outcome.has("Updated")
    }

    private fun report(status: EngineStatus, installed: Boolean) {
        core.executor.post { onEngine?.invoke(status, installed) }
    }
}
