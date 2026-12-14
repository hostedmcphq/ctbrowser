package com.ctbrowser.core

import android.os.Process
import android.os.SystemClock
import android.util.Log
import com.ctbrowser.BuildConfig
import java.io.File
import java.util.Locale
import java.util.concurrent.atomic.AtomicInteger

/**
 * Measurements for the budgets of docs/09 §8 on phones (week 18). Dev builds only: every call
 * site checks [ON], a constant that is false in prod, so R8 drops this object there. Results go
 * to logcat under `CT_BENCH`; `tool/bench/phone.py` drives it with `am start --es bench …`.
 */
object Bench {
    const val ON = BuildConfig.MEASURE
    private const val TAG = "CT_BENCH"

    /** Durations in ns from any thread; past the buffer, samples wait for the next report. */
    class Samples(private val name: String) {
        private val values = LongArray(1 shl 16)
        private val count = AtomicInteger()

        fun add(nanos: Long) {
            val i = count.getAndIncrement()
            if (i < values.size) values[i] = nanos
        }

        /** p50, p95, p99 and max since the last report, which starts a new window. */
        fun report(label: String) {
            val n = minOf(count.getAndSet(0), values.size)
            val sorted = values.copyOf(n).apply { sort() }
            fun us(q: Double) = if (n == 0) 0.0 else sorted[minOf(n - 1, (q * n).toInt())] / 1000.0
            log("$name $label n=$n p50=%.1fus p95=%.1fus p99=%.1fus max=%.1fus".format(Locale.ROOT, us(0.50), us(0.95), us(0.99), us(1.0)))
        }
    }

    /** `shouldInterceptRequest` end to end: wall time, the thread's CPU time, and `CtCore.check` (JNI + Rust) alone. */
    val interceptWall = Samples("intercept_wall")
    val interceptCpu = Samples("intercept_cpu")
    val core = Samples("core_check")

    /** `intercept_wall` again, split by the kind of core the thread was on (one call in four). */
    private val wallLittle = Samples("intercept_wall_little")
    private val wallBig = Samples("intercept_wall_big")
    private val sampled = AtomicInteger()

    /** CPUs of the slowest cluster (lowest `cpuinfo_max_freq`); empty on one-cluster phones. */
    private val littleCpus: Set<Int> by lazy {
        val max = (File("/sys/devices/system/cpu").list() ?: emptyArray())
            .mapNotNull { Regex("cpu(\\d+)").matchEntire(it)?.groupValues?.get(1)?.toInt() }
            .associateWith { c -> runCatching { File("/sys/devices/system/cpu/cpu$c/cpufreq/cpuinfo_max_freq").readText().trim().toLong() }.getOrDefault(0L) }
        val low = max.values.minOrNull() ?: 0L
        if (max.values.distinct().size < 2) emptySet() else max.filterValues { it == low }.keys
    }

    /** The CPU this thread last ran on (`/proc/thread-self/stat` field 39), or -1. */
    fun cpu(): Int = runCatching {
        val s = File("/proc/thread-self/stat").readText()
        s.substring(s.lastIndexOf(')') + 2).split(' ')[36].toInt()
    }.getOrDefault(-1)

    /** The clock of [cpu] in MHz right now (`scaling_cur_freq`), or -1 when unreadable. */
    private fun mhz(cpu: Int): Int = if (cpu < 0) -1 else runCatching {
        File("/sys/devices/system/cpu/cpu$cpu/cpufreq/scaling_cur_freq").readText().trim().toInt() / 1000
    }.getOrDefault(-1)

    private fun median(values: List<Int>) = values.sorted().let { if (it.isEmpty()) -1 else it[it.size / 2] }

    /** Calls per thread name and the most running at once: are intercepts serial or parallel? */
    private val threads = java.util.concurrent.ConcurrentHashMap<String, AtomicInteger>()
    private val inside = AtomicInteger()
    private val mostInside = AtomicInteger()

    fun enter() {
        val n = inside.incrementAndGet()
        mostInside.accumulateAndGet(n, ::maxOf)
        threads.computeIfAbsent(Thread.currentThread().name) { AtomicInteger() }.incrementAndGet()
    }

    fun leave() {
        inside.decrementAndGet()
    }

    /** After a timed call: files one call in four under the cluster it ran on. */
    fun byCluster(nanos: Long) {
        if (sampled.getAndIncrement() % 4 != 0) return
        val c = cpu()
        if (c >= 0) (if (c in littleCpus) wallLittle else wallBig).add(nanos)
    }

    /** The last requests checked, to replay through JNI on one thread (`bench replay`). */
    private val recent = java.util.ArrayDeque<Array<String?>>()

    fun record(url: String, source: String, accept: String?, tab: Int) = synchronized(recent) {
        if (recent.size == 2000) recent.removeFirst()
        recent.addLast(arrayOf(url, source, accept, tab.toString()))
    }

