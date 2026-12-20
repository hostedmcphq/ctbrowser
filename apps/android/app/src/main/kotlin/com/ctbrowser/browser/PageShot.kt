package com.ctbrowser.browser

import android.animation.ValueAnimator
import android.app.ActivityManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.HardwareRenderer
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.RenderNode
import android.graphics.drawable.ColorDrawable
import android.hardware.HardwareBuffer
import android.media.Image
import android.media.ImageReader
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.webkit.WebView
import android.widget.ImageView
import androidx.annotation.RequiresApi
import com.ctbrowser.R
import com.ctbrowser.tabs.Tab
import com.ctbrowser.ui.EASE_OUT
import com.ctbrowser.ui.Theme
import com.ctbrowser.ui.t
import org.json.JSONObject
import java.util.concurrent.FutureTask
import kotlin.concurrent.thread

/**
 * Menu › Full-page screenshot (docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md).
 * WebView draws only what is in view, so the page is scrolled a screenful at a time, under a still
 * picture of itself, and each screenful ([Camera]) goes to its place in one bitmap.
 */
class PageShot(private val activity: BrowserActivity) {
    private class Shot(val tab: Tab, val web: TabWebViews.CtWebView, val cover: ImageView, val done: (Bitmap, Boolean) -> Unit, val failed: () -> Unit) {
        val left = web.scrollX
        val top = web.scrollY
        val width = web.width
        val height = web.height

        @Suppress("DEPRECATION")
        val zoom = web.scale
        val bars = web.isVerticalScrollBarEnabled to web.isHorizontalScrollBarEnabled
        var bitmap: Bitmap? = null
        val camera = Camera(web)
        /** The screenful on its way into the picture. */
        var copying: FutureTask<Unit>? = null
        var scale = 1f
        /** How far down the page the picture goes, in its pixels on the screen. */
        var end = 0
        var cut = false
        /** Tenths of a second left to wait for images, for all screenfuls together. */
        var waits = 50
        /** Done, failed or cancelled: only the page is still to be put back. */
        var over = false
    }

    private val main = Handler(Looper.getMainLooper())
    /** The core's scripts, `capture.js` and `capture_still.js`, once they were asked for. */
    private var ready = ""
    private var still = ""
    private var shot: Shot? = null

    /** From the first scroll until the page is back where it was. */
    val running get() = shot != null

    /** The most pixels of a picture; less when the memory at hand does not hold them. */
    internal var maxPixels = 40_000_000.0

