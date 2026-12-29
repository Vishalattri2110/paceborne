// SPDX-License-Identifier: Apache-2.0
package io.github.ericcurtin.paceborne

import android.content.Context
import android.speech.tts.TextToSpeech
import java.util.Locale

/** Speaks sentences at once with a voice of the phone, for breathing, meditation and workouts. */
object Speech {
    private var engine: TextToSpeech? = null
    private var ready = false
    private val waiting = ArrayList<String>()

    /** An empty text stops in the middle of a sentence. */
    @Synchronized
    fun say(context: Context, text: String) {
        if (text.isEmpty()) {
            waiting.clear()
            engine?.stop()
            return
        }
        if (ready) {
            engine?.speak(text, TextToSpeech.QUEUE_ADD, null, text.hashCode().toString())
            return
        }
        waiting.add(text)
        if (engine == null) {
            engine = TextToSpeech(context.applicationContext) { state -> begin(state == TextToSpeech.SUCCESS) }
        }
    }

    @Synchronized
    private fun begin(good: Boolean) {
        val engine = engine
        if (!good || engine == null) {
            // The next sentence tries again.
            engine?.shutdown()
            this.engine = null
            waiting.clear()
            return
        }
        engine.setLanguage(Locale.UK)
        // Only a voice that works without a network: what is said stays on the phone.
        val voice = try {
            engine.voices.orEmpty().filter {
                it.locale.language == "en" && !it.isNetworkConnectionRequired &&
                    TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED !in it.features
            }.minByOrNull { it.name }
        } catch (_: RuntimeException) {
            null
        }
        voice?.let { engine.setVoice(it) }
        engine.setSpeechRate(0.95f)
        ready = true
        for (text in waiting) engine.speak(text, TextToSpeech.QUEUE_ADD, null, text.hashCode().toString())
        waiting.clear()
    }
}
