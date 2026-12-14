package com.ctbrowser.core

import android.os.Handler
import android.os.Looper
import org.json.JSONObject
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/** An error from the core: [kind] is the `CtError` variant or "Panic" (docs/03 §3). */
class CoreException(val kind: String, message: String) : Exception(message)

/**
 * Background threads for core calls; results come back on the main looper (docs/06 §1). Open so
 * JVM tests run everything at once on the calling thread; threads start on first use.
 */
open class CoreExecutor {
    private val pool: ExecutorService by lazy {
        Executors.newFixedThreadPool(2) { r -> Thread(r, "ct-core").apply { priority = Thread.NORM_PRIORITY - 1 } }
    }
    private val main by lazy { Handler(Looper.getMainLooper()) }
    private val lane: ExecutorService by lazy {
        Executors.newSingleThreadExecutor { r -> Thread(r, "ct-core-serial").apply { priority = Thread.NORM_PRIORITY - 1 } }
    }

    open fun <T> run(work: () -> T, done: (Result<T>) -> Unit) {
        pool.execute {
            val result = runCatching(work)
            main.post { done(result) }
        }
    }

    open fun execute(work: Runnable) = pool.execute(work)

    /** One at a time, in order: writes whose order matters (a visit, then its title). */
    open fun serial(work: Runnable) = lane.execute(work)

    open fun post(work: Runnable) {
        main.post(work)
    }

    /** Runs [work] on the main thread after [ms], replacing an earlier schedule of it. */
    open fun postDelayed(work: Runnable, ms: Long) {
        main.removeCallbacks(work)
        main.postDelayed(work, ms)
    }

    open fun cancel(work: Runnable) = main.removeCallbacks(work)
}

/**
 * Typed access to the dispatcher (ADR-25). Calls block, so they run on [CoreExecutor].
 * [transport] is `CtCore.call` in the app and a fake in JVM tests.
 */
class Core(
    val executor: CoreExecutor,
    private val transport: (method: String, args: String) -> String = CtCore::call,
    private val onMainThread: () -> Boolean = { Looper.myLooper() == Looper.getMainLooper() },
) {

    /** Runs [method] now on the calling thread and returns the `ok` value. */
    fun call(method: String, args: JSONObject = JSONObject()): Any? {
        check(!onMainThread()) { "core call $method on the UI thread" }
        return unwrap(transport(method, args.toString()))
    }

    fun <T> async(method: String, args: JSONObject = JSONObject(), parse: (Any?) -> T, done: (Result<T>) -> Unit) =
        executor.run({ parse(call(method, args)) }, done)

    companion object {
        /** `{"ok": value}` → value; `{"err": {...}}` → [CoreException]. */
        fun unwrap(answer: String): Any? {
            val json = JSONObject(answer)
            json.optJSONObject("err")?.let { throw CoreException(it.optString("kind"), it.optString("message")) }
            return json.opt("ok").takeUnless { it == JSONObject.NULL }
        }
    }
}
