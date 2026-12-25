package io.github.kinneko.chibindroid

import java.io.Closeable
import java.io.File
import java.text.Normalizer

/**
 * Japanese text to speech on the device: chibi-tts speaks what LexiBit-Yomi or chibi-yomi ([ChibiReader])
 * makes of the text (chibi-runtime's Speaker).
 *
 * ```
 * val tts = ChibiTts.open(ChibiModels.fromAssets(context))
 * tts.speak("こんにちは。今日はいい天気ですね。", voice = tts.voiceIndex("mio")) { _, samples ->
 *     track.write(ChibiAudio.toPcm16(samples), ...)   // mono, tts.sampleRate Hz
 *     true                                                // false stops before the next sentence
 * }
 * tts.close()
 * ```
 *
 * The work is slow enough (about 0.25x real time on 4 cores of a 2019 phone) to keep off the main thread. One object
 * may be shared between threads: its calls run one at a time. [close] frees the models (about 16 MB).
 */
class ChibiTts private constructor(private var handle: Long) : Closeable {
    /** Samples a second of the audio (mono, -1..1). */
    val sampleRate: Int = Native.ttsSampleRate(handle)

    /** The voices' names ("yamato", "mio"), by the index the synthesis takes. */
    val voices: List<String> = Native.ttsVoices(handle).toList()

    /** The index of the voice called [name]; throws if there is none. */
    fun voiceIndex(name: String): Int =
        voices.indexOf(name).takeIf { it >= 0 } ?: throw ChibiException("no voice \"$name\" (voices: $voices)")

    /**
     * One sentence -> its audio; empty if there is nothing to read. [speed] 1 is the voice's own pace (0.25..4);
     * [semitones] raises the pitch, or lowers it when negative, keeping the voice's timbre. A long text is better
     * given to [speak], which splits it.
     */
    @Synchronized
    fun synthesize(sentence: String, voice: Int = 0, speed: Float = 1f, semitones: Float = 0f): FloatArray =
        Native.ttsSynth(open(), nfkc(sentence), voice, speed, semitones)

    /**
     * Reads [text] a sentence at a time, giving each sentence's audio to [onAudio] as soon as it is made, so playback
     * can start after the first one. Returns when the text is done, or when [onAudio] returns false.
     */
    fun speak(text: String, voice: Int = 0, speed: Float = 1f, semitones: Float = 0f, onAudio: (sentence: String, samples: FloatArray) -> Boolean) {
        for (s in sentences(text)) {
            val audio = synthesize(s, voice, speed, semitones)
            if (audio.isNotEmpty() && !onAudio(s, audio)) return
        }
    }

    /** All of [text] as one clip (the sentences one after another). */
    fun synthesizeAll(text: String, voice: Int = 0, speed: Float = 1f, semitones: Float = 0f): FloatArray {
        val parts = ArrayList<FloatArray>()
        speak(text, voice, speed, semitones) { _, a -> parts += a; true }
        return ChibiAudio.join(parts)
    }

    /**
     * A reading in katakana or hiragana with accent marks (' after the mora where the pitch falls, / between phrases,
     * _ for a pause), for words the reader gets wrong; [sentence] gives the final mark (。？！).
     */
    @Synchronized
    fun synthesizeReading(reading: String, sentence: String = "。", voice: Int = 0, speed: Float = 1f, semitones: Float = 0f): FloatArray =
        Native.ttsSynthReading(open(), reading, sentence, voice, speed, semitones)

    /** What the model reads of a sentence (phones with their pitch), an utterance a line, for diagnostics. */
    @Synchronized
    fun describe(sentence: String): String = Native.ttsDescribe(open(), nfkc(sentence))

    @Synchronized
    override fun close() {
        val h = handle
        handle = 0
        if (h != 0L) Native.ttsClose(h)
    }

    private fun open(): Long = handle.takeIf { it != 0L } ?: throw ChibiException("the engine is closed")

    companion object {
        /**
         * The models from files: chibi-tts and chibi-yomi (GGUF) and chibi-yomi's English words (words.tsv, or null for
         * its few built-in ones). [threads] sizes chibindroid's thread pool if this is the first model the process
         * opens (0: one a core); see [ChibiModels.threads].
         */
        @JvmStatic
        fun open(voice: File, yomi: File, words: File?, threads: Int = 0): ChibiTts =
            ChibiTts(Native.ttsOpenFiles(voice.absolutePath, yomi.absolutePath, words?.absolutePath, threads))

        /** chibi-tts read by LexiBit-Yomi, from files: the voice, dictionary.lyx and a model (.lbq). */
        @JvmStatic
        fun openLexiBit(voice: File, dictionary: File, model: File, threads: Int = 0): ChibiTts =
            ChibiTts(Native.ttsOpenLexiBitFiles(voice.absolutePath, dictionary.absolutePath, model.absolutePath, threads))

        /**
         * The models from a folder holding [ChibiModels.TTS] and the files of a [ChibiReader]: LexiBit-Yomi if both of
         * its files are there, else chibi-yomi.
         */
        @JvmStatic
        fun open(dir: File, threads: Int = 0): ChibiTts {
            val lexibit = File(dir, ChibiModels.DICTIONARY).isFile && File(dir, ChibiModels.LEXIBIT).isFile
            return open(dir, if (lexibit) ChibiReader.LEXIBIT else ChibiReader.YOMI, threads)
        }

        /** The models from a folder holding [ChibiModels.TTS] and the files of [reader]. */
        @JvmStatic
        fun open(dir: File, reader: ChibiReader, threads: Int = 0): ChibiTts {
            val voice = File(dir, ChibiModels.TTS)
            return when (reader) {
                ChibiReader.LEXIBIT -> openLexiBit(voice, File(dir, ChibiModels.DICTIONARY), File(dir, ChibiModels.LEXIBIT), threads)
                ChibiReader.YOMI -> open(voice, File(dir, ChibiModels.YOMI), File(dir, ChibiModels.WORDS).takeIf { it.isFile }, threads)
            }
        }

        /** The models from memory (copied; the arrays may be dropped afterwards). */
        @JvmStatic
        fun open(voice: ByteArray, yomi: ByteArray, words: String?, threads: Int = 0): ChibiTts =
            ChibiTts(Native.ttsOpen(voice, yomi, words, threads))

        /** chibi-tts read by LexiBit-Yomi, from memory (copied). */
        @JvmStatic
        fun openLexiBit(voice: ByteArray, dictionary: ByteArray, model: ByteArray, threads: Int = 0): ChibiTts =
            ChibiTts(Native.ttsOpenLexiBit(voice, dictionary, model, threads))

        /** [text]'s sentences as [speak] reads them (a final 。 is added when the text has no final mark). */
        @JvmStatic
        fun sentences(text: String): List<String> = Native.sentences(nfkc(text)).toList()

        private fun nfkc(s: String) = Normalizer.normalize(s, Normalizer.Form.NFKC)
    }
}
