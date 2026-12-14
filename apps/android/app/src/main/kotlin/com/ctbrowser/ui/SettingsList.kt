package com.ctbrowser.ui

import android.app.Activity
import android.content.Context
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.ScrollView
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.browser.themedSwitch

/**
 * Settings-style screen (DESIGN.md §5, docs/10 §4 `SettingsList`): a bare bar with back, a
 * large title, then plain rows edge to edge under section headings, hairlines between them.
 */
open class ListScreen(
    protected val activity: Activity,
    protected val p: Palette,
    title: String,
    private val onClose: () -> Unit,
) : Screen {
    val bar = LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        addView(iconButton(activity, p, R.drawable.ic_arrow_back, t(R.string.back)) { onClose() })
        addView(View(activity), LinearLayout.LayoutParams(0, 1, 1f))
    }
    val body = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(0, 0, 0, activity.dp(32))
    }
    val titleView = text(activity, title, 32f, p.ink, bold = true).apply {
        setPadding(activity.dp(16), 0, activity.dp(16), activity.dp(8))
    }
    val scroll = ScrollView(activity).apply {
        isVerticalScrollBarEnabled = false
        addView(body, MATCH_PARENT, WRAP_CONTENT)
    }

    override val view: View = FrameLayout(activity).apply {
        setBackgroundColor(p.paper)
        addView(LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            addView(bar, LinearLayout.LayoutParams(MATCH_PARENT, activity.dp(56)))
            addView(scroll, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        }, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
    }

    init {
        body.addView(titleView)
    }

    /** An icon action at the end of the bar. */
    fun action(res: Int, label: String, onTap: () -> Unit) =
        bar.addView(iconButton(activity, p, res, label) { onTap() })

    fun section(title: String?) {
        if (title == null) return
        body.addView(text(activity, title, 13f, p.accent, bold = true).apply {
            setPadding(activity.dp(16), activity.dp(20), activity.dp(16), activity.dp(4))
        })
    }

    fun divider(indentDp: Int = 56) = body.addView(View(activity).apply { setBackgroundColor(p.line) },
        LinearLayout.LayoutParams(MATCH_PARENT, 1).apply { marginStart = activity.dp(indentDp) })

    /** A row with icon, title, explanation and a value plus chevron; or a switch when [checked] is set. */
    fun tile(
        res: Int, title: String, subtitle: String? = null, value: String? = null, accent: Boolean = false,
        checked: Boolean? = null, enabled: Boolean = true, onSwitch: ((Boolean) -> Unit)? = null, onTap: (() -> Unit)? = null,
    ): SettingsTile = SettingsTile(activity, p, res, title, subtitle, value, accent, checked, enabled, onSwitch, onTap).also { body.addView(it) }

    fun note(value: String) = body.addView(text(activity, value, 13f, p.inkMuted).apply {
        setPadding(activity.dp(16), activity.dp(8), activity.dp(16), activity.dp(12))
        setLineSpacing(0f, 1.25f)
    })

    fun empty(res: Int, message: String) = body.addView(LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(activity.dp(32), activity.dp(64), activity.dp(32), 0)
        addView(ImageView(activity).apply { setImageDrawable(icon(activity, res, p.inkMuted)) }, LinearLayout.LayoutParams(activity.dp(48), activity.dp(48)))
        addView(text(activity, message, 15f, p.inkMuted).apply { gravity = Gravity.CENTER; setPadding(0, activity.dp(12), 0, 0); setLineSpacing(0f, 1.3f) })
    })

    override fun onBack(): Boolean = false
}

/** One settings row (docs/10 §4): icon, title, explanation, value or switch, chevron. */
class SettingsTile(
    context: Context, private val p: Palette, res: Int, title: String, subtitle: String?, value: String?, accent: Boolean,
    checked: Boolean?, enabled: Boolean, private val onSwitch: ((Boolean) -> Unit)?, onTap: (() -> Unit)?,
) : LinearLayout(context) {
    private val sub = text(context, subtitle ?: "", 13f, p.inkMuted)
    private val valueView = text(context, value ?: "", 15f, p.inkMuted).apply { setSingleLine(); ellipsize = TextUtils.TruncateAt.END; maxWidth = context.dp(140) }
    val switch = checked?.let { themedSwitch(context, p).apply { isChecked = it; isClickable = false; isFocusable = false } }

    init {
        orientation = HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = context.dp(60)
        setPadding(context.dp(16), context.dp(10), context.dp(12), context.dp(10))
        background = ripple(p, null, ColorDrawable(Color.WHITE))
        isEnabled = enabled
        alpha = if (enabled) 1f else 0.38f
        addView(ImageView(context).apply { setImageDrawable(icon(context, res, if (accent) p.accent else p.inkMuted)) }, LayoutParams(context.dp(24), context.dp(24)))
        addView(LinearLayout(context).apply {
            orientation = VERTICAL
            addView(text(context, title, 16f, p.ink, bold = true))
            if (subtitle != null) addView(sub.apply { setPadding(0, context.dp(2), 0, 0); setLineSpacing(0f, 1.2f) })
        }, LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = context.dp(16) })
        if (value != null) addView(valueView, LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = context.dp(8) })
        if (switch != null) addView(switch, LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = context.dp(8) })
        else if (onTap != null) addView(ImageView(context).apply { setImageDrawable(icon(context, R.drawable.ic_chevron_right, p.inkMuted)) },
            LayoutParams(context.dp(24), context.dp(24)).apply { marginStart = context.dp(4) })
        contentDescription = listOfNotNull(title, subtitle, value).joinToString(". ")
        whenTapped(null) {
            if (switch != null) {
                switch.isChecked = !switch.isChecked
                haptic(Haptic.toggle(switch.isChecked))
                onSwitch?.invoke(switch.isChecked)
            } else if (onTap != null) {
                haptic(Haptic.TAP)
                onTap()
            }
        }
    }

    fun setValue(v: String) { valueView.text = v }
    fun setSubtitle(v: String) { sub.text = v }
}

/** A list of choices in a sheet, the current one marked (radio). */
fun choiceSheet(activity: Activity, p: Palette, title: String, options: List<Pair<String, String>>, current: String, repick: Set<String> = emptySet(), onPick: (String) -> Unit) {
    val sheet = Sheet(activity, p)
    sheet.title(title)
    for ((id, label) in options) {
        val radio = RadioButton(activity).apply {
            isChecked = id == current
            isClickable = false
            buttonTintList = android.content.res.ColorStateList.valueOf(p.accent)
        }
        sheet.content.addView(LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = activity.dp(52)
            setPadding(activity.dp(12), 0, activity.dp(16), 0)
            background = ripple(p, null, ColorDrawable(Color.WHITE))
            addView(radio)
            addView(text(activity, label, 16f, p.ink), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = activity.dp(8) })
            whenTapped(Haptic.SELECT) {
                sheet.dismiss()
                if (id != current || id in repick) onPick(id)
            }
        }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }
    sheet.show()
}

