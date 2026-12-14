package com.ctbrowser.browser

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.Looper

/**
 * Runs [onBack] once, on the main thread, when a working network comes back after there was none:
 * the offline status page then loads the page again by itself
 * (docs/decisions/2026-12-05-halaman-status.md §2). A working network that is already up when
 * watching starts has to go away and come back first; reloading at once would only show the same
 * page. A network without a working internet (not validated) counts as none.
 */
class OnlineWatch(context: Context, private val onBack: () -> Unit) {
    private val cm = context.getSystemService(ConnectivityManager::class.java)
    private val main = Handler(Looper.getMainLooper())

    @Volatile private var armed = cm?.let { c ->
        c.activeNetwork?.let { c.getNetworkCapabilities(it) }?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) != true
    } ?: false
    @Volatile private var done = false

    private val callback = object : ConnectivityManager.NetworkCallback() {
        override fun onLost(network: Network) {
            armed = true
        }

        override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
            if (!armed || done || !caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)) return
            done = true
            main.post { onBack() }
        }
    }

    init {
        runCatching { cm?.registerDefaultNetworkCallback(callback) }
    }

    fun stop() {
        done = true
        runCatching { cm?.unregisterNetworkCallback(callback) }
    }

    companion object {
        /** False when the phone has no network at all (Wi-Fi and mobile data off, airplane mode). */
        fun anyNetwork(context: Context): Boolean =
            context.getSystemService(ConnectivityManager::class.java)?.activeNetwork != null
    }
}
