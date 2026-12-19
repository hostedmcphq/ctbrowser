package com.ctbrowser.browser

import android.app.Activity
import android.content.Context
import android.graphics.Color
import android.net.http.SslCertificate
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.text.InputType
import android.view.inputmethod.EditorInfo
import android.widget.Button
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.core.CtCore
import com.ctbrowser.core.Format
import com.ctbrowser.core.Core
import com.ctbrowser.profiles.Profiles
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.Toggle
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.haptic
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.text
import org.json.JSONObject
import java.text.DateFormat
import com.ctbrowser.ui.t

/** The app's switch, [Toggle] (no Material Components). */
fun themedSwitch(context: Context, p: Palette): Toggle = Toggle(context, p)

/** Filled button, accent by default, 48 dp (docs/10 §10). */
fun primaryButton(context: Context, p: Palette, label: String, fill: Int = p.accent, onClick: () -> Unit): Button = Button(context).apply {
    text = label
    isAllCaps = false
    style(16f, p.onAccent, bold = true)
    background = ripple(p, rounded(fill, context.dpf(24f)), rounded(Color.WHITE, context.dpf(24f)))
    stateListAnimator = null
    minHeight = context.dp(48)
    setPadding(context.dp(24), 0, context.dp(24), 0)
    whenTapped(Haptic.CONFIRM) { onClick() }
}

fun textButton(context: Context, p: Palette, label: String, color: Int = p.accent, onClick: () -> Unit): TextView =
    text(context, label, 15f, color, bold = true).apply {
        gravity = Gravity.CENTER
        minHeight = context.dp(48)
        setPadding(context.dp(12), 0, context.dp(12), 0)
        background = ripple(p, null, rounded(Color.WHITE, context.dpf(24f)))
        whenTapped { onClick() }
    }

/** Single-line text field on the field tint, used by sheets that ask for a name or address. */
fun inputField(context: Context, p: Palette, value: String, hint: String, url: Boolean = false): EditText = EditText(context).apply {
    setText(value)
    this.hint = hint
    setSingleLine()
    style(16f, p.ink)
    setHintTextColor(p.inkMuted)
    inputType = if (url) InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
    else InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
    background = rounded(p.field, context.dpf(12f))
    setPadding(context.dp(14), context.dp(12), context.dp(14), context.dp(12))
}

/**
 * Cancel on the left, the action filled on the right: the end of every asking sheet. Without
 * [dismiss] the action closes the sheet itself, once its answer is complete.
 */
fun sheetActions(context: Context, p: Palette, sheet: Sheet, action: String, fill: Int = p.accent, dismiss: Boolean = true, onAction: () -> Unit): View =
    LinearLayout(context).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL or Gravity.END
        setPadding(context.dp(8), context.dp(8), context.dp(20), 0)
        addView(textButton(context, p, t(R.string.cancel), p.inkMuted) { sheet.dismiss() })
        addView(primaryButton(context, p, action, fill) {
            if (dismiss) sheet.dismiss()
            onAction()
        }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = context.dp(8) })
    }

/** Asks before something that cannot be undone, in a sheet like the rest of the app. */
fun confirmSheet(activity: Activity, p: Palette, title: String, message: String?, action: String, destructive: Boolean = true, onConfirm: () -> Unit) {
    val sheet = Sheet(activity, p)
    sheet.title(title)
    if (message != null) sheet.content.addView(text(activity, message, 15f, p.inkMuted).apply {
        setPadding(activity.dp(20), 0, activity.dp(20), activity.dp(8))
    })
    sheet.content.addView(sheetActions(activity, p, sheet, action, if (destructive) p.alert else p.accent, onAction = onConfirm))
    sheet.show()
}

