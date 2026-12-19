package com.ctbrowser.browser

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import java.util.Locale

/**
 * Read aloud in reader mode (docs/superpowers/specs/2026-12-19-five-features-design.md §1): the
 * system's TextToSpeech, one utterance per chunk. Never in the background: the reader stops it
 * when it closes and the browser when the app leaves the screen.
 */
class ReadAloud(context: Context, private val onChange: () -> Unit) {
    private val main = Handler(Looper.getMainLooper())
    private var chunks: List<String> = emptyList()
    private var locale: Locale? = null

    /** The chunk being read, and where play picks up after a pause. */
    private var at = 0

    /** [at], for tests. */
    val position get() = at

    /** True once an engine is bound; until then (or without one) the control stays hidden. */
    var available = false
        private set
    var speaking = false
        private set
    var speed = 1f
        private set

    private val tts: TextToSpeech = TextToSpeech(context.applicationContext) { status ->
        main.post {
            available = status == TextToSpeech.SUCCESS
            onChange()
        }
    }

    init {
        tts.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
            override fun onStart(id: String) {
                main.post { index(id)?.let { at = it } }
            }

            override fun onDone(id: String) {
                main.post {
                    val i = index(id) ?: return@post
                    if (i == chunks.lastIndex && speaking) {
                        speaking = false
                        at = 0
                        onChange()
                    }
                }
            }

            @Deprecated("Platform API")
            override fun onError(id: String) = onDone(id)
        })
    }

    private fun index(id: String) = id.removePrefix(PREFIX).toIntOrNull()

    /** The text to read and its language tag; reading starts from the top. */
    fun load(text: List<String>, lang: String) {
        chunks = text.filter { it.isNotBlank() }
        locale = lang.takeIf { it.isNotBlank() }?.let { Locale.forLanguageTag(it) }
        at = 0
    }

    fun toggle() = if (speaking) pause() else play()

    fun play() {
        if (!available || chunks.isEmpty()) return
        val wanted = locale
        val result = if (wanted != null) tts.setLanguage(wanted) else TextToSpeech.LANG_NOT_SUPPORTED
        if (result < TextToSpeech.LANG_AVAILABLE) tts.setLanguage(Locale.getDefault())
        tts.setSpeechRate(speed)
        for (i in at until chunks.size) {
            tts.speak(chunks[i], if (i == at) TextToSpeech.QUEUE_FLUSH else TextToSpeech.QUEUE_ADD, null, "$PREFIX$i")
        }
        speaking = true
        onChange()
    }

    fun pause() {
        if (!speaking) return
        speaking = false
        tts.stop()
        onChange()
    }

    /** Reader closed: silent, and the next play starts from the top. */
    fun stop() {
        pause()
        at = 0
    }

    /** 1× → 1.5× → 0.75× → 1×; a voice already reading goes on at the new speed. */
    fun nextSpeed() {
        speed = SPEEDS[(SPEEDS.indexOf(speed) + 1) % SPEEDS.size]
        if (speaking) {
            tts.stop()
            speaking = false
            play()
        } else {
            onChange()
        }
    }

    fun isSpeakingNow() = tts.isSpeaking

    fun shutdown() {
        speaking = false
        tts.stop()
        tts.shutdown()
    }

    companion object {
        val SPEEDS = listOf(1f, 1.5f, 0.75f)
        private const val PREFIX = "ct-"

        /** "1×", "1.5×", "0.75×" */
        fun label(speed: Float): String = (if (speed % 1f == 0f) speed.toInt().toString() else speed.toString()) + "×"
    }
}
