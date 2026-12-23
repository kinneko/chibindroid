package io.github.kinneko.chibindroid

import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.floor

/** Small helpers for the audio ChibiTts makes and ChibiAsr takes (mono, -1..1). */
object ChibiAudio {
    /** -1..1 -> 16-bit PCM (for AudioTrack's ENCODING_PCM_16BIT), clipped; halves round away from zero, as Rust's
     *  round() does, so a WAV file from here and one from chibi-cli are the same. */
    @JvmStatic
    fun toPcm16(x: FloatArray): ShortArray = ShortArray(x.size) {
        val v = (x[it].coerceIn(-1f, 1f) * 32767f).toDouble() // exact in a double, and so is v ± 0.5
        (if (v < 0) -floor(-v + 0.5) else floor(v + 0.5)).toInt().toShort()
    }

    /** 16-bit PCM (from AudioRecord) -> -1..1. */
    @JvmStatic
    fun toFloat(pcm: ShortArray): FloatArray = FloatArray(pcm.size) { pcm[it] / 32768f }

    /** Linear interpolation from [from] Hz to [to] Hz (enough for speech going into ChibiAsr). */
    @JvmStatic
    fun resample(x: FloatArray, from: Int, to: Int): FloatArray {
        if (from == to || x.isEmpty()) return x
        val ratio = from.toDouble() / to
        return FloatArray((x.size / ratio).toInt()) { i ->
            val p = i * ratio
            val j = p.toInt()
            val f = (p - j).toFloat()
            val a = x[j.coerceAtMost(x.size - 1)]
            val b = x[(j + 1).coerceAtMost(x.size - 1)]
            a + (b - a) * f
        }
    }

    /** Clips one after another. */
    @JvmStatic
    fun join(parts: List<FloatArray>): FloatArray {
        val out = FloatArray(parts.sumOf { it.size })
        var at = 0
        for (p in parts) { p.copyInto(out, at); at += p.size }
        return out
    }

    /** A 16-bit mono WAV file of [x]. */
    @JvmStatic
    fun toWav(x: FloatArray, sampleRate: Int): ByteArray {
        val pcm = toPcm16(x)
        val b = ByteBuffer.allocate(44 + pcm.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        b.put("RIFF".toByteArray()).putInt(36 + pcm.size * 2).put("WAVEfmt ".toByteArray())
        b.putInt(16).putShort(1).putShort(1).putInt(sampleRate).putInt(sampleRate * 2).putShort(2).putShort(16)
        b.put("data".toByteArray()).putInt(pcm.size * 2)
        pcm.forEach { b.putShort(it) }
        return b.array()
    }

    /** A 16-bit WAV file (mono, or the first channel) -> its samples and rate. */
    @JvmStatic
    fun fromWav(bytes: ByteArray): Pair<FloatArray, Int> {
        require(bytes.size >= 12 && String(bytes, 0, 4) == "RIFF" && String(bytes, 8, 4) == "WAVE") { "not a WAV file" }
        val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        var at = 12
        var rate = 16000
        var channels = 1
        var bits = 16
        var start = 0
        var len = 0
        while (at + 8 <= bytes.size) {
            val id = String(bytes, at, 4)
            val size = b.getInt(at + 4)
            if (id == "fmt ") { channels = b.getShort(at + 10).toInt(); rate = b.getInt(at + 12); bits = b.getShort(at + 22).toInt() }
            if (id == "data") { start = at + 8; len = minOf(size, bytes.size - start) }
            at += 8 + size + (size and 1)
        }
        require(bits == 16) { "only 16-bit WAV files" }
        val frames = len / 2 / channels
        return FloatArray(frames) { b.getShort(start + it * 2 * channels) / 32768f } to rate
    }

}
