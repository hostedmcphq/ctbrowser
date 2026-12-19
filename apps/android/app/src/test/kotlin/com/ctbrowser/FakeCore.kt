package com.ctbrowser

import com.ctbrowser.core.Core
import com.ctbrowser.core.CoreExecutor
import org.json.JSONObject

/** Runs every core job at once on the test thread; delayed jobs wait until [runDelayed]. */
class ImmediateExecutor : CoreExecutor() {
    val delayed = LinkedHashSet<Runnable>()
    /** A busy pool: [run] jobs wait until [runHeld]. */
    var hold = false
    private val held = ArrayList<() -> Unit>()

    override fun <T> run(work: () -> T, done: (Result<T>) -> Unit) {
        val job = { done(runCatching(work)) }
        if (hold) held += job else job()
    }
    override fun execute(work: Runnable) = work.run()
    override fun serial(work: Runnable) = work.run()
    override fun post(work: Runnable) = work.run()
    override fun postDelayed(work: Runnable, ms: Long) {
        delayed += work
    }
    override fun cancel(work: Runnable) {
        delayed -= work
    }

    fun runHeld() {
        hold = false
        held.toList().also { held.clear() }.forEach { it() }
    }

    fun runDelayed() = delayed.toList().also { delayed.clear() }.forEach { it.run() }
}

/**
 * The dispatcher's side of ADR-25 for JVM tests: each method answers from [handlers] with the
 * `ok` value, or an `err` when the handler throws. Every call is kept in [calls].
 */
class FakeCore {
    val executor = ImmediateExecutor()
    val calls = mutableListOf<Pair<String, JSONObject>>()
    val handlers = mutableMapOf<String, (JSONObject) -> Any?>()
    val core = Core(executor, ::answer) { false }

    fun on(method: String, handler: (JSONObject) -> Any?) {
        handlers[method] = handler
    }

    fun called(method: String) = calls.filter { it.first == method }.map { it.second }

    private fun answer(method: String, args: String): String {
        val a = JSONObject(args)
        calls += method to a
        val h = handlers[method] ?: return JSONObject().put("ok", JSONObject.NULL).toString()
        return try {
            JSONObject().put("ok", h(a) ?: JSONObject.NULL).toString()
        } catch (e: Exception) {
            JSONObject().put("err", JSONObject().put("kind", "Storage").put("message", e.message)).toString()
        }
    }
}
