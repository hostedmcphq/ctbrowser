package com.ctbrowser.adblock

import com.ctbrowser.core.Core
import com.ctbrowser.core.EngineStatus

/**
 * Engine lifecycle (docs/09 §7): load after the first frame, then update lists in the background.
 * [generation] grows whenever a new engine is installed: host scripts must be rebuilt.
 */
class AdblockStatusStore(private val core: Core, private val filters: FilterUpdateCoordinator) {
    var engine: EngineStatus = EngineStatus.EMPTY
        private set
    var updating = false
        private set
    var lastError: String? = null
        private set
    var generation = 0
        private set
    private val listeners = mutableListOf<() -> Unit>()

    fun addListener(l: () -> Unit) = listeners.add(l)
    fun removeListener(l: () -> Unit) = listeners.remove(l)
    private fun changed() = listeners.toList().forEach { it() }

    init {
        filters.onEngine = { status, installed ->
            engine = status
            if (installed) generation++
            changed()
        }
        filters.onRunning = { running, error ->
            updating = running
            lastError = error
            changed()
        }
    }

    fun start(firstRun: Boolean) = filters.start(force = firstRun)

    fun update(force: Boolean) = filters.update(force)

    /** After switching lists or the preset: rebuild from disk now, then fetch new lists. */
    fun listsChanged() {
        core.executor.run({ EngineStatus.of(core.call("filters.rebuildEngine")) }) { r ->
            r.getOrNull()?.let { engine = it; generation++; changed() }
            filters.update(force = false)
        }
    }
}
