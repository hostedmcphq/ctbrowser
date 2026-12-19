package com.ctbrowser.profiles

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.text.InputFilter
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.confirmSheet
import com.ctbrowser.browser.inputField
import com.ctbrowser.browser.sheetActions
import com.ctbrowser.tabs.colorRow
import com.ctbrowser.tabs.groupTint
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import com.ctbrowser.ui.tp
import com.ctbrowser.ui.whenTapped

/** The first letter of the profile's name on its colour; the caller gives it a square size. */
fun profileAvatar(context: Context, profile: Profile): View = TextView(context).apply {
    style(15f, Color.WHITE, bold = true)
    // Part of a drawing, not of the text: it keeps its size next to a larger font setting.
    setTextSize(android.util.TypedValue.COMPLEX_UNIT_DIP, 15f)
    text = profile.letter(t(R.string.profile_main))
    gravity = Gravity.CENTER
    includeFontPadding = false
    background = oval(groupTint(profile.color))
    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
}

/** Avatar, name, tab count and [end]; [profile] of the browser's tabs counts them live. */
private fun profileRow(browser: BrowserActivity, p: Palette, profile: Profile, end: Int?, onTap: () -> Unit): View {
    val active = profile.id == browser.graph.profiles.active.id
    val tabs = if (active) browser.graph.tabs.tabs.count { !it.incognito && it.url != null } else profile.tabs
    val name = profile.label(t(R.string.profile_main))
    val count = tp(R.plurals.tabs_count, tabs)
    return LinearLayout(browser).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(60)
        setPadding(dp(16), dp(8), dp(16), dp(8))
        background = ripple(p, null, ColorDrawable(Color.WHITE))
        addView(profileAvatar(context, profile), LinearLayout.LayoutParams(dp(32), dp(32)))
        addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(context, name, 16f, p.ink, bold = true).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END })
            addView(text(context, count, 13f, p.inkMuted))
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(16) })
        if (end != null) addView(ImageView(context).apply { setImageDrawable(icon(context, end, if (end == R.drawable.ic_check) p.accent else p.inkMuted)) },
            LinearLayout.LayoutParams(dp(24), dp(24)).apply { marginStart = dp(8) })
        contentDescription = "$name. $count"
        isSelected = active
        tag = "profile:" + profile.id
        whenTapped(Haptic.SELECT) { onTap() }
    }
}

/** The avatar's sheet (docs/superpowers/specs/2026-12-19-profiles-design.md): tap a profile to switch. */
fun profileSheet(browser: BrowserActivity) {
    val p = browser.palette
    val profiles = browser.graph.profiles
    val sheet = Sheet(browser, p)
    sheet.title(t(R.string.profiles))
    for (profile in profiles.all) {
        val active = profile.id == profiles.active.id
        sheet.content.addView(profileRow(browser, p, profile, if (active) R.drawable.ic_check else null) {
            sheet.dismiss()
            browser.switchProfile(profile.id)
        }, MATCH_PARENT, WRAP_CONTENT)
    }
    sheet.divider()
    if (!profiles.full) sheet.row(R.drawable.ic_add, t(R.string.add_profile)) { editProfileSheet(browser, null) }
    sheet.row(R.drawable.ic_settings, t(R.string.manage_profiles)) { browser.openScreen("profiles") }
    sheet.show()
}

/**
 * Name and colour of [profile], or of a new one (null), which opens when it is made. [onChanged]
 * runs after a saved change or a delete.
 */
fun editProfileSheet(browser: BrowserActivity, profile: Profile?, onChanged: () -> Unit = {}) {
    val p = browser.palette
    val profiles = browser.graph.profiles
    val sheet = Sheet(browser, p)
    sheet.title(t(if (profile == null) R.string.add_profile else R.string.profile_name))
    val field = inputField(browser, p, profile?.name.orEmpty(), if (profile?.main == true) t(R.string.profile_main) else t(R.string.profile_name))
    field.filters = arrayOf(InputFilter.LengthFilter(Profiles.MAX_NAME))
    sheet.content.addView(field, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
        setMargins(browser.dp(20), 0, browser.dp(20), browser.dp(8))
    })
    var color = profile?.color ?: profiles.freeColor()
    sheet.content.addView(colorRow(browser, p, color) { color = it })

    fun failed() = browser.snack(t(R.string.could_not_change_profile))
    fun save() {
        val name = field.text.toString().trim()
        // Main goes back to its translated name; another profile needs one.
        if (name.isEmpty() && profile?.main != true) { field.requestFocus(); return }
        sheet.dismiss()
        if (profile == null) profiles.create(name, color) { r ->
            r.onSuccess { browser.switchProfile(it.id); onChanged() }.onFailure { failed() }
        } else profiles.update(profile.id, name, color) { r ->
            if (r.isFailure) failed()
            browser.showProfile()
            onChanged()
        }
    }
    field.imeOptions = EditorInfo.IME_ACTION_DONE
    field.setOnEditorActionListener { _, _, _ -> save(); true }
    if (profile != null && !profile.main) sheet.row(R.drawable.ic_delete, t(R.string.delete_profile)) {
        confirmSheet(browser, p, t(R.string.delete_x, profile.name), t(R.string.delete_profile_explained), t(R.string.delete)) {
            deleteProfile(browser, profile, onChanged)
        }
    }
    sheet.content.addView(sheetActions(browser, p, sheet, t(if (profile == null) R.string.add else R.string.save), dismiss = false) { save() })
    sheet.show()
    if (profile == null) sheet.focus(field)
}

/** The active profile cannot go while its pages are open: Main opens first. */
private fun deleteProfile(browser: BrowserActivity, profile: Profile, onChanged: () -> Unit) {
    val profiles = browser.graph.profiles
    fun delete() = profiles.delete(browser, profile.id) { r ->
        browser.snack(if (r.isSuccess) t(R.string.deleted_x, profile.name) else t(R.string.could_not_change_profile))
        onChanged()
    }
    if (profile.id == profiles.active.id) browser.switchProfile(Profiles.MAIN, ::delete) else delete()
}

/** Settings › Profiles: the same list, each opening its name, colour and delete. */
class ProfilesScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.profiles), { browser.navigator.pop() }) {
    private val profiles = browser.graph.profiles

    init {
        build()
    }

    override fun onResume() = build()

    private fun build() {
        body.removeViews(1, body.childCount - 1)
        note(t(R.string.profiles_explained))
        for (profile in profiles.all) {
            body.addView(profileRow(browser, p, profile, R.drawable.ic_chevron_right) { editProfileSheet(browser, profile) { build() } })
            divider(64)
        }
        if (profiles.full) note(t(R.string.profile_limit, profiles.max))
        else tile(R.drawable.ic_add, t(R.string.add_profile), accent = true) { editProfileSheet(browser, null) { build() } }
    }
}
