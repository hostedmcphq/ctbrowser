package com.ctbrowser.browser

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.Looper

/**
 * Whether the network costs money (docs/decisions/2026-12-07-setelan-via.md §5.5 "Only on
 * Wi-Fi"): mobile data, or a Wi-Fi Android marks as metered, as a phone's hotspot. [onChange]
 * runs on the main thread after every change.
 */
class MeteredWatch(context: Context, private val onChange: () -> Unit) {
    private val cm = context.getSystemService(ConnectivityManager::class.java)
    private val main = Handler(Looper.getMainLooper())

    @Volatile var metered = cm?.isActiveNetworkMetered ?: false
        private set

    private val callback = object : ConnectivityManager.NetworkCallback() {
        override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
            val now = !caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
            if (now == metered) return
            metered = now
            main.post(onChange)
        }
    }

    init {
        runCatching { cm?.registerDefaultNetworkCallback(callback) }
    }

    fun stop() {
        runCatching { cm?.unregisterNetworkCallback(callback) }
    }
}