/** Asks for one line of text, such as a folder name; the keyboard opens with it. */
fun promptSheet(activity: Activity, p: Palette, title: String, hint: String, action: String, initial: String = "", url: Boolean = false, onDone: (String) -> Unit) {
    val sheet = Sheet(activity, p)
    sheet.title(title)
    val field = inputField(activity, p, initial, hint, url)
    sheet.content.addView(field, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
        setMargins(activity.dp(20), 0, activity.dp(20), activity.dp(4))
    })
    fun done() {
        val value = field.text.toString().trim()
        if (value.isEmpty()) return
        sheet.dismiss()
        onDone(value)
    }
    field.imeOptions = EditorInfo.IME_ACTION_DONE
    field.setOnEditorActionListener { _, _, _ -> done(); true }
    sheet.content.addView(LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL or Gravity.END
        setPadding(activity.dp(8), activity.dp(8), activity.dp(20), 0)
        addView(textButton(activity, p, t(R.string.cancel), p.inkMuted) { sheet.dismiss() })
        addView(primaryButton(activity, p, action) { done() },
            LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(8) })
    })
    sheet.show()
    sheet.focus(field)
}

/**
 * A site's own sign-in (HTTP Basic or Digest, docs/06 §8.7). Nothing is stored; closing the sheet
 * any other way than Sign in answers "no", and the site shows its own refusal page.
 */
fun signInSheet(activity: Activity, p: Palette, host: String, plainHttp: Boolean, onAnswer: (Pair<String, String>?) -> Unit) {
    val sheet = Sheet(activity, p)
    var answered = false
    fun answer(value: Pair<String, String>?) {
        if (answered) return
        answered = true
        onAnswer(value)
    }
    sheet.onDismiss = { answer(null) }
    sheet.title(t(R.string.sign_in))
    sheet.content.addView(text(activity, t(R.string.x_asks_you_to_sign_in, host), 15f, p.inkMuted).apply {
        setPadding(activity.dp(20), 0, activity.dp(20), activity.dp(12))
    })
    if (plainHttp) sheet.content.addView(text(activity, t(R.string.sign_in_not_private), 14f, p.alert).apply {
        setPadding(activity.dp(20), 0, activity.dp(20), activity.dp(12))
    })
    val user = inputField(activity, p, "", t(R.string.user_name)).apply {
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_NORMAL
        imeOptions = EditorInfo.IME_ACTION_NEXT
    }
    val pass = inputField(activity, p, "", t(R.string.password)).apply {
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        imeOptions = EditorInfo.IME_ACTION_DONE
    }
    fun done() {
        answer(user.text.toString() to pass.text.toString())
        sheet.dismiss()
    }
    pass.setOnEditorActionListener { _, _, _ -> done(); true }
    for (f in listOf(user, pass)) sheet.content.addView(f, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
        setMargins(activity.dp(20), 0, activity.dp(20), activity.dp(8))
    })
    sheet.content.addView(LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL or Gravity.END
        setPadding(activity.dp(8), activity.dp(4), activity.dp(20), 0)
        addView(textButton(activity, p, t(R.string.cancel), p.inkMuted) { sheet.dismiss() })
        addView(primaryButton(activity, p, t(R.string.sign_in)) { done() },
            LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(8) })
    })
    sheet.show()
    sheet.focus(user)
}

/** A switch row: title, explanation, switch; the whole row toggles. */
fun switchRow(context: Context, p: Palette, title: String, subtitle: String?, checked: Boolean, onChange: (Boolean) -> Unit): View {
    val sw = themedSwitch(context, p).apply { isChecked = checked; isClickable = false; isFocusable = false }
    return LinearLayout(context).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(60)
        setPadding(context.dp(20), context.dp(8), context.dp(16), context.dp(8))
        background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
        addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(context, title, 16f, p.ink, bold = true))
            if (subtitle != null) addView(text(context, subtitle, 13f, p.inkMuted).apply { setPadding(0, context.dp(2), 0, 0) })
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        addView(sw, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = context.dp(12) })
        contentDescription = title
        whenTapped(null) {
            sw.isChecked = !sw.isChecked
            haptic(Haptic.toggle(sw.isChecked))
            onChange(sw.isChecked)
        }
    }
}

