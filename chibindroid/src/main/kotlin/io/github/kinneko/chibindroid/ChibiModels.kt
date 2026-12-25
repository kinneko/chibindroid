package io.github.kinneko.chibindroid

import android.content.Context
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/**
 * The model files and where to get them. chibindroid does not ship them (49 MB in all): put them in the app's assets
 * (scripts/fetch-models.sh) and use [fromAssets], or fetch them on the device with [download].
 *
 * They are simulacra-inc's int8 models on Hugging Face, at the revisions chibi-runtime 0.6.0 pins (Apache-2.0), and the
 * dictionary and standard model of sizumita's LexiBit-Yomi, at the revision chibi-runtime-lexibit 0.1.1 pins
 * (CC BY-SA 4.0: an app that ships them must credit it; [LEXIBIT_NOTICE] says what they were made from).
 */
object ChibiModels {
    const val TTS = "chibi-tts-int8.gguf"
    const val YOMI = "chibi-yomi-int8.gguf"
    const val WORDS = "words.tsv"
    const val DICTIONARY = "dictionary.lyx"
    const val LEXIBIT = "lexibit-yomi-standard.lbq"
    const val LEXIBIT_NOTICE = "lexibit-yomi-NOTICE.txt"
    const val ASR = "chibi-asr-int8.gguf"

    /** One file: its name here, where it comes from, and its SHA-256. */
    data class ModelFile(val name: String, val url: String, val sha256: String, val bytes: Long)

    private fun hf(repo: String, rev: String, path: String) = "https://huggingface.co/simulacra-inc/$repo/resolve/$rev/$path"

    private fun lexibit(path: String) =
        "https://huggingface.co/sizumita/lexibit-yomi/resolve/914dcb443df73823dca5252a6bb9c82f0a2f37f8/$path"

    private val VOICE =
        ModelFile(TTS, hf("chibi-tts", "f1d97065f3bd87586e2af41aef24e9acc8569c95", "chibi-runtime/$TTS"),
            "38b778d93e4defa6567f4ecf976be129b7e39ae456b16996d4a2fe670a248b66", 5050656)

    /** For speech ([ChibiTts]) with [ChibiReader.YOMI]. */
    @JvmField
    val SPEECH_YOMI = listOf(
        VOICE,
        ModelFile(YOMI, hf("chibi-yomi", "d76d99c3c193db5bdd3086cb1723e80fb70749fd", "chibi-runtime/$YOMI"),
            "340682bf27f951d72f36e963c93589c1267a05eaee698f82f9c539dc345feebc", 11232544),
        ModelFile(WORDS, hf("chibi-yomi", "d76d99c3c193db5bdd3086cb1723e80fb70749fd", WORDS),
            "81fe65501b38d1428b8b23b721163d4cd80a2add9789f30fa1b66f799c0e5c3e", 193974),
    )

    /** For speech ([ChibiTts]) with [ChibiReader.LEXIBIT]. */
    @JvmField
    val SPEECH_LEXIBIT = listOf(
        VOICE,
        ModelFile(DICTIONARY, lexibit(DICTIONARY), "968e86e304f2edef87adc0f652966123e8b8c186a2e820d03a4a62e1d84c3227", 1303632),
        ModelFile(LEXIBIT, lexibit("lexibit-runtime/$LEXIBIT"),
            "c54e65bdde37b5b2a77fb59edcc6d6e4f55dc70513617a3023a87587eec7cd03", 1397404),
        ModelFile(LEXIBIT_NOTICE, lexibit("NOTICE.txt"), "cffa0f6c87a338cf903853da8af78060aeaaedf610904e4e3d1a44695a29f2b5", 73958),
    )

    /** For speech ([ChibiTts]) with either reader. */
    @JvmField
    val SPEECH = (SPEECH_LEXIBIT + SPEECH_YOMI).distinct()

    /** For recognition ([ChibiAsr]). */
    @JvmField
    val RECOGNITION = listOf(
        ModelFile(ASR, hf("chibi-asr", "bee9f64dd4298ae1edae0ddcab22ff058512387f", "chibi-runtime/$ASR"),
            "bdf20f38572f970f72bda717acc3f0024db5cf0cf1217483dd848fe472cd50f1", 30045184),
    )

    @JvmField
    val ALL = SPEECH + RECOGNITION

    /**
     * The models in the app's assets folder [assetDir], copied once to a folder of the app's own (the models are read
     * from files, and assets are not files). Copies again when a file's size has changed. Returns that folder, for
     * [ChibiTts.open] and [ChibiAsr.open]. Files missing from the assets are skipped.
     */
    @JvmStatic
    @JvmOverloads
    fun fromAssets(context: Context, assetDir: String = "chibi"): File {
        val dir = File(context.noBackupFilesDir, "chibindroid").apply { mkdirs() }
        val present = context.assets.list(assetDir)?.toSet().orEmpty()
        for (f in ALL) {
            if (f.name !in present) continue
            val out = File(dir, f.name)
            if (out.isFile && out.length() == f.bytes) continue
            val part = File(dir, f.name + ".part")
            context.assets.open("$assetDir/${f.name}").use { input -> part.outputStream().use { input.copyTo(it, 1 shl 16) } }
            if (!part.renameTo(out)) throw IOException("could not write $out")
        }
        return dir
    }

    /**
     * Downloads [files] into [dir] (blocking; needs the INTERNET permission), checking each file's SHA-256. Files
     * already there and right are kept. [onProgress] gets the file and the bytes done of it.
     */
    @JvmStatic
    @JvmOverloads
    fun download(dir: File, files: List<ModelFile> = ALL, onProgress: (ModelFile, Long) -> Unit = { _, _ -> }): File {
        dir.mkdirs()
        for (f in files) {
            val out = File(dir, f.name)
            if (out.isFile && out.length() == f.bytes && sha256(out) == f.sha256) continue
            val part = File(dir, f.name + ".part")
            val c = URL(f.url).openConnection() as HttpURLConnection
            c.connectTimeout = 30_000
            c.readTimeout = 60_000
            try {
                if (c.responseCode != 200) throw IOException("${f.url}: HTTP ${c.responseCode}")
                c.inputStream.use { input ->
                    part.outputStream().use { o ->
                        val buf = ByteArray(1 shl 16)
                        var done = 0L
                        while (true) {
                            val n = input.read(buf)
                            if (n < 0) break
                            o.write(buf, 0, n)
                            done += n
                            onProgress(f, done)
                        }
                    }
                }
            } finally {
                c.disconnect()
            }
            val got = sha256(part)
            if (got != f.sha256) { part.delete(); throw IOException("${f.name}: SHA-256 $got, expected ${f.sha256}") }
            if (!part.renameTo(out)) throw IOException("could not write $out")
        }
        return dir
    }

    /** The size of chibindroid's thread pool: set by the first model the process opens, 0 before that. */
    @JvmStatic
    fun threads(): Int = Native.threads()

    private fun sha256(f: File): String {
        val d = MessageDigest.getInstance("SHA-256")
        f.inputStream().use { input ->
            val buf = ByteArray(1 shl 16)
            while (true) { val n = input.read(buf); if (n < 0) break; d.update(buf, 0, n) }
        }
        return d.digest().joinToString("") { "%02x".format(it) }
    }
}