    /**
     * Replays the recorded requests twice through `CtCore.check` on the calling thread: as
     * subresources (JNI + Rust engine), then as main frames, which Rust answers before the
     * engine (JNI and string passing only). Then 500 of them 3 ms apart, as a page load spaces
     * them. Blocked ones count again in the dev app's shield and daily stats. Call off the main
     * thread.
     */
    fun replay() {
        val requests = synchronized(recent) { recent.toList() }
        val full = Samples("replay_check")
        val bare = Samples("replay_jni_only")
        val busyMhz = ArrayList<Int>()
        repeat(2) { round ->
            for ((i, r) in requests.withIndex()) {
                val t0 = SystemClock.elapsedRealtimeNanos()
                CtCore.check(r[0]!!, r[1]!!, false, r[2], r[3]!!.toInt())
                val t1 = SystemClock.elapsedRealtimeNanos()
                CtCore.check(r[0]!!, r[1]!!, true, r[2], r[3]!!.toInt())
                val t2 = SystemClock.elapsedRealtimeNanos()
                full.add(t1 - t0); bare.add(t2 - t1)
                if (i % 50 == 0) busyMhz += mhz(cpu())
            }
            full.report(if (round == 0) "first" else "warm")
            bare.report(if (round == 0) "first" else "warm")
        }
        // Spread out like a page load: the scheduler sees a light thread and keeps the clock low.
        val little = Samples("replay_sparse_little")
        val big = Samples("replay_sparse_big")
        val littleMhz = ArrayList<Int>()
        val bigMhz = ArrayList<Int>()
        for (r in requests.take(500)) {
            Thread.sleep(3)
            val t0 = SystemClock.elapsedRealtimeNanos()
            CtCore.check(r[0]!!, r[1]!!, false, r[2], r[3]!!.toInt())
            val t1 = SystemClock.elapsedRealtimeNanos()
            val c = cpu()
            if (c < 0) continue
            if (c in littleCpus) { little.add(t1 - t0); littleMhz += mhz(c) } else { big.add(t1 - t0); bigMhz += mhz(c) }
        }
        little.report("sparse")
        big.report("sparse")
        log("replay_mhz median back_to_back=${median(busyMhz)} sparse_little=${median(littleMhz)} sparse_big=${median(bigMhz)}")
    }

    fun interceptReport(label: String) {
        log("intercept_threads $label most_at_once=${mostInside.getAndSet(0)} " + threads.entries.sortedByDescending { it.value.get() }.joinToString { "${it.key}=${it.value.get()}" })
        threads.clear()
        wallLittle.report(label)
        wallBig.report(label)
        interceptWall.report(label)
        interceptCpu.report(label)
        core.report(label)
    }

    /** Resident memory of the process (`/proc/self/statm`, 4 KB pages). */
    fun rssKb(): Long = runCatching { File("/proc/self/statm").readText().trim().split(' ')[1].toLong() * 4 }.getOrDefault(0)

    /**
     * One `bench load` (main thread): ms from the navigation to the first paint and to the load
     * event. Each load gets a tab of its own ([loadTab]), so a page still finishing in an earlier
     * tab cannot answer for it: on the same site its host matched, with its blocked count.
     */
    private var loadStart = 0L
    private var loadSite = ""
    var loadTab: String? = null
    private var visibleSeen = false
    private var finishedSeen = false

    fun loadBegin(url: String) {
        loadStart = SystemClock.elapsedRealtime()
        loadSite = (android.net.Uri.parse(url).host ?: "").removePrefix("www.")
        loadTab = null
        visibleSeen = false
        finishedSeen = false
    }

    /** Only the page asked for, in its own tab: not `about:blank`, nor another tab's page. */
    private fun ours(url: String, tab: String) = loadStart > 0 && tab == loadTab && loadSite.isNotEmpty() &&
        (android.net.Uri.parse(url).host ?: "").endsWith(loadSite)

    fun pageVisible(url: String, tab: String) {
        if (visibleSeen || !ours(url, tab)) return
        visibleSeen = true
        log("page_visible $loadSite ms=${SystemClock.elapsedRealtime() - loadStart}")
    }

    fun pageFinished(url: String, tab: String, blocked: Int) {
        if (finishedSeen || !ours(url, tab)) return
        finishedSeen = true
        log("page_finished $loadSite ms=${SystemClock.elapsedRealtime() - loadStart} blocked=$blocked")
    }

    /** A startup milestone: ms since the process started. */
    fun mark(name: String) = log("start $name at=${sinceProcessStartMs()}ms")

    fun sinceProcessStartMs(): Long = SystemClock.elapsedRealtime() - Process.getStartElapsedRealtime()

    fun log(message: String) {
        Log.i(TAG, message)
    }
}