/** Whether ad blocking is on for the site (typed JNI, an in-memory read). */
@Suppress("UnusedReceiverParameter")
fun Core.siteEnabledNow(url: String): Boolean = CtCore.isSiteEnabled(url)

/**
 * The site sheet behind the omnibox's site button (docs/decisions/2026-12-07-omnibox-satu-tombol.md),
 * grown out of the address bar [anchor], in two levels so it opens small (owner, 7 December 2026).
 * The summary: the domain, the connection as one row, this page's blocked count with the site's ad
 * blocking switch, the privacy report, the simplified view when [onReader] is given, then what was
 * set for the site and its cookies. The connection row opens its explanation and the certificate
 * (docs/07 §4.2), the blocked row the split and the ad blocking settings, both in the same sheet;
 * Back returns to the summary. [onClosed] gets true when the site switch changed, so the page
 * reloads with the new setting.
 */
fun showSiteSheet(activity: Activity, p: Palette, core: Core, profiles: Profiles, url: String, tabId: Int, certificate: SslCertificate?, bypassed: Boolean,
                  incognito: Boolean = false, anchor: View? = null, onReader: (() -> Unit)? = null, onAdblockSettings: () -> Unit = {},
                  onSiteSettings: (() -> Unit)? = null, onReport: (() -> Unit)? = null, onClosed: (Boolean) -> Unit) {
    val sheet = Sheet(activity, p, anchor)
    val https = url.startsWith("https://")
    val secure = https && !bypassed
    val (res, color, title, body) = when {
        secure -> Quad(R.drawable.ic_lock, p.ink, t(R.string.connection_is_secure),
            t(R.string.what_you_send_to_this_site))
        bypassed -> Quad(R.drawable.ic_gpp_bad, p.alert, t(R.string.certificate_not_valid),
            t(R.string.you_chose_to_continue_although_the))
        else -> Quad(R.drawable.ic_warning, p.alert, t(R.string.connection_is_not_secure),
            t(R.string.this_site_does_not_use_encryption))
    }
    fun level(shown: Boolean) = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        visibility = if (shown) View.VISIBLE else View.GONE
        sheet.content.addView(this, MATCH_PARENT, WRAP_CONTENT)
    }
    val summary = level(true)
    val connection = level(false)
    val blockedLevel = level(false)
    var current: View = summary
    fun go(next: View, focus: View?) {
        if (next === current) return
        sheet.swap(current, next, focus)
        current = next
    }
    sheet.onBack = { (current !== summary).also { if (it) go(summary, null) } }

    /** A second level's head: Back to the summary and the level's name. */
    fun head(into: LinearLayout, name: String, tint: Int): View {
        val label = text(activity, name, 18f, tint, bold = true).apply { if (android.os.Build.VERSION.SDK_INT >= 28) isAccessibilityHeading = true }
        into.addView(LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(activity.dp(8), 0, activity.dp(20), activity.dp(4))
            addView(com.ctbrowser.ui.iconButton(activity, p, R.drawable.ic_arrow_back, t(R.string.back)) { go(summary, null) })
            addView(label, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(4) })
        })
        return label
    }

    /** A summary row that opens a second level: icon, title, what it holds at the end, chevron. */
    fun link(iconRes: Int, iconTint: Int, name: String, nameTint: Int, onTap: () -> Unit) = LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = activity.dp(52)
        setPadding(activity.dp(20), 0, activity.dp(16), 0)
        background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
        addView(ImageView(activity).apply { setImageDrawable(icon(activity, iconRes, iconTint)) },
            LinearLayout.LayoutParams(activity.dp(24), activity.dp(24)).apply { marginEnd = activity.dp(20) })
        addView(text(activity, name, 16f, nameTint), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        addView(ImageView(activity).apply { setImageDrawable(icon(activity, R.drawable.ic_chevron_right, p.inkMuted)) },
            LinearLayout.LayoutParams(activity.dp(20), activity.dp(20)))
        contentDescription = name
        whenTapped { onTap() }
    }

    // ---------- the summary ----------
    summary.addView(TextView(activity).apply {
        text = domainText(activity, url, p, showRest = false)
        style(18f, p.ink)
        setPadding(activity.dp(20), 0, activity.dp(20), activity.dp(8))
    })
    lateinit var connectionHead: View
    summary.addView(link(res, color, title, if (color == p.alert) p.alert else p.ink) { go(connection, connectionHead) })

    // Ad blocking on this page (the former shield sheet, docs/10 §4 `ShieldSheet`): the count and
    // what it means open the split; the switch beside them turns blocking off for the site.
    val initial = core.siteEnabledNow(url)
    var blocking = initial
    val stats = CtCore.tabStats(tabId)
    val blocked = (stats ushr 32).toInt()
    val trackers = (stats and 0xFFFFFFFFL).toInt()
    lateinit var blockedHead: View
    val reload = primaryButton(activity, p, t(R.string.reload_page)) { sheet.dismiss() }.apply { visibility = View.GONE }
    val toggle = themedSwitch(activity, p).apply {
        isChecked = blocking
        contentDescription = t(R.string.block_ads_on_this_site)
        setOnCheckedChangeListener { _, on ->
            core.executor.run({ core.call("adblock.setSiteEnabled", JSONObject().put("url_or_host", url).put("enabled", on)) }) { r ->
                if (r.isSuccess) blocking = on
                reload.visibility = if (blocking != initial) View.VISIBLE else View.GONE
            }
        }
    }
    summary.addView(LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(0, 0, activity.dp(16), 0)
        addView(LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = activity.dp(64)
            setPadding(activity.dp(20), activity.dp(8), activity.dp(12), activity.dp(8))
            background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
            addView(ImageView(activity).apply { setImageDrawable(icon(activity, R.drawable.ic_shield, if (initial) p.accent else p.inkMuted)) },
                LinearLayout.LayoutParams(activity.dp(24), activity.dp(24)).apply { marginEnd = activity.dp(20) })
            addView(LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                addView(text(activity, t(R.string.block_ads_on_this_site), 16f, p.ink))
                addView(text(activity, t(if (initial) R.string.ads_and_trackers_blocked_on_this else R.string.ad_blocking_is_off_on_this), 13f, p.inkMuted)
                    .apply { setPadding(0, activity.dp(2), 0, 0) })
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            // The count in the omnibox badge's colours (DESIGN.md §1), so the two read as one.
            if (initial) addView(text(activity, Format.digits(blocked), 14f, p.onAccent, bold = true).apply {
                fontFeatureSettings = "tnum"
                gravity = Gravity.CENTER
                minWidth = activity.dp(28)
                setPadding(activity.dp(8), activity.dp(3), activity.dp(8), activity.dp(3))
                background = rounded(p.accent, activity.dpf(12f))
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(12) })
            contentDescription = if (initial) "${t(R.string.ads_and_trackers_blocked_on_this)}: ${Format.digits(blocked)}" else t(R.string.ad_blocking_is_off_on_this)
            whenTapped { go(blockedLevel, blockedHead) }
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        addView(View(activity).apply { setBackgroundColor(p.line) }, LinearLayout.LayoutParams(1, activity.dp(32)).apply { marginEnd = activity.dp(12) })
        // 48 dp tall to the finger; the 32 dp track sits in the middle.
        addView(toggle, LinearLayout.LayoutParams(activity.dp(56), activity.dp(48)))
    })
    summary.addView(LinearLayout(activity).apply {
        gravity = Gravity.END
        setPadding(activity.dp(20), 0, activity.dp(20), 0)
        addView(reload)
    })
    sheet.divider(summary)
    // The privacy report (docs/decisions/2026-12-05-laporan-privasi.md §5.2), also with blocking off.
    if (onReport != null) sheet.row(R.drawable.ic_fingerprint, t(R.string.privacy_report), into = summary) { onReport() }
    // The simplified view, on pages that read as an article (docs/09 §11.4).
    if (onReader != null) sheet.row(R.drawable.ic_chrome_reader_mode, t(R.string.simplified_view), into = summary) { onReader() }
    if (url.startsWith("http")) {
        // Full page info (docs/09 §11.4): what this site was allowed or refused, then its cookies.
        // Only what was set for this site; the defaults for every site live in Settings.
        val perms = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
        summary.addView(perms)
        core.executor.run({
            com.ctbrowser.settings.SiteSettings.of(core.call("sites.getSiteSettings", JSONObject().put("url_or_host", url)) as JSONObject)
        }) { r ->
            val site = r.getOrNull() ?: return@run
            val set = com.ctbrowser.settings.SitePermission.entries.filter { it.available }
                .mapNotNull { perm -> site.states[perm]?.takeIf { it != com.ctbrowser.settings.PermissionState.Default }?.let { perm to it } }
            for ((perm, state) in set) {
                val value = text(activity, t(if (state == com.ctbrowser.settings.PermissionState.Allow) R.string.allowed else R.string.blocked), 14f, p.inkMuted)
                sheet.row(perm.icon, t(perm.title), end = value, into = perms) { onSiteSettings?.invoke() }
            }
        }
        // Cookies and storage one by one live in the privacy report (§5.2), opened at Cookies.
        val cookies = SiteData.cookieNames(url, profiles, incognito).size
        val count = text(activity, com.ctbrowser.ui.tp(R.plurals.cookies_count, cookies), 14f, p.inkMuted)
        if (onReport != null) sheet.row(R.drawable.ic_cookie, t(R.string.cookies_and_site_data), end = count, into = summary) { onReport() }
        if (onSiteSettings != null) sheet.row(R.drawable.ic_tune, t(R.string.site_settings), into = summary) { onSiteSettings() }
    }

    // ---------- the connection ----------
    connectionHead = head(connection, title, color)
    connection.addView(text(activity, body, 15f, p.inkMuted).apply {
        setLineSpacing(0f, 1.25f)
        setPadding(activity.dp(20), 0, activity.dp(20), 0)
    })
    if (https) {
        val box = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(activity.dp(14), activity.dp(6), activity.dp(14), activity.dp(6))
            background = rounded(Color.TRANSPARENT, activity.dpf(12f), 1, p.line)
        }
        if (certificate == null) box.addView(text(activity, t(R.string.certificate_details_are_not_available_for), 14f, p.inkMuted).apply { setPadding(0, activity.dp(8), 0, activity.dp(8)) })
        else {
            fun name(d: SslCertificate.DName?) = listOfNotNull(d?.cName, d?.oName).filter { it.isNotEmpty() }.distinct().joinToString(", ")
            val rows = listOf(
                t(R.string.issued_to) to name(certificate.issuedTo),
                t(R.string.issued_by) to name(certificate.issuedBy),
                t(R.string.valid_until) to (certificate.validNotAfterDate?.let { DateFormat.getDateInstance(DateFormat.MEDIUM).format(it) } ?: ""),
            ).filter { it.second.isNotEmpty() }
            for ((label, value) in rows) box.addView(LinearLayout(activity).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(0, activity.dp(8), 0, activity.dp(8))
                addView(text(activity, label, 13f, p.inkMuted), LinearLayout.LayoutParams(activity.dp(96), WRAP_CONTENT))
                addView(text(activity, value, 14f, p.ink), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            })
        }
        connection.addView(box, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(activity.dp(20), activity.dp(16), activity.dp(20), activity.dp(8)) })
    }

    // ---------- the blocked split ----------
    blockedHead = head(blockedLevel, t(R.string.ad_blocking), p.ink)
    blockedLevel.addView(LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(activity.dp(20), 0, activity.dp(20), 0)
        addView(text(activity, if (initial) t(R.string.ads_and_trackers_blocked_on_this) else t(R.string.ad_blocking_is_off_on_this), 16f, p.inkMuted),
            LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        if (initial) addView(text(activity, Format.digits(blocked), 40f, p.accent, bold = true).apply { fontFeatureSettings = "tnum" })
    })
    if (initial) blockedLevel.addView(LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        setPadding(activity.dp(20), activity.dp(12), activity.dp(20), activity.dp(4))
        fun stat(label: String, value: Int) = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(activity.dp(14), activity.dp(10), activity.dp(14), activity.dp(10))
            background = rounded(Color.TRANSPARENT, activity.dpf(12f), 1, p.line)
            addView(text(activity, label, 13f, p.inkMuted))
            addView(text(activity, Format.digits(value), 20f, p.ink, bold = true).apply { fontFeatureSettings = "tnum" })
        }
        addView(stat(t(R.string.ads_and_other), blocked - trackers), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginEnd = activity.dp(12) })
        addView(stat(t(R.string.trackers), trackers), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
    })
    blockedLevel.addView(text(activity, t(R.string.turn_off_if_the_page_looks_2), 13f, p.inkMuted).apply {
        setPadding(activity.dp(20), activity.dp(8), activity.dp(20), 0)
    })
    blockedLevel.addView(LinearLayout(activity).apply {
        setPadding(activity.dp(8), 0, activity.dp(20), 0)
        addView(textButton(activity, p, t(R.string.ad_blocking_settings)) { sheet.dismiss(); onAdblockSettings() })
    })

    sheet.onDismiss = { onClosed(blocking != initial) }
    sheet.show()
}

