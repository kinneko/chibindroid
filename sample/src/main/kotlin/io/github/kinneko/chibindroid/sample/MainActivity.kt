package io.github.kinneko.chibindroid.sample

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.os.Bundle
import android.view.MotionEvent
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Spinner
import android.widget.TextView
import io.github.kinneko.chibindroid.ChibiAsr
import io.github.kinneko.chibindroid.ChibiAudio
import io.github.kinneko.chibindroid.ChibiModels
import io.github.kinneko.chibindroid.ChibiTts
import java.io.File
import java.util.concurrent.Executors

/**
 * chibindroid in a few lines: type Japanese and press 話す to hear it; hold 押して話す, speak, and let go to see what
 * chibi-asr heard. The models come from assets/chibi (scripts/fetch-models.sh sample/src/main/assets/chibi).
 */
class MainActivity : Activity() {
    private val work = Executors.newSingleThreadExecutor()
    private val listening = Executors.newSingleThreadExecutor()
    private var tts: ChibiTts? = null
    private var asr: ChibiAsr? = null
    @Volatile private var recording = false

    private lateinit var status: TextView
    private lateinit var text: EditText
    private lateinit var voice: Spinner
    private lateinit var speed: SeekBar
    private lateinit var pitch: SeekBar
    private lateinit var heard: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val pad = (16 * resources.displayMetrics.density).toInt()
        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(pad, pad, pad, pad) }
        status = TextView(this).apply { text = "モデルを読み込んでいます…" }
        text = EditText(this).apply { setText("こんにちは。chibindroidは、端末の中だけで日本語を話したり聞き取ったりします。") }
        voice = Spinner(this)
        val speedLabel = TextView(this)
        speed = slider(25, 200, 100) { speedLabel.text = "速さ ${it / 100f}" }
        val pitchLabel = TextView(this)
        pitch = slider(0, 24, 12) { pitchLabel.text = "高さ ${it - 12} 半音" }
        val speak = Button(this).apply { text = "話す"; setOnClickListener { speak() } }
        val hold = Button(this).apply { text = "押して話す" }
        heard = TextView(this).apply { textSize = 18f }
        hold.setOnTouchListener { v, e ->
            when (e.action) {
                MotionEvent.ACTION_DOWN -> startListening()
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> { recording = false; v.performClick() }
            }
            true
        }
        listOf(status, text, voice, speedLabel, speed, pitchLabel, pitch, speak, hold, heard).forEach(column::addView)
        setContentView(ScrollView(this).apply { addView(column) })

        work.execute {
            try {
                val dir = ChibiModels.fromAssets(this)
                val t = ChibiTts.open(dir)
                val a = if (File(dir, ChibiModels.ASR).isFile) ChibiAsr.open(File(dir, ChibiModels.ASR)) else null
                tts = t; asr = a
                runOnUiThread {
                    voice.adapter = ArrayAdapter(this, android.R.layout.simple_spinner_dropdown_item, t.voices)
                    status.text = "準備ができました（${ChibiModels.threads()} スレッド${if (a == null) "、認識モデルなし" else ""}）"
                }
            } catch (e: Exception) {
                runOnUiThread { status.text = "読み込めませんでした: ${e.message}" }
            }
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 1)
        }
    }

    private fun slider(min: Int, max: Int, value: Int, show: (Int) -> Unit) = SeekBar(this).apply {
        this.max = max - min
        progress = value - min
        show(value)
        setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(s: SeekBar, p: Int, fromUser: Boolean) = show(p + min)
            override fun onStartTrackingTouch(s: SeekBar) {}
            override fun onStopTrackingTouch(s: SeekBar) {}
        })
    }

    /** Synthesises a sentence at a time and plays each as soon as it is made. */
    private fun speak() {
        val t = tts ?: return
        val say = text.text.toString()
        val v = voice.selectedItemPosition.coerceAtLeast(0)
        val sp = (speed.progress + 25) / 100f
        val st = (pitch.progress - 12).toFloat()
        work.execute {
            val track = AudioTrack.Builder()
                .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
                .setAudioFormat(AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setSampleRate(t.sampleRate).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
                .setTransferMode(AudioTrack.MODE_STREAM)
                .setBufferSizeInBytes(t.sampleRate * 2)
                .build()
            var written = 0
            try {
                track.play()
                t.speak(say, v, sp, st) { _, samples ->
                    val pcm = ChibiAudio.toPcm16(samples)
                    track.write(pcm, 0, pcm.size)   // blocks while the buffer is full
                    written += pcm.size
                    true
                }
                // Let what is buffered finish before the track is let go.
                while (track.playbackHeadPosition < written) Thread.sleep(20)
            } catch (e: Exception) {
                runOnUiThread { status.text = "話せませんでした: ${e.message}" }
            } finally {
                track.release()
            }
        }
    }

    /** Records at 16 kHz while the button is held, then recognises the whole recording. */
    private fun startListening() {
        val a = asr ?: return
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) return
        recording = true
        heard.text = "聞いています…"
        listening.execute {
            val rate = 16000
            val min = AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
            val rec = AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, rate, AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT, maxOf(min, rate))
            val chunks = ArrayList<ShortArray>()
            try {
                rec.startRecording()
                val buf = ShortArray(rate / 10)
                while (recording && chunks.size < 300) {
                    val n = rec.read(buf, 0, buf.size)
                    if (n > 0) chunks += buf.copyOf(n)
                }
            } finally {
                rec.release()
            }
            val pcm = ShortArray(chunks.sumOf { it.size }).also { out -> var at = 0; chunks.forEach { it.copyInto(out, at); at += it.size } }
            if (pcm.size < rate / 4) { runOnUiThread { heard.text = "短すぎました" }; return@execute }
            runOnUiThread { heard.text = "認識しています…" }
            val r = a.recognize(pcm, rate)
            runOnUiThread { heard.text = "${r.text}\n（${r.kana}、${pcm.size * 1000L / rate} ms の音声を ${r.millis} ms で認識）" }
        }
    }

    override fun onDestroy() {
        recording = false
        work.execute { tts?.close(); asr?.close() }
        work.shutdown()
        listening.shutdown()
        super.onDestroy()
    }
}