    /** [done] gets the picture and whether the end of the page is missing from it. */
    fun start(tab: Tab, done: (Bitmap, Boolean) -> Unit, failed: () -> Unit) {
        val web = tab.web as? TabWebViews.CtWebView
        if (running || web == null || web.width == 0 || web.height == 0) return
        val cover = ImageView(activity).apply {
            scaleType = ImageView.ScaleType.FIT_XY
            isClickable = true // the page takes no touches meanwhile
            importantForAccessibility = ImageView.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        val s = Shot(tab, web, cover, done, failed)
        shot = s
        step(s) {
            cover.setImageBitmap(s.camera.take()().copy(Bitmap.Config.ARGB_8888, false))
            activity.coverPage(cover)
            flash(cover)
            web.isVerticalScrollBarEnabled = false
            web.isHorizontalScrollBarEnabled = false
            activity.snack(t(R.string.taking_full_page_screenshot), t(R.string.cancel), ms = LONGEST_MS) { cancel() }
            main.postDelayed({ fail(s) }, LONGEST_MS)
            core("capture.scripts", JSONObject(), s) {
                val scripts = it as JSONObject
                ready = scripts.getString("ready")
                still = scripts.getString("still")
                settle(s)
            }
        }
    }

    /** The white of a shutter over the still picture, once the menu is gone (DESIGN.md §6). */
    private fun flash(cover: ImageView) {
        if (!Theme.animate()) return
        val white = ColorDrawable(Color.WHITE).apply { alpha = 0 }
        cover.foreground = white
        ValueAnimator.ofInt(217, 0).apply {
            startDelay = 100
            duration = 350
            interpolator = EASE_OUT
            addUpdateListener { white.alpha = it.animatedValue as Int }
        }.start()
    }

    /** Stops without a word; true when there was something to stop. */
    fun cancel(): Boolean {
        val s = shot?.takeIf { !it.over } ?: return false
        activity.clearSnack()
        restore(s)
        return true
    }

    /** The page left the screen: no picture. */
    fun interrupt() {
        shot?.let(::fail)
    }

    /** The active tab or its page changed: a WebView that is closed never answers what it was asked. */
    fun pageChanged() {
        shot?.takeIf { !here(it) }?.let(::fail)
    }

    private fun here(s: Shot) = s.tab.web === s.web && activity.graph.tabs.active === s.tab && !s.tab.loading && s.tab.error == null &&
        s.web.width == s.width && s.web.height == s.height

    /** [run], unless the picture ended meanwhile; a page that is gone or an error ends it. */
    private fun step(s: Shot, run: () -> Unit) {
        if (s.over) return
        // Throwable: a bitmap this large can also be an OutOfMemoryError.
        if (!here(s) || runCatching(run).isFailure) fail(s)
    }

    /** The core's first script scrolls the page through once, so that what loads on scrolling is there. */
    private fun settle(s: Shot) {
        s.web.evaluateJavascript("$ready($SCROLL_MS, false)") { answer ->
            step(s) {
                if (answer == "\"\"") main.postDelayed({ step(s) { settle(s) } }, 50)
                else {
                    check(answer.startsWith("\"")) { "the page gave no answer" }
                    s.web.zoomBy(0.02f) // the whole width, where the page is zoomed in
                    drawn(s) { begin(s) }
                }
            }
        }
    }

    /** From the top of the page: its size may be another one further down. */
    private fun begin(s: Shot) {
        s.web.scrollTo(0, 0)
        drawn(s) { drawn(s) { measure(s) } }
    }

    private fun measure(s: Shot) {
        val height = maxOf(s.web.scrollRange, s.height)
        val memory = ActivityManager.MemoryInfo().also { activity.getSystemService(ActivityManager::class.java).getMemoryInfo(it) }
        // A third of what is free, at 4 bytes a pixel.
        val room = (memory.availMem - memory.threshold) / 3.0 / 4
        val size = JSONObject().put("width", s.width).put("height", height).put("density", 1).put("max_pixels", minOf(maxPixels, room)).put("max_side", MAX_SIDE)
        core("capture.plan", size, s) { answer ->
            val plan = answer as JSONObject
            s.scale = plan.getDouble("scale").toFloat()
            s.cut = plan.getBoolean("cut")
            s.copying?.get()
            s.bitmap?.recycle()
            val tall = plan.getInt("height")
            s.end = if (s.cut) (tall / s.scale).toInt() else height
            // With room for a page that gets longer meanwhile. What stays empty of it takes no memory.
            val more = if (s.cut) 0 else (2 * s.height * s.scale).toInt()
            s.bitmap = Bitmap.createBitmap(plan.getInt("width"), minOf(tall + more, MAX_SIDE), Bitmap.Config.ARGB_8888)
            tile(s, 0)
        }
    }

    private fun core(method: String, args: JSONObject, s: Shot, then: (Any?) -> Unit) =
        activity.graph.core.async(method, args, { it }) { r -> step(s) { then(r.getOrThrow()) } }

    private fun tile(s: Shot, from: Int) {
        // The page may be shorter by now. A WebView scrolled past its end says it is there, and shows less.
        if (!s.cut) s.end = minOf(s.end, maxOf(s.web.scrollRange, s.height))
        val last = from + s.height >= s.end
        // The last screenful ends where the page does.
        val y = if (last && !s.cut) s.end - s.height else from
        s.web.scrollTo(0, y)
        // After what the page itself does about the scroll: a bar that now stands still, the next rows of a list.
        drawn(s) { drawn(s) { still(s, from, last) } }
    }

    /** Draws what is in view, once its images are there or the time for such waits is used up. */
    private fun still(s: Shot, from: Int, last: Boolean) {
        s.web.evaluateJavascript("$still(${from == 0}, ${last && !s.cut}, false)") { answer ->
            step(s) {
                check(answer != "\"\"") { "another page" }
                when {
                    answer == "\"wait\"" && s.waits-- > 0 -> main.postDelayed({ step(s) { still(s, from, last) } }, 100)
                    answer == "\"soon\"" -> drawn(s) { still(s, from, last) }
                    answer == "\"moved\"" -> begin(s)
                    answer == "\"longer\"" -> drawn(s) {
                        val end = s.web.scrollRange
                        if (end <= s.end || end * s.scale > s.bitmap!!.height) return@drawn begin(s)
                        s.end = end
                        tile(s, from)
                    }
                    // Shorter since it was scrolled here, so this is the last screenful.
                    !last && !s.cut && from + s.height >= s.web.scrollRange -> tile(s, from)
                    else -> drawn(s) {
                        draw(s)
                        if (last) finish(s) else tile(s, from + s.height - OVERLAP)
                    }
                }
            }
        }
    }

    /** What is in view, to its place in the picture, while the page goes on to the next. */
    private fun draw(s: Shot) {
        s.copying?.get()
        val view = s.camera.take()
        val picture = s.bitmap!!
        val top = s.web.scrollY.toFloat()
        val copying = FutureTask<Unit> { Canvas(picture).apply { scale(s.scale, s.scale) }.drawBitmap(view(), 0f, top, Paint(Paint.FILTER_BITMAP_FLAG)) }
        s.copying = copying
        thread { copying.run() }
    }

    /** [then], once what the page has now is ready to draw. */
    private fun drawn(s: Shot, then: () -> Unit) = shown(s) { step(s, then) }

    private fun shown(s: Shot, then: () -> Unit) {
        if (s.tab.web !== s.web) return then()
        s.web.postVisualStateCallback(0, object : WebView.VisualStateCallback() {
            override fun onComplete(requestId: Long) = then()
        })
    }

    private fun finish(s: Shot) {
        s.copying?.get()
        val bitmap = s.bitmap!!
        // Nothing is below the end of the page, which got shorter if it is further up than it was.
        if (!s.cut) bitmap.reconfigure(bitmap.width, (minOf(s.web.scrollRange, s.end) * s.scale).toInt().coerceIn(1, bitmap.height), Bitmap.Config.ARGB_8888)
        s.bitmap = null
        restore(s)
        s.done(bitmap, s.cut)
    }

    private fun fail(s: Shot) {
        if (s.over) return
        restore(s)
        activity.clearSnack()
        s.failed()
    }

    /** The page as it was: styles, zoom, place; its still picture goes once it is drawn again. */
    private fun restore(s: Shot) {
        s.over = true
        runCatching { s.copying?.get() }
        s.bitmap?.recycle()
        s.bitmap = null
        s.camera.close()
        val uncover = {
            if (shot === s) {
                shot = null
                activity.uncoverPage(s.cover)
            }
        }
        val web = s.web
        if (s.tab.web !== web || web.parent == null) return uncover()
        web.isVerticalScrollBarEnabled = s.bars.first
        web.isHorizontalScrollBarEnabled = s.bars.second
        if (ready.isEmpty()) return uncover()
        web.evaluateJavascript("(() => { const here = Symbol.for('ct.capture') in window; $still(false, false, true); $ready(0, true); return here })()") { same ->
            // One after the other: a scroll of the view on top of the page's own adds the two up.
            shown(s) {
                if (s.tab.web !== web || same != "true") return@shown uncover()
                @Suppress("DEPRECATION")
                if (web.scale != s.zoom) web.zoomBy((s.zoom / web.scale).coerceIn(0.02f, 100f))
                web.scrollTo(s.left, s.top)
                shown(s, uncover)
            }
        }
        // A page that no longer answers does not keep its cover.
        main.postDelayed(uncover, 1500)
    }

    companion object {
        private const val SCROLL_MS = 5000
        private const val LONGEST_MS = 40_000L
        /** Pixels two screenfuls share, so that a scaled picture has no seam between them. */
        private const val OVERLAP = 4
        /** JPEG ends at 65,535. */
        private const val MAX_SIDE = 65_000
    }
}

/**
 * Pictures of what a WebView has in view. On Android 10 and later the GPU draws them, as it does for
 * the screen. Without it ([View.draw][android.view.View.draw] on a bitmap) videos and WebGL stay empty
 * and some layers of a page come out of shape, which is all that Android 7 to 9 have.
 */
private class Camera(private val web: WebView) {
    private val gpu = if (Build.VERSION.SDK_INT >= 29) runCatching { Gpu(web.width, web.height) }.getOrNull() else null
    private val view by lazy { Bitmap.createBitmap(web.width, web.height, Bitmap.Config.ARGB_8888) }

