# chibindroid

**Unofficial** Android library for [chibi-runtime](https://github.com/simulacra-inc/chibi-runtime): on-device Japanese
text to speech (chibi-tts, reading with [LexiBit-Yomi](https://github.com/sizumita/lexibit-yomi) or chibi-yomi) and
speech recognition (chibi-asr), in Rust behind a small Kotlin API. Nothing leaves the device and no
network is needed once the models are there.

[日本語](README.ja.md)

- Speech: Japanese text (with some English words) to 24 kHz audio, sentence by sentence; two voices (`yamato`, `mio`),
  speed and pitch.
- Recognition: one utterance of 16 kHz audio to Japanese text with its kana reading.
- The same output as chibi-runtime (with chibi-yomi, the sentence splitting and model input matched v0.4.0's JavaScript
  on 2,053 sentences; with LexiBit-Yomi, the readings and accents match chibi-runtime-lexibit 0.1.1 on 496; speech is
  bit-identical across thread counts).
- One `.so` of about 1.6 MB (arm64-v8a) plus the models (49 MB, not included).

chibindroid is not affiliated with or endorsed by simulacra-inc or sizumita.

## Speed

THINKLET (Android 8.1, Snapdragon, 8 cores at 1.8 GHz), int8 models, default threads (one a core),
measured with chibindroid 0.1.0 (chibi-yomi; LexiBit-Yomi has not been measured on it):

- Speech: real-time factor 0.25 (23 s of speech in 5.8 s); the first sentence is ready in 0.2 to 1.4 s.
- Recognition: real-time factor 0.36 (a 2 s command in about 0.7 s).
- Memory: about 16 MB for speech and 30 MB for recognition (the model files, read in place).

## Use

### 1. Add the library

There is no published artifact yet. Build it from source (see Build) and either include the module:

```kotlin
// settings.gradle.kts
include(":chibindroid")
project(":chibindroid").projectDir = file("path/to/chibindroid/chibindroid")
// app/build.gradle.kts
dependencies { implementation(project(":chibindroid")) }
```

or use the AAR from `./gradlew :chibindroid:assembleRelease` (`chibindroid/build/outputs/aar/`).

### 2. Get the models

Either put them in your app's assets (`scripts/fetch-models.sh app/src/main/assets/chibi`) and call
`ChibiModels.fromAssets(context)`, which copies them once to a folder of the app; or download them on the device
with `ChibiModels.download(dir)` (needs the INTERNET permission; each file's SHA-256 is checked). Leave out what you do
not use:

- Speech: `chibi-tts-int8.gguf`, and the files of one reader:
  - LexiBit-Yomi: `dictionary.lyx` and `lexibit-yomi-standard.lbq` (**CC BY-SA 4.0**: if your app ships them, credit
    LexiBit-Yomi by sizumita with a link to the licence, and keep `lexibit-yomi-NOTICE.txt`)
  - chibi-yomi: `chibi-yomi-int8.gguf` and `words.tsv` (Apache-2.0)
- Recognition: `chibi-asr-int8.gguf`

For assets, keep them uncompressed so the first copy is quick:

```kotlin
android { androidResources { noCompress += listOf("gguf", "tsv", "lyx", "lbq") } }
```

### 3. Speak

```kotlin
val dir = ChibiModels.fromAssets(context)          // off the main thread
val tts = ChibiTts.open(dir)
tts.speak("こんにちは。今日はいい天気ですね。", voice = tts.voiceIndex("mio"), speed = 1f, semitones = 0f) { sentence, samples ->
    val pcm = ChibiAudio.toPcm16(samples)          // mono, tts.sampleRate (24000) Hz
    track.write(pcm, 0, pcm.size)                  // an AudioTrack in MODE_STREAM
    true                                           // false stops before the next sentence
}
tts.close()
```

`synthesize(sentence)` makes one sentence, `synthesizeAll(text)` a whole text as one clip, and
`synthesizeReading("シンクレ'ット")` reads kana with accent marks, for words the reader gets wrong.

`ChibiTts.open(dir)` reads with LexiBit-Yomi if its files are in the folder, else with chibi-yomi; to choose, give
`ChibiReader.LEXIBIT` or `ChibiReader.YOMI`: `ChibiTts.open(dir, ChibiReader.YOMI)`.

### 4. Recognise

```kotlin
val asr = ChibiAsr.open(File(dir, ChibiModels.ASR))
val heard = asr.recognize(pcm, sampleRate = 16000) // ShortArray from AudioRecord, or FloatArray in -1..1
Log.i("app", "${heard.text} (${heard.kana}) in ${heard.millis} ms")
asr.close()
```

Give it one utterance (up to about 20 s) after the speaker has stopped; finding where speech starts and ends is up to
the app. Other sample rates are resampled to 16 kHz.

### Notes

- Calls take hundreds of milliseconds: keep them off the main thread. An object may be shared between threads; its
  calls run one at a time.
- Speech and recognition share one thread pool of chibindroid's own, sized by the first `open` of the process
  (`threads`, 0 = one a core).
- Failures throw `ChibiException`.
- ABIs: arm64-v8a (with a NEON kernel) and x86_64 (for emulators, slower). minSdk 26.

## Sample app

`sample/`: type text and press 話す to hear it, hold 押して話す to have it recognised.

```sh
scripts/fetch-models.sh            # into sample/src/main/assets/chibi
./gradlew :sample:installDebug
```

## Build

- JDK 17, Android SDK 35, the NDK (tested with r30; `ANDROID_NDK_HOME`, or `ndk.dir` in local.properties)
- Rust 1.85 or later (tested with 1.95) with `rustup target add aarch64-linux-android x86_64-linux-android`

```sh
./gradlew :chibindroid:assembleRelease
```

Gradle runs `rust/build.sh`, which builds `libchibindroid.so` with Cargo for the ABIs in `gradle.properties`
(`chibindroid.abis`). The Rust side depends on [kinneko/chibi-runtime](https://github.com/kinneko/chibi-runtime)
(branch `neon-mt-main`): chibi-runtime 0.6.0 with one commit that adds a NEON kernel and splits `linear_rows`
over the caller's rayon pool in `crates/core`, for native builds only. The outputs are bit for bit those of
chibi-runtime itself, at any number of threads. `rust/lexibit-runtime` is LexiBit-Yomi's runtime with NEON kernels
(see its README).

## Tests

- `./gradlew :chibindroid:testDebugUnitTest`, and `cargo test --release --lib` in `rust/`.
- On a device: push the models to `/data/local/tmp/chibi/`, then
  `./gradlew :chibindroid:connectedDebugAndroidTest` (see `OnDeviceTest` for the optional reference files).
- `rust/target/aarch64-linux-android/release/chibi-cli` runs on a device through adb, for speed and output checks.

## License

Apache License 2.0 (see `LICENSE` and `NOTICE`). The chibi models are simulacra-inc's, also under Apache
License 2.0; LexiBit-Yomi's dictionary and model are sizumita's, under CC BY-SA 4.0.
