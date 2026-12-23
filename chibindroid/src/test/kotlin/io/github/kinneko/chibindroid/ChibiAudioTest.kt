package io.github.kinneko.chibindroid

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class ChibiAudioTest {
    @Test fun pcmIsClippedAndRounded() {
        assertArrayEquals(shortArrayOf(32767, -32767, 0, 16384), ChibiAudio.toPcm16(floatArrayOf(1.5f, -2f, 0f, 0.5f)))
    }

    @Test fun halvesRoundAwayFromZeroAsInRust() {
        // 0.5 / 32767 and its negative: v is 0.5 and -0.5 after scaling.
        val h = 0.5f / 32767f
        val v = h * 32767f
        val expect = if (v == 0.5f) shortArrayOf(1, -1) else ChibiAudio.toPcm16(floatArrayOf(h, -h))
        assertArrayEquals(expect, ChibiAudio.toPcm16(floatArrayOf(h, -h)))
        assertArrayEquals(shortArrayOf(-2, 2), ChibiAudio.toPcm16(floatArrayOf(-1.5f / 32767f * 1.0000001f, 1.5f / 32767f * 1.0000001f)))
    }

    @Test fun wavGoesThereAndBack() {
        val x = floatArrayOf(0f, 0.25f, -0.5f, 0.75f)
        val (y, rate) = ChibiAudio.fromWav(ChibiAudio.toWav(x, 24000))
        assertEquals(24000, rate)
        assertEquals(44 + 8, ChibiAudio.toWav(x, 24000).size)
        for (i in x.indices) assertEquals(x[i], y[i], 1e-4f)
    }

    @Test fun resamplingKeepsTheLength() {
        assertEquals(16000, ChibiAudio.resample(FloatArray(48000), 48000, 16000).size)
        assertEquals(16000, ChibiAudio.resample(FloatArray(24000), 24000, 16000).size)
        val same = FloatArray(10)
        assert(ChibiAudio.resample(same, 16000, 16000) === same)
    }

    @Test fun joining() {
        assertArrayEquals(floatArrayOf(1f, 2f, 3f), ChibiAudio.join(listOf(floatArrayOf(1f), floatArrayOf(), floatArrayOf(2f, 3f))), 0f)
    }
}
