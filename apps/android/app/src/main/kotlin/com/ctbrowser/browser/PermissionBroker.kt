package com.ctbrowser.browser

import android.Manifest
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import android.widget.LinearLayout
import com.ctbrowser.R
import com.ctbrowser.core.DisplayUrl
import com.ctbrowser.settings.PermissionState
import com.ctbrowser.settings.SitePermission
import com.ctbrowser.settings.SitePolicy
import com.ctbrowser.tabs.Tab
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import org.json.JSONObject

/**
 * Camera, microphone and location for pages (docs/06 §8.7, docs/07 §13): the site's setting
 * decides, otherwise an Allow/Block sheet for the tab in view. Android's own permission is asked
 * only after the person allowed the site. Answers in incognito are not saved.
 */
class PermissionBroker(private val activity: BrowserActivity) {
    private var asking: Pair<Any, Sheet>? = null

    /** `getUserMedia` (camera, microphone) and protected content (DRM); anything else (MIDI) is refused. */
    fun onRequest(tab: Tab, request: PermissionRequest) {
        val origin = request.origin.toString()
        val wanted = request.resources.mapNotNull {
            when (it) {
                PermissionRequest.RESOURCE_VIDEO_CAPTURE -> SitePermission.Camera
                PermissionRequest.RESOURCE_AUDIO_CAPTURE -> SitePermission.Microphone
                PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID -> SitePermission.ProtectedMedia
                else -> null
            }
        }.distinct()
        if (wanted.isEmpty() || !secure(origin)) return request.deny()
        decide(tab, origin, wanted, request) { allowed ->
            if (!allowed) return@decide request.deny()
            request.grant(request.resources.filter {
                it == PermissionRequest.RESOURCE_VIDEO_CAPTURE || it == PermissionRequest.RESOURCE_AUDIO_CAPTURE ||
                    it == PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID
            }.toTypedArray())
        }
    }

    /** The page withdrew its request: its sheet goes too. */
    fun onCanceled(request: PermissionRequest) {
        val (key, sheet) = asking ?: return
        if (key === request) sheet.dismiss()
    }

    fun onGeolocation(tab: Tab, origin: String, callback: GeolocationPermissions.Callback) {
        if (!secure(origin)) return callback.invoke(origin, false, false)
        // WebView does not keep the answer (retain = false): Site settings does.
        decide(tab, origin, listOf(SitePermission.Location), callback) { allowed -> callback.invoke(origin, allowed, false) }
    }

    /** Pages on https, or on this device, where browsers allow these features at all. */
    private fun secure(origin: String) = origin.startsWith("https://") ||
        origin.startsWith("http://localhost") || origin.startsWith("http://127.0.0.1")

    private fun decide(tab: Tab, origin: String, wanted: List<SitePermission>, key: Any, done: (Boolean) -> Unit) {
        // Incognito keeps a site's Block but asks again where normal tabs allowed (docs/07 §13).
        val states = wanted.map { p ->
            SitePolicy.state(origin, p).let { if (tab.incognito && it == PermissionState.Allow) PermissionState.Default else it }
        }
        when {
            PermissionState.Block in states -> done(false)
            states.all { it == PermissionState.Allow } -> android(wanted, done)
            // Only the tab in view may ask; a background tab is refused.
            tab !== activity.graph.tabs.active || activity.isFinishing -> done(false)
            else -> ask(tab, origin, wanted, key) { allow ->
                if (!tab.incognito && allow != null) remember(origin, wanted.filterIndexed { i, _ -> states[i] == PermissionState.Default }, allow)
                if (allow == true) android(wanted, done) else done(false)
            }
        }
    }

    /** The answer becomes the site's setting (normal tabs only). */
    private fun remember(origin: String, perms: List<SitePermission>, allow: Boolean) {
        val core = activity.graph.core
        for (p in perms) {
            val args = JSONObject().put("url_or_host", origin).put("permission", p.name)
                .put("state", if (allow) PermissionState.Allow.name else PermissionState.Block.name)
            core.executor.run({ core.call("sites.setSitePermission", args) }) {}
        }
    }

    /** Android's permission for what the site was allowed; a refusal there is explained once. */
    private fun android(wanted: List<SitePermission>, done: (Boolean) -> Unit) {
        val perms = wanted.flatMap {
            when (it) {
                SitePermission.Camera -> listOf(Manifest.permission.CAMERA)
                SitePermission.Microphone -> listOf(Manifest.permission.RECORD_AUDIO)
                SitePermission.Location -> listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION)
                else -> emptyList() // protected content needs no Android permission
            }
        }
        if (perms.isEmpty()) return done(true)
        activity.withPermissions(perms) { granted ->
            val ok = wanted.all {
                when (it) {
                    SitePermission.Camera -> granted[Manifest.permission.CAMERA] == true
                    SitePermission.Microphone -> granted[Manifest.permission.RECORD_AUDIO] == true
                    SitePermission.Location -> granted[Manifest.permission.ACCESS_FINE_LOCATION] == true || granted[Manifest.permission.ACCESS_COARSE_LOCATION] == true
                    else -> true
                }
            }
            if (!ok) activity.snack(t(R.string.ctbrowser_has_no_permission_for_x, what(wanted)), t(R.string.settings)) { activity.openAppSettings() }
            done(ok)
        }
    }

    /** Allow/Block sheet; null when it was closed without an answer. */
    private fun ask(tab: Tab, origin: String, wanted: List<SitePermission>, key: Any, onAnswer: (Boolean?) -> Unit) {
        asking?.second?.dismiss()
        val p = activity.palette
        val sheet = Sheet(activity, p)
        var answered = false
        fun answer(v: Boolean?) {
            if (answered) return
            answered = true
            if (asking?.first === key) asking = null
            onAnswer(v)
        }
        sheet.onDismiss = { answer(null) }
        val site = DisplayUrl.of(origin).let { it.sub + it.domain }.ifEmpty { origin }
        val drm = SitePermission.ProtectedMedia in wanted
        sheet.title(if (drm) t(R.string.x_wants_to_play_protected_content, site) else t(R.string.x_wants_to_use_y, site, what(wanted)))
        val note = t(if (tab.incognito) R.string.incognito_answer_not_saved else R.string.you_can_change_this_in_site_settings)
        sheet.content.addView(text(activity, if (drm) t(R.string.protected_content_explained) + " " + note else note, 14f, p.inkMuted).apply {
            setPadding(activity.dp(20), 0, activity.dp(20), activity.dp(8))
        })
        sheet.content.addView(LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL or Gravity.END
            setPadding(activity.dp(8), activity.dp(8), activity.dp(20), 0)
            addView(textButton(activity, p, t(R.string.block), p.inkMuted) { answer(false); sheet.dismiss() })
            addView(primaryButton(activity, p, t(R.string.allow)) { answer(true); sheet.dismiss() },
                LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(8) })
        })
        asking = key to sheet
        sheet.show()
    }

    private fun what(wanted: List<SitePermission>) = t(when {
        SitePermission.Location in wanted -> R.string.your_location
        SitePermission.Camera in wanted && SitePermission.Microphone in wanted -> R.string.your_camera_and_microphone
        SitePermission.Camera in wanted -> R.string.your_camera
        else -> R.string.your_microphone
    })
}
