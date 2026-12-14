package com.ctbrowser.ui

import android.animation.ArgbEvaluator
import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.view.View
import android.view.animation.PathInterpolator
import android.widget.CompoundButton

/**
 * The app's switch (docs/10 §4 `Toggle`), drawn in code instead of the platform `Switch`, whose
 * thumb sticks out of a thin track. A 52 × 32 dp pill: off it is outlined with a small 16 dp
 * thumb, on it fills with `accent` and the thumb grows to 24 dp at the far end. Rows toggle it;
 * screen readers hear a switch.
 */
@SuppressLint("ViewConstructor")
class Toggle(context: Context, private val p: Palette) : CompoundButton(context) {
    /** 0 = off, 1 = on; between the two while the thumb slides. */
    var position = 0f
        private set

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val track = RectF()
    private val argb = ArgbEvaluator()
    private var animator: ValueAnimator? = null
    private val w = context.dpf(52f)
    private val h = context.dpf(32f)
    private val outline = context.dpf(2f)
    private val offThumb = context.dpf(16f)
    private val onThumb = context.dpf(24f)
    /** False while CompoundButton's constructor calls [setChecked], before these fields exist. */
    private var ready = false

    init {
        ready = true
        // A bare CompoundButton has no style, so a finger on it did nothing: tappable like the
        // platform Switch. Rows that flip it themselves turn this off.
        isClickable = true
        isFocusable = true
        buttonDrawable = null
        background = null
        setPadding(0, 0, 0, 0)
        minWidth = 0
        minHeight = 0
        minimumWidth = 0
        minimumHeight = 0
    }

    override fun getAccessibilityClassName(): CharSequence = "android.widget.Switch"

    /** A tap on the switch itself feels on or off; rows that flip it play the same (see [Haptic]). */
    override fun performClick(): Boolean {
        val handled = super.performClick()
        haptic(Haptic.toggle(isChecked))
        return handled
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        setMeasuredDimension(
            View.resolveSize(Math.round(w), widthMeasureSpec),
            View.resolveSize(Math.round(h), heightMeasureSpec),
        )
    }

    override fun setChecked(checked: Boolean) {
        val changed = checked != isChecked
        super.setChecked(checked)
        if (!ready) return
        val target = if (checked) 1f else 0f
        animator?.cancel()
        if (!changed && position == target) return
        if (!isAttachedToWindow || !isLaidOut || !Theme.animate()) {
            position = target
            invalidate()
            return
        }
        animator = ValueAnimator.ofFloat(position, target).apply {
            duration = Theme.ms(150)
            interpolator = PathInterpolator(0.2f, 0f, 0f, 1f)
            addUpdateListener { position = it.animatedValue as Float; invalidate() }
            start()
        }
    }

    /** Ends a running slide at once. */
    fun jumpToEnd() {
        animator?.end()
        animator = null
        position = if (isChecked) 1f else 0f
        invalidate()
    }

    fun thumbDiameter(): Float = offThumb + (onThumb - offThumb) * position

    /** The thumb's centre from the view's left edge, mirrored right to left. */
    fun thumbCenterX(): Float {
        val left = (width - w) / 2f
        val from = h / 2f
        val x = from + (w - 2 * from) * position
        return left + if (layoutDirection == View.LAYOUT_DIRECTION_RTL) w - x else x
    }

    override fun onDraw(canvas: Canvas) {
        val left = (width - w) / 2f
        val top = (height - h) / 2f
        val r = h / 2f
        val color = { off: Int, on: Int -> argb.evaluate(position, off, on) as Int }
        // Track: the field tint off, accent on.
        track.set(left, top, left + w, top + h)
        paint.style = Paint.Style.FILL
        paint.color = color(p.field, p.accent)
        canvas.drawRoundRect(track, r, r, paint)
        // Outline, fading out as the fill comes in.
        if (position < 1f) {
            paint.style = Paint.Style.STROKE
            paint.strokeWidth = outline
            paint.color = (p.inkMuted and 0x00FFFFFF) or (Math.round(255 * (1f - position)) shl 24)
            track.inset(outline / 2f, outline / 2f)
            canvas.drawRoundRect(track, r - outline / 2f, r - outline / 2f, paint)
        }
        // Thumb.
        paint.style = Paint.Style.FILL
        paint.color = color(p.inkMuted, p.onAccent)
        canvas.drawCircle(thumbCenterX(), top + r, thumbDiameter() / 2f, paint)
    }
}
