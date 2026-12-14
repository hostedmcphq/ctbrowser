package com.ctbrowser.browser

import android.annotation.SuppressLint
import android.content.Context
import android.os.Build
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Space
import androidx.annotation.DrawableRes
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Theme
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.text

/**
 * A page shown instead of a site: failures, certificate and https warnings, blocked pages
 * (docs/decisions/2026-12-05-halaman-status.md, docs/10 §4). A status tile in the shape of the
 * new tab page's site tiles, the title, a sentence or two, the technical code, and the actions at
 * the bottom where the thumb is. The words sit about 40 % down; the page scrolls when short.
 */
@SuppressLint("ViewConstructor")
class StatusPage(context: Context, p: Palette, spec: Spec) : FrameLayout(context) {
    /** [color] of a text button; the main button is always the `accent` fill. */
    class Action(val label: String, val color: Int? = null, val run: () -> Unit)

    class Spec(
        @DrawableRes val icon: Int,
        val tint: Int,
        val title: String,
        val body: String,
        val code: String? = null,
        val primary: Action,
        val secondary: Action? = null,
    )

    private val column = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        addView(Space(context), LinearLayout.LayoutParams(MATCH_PARENT, 0, 2f))
        addView(FrameLayout(context).apply {
            background = rounded(p.field, context.dpf(20f))
            importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            addView(ImageView(context).apply { setImageDrawable(icon(context, spec.icon, spec.tint)) },
                LayoutParams(context.dp(32), context.dp(32), Gravity.CENTER))
        }, LinearLayout.LayoutParams(context.dp(64), context.dp(64)))
        addView(text(context, spec.title, 22f, p.ink, bold = true).apply {
            setPadding(0, context.dp(24), 0, context.dp(8))
            if (Build.VERSION.SDK_INT >= 28) isAccessibilityHeading = true
        })
        addView(text(context, spec.body, 16f, p.inkMuted))
        spec.code?.let {
            addView(text(context, it, 13f, p.inkMuted).apply {
                setPadding(0, context.dp(12), 0, 0)
                setTextIsSelectable(true)
            })
        }
        addView(Space(context), LinearLayout.LayoutParams(MATCH_PARENT, 0, 3f))
        addView(primaryButton(context, p, spec.primary.label, onClick = spec.primary.run),
            LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(24) })
        spec.secondary?.let { s ->
            addView(textButton(context, p, s.label, s.color ?: p.accent, s.run),
                LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = context.dp(4) })
        }
    }

    init {
        setBackgroundColor(p.paper)
        isClickable = true
        pad(context.resources.displayMetrics.widthPixels)
        addView(ScrollView(context).apply {
            isFillViewport = true
            addView(column, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }, LayoutParams(MATCH_PARENT, MATCH_PARENT))
        if (Theme.animate()) {
            alpha = 0f
            animate().alpha(1f).setDuration(150).start()
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        pad(w)
    }

    /** A column of at most 520 dp, centred on wide screens. */
    private fun pad(width: Int) {
        val side = maxOf(dp(24), (width - dp(520)) / 2)
        if (column.paddingLeft != side) column.setPadding(side, dp(24), side, dp(24))
    }
}
