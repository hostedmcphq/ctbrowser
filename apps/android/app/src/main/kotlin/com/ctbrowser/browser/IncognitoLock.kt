package com.ctbrowser.browser

import android.annotation.SuppressLint
import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import com.ctbrowser.R
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text

/**
 * Incognito lock (docs/06 §8.7, docs/09 §11.4): after the app was in the background, incognito
 * tabs stay covered until the person unlocks with a fingerprint, face or the screen lock
 * (`BiometricPrompt`, 0 KB). API 30+ takes the screen lock too; API 28–29 biometrics only.
 */
object IncognitoLock {
    /** The phone can prove it is its owner; otherwise the setting cannot be turned on. */
    fun available(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < 28) return false
        val keyguard = context.getSystemService(KeyguardManager::class.java) ?: return false
        if (!keyguard.isDeviceSecure) return false
        if (Build.VERSION.SDK_INT >= 30) return true
        if (Build.VERSION.SDK_INT == 29) {
            @Suppress("DEPRECATION")
            return context.getSystemService(BiometricManager::class.java)?.canAuthenticate() == BiometricManager.BIOMETRIC_SUCCESS
        }
        // Android 9: FingerprintManager, which left the SDK in API 37 but is still on the phone.
        if (!context.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_FINGERPRINT)) return false
        val fingerprints = context.getSystemService("fingerprint") ?: return false
        return runCatching { fingerprints.javaClass.getMethod("hasEnrolledFingerprints").invoke(fingerprints) == true }.getOrDefault(false)
    }

    /** Shows the system's unlock prompt; [done] gets true once the person is through. */
    @SuppressLint("NewApi") // callers check available() first
    fun unlock(activity: Activity, done: (Boolean) -> Unit) {
        if (Build.VERSION.SDK_INT < 28) return done(false)
        val builder = BiometricPrompt.Builder(activity).setTitle(t(R.string.unlock_incognito_tabs))
        if (Build.VERSION.SDK_INT >= 30) {
            builder.setAllowedAuthenticators(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK or
                android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL)
        } else {
            builder.setNegativeButton(t(R.string.cancel), activity.mainExecutor) { _, _ -> done(false) }
        }
        val callback = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult?) = done(true)
            override fun onAuthenticationError(errorCode: Int, errString: CharSequence?) = done(false)
        }
        runCatching { builder.build().authenticate(CancellationSignal(), activity.mainExecutor, callback) }.onFailure { done(false) }
    }
}

/** What covers incognito tabs while they are locked. */
@SuppressLint("ViewConstructor")
class IncognitoLockView(context: Context, p: Palette, onUnlock: () -> Unit, onOtherTabs: (() -> Unit)?) : FrameLayout(context) {
    init {
        setBackgroundColor(p.paper)
        isClickable = true
        isFocusable = true
        addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(28), 0, dp(28), 0)
            addView(ImageView(context).apply { setImageDrawable(icon(context, R.drawable.ic_lock, p.inkMuted)) }, LinearLayout.LayoutParams(dp(40), dp(40)))
            addView(text(context, t(R.string.incognito_tabs_are_locked), 22f, p.ink, bold = true).apply {
                gravity = Gravity.CENTER
                setPadding(0, dp(16), 0, dp(24))
                if (Build.VERSION.SDK_INT >= 28) isAccessibilityHeading = true
            })
            addView(primaryButton(context, p, t(R.string.unlock)) { onUnlock() }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
            onOtherTabs?.let { addView(textButton(context, p, t(R.string.see_other_tabs)) { it() }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = dp(8) }) }
        }, LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER))
    }
}