    /** Takes it now, and gives it when asked, on any thread; it holds until the next one is taken. */
    fun take(): () -> Bitmap {
        if (Build.VERSION.SDK_INT >= 29 && gpu != null) {
            val image = gpu.take(::draw)
            if (image != null) return { gpu.read(image) }
        }
        view.eraseColor(Color.TRANSPARENT)
        draw(Canvas(view))
        return { view }
    }

    private fun draw(canvas: Canvas) {
        canvas.translate(-web.scrollX.toFloat(), -web.scrollY.toFloat())
        web.draw(canvas)
    }

    fun close() {
        if (Build.VERSION.SDK_INT >= 29) gpu?.close()
    }

    @RequiresApi(29)
    private class Gpu(width: Int, height: Int) {
        private val images = ImageReader.newInstance(width, height, PixelFormat.RGBA_8888, 2, HardwareBuffer.USAGE_GPU_COLOR_OUTPUT or HardwareBuffer.USAGE_CPU_READ_OFTEN)
        private val node = RenderNode("page").apply { setPosition(0, 0, width, height) }
        private val renderer = HardwareRenderer().also {
            it.setSurface(images.surface)
            it.setContentRoot(node)
        }

        private var view: Bitmap? = null

        /** Null when the GPU gave nothing. */
        fun take(draw: (Canvas) -> Unit): Image? = runCatching {
            draw(node.beginRecording())
            node.endRecording()
            renderer.createRenderRequest().setWaitForPresent(true).syncAndDraw()
            images.acquireLatestImage()
        }.getOrNull()

        /** Its rows can be longer than the view is wide. */
        fun read(image: Image): Bitmap = image.use {
            val rows = it.planes[0]
            val to = view ?: Bitmap.createBitmap(rows.rowStride / rows.pixelStride, it.height, Bitmap.Config.ARGB_8888).also { new -> view = new }
            to.copyPixelsFromBuffer(rows.buffer)
            to
        }

        fun close() {
            renderer.destroy()
            node.discardDisplayList()
            images.close()
        }
    }
}
