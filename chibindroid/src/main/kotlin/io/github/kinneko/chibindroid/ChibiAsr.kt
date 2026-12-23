package io.github.kinneko.chibindroid

import java.io.Closeable
import java.io.File

/**
 * Japanese speech recognition on the device with chibi-asr: one utterance (a few seconds, after the speaker has
 * stopped) to text, as chibi-runtime's Recognizer.recognize does. It adds its own silence on both sides.
 *
 * ```
 * val asr = ChibiAsr.open(File(ChibiModels.fromAssets(context), ChibiModels.ASR))
 * val heard = asr.recognize(samples, sampleRate = 16000)   // mono, -1..1
 * println(heard.text)
 * ```
 *
 * About 0.4x real time on 4 cores of a 2019 phone; keep it off the main thread. One object may be shared between
 * threads: its calls run one at a time. [close] frees the model (30 MB).
 */
class ChibiAsr private constructor(private var handle: Long) : Closeable {

    /** What was heard. [kana] is the reading in katakana; [ctc] the text of the model's CTC head, for diagnostics. */
    data class Result(val text: String, val kana: String, val ctc: String, val millis: Long)

    /** Mono samples (-1..1) at [sampleRate] (resampled to 16 kHz if it is another rate) -> what was said. */
    @Synchronized
    fun recognize(samples: FloatArray, sampleRate: Int = 16000): Result {
        val r = Native.asrRecognize(open(), ChibiAudio.resample(samples, sampleRate, 16000))
        return Result(r[0], r[1], r[2], r[3].toLongOrNull() ?: 0L)
    }

    /** 16-bit mono PCM at [sampleRate] -> what was said. */
    fun recognize(pcm: ShortArray, sampleRate: Int = 16000): Result = recognize(ChibiAudio.toFloat(pcm), sampleRate)

    @Synchronized
    override fun close() {
        val h = handle
        handle = 0
        if (h != 0L) Native.asrClose(h)
    }

    private fun open(): Long = handle.takeIf { it != 0L } ?: throw ChibiException("the recogniser is closed")

    companion object {
        /** The chibi-asr model (GGUF) from a file. [threads] as [ChibiTts.open]. */
        @JvmStatic
        fun open(model: File, threads: Int = 0): ChibiAsr = ChibiAsr(Native.asrOpenFile(model.absolutePath, threads))

        /** The model from memory (copied). */
        @JvmStatic
        fun open(model: ByteArray, threads: Int = 0): ChibiAsr = ChibiAsr(Native.asrOpen(model, threads))
    }
}
