package io.github.kinneko.chibindroid

/** The JNI of libchibindroid.so (rust/src/lib.rs). Use [ChibiTts] and [ChibiAsr]. Failures throw [ChibiException]. */
internal object Native {
    init {
        System.loadLibrary("chibindroid")
    }

    @JvmStatic external fun ttsOpen(voice: ByteArray, yomi: ByteArray, words: String?, threads: Int): Long
    @JvmStatic external fun ttsOpenFiles(voice: String, yomi: String, words: String?, threads: Int): Long
    @JvmStatic external fun ttsOpenLexiBit(voice: ByteArray, dictionary: ByteArray, model: ByteArray, threads: Int): Long
    @JvmStatic external fun ttsOpenLexiBitFiles(voice: String, dictionary: String, model: String, threads: Int): Long
    @JvmStatic external fun ttsClose(handle: Long)
    @JvmStatic external fun ttsSampleRate(handle: Long): Int
    @JvmStatic external fun ttsVoices(handle: Long): Array<String>
    @JvmStatic external fun sentences(text: String): Array<String>
    @JvmStatic external fun ttsSynth(handle: Long, sentence: String, voice: Int, speed: Float, semitones: Float): FloatArray
    @JvmStatic external fun ttsSynthReading(handle: Long, reading: String, sentence: String, voice: Int, speed: Float, semitones: Float): FloatArray
    @JvmStatic external fun ttsDescribe(handle: Long, sentence: String): String
    @JvmStatic external fun threads(): Int

    @JvmStatic external fun asrOpen(model: ByteArray, threads: Int): Long
    @JvmStatic external fun asrOpenFile(path: String, threads: Int): Long
    @JvmStatic external fun asrClose(handle: Long)
    /** [text, kana, ctc, milliseconds] */
    @JvmStatic external fun asrRecognize(handle: Long, samples: FloatArray): Array<String>
}
