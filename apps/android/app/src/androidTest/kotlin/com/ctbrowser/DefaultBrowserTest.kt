package com.ctbrowser

import android.app.role.RoleManager
import android.content.Intent
import android.os.Build
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.ctbrowser.browser.BrowserActivity
import org.junit.Assert.assertEquals
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Start browsing on the welcome screen offers the system's own "default browser" dialog (owner,
 * 19 December 2026), unless CTBrowser already is the default.
 */
@RunWith(AndroidJUnit4::class)
class DefaultBrowserTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Test
    fun startBrowsingOffersTheBrowserRole() {
        assumeTrue("the role dialog is Android 10+", Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q)
        val roles = app.getSystemService(RoleManager::class.java)
        assumeTrue(roles.isRoleAvailable(RoleManager.ROLE_BROWSER) && !roles.isRoleHeld(RoleManager.ROLE_BROWSER))
        val latch = CountDownLatch(1)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { app.graph.settings.set("onboarding_done", false) { latch.countDown() } }
        latch.await(10, TimeUnit.SECONDS)

        val asked = CopyOnWriteArrayList<Intent>()
        ActivityScenario.launch(BrowserActivity::class.java).use { scenario ->
            scenario.onActivity { a ->
                a.askForRole = { asked.add(it) }
                val start = find(a.window.decorView) { it is Button && it.text.toString() == a.getString(R.string.start_browsing) }
                start!!.performClick()
            }
            val deadline = System.currentTimeMillis() + 10_000
            while (asked.isEmpty() && System.currentTimeMillis() < deadline) Thread.sleep(100)
        }
        assertEquals(1, asked.size)
        assertEquals(roles.createRequestRoleIntent(RoleManager.ROLE_BROWSER).action, asked.single().action)
        assertEquals(RoleManager.ROLE_BROWSER, asked.single().getStringExtra("android.intent.extra.ROLE_NAME"))
    }

    private fun find(v: View, match: (View) -> Boolean): View? {
        if (match(v)) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) find(v.getChildAt(i), match)?.let { return it }
        return null
    }
}
