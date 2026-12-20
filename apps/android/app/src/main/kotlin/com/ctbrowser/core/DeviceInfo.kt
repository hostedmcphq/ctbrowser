package com.ctbrowser.core

import android.app.Activity
import android.app.ActivityManager
import android.app.role.RoleManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.telephony.TelephonyManager
import androidx.webkit.WebViewFeature
import java.util.Locale

/** Device facts and system actions (docs/06 §3 `core`). */
object DeviceInfo {
    /** WebView profile of incognito tabs (ADR-23). */
    const val INCOGNITO_PROFILE = "ct_incognito"

    fun totalRamMb(context: Context): Int {
        val info = ActivityManager.MemoryInfo()
        (context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).getMemoryInfo(info)
        return (info.totalMem / (1024 * 1024)).toInt()
    }

    /** SIM country, else network country, else the locale's; no permission needed. */
    fun country(context: Context): String {
        val tm = context.getSystemService(Context.TELEPHONY_SERVICE) as? TelephonyManager
        return listOfNotNull(tm?.simCountryIso, tm?.networkCountryIso, Locale.getDefault().country)
            .firstOrNull { it.length == 2 }?.lowercase() ?: ""
    }

    /**
     * Android 10+: who holds the browser role. Asking who opens a link is for older ones only: since
     * Android 11 an app does not see the other browsers, and the answer is always this app.
     */
    fun isDefaultBrowser(context: Context): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val roles = context.getSystemService(RoleManager::class.java)
            if (roles != null && roles.isRoleAvailable(RoleManager.ROLE_BROWSER)) return roles.isRoleHeld(RoleManager.ROLE_BROWSER)
        }
        val pkg = context.packageManager.resolveActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://")), 0)
            ?.activityInfo?.packageName
        return pkg == context.packageName
    }

    /** The system's "default browser" dialog (Android 10+), or null: older, or already the default. */
    fun browserRoleIntent(context: Context): Intent? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return null
        val roles = context.getSystemService(RoleManager::class.java) ?: return null
        if (!roles.isRoleAvailable(RoleManager.ROLE_BROWSER) || roles.isRoleHeld(RoleManager.ROLE_BROWSER)) return null
        return roles.createRequestRoleIntent(RoleManager.ROLE_BROWSER)
    }

    /** The system's screen for default apps. */
    fun openDefaultApps(activity: Activity) {
        runCatching { activity.startActivity(Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS)) }
    }

    /** Incognito needs its own WebView profile; without it the option is not offered (ADR-23). */
    val multiProfile: Boolean by lazy { WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE) }

    /** An address goes without its tracking parameters ([cleanLink]). */
    fun share(activity: Activity, text: String, subject: String?) {
        val send = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, cleanLink(text))
            if (!subject.isNullOrEmpty()) putExtra(Intent.EXTRA_SUBJECT, subject)
        }
        runCatching { activity.startActivity(Intent.createChooser(send, null)) }
    }
}
