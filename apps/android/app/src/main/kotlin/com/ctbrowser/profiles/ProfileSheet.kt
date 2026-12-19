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
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.confirmSheet
import com.ctbrowser.browser.inputField
import com.ctbrowser.tabs.colorRow
import com.ctbrowser.tabs.groupTint
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.oval
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import com.ctbrowser.ui.tp
import com.ctbrowser.ui.whenTapped

/** The first letter of the profile's name on its colour; the caller gives it a square size. */
fun profileAvatar(context: Context, profile: Profile, letterDp: Float = 15f): View = TextView(context).apply {
    style(letterDp, Color.WHITE, bold = true)
    // Part of a drawing, not of the text: it keeps its size next to a larger font setting.
    setTextSize(android.util.TypedValue.COMPLEX_UNIT_DIP, letterDp)
    text = profile.letter(t(R.string.profile_main))
    gravity = Gravity.CENTER
    includeFontPadding = false
    background = oval(groupTint(profile.color))
    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
}

/** A profile's open pages: the active one's are counted live, another's as they were left. */
private fun tabCount(browser: BrowserActivity, profile: Profile) =
    if (profile.id == browser.graph.profiles.active.id) browser.graph.tabs.tabs.count { !it.incognito && it.url != null } else profile.tabs

/** A profile in Settings: avatar, name, tab count. */
private fun profileRow(browser: BrowserActivity, p: Palette, profile: Profile, onTap: () -> Unit): View {
    val name = profile.label(t(R.string.profile_main))
    val count = tp(R.plurals.tabs_count, tabCount(browser, profile))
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
        addView(ImageView(context).apply { setImageDrawable(icon(context, R.drawable.ic_chevron_right, p.inkMuted)) },
            LinearLayout.LayoutParams(dp(24), dp(24)).apply { marginStart = dp(8) })
        contentDescription = "$name. $count"
        whenTapped { onTap() }
    }
}

/** The ring around an avatar in a [cell] of the line: [full] where there is room, else [gap] less than the cell. */
fun ringSize(cell: Int, full: Int, gap: Int): Int = minOf(full, cell - gap)

/**
 * The sheet's line of avatars: cells of 80 dp from the start, or as many narrower ones as the
 * width gives, whose rings and avatars shrink with them.
 */
private class AvatarLine(context: Context) : LinearLayout(context) {
    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val cell = minOf(dp(80), (MeasureSpec.getSize(widthSpec) - paddingLeft - paddingRight) / childCount.coerceAtLeast(1))
        val ring = ringSize(cell, dp(64), dp(4))
        for (i in 0 until childCount) {
            val column = getChildAt(i) as LinearLayout
            column.layoutParams.width = cell
            val frame = column.getChildAt(0) as FrameLayout
            for ((v, size) in listOf(frame to ring, frame.getChildAt(0) to ring - dp(12))) v.layoutParams.apply { width = size; height = size }
        }
        super.onMeasure(widthSpec, heightSpec)
    }
}

/** One avatar of the sheet's line, its name under it; the active one wears the accent ring. */
private fun avatarCell(browser: BrowserActivity, p: Palette, avatar: View, name: String, count: String?, active: Boolean, onTap: () -> Unit) = LinearLayout(browser).apply {
    orientation = LinearLayout.VERTICAL
    gravity = Gravity.CENTER_HORIZONTAL
    setPadding(0, dp(8), 0, dp(8))
    background = ripple(p, null, rounded(Color.WHITE, dpf(18f)))
    addView(FrameLayout(context).apply {
        if (active) background = oval(Color.TRANSPARENT).apply { setStroke(dp(3), p.accent) }
        addView(avatar, FrameLayout.LayoutParams(0, 0, Gravity.CENTER)) // sized by [AvatarLine]
    }, LinearLayout.LayoutParams(0, 0))
    for ((value, size, color) in listOf(Triple(name, 14f, p.ink), Triple(count, 13f, p.inkMuted))) if (value != null) {
        addView(text(context, value, size, color, bold = value == name).apply {
            setSingleLine(); ellipsize = TextUtils.TruncateAt.END
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(2), dp(if (value == name) 6 else 0), dp(2), 0)
        }, MATCH_PARENT, WRAP_CONTENT)
    }
    isSelected = active
    whenTapped(Haptic.SELECT) { onTap() }
}

/**
 * The avatar's sheet (docs/superpowers/specs/2026-12-19-profiles-design.md): every profile on one
 * line, which five always fit, then Add while there is room; a tap switches.
 */
fun profileSheet(browser: BrowserActivity) {
    val p = browser.palette
    val profiles = browser.graph.profiles
    val sheet = Sheet(browser, p)
    sheet.title(t(R.string.profiles))
    val cells = profiles.all.map { profile ->
        val active = profile.id == profiles.active.id
        val name = profile.label(t(R.string.profile_main))
        val count = tp(R.plurals.tabs_count, tabCount(browser, profile))
        avatarCell(browser, p, profileAvatar(browser, profile, 20f), name, count, active) {
            // Once the sheet is gone: the change keeps the main thread busy, which its exit would show.
            sheet.onDismiss = { browser.switchProfile(profile.id) }
            sheet.dismiss()
        }.apply { contentDescription = "$name. $count"; tag = "profile:" + profile.id }
    } + if (profiles.full) emptyList() else listOf(avatarCell(browser, p, ImageView(browser).apply {
        setImageDrawable(icon(browser, R.drawable.ic_add, p.ink))
        scaleType = ImageView.ScaleType.CENTER
        background = oval(p.field)
    }, t(R.string.add), null, false) {
        sheet.dismiss()
        editProfileSheet(browser, null)
    }.apply { contentDescription = t(R.string.add_profile) })
    sheet.content.addView(AvatarLine(browser).apply {
        tag = "profiles"
        setPadding(dp(12), 0, dp(12), dp(4))
        for (c in cells) addView(c, LinearLayout.LayoutParams(0, WRAP_CONTENT))
    }, MATCH_PARENT, WRAP_CONTENT)
    sheet.button(t(R.string.manage_profiles)) { browser.openScreen("profiles") }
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
    sheet.field(field)
    var color = profile?.color ?: profiles.freeColor()
    sheet.content.addView(colorRow(browser, p, color, avatar = true) { color = it })

    fun failed() = browser.snack(t(R.string.could_not_change_profile))
    fun save() {
        val name = field.text.toString().trim()
        // Main goes back to its translated name; another profile needs one.
        if (name.isEmpty() && profile?.main != true) { field.requestFocus(); return }
        if (profile == null) sheet.onDismiss = {
            profiles.create(name, color) { r ->
                r.onSuccess { browser.switchProfile(it.id); onChanged() }.onFailure { failed() }
            }
        }
        sheet.dismiss()
        if (profile != null) profiles.update(profile.id, name, color) { r ->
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
    sheet.actions(t(if (profile == null) R.string.add else R.string.save), dismiss = false) { save() }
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
            body.addView(profileRow(browser, p, profile) { editProfileSheet(browser, profile) { build() } })
            divider(64)
        }
        if (profiles.full) note(t(R.string.profile_limit, profiles.max))
        else tile(R.drawable.ic_add, t(R.string.add_profile), accent = true) { editProfileSheet(browser, null) { build() } }
    }
}