/**
 * One site's cookies and storage (docs/09 §11.4). WebView has no per-site delete: each cookie the
 * page can see is overwritten as expired for the host and its parent domains, and the origin's
 * storage goes through `WebStorage.deleteOrigin`.
 */
object SiteData {
    fun cookieNames(url: String, profiles: Profiles, incognito: Boolean = false): List<String> =
        SiteCookies.list(url, profiles.cookies(incognito)).map { it.first }.distinct()

    fun label(url: String): String = com.ctbrowser.core.DisplayUrl.of(url).domain

    /**
     * Storage the origin keeps in the renderer (localStorage, IndexedDB, Cache Storage, service
     * workers) is cleared from inside the page itself, which shows that origin.
     */
    private const val CLEAR_JS = "(function(){try{localStorage.clear();sessionStorage.clear()}catch(e){}" +
        "var w=[];try{if(indexedDB.databases)w.push(indexedDB.databases().then(function(d){d.forEach(function(x){indexedDB.deleteDatabase(x.name)})}))}catch(e){}" +
        "try{if(window.caches)w.push(caches.keys().then(function(k){return Promise.all(k.map(function(n){return caches.delete(n)}))}))}catch(e){}" +
        "try{if(navigator.serviceWorker)w.push(navigator.serviceWorker.getRegistrations().then(function(r){r.forEach(function(x){x.unregister()})}))}catch(e){}" +
        "return w.length})()"

    fun delete(url: String, web: android.webkit.WebView?, profiles: Profiles, incognito: Boolean = false, done: () -> Unit) {
        val same = web?.url?.let { android.net.Uri.parse(it) }?.let { it.scheme + "://" + it.encodedAuthority } ==
            android.net.Uri.parse(url).let { it.scheme + "://" + it.encodedAuthority }
        deleteCookies(url, profiles, incognito)
        if (web != null && same) web.evaluateJavascript(CLEAR_JS) { web.postDelayed(done, 150) } else done()
    }

    /** Each cookie the page can see goes one by one ([SiteCookies]); then the origin's storage. */
    private fun deleteCookies(url: String, profiles: Profiles, incognito: Boolean) {
        val uri = android.net.Uri.parse(url)
        if (uri.host == null) return
        val cm = profiles.cookies(incognito) ?: return
        for ((name, _) in SiteCookies.list(url, cm).distinctBy { it.first }) SiteCookies.expire(url, name, cm)
        cm.flush()
        profiles.storage(incognito)?.deleteOrigin("${uri.scheme}://${uri.encodedAuthority}")
    }
}

private data class Quad(val res: Int, val color: Int, val title: String, val body: String)
