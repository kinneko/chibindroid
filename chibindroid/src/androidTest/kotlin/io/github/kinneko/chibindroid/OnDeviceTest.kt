package io.github.kinneko.chibindroid

import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * On a device with the models in a folder it can read (instrumentation argument "models", default /data/local/tmp/chibi):
 *
 *   adb push <models> /data/local/tmp/chibi/
 *   adb shell am instrument -w -e models /data/local/tmp/chibi io.github.kinneko.chibindroid.test/androidx.test.runner.AndroidJUnitRunner
 *
 * Optional in that folder: reference.wav (chibi-cli speak, with chibi-yomi, of [TEXT], mio, CHIBI_SPEED=0.9 CHIBI_PITCH=-2), compared byte for byte;
 * and WAV files named for what is said in them under asr/ (asr/今何時？.wav), recognised and compared.
 */
@RunWith(AndroidJUnit4::class)
class OnDeviceTest {
    private val dir = File(InstrumentationRegistry.getArguments().getString("models") ?: "/data/local/tmp/chibi")

    private fun need(vararg names: String) = assumeTrue("models not in $dir", names.all { File(dir, it).canRead() })

    @Test fun speaks() {
        need(ChibiModels.TTS, ChibiModels.YOMI, ChibiModels.WORDS)
        ChibiTts.open(dir, ChibiReader.YOMI, threads = 4).use { tts ->
            assertEquals(listOf("yamato", "mio"), tts.voices)
            val t0 = System.nanoTime()
            val audio = tts.synthesizeAll(TEXT, tts.voiceIndex("mio"), 0.9f, -2f)
            val ms = (System.nanoTime() - t0) / 1_000_000
            Log.i(TAG, "speech: ${audio.size} samples at ${tts.sampleRate} Hz in $ms ms, ${ChibiModels.threads()} threads")
            assertTrue(audio.size > tts.sampleRate)
            val ref = File(dir, "reference.wav")
            if (ref.canRead()) assertArrayEquals("same as chibi-cli", ref.readBytes(), ChibiAudio.toWav(audio, tts.sampleRate))
            assertEquals(listOf("こんにちは。", "今日はいい天気ですね。", "明日の会議は午後3時からです。"), ChibiTts.sentences(TEXT))
            assertTrue(tts.synthesizeReading("シンクレ'ット", "。").isNotEmpty())
        }
    }

    @Test fun speaksWithLexiBit() {
        need(ChibiModels.TTS, ChibiModels.DICTIONARY, ChibiModels.LEXIBIT)
        ChibiTts.open(dir, threads = 4).use { tts ->
            val t0 = System.nanoTime()
            val audio = tts.synthesizeAll(TEXT, tts.voiceIndex("mio"), 0.9f, -2f)
            Log.i(TAG, "speech (LexiBit-Yomi): ${audio.size} samples in ${(System.nanoTime() - t0) / 1_000_000} ms")
            assertTrue(audio.size > tts.sampleRate)
            assertTrue(tts.describe("会議は1/4に開催。").contains("i ch i g a ts u"))
        }
    }

    @Test fun recognises() {
        need(ChibiModels.ASR)
        ChibiAsr.open(File(dir, ChibiModels.ASR), threads = 4).use { asr ->
            val files = File(dir, "asr").listFiles { f -> f.name.endsWith(".wav") }.orEmpty().sortedBy { it.name }
            assumeTrue("no asr/*.wav", files.isNotEmpty())
            for (f in files) {
                val (x, rate) = ChibiAudio.fromWav(f.readBytes())
                val heard = asr.recognize(x, rate)
                Log.i(TAG, "${f.name}: \"${heard.text}\" (${heard.kana}) in ${heard.millis} ms")
                assertEquals(f.name.removeSuffix(".wav"), heard.text)
            }
        }
    }

    @Test fun closedObjectsSaySo() {
        need(ChibiModels.ASR)
        val asr = ChibiAsr.open(File(dir, ChibiModels.ASR))
        asr.close()
        asr.close()
        val e = runCatching { asr.recognize(FloatArray(16000)) }.exceptionOrNull()
        assertTrue(e is ChibiException)
        val bad = runCatching { ChibiAsr.open(File(dir, "no-such-model.gguf")) }.exceptionOrNull()
        assertTrue("$bad", bad is ChibiException)
    }

    companion object {
        private const val TAG = "chibindroid-test"
        const val TEXT = "こんにちは。今日はいい天気ですね。明日の会議は午後3時からです。"
    }
}
