package com.ctbrowser.ui

import android.content.Context
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.util.TypedValue
import android.view.View
import android.widget.TextView
import com.ctbrowser.R

/** DESIGN.md §3 tokens: two core neutrals, one accent (`accent`), one status color (`alert`). */
data class Palette(
    val paper: Int,
    val ink: Int,
    val inkMuted: Int,
    val line: Int,
    val field: Int,
    /** Navy in the light theme, saffron in the dark one: filled controls, the blocked count, progress. */
    val accent: Int,
    /** `accent` at 10 % over `field`: the counter capsule. */
    val accentPill: Int,
    val alert: Int,
    /** Unavailable controls. Never used for text. */
    val disabled: Int,
    /** White field while editing (light) or `field` (dark). */
    val editField: Int,
    /** Text and marks on `accent` (buttons, badges): saffron on navy, navy on saffron. */
    val onAccent: Int,
    val dark: Boolean,
) {
    companion object {
        val LIGHT = Palette(
            paper = 0xFFF4F5F7.toInt(), ink = 0xFF0F1A2B.toInt(), inkMuted = 0xFF5B6472.toInt(),
            line = 0xFFDADDE3.toInt(), field = 0xFFE6E9EE.toInt(), accent = 0xFF0F1A2B.toInt(),
            accentPill = 0xFFD0D4DB.toInt(), alert = 0xFFB3261E.toInt(), disabled = 0xFFAEB4BC.toInt(),
            editField = 0xFFFFFFFF.toInt(), onAccent = 0xFFF5B301.toInt(), dark = false,
        )
        val DARK = Palette(
            paper = 0xFF0E141D.toInt(), ink = 0xFFE7EAEF.toInt(), inkMuted = 0xFF9AA3B0.toInt(),
            line = 0xFF252D38.toInt(), field = 0xFF1A212C.toInt(), accent = 0xFFF5B301.toInt(),
            accentPill = 0xFF303028.toInt(), alert = 0xFFF2B8B5.toInt(), disabled = 0xFF5A6370.toInt(),
            editField = 0xFF1A212C.toInt(), onAccent = 0xFF0F1A2B.toInt(), dark = true,
        )

        /** Incognito chrome: dark in both themes (DESIGN.md §3 `incognito`). */
        val INCOGNITO = DARK.copy(paper = 0xFF2B2D31.toInt(), field = 0xFF3A3D42.toInt(), editField = 0xFF3A3D42.toInt())
    }
}

/**
 * The app's look in one place (docs/06 §12): palette for the chosen theme, the font, sizes in dp,
 * and drawables built in code (no AppCompat).
 */
object Theme {
    /** "system" | "light" | "dark", from Settings. */
    var mode: String = "system"

    fun palette(context: Context): Palette = when (mode) {
        "light" -> Palette.LIGHT
        "dark" -> Palette.DARK
        else -> if (systemDark(context)) Palette.DARK else Palette.LIGHT
    }

    fun systemDark(context: Context) =
        context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES

    private var regular: Typeface? = null
    private var semibold: Typeface? = null

    fun font(context: Context, bold: Boolean = false): Typeface {
        if (regular == null) {
            regular = androidx.core.content.res.ResourcesCompat.getFont(context, R.font.atkinson_regular)
            semibold = androidx.core.content.res.ResourcesCompat.getFont(context, R.font.atkinson_semibold)
        }
        return (if (bold) semibold else regular)!!
    }

    /** Animations off when the system asks for it (DESIGN.md §6). */
    fun animate(): Boolean = android.os.Build.VERSION.SDK_INT < 26 || android.animation.ValueAnimator.areAnimatorsEnabled()

    fun ms(duration: Long): Long = if (animate()) duration else 0L
}

fun Context.dp(v: Int): Int = (v * resources.displayMetrics.density + 0.5f).toInt()
fun Context.dpf(v: Float): Float = v * resources.displayMetrics.density
fun View.dp(v: Int): Int = context.dp(v)
fun View.dpf(v: Float): Float = context.dpf(v)

/** Text in the app font and type scale (DESIGN.md §4). */
fun TextView.style(sizeSp: Float, color: Int, bold: Boolean = false, lineHeightSp: Float? = null) {
    typeface = Theme.font(context, bold)
    setTextSize(TypedValue.COMPLEX_UNIT_SP, sizeSp)
    setTextColor(color)
    includeFontPadding = false
    if (lineHeightSp != null && android.os.Build.VERSION.SDK_INT >= 28) {
        lineHeight = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, lineHeightSp, resources.displayMetrics).toInt()
    }
}

fun rounded(color: Int, radiusPx: Float, strokePx: Int = 0, strokeColor: Int = 0): GradientDrawable =
    GradientDrawable().apply {
        setColor(color)
        cornerRadius = radiusPx
        if (strokePx > 0) setStroke(strokePx, strokeColor)
    }

fun oval(color: Int): GradientDrawable = GradientDrawable().apply {
    shape = GradientDrawable.OVAL
    setColor(color)
}

/** Touch feedback in `ink` at 12 %, bounded by [mask] or the view when null (circle for icons). */
fun ripple(palette: Palette, content: Drawable?, mask: Drawable?): RippleDrawable {
    val tint = (palette.ink and 0x00FFFFFF) or 0x1F000000
    return RippleDrawable(ColorStateList.valueOf(tint), content, mask)
}

fun icon(context: Context, res: Int, color: Int): Drawable =
    context.getDrawable(res)!!.mutate().apply { setTint(color) }
