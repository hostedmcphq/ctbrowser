package com.ctbrowser

import android.view.View
import android.widget.FrameLayout
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.Toggle
import com.ctbrowser.ui.dp
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** The app's switch (docs/10 §4 `Toggle`): a 52 × 32 dp pill whose thumb grows and slides when on. */
@RunWith(AndroidJUnit4::class)
class ToggleTest {
    private val context = ApplicationProvider.getApplicationContext<CtApp>()
    private val main = InstrumentationRegistry.getInstrumentation()

    @Test
    fun theToggleIsAPillWithTheThumbInside() = main.runOnMainSync {
        val t = Toggle(context, Palette.LIGHT)
        t.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
        assertEquals(context.dp(52), t.measuredWidth)
        assertEquals(context.dp(32), t.measuredHeight)
        assertEquals(0f, t.position, 0f)
        assertEquals(context.dp(16).toFloat(), t.thumbDiameter(), 1f)
        t.isChecked = true // not on screen yet: no animation
        assertEquals(1f, t.position, 0f)
        assertEquals(context.dp(24).toFloat(), t.thumbDiameter(), 1f)
    }

    @Test
    fun theThumbSlidesToTheOtherEndOnScreen() {
        lateinit var t: Toggle
        main.runOnMainSync {
            t = Toggle(context, Palette.LIGHT)
            val host = FrameLayout(context).apply { addView(t) }
            host.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
            host.layout(0, 0, host.measuredWidth, host.measuredHeight)
            assertEquals(context.dp(16).toFloat(), t.thumbCenterX(), 1f)
            t.isChecked = true
            t.jumpToEnd()
            assertEquals((context.dp(52) - context.dp(16)).toFloat(), t.thumbCenterX(), 1f)
        }
    }

    @Test
    fun screenReadersHearASwitch() = main.runOnMainSync {
        assertEquals("android.widget.Switch", Toggle(context, Palette.DARK).accessibilityClassName)
    }
}
