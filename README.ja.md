# chibindroid

[chibi-runtime](https://github.com/simulacra-inc/chibi-runtime) の**非公式**な Android 用ライブラリです。端末の中だけで、日本語の音声合成（chibi-tts。読みは [LexiBit-Yomi](https://github.com/sizumita/lexibit-yomi) か chibi-yomi）と音声認識（chibi-asr）を行います。中身は Rust で、Kotlin の小さな API から使います。モデルを置いた後は、ネットワークを使いません。

[English](README.md)

- 音声合成: 日本語の文章（少しの英単語を含む）を、文ごとに 24 kHz の音声にします。声は `yamato` と `mio` の 2 種類で、速さと高さを変えられます。
- 音声認識: 16 kHz の発話 1 つを、日本語の文章とカタカナの読みにします。
- 結果は chibi-runtime と同じです。chibi-yomi では、文の分け方とモデルへの入力が v0.4.0 の JavaScript 版と 2,053 文で一致しました。LexiBit-Yomi では、読みとアクセントが chibi-runtime-lexibit 0.1.1 と 496 文で一致しました。音声は、スレッド数を変えてもビット単位で同じです。
- 本体は約 1.6 MB の `.so` 1 つです（arm64-v8a）。モデル（49 MB）は含みません。

chibindroid は simulacra-inc、sizumita とは関係がなく、承認も受けていません。

## 速さ

THINKLET（Android 8.1、Snapdragon、1.8 GHz × 8 コア）、int8 モデル、スレッド数は既定（コアの数だけ）。chibindroid 0.1.0（chibi-yomi）で測った値です。LexiBit-Yomi ではまだ測っていません。

- 音声合成: 実時間比 0.25（23 秒の音声を 5.8 秒で作成）。最初の文は 0.2〜1.4 秒でできます。
- 音声認識: 実時間比 0.36（2 秒のコマンドを約 0.7 秒で認識）。
- メモリ: 音声合成で約 16 MB、音声認識で約 30 MB（モデルのファイルをそのまま読みます）。

## 使い方

### 1. ライブラリを加える

まだ配布物（Maven など）はありません。ソースからビルドして（「ビルド」を参照）、モジュールとして取り込むか、

```kotlin
// settings.gradle.kts
include(":chibindroid")
project(":chibindroid").projectDir = file("path/to/chibindroid/chibindroid")
// app/build.gradle.kts
dependencies { implementation(project(":chibindroid")) }
```

`./gradlew :chibindroid:assembleRelease` で作った AAR（`chibindroid/build/outputs/aar/`）を使います。

### 2. モデルを用意する

アプリの assets に入れて（`scripts/fetch-models.sh app/src/main/assets/chibi`）`ChibiModels.fromAssets(context)` を呼ぶか、端末で `ChibiModels.download(dir)` でダウンロードします。`fromAssets` は、最初に一度だけアプリのフォルダにコピーします。`download` には INTERNET 権限が必要で、ファイルごとに SHA-256 を確かめます。

使わないものは省けます。
- 音声合成: `chibi-tts-int8.gguf` と、どちらかの読み手のファイル
  - LexiBit-Yomi: `dictionary.lyx`、`lexibit-yomi-standard.lbq`（**CC BY-SA 4.0**。アプリに入れて配る場合は、sizumita の LexiBit-Yomi であることとライセンスへのリンクを表示し、`lexibit-yomi-NOTICE.txt` も付けてください）
  - chibi-yomi: `chibi-yomi-int8.gguf`、`words.tsv`（Apache-2.0）
- 音声認識: `chibi-asr-int8.gguf`

assets に入れる場合は、最初のコピーが速くなるよう、圧縮しない設定にします。

```kotlin
android { androidResources { noCompress += listOf("gguf", "tsv", "lyx", "lbq") } }
```

### 3. 話す

```kotlin
val dir = ChibiModels.fromAssets(context)          // メインスレッド以外で
val tts = ChibiTts.open(dir)
tts.speak("こんにちは。今日はいい天気ですね。", voice = tts.voiceIndex("mio"), speed = 1f, semitones = 0f) { sentence, samples ->
    val pcm = ChibiAudio.toPcm16(samples)          // モノラル、tts.sampleRate（24000）Hz
    track.write(pcm, 0, pcm.size)                  // MODE_STREAM の AudioTrack
    true                                           // false を返すと、次の文の前で止まる
}
tts.close()
```

- `synthesize(sentence)`: 1 文を音声にします。
- `synthesizeAll(text)`: 文章全体を 1 つの音声にします。
- `synthesizeReading("シンクレ'ット")`: アクセント記号付きのカナを読みます。読み手が読み間違える言葉に使います。

`ChibiTts.open(dir)` は、フォルダに LexiBit-Yomi のファイルがあれば LexiBit-Yomi で、なければ chibi-yomi で読みます。選ぶ場合は `ChibiTts.open(dir, ChibiReader.YOMI)` のように、`ChibiReader.LEXIBIT` か `ChibiReader.YOMI` を渡します。

### 4. 認識する

```kotlin
val asr = ChibiAsr.open(File(dir, ChibiModels.ASR))
val heard = asr.recognize(pcm, sampleRate = 16000) // AudioRecord の ShortArray、または -1..1 の FloatArray
Log.i("app", "${heard.text} (${heard.kana}) ${heard.millis} ms")
asr.close()
```

話し終わった後の発話 1 つ（20 秒ほどまで）を渡します。話し始めと話し終わりを見つけるのは、アプリの役目です。16 kHz 以外のサンプリングレートは、16 kHz に変換してから認識します。

### 注意

- 1 回の呼び出しに数百ミリ秒かかります。メインスレッド以外で呼んでください。1 つのオブジェクトを複数のスレッドで共有できます（呼び出しは 1 つずつ順に処理します）。
- 音声合成と音声認識は、chibindroid 専用のスレッドプールを共有します。プールの大きさは、そのプロセスで最初に呼んだ `open` の `threads` で決まります（0 はコアの数だけ）。
- 失敗すると `ChibiException` を投げます。
- 対応する ABI は arm64-v8a（NEON 版の計算）と x86_64（エミュレーター向け、遅い）です。minSdk は 26 です。

## サンプルアプリ

`sample/`: 文章を入れて「話す」を押すと読み上げます。「押して話す」を押している間に話すと、認識した文章を表示します。

```sh
scripts/fetch-models.sh            # sample/src/main/assets/chibi に置く
./gradlew :sample:installDebug
```

## ビルド

- JDK 17、Android SDK 35、NDK（r30 で確認。`ANDROID_NDK_HOME` か、local.properties の `ndk.dir`）
- Rust 1.85 以降（1.95 で確認）と `rustup target add aarch64-linux-android x86_64-linux-android`

```sh
./gradlew :chibindroid:assembleRelease
```

Gradle が `rust/build.sh` を呼び、`gradle.properties` の `chibindroid.abis` にある ABI ごとに、Cargo で `libchibindroid.so` を作ります。Rust 側は [kinneko/chibi-runtime](https://github.com/kinneko/chibi-runtime) の `neon-mt-main` ブランチを使います。これは chibi-runtime 0.6.0 に、コミットを 1 つ加えたものです。そのコミットは `crates/core` に、NEON 版の計算と、`linear_rows` を呼び出し元の rayon のスレッドプールで並列に計算する処理を足します（ネイティブ向けのビルドだけ）。出力は、スレッド数によらず chibi-runtime そのものとビット単位で同じです。`rust/lexibit-runtime` は、LexiBit-Yomi の実行部に NEON 版の計算を加えたものです（同じ場所の README を参照）。

## テスト

- `./gradlew :chibindroid:testDebugUnitTest`、および `rust/` で `cargo test --release --lib`
- 端末で: モデルを `/data/local/tmp/chibi/` に置いてから `./gradlew :chibindroid:connectedDebugAndroidTest`（比べるための参照ファイルは `OnDeviceTest` を参照）
- `rust/target/aarch64-linux-android/release/chibi-cli` は、adb で端末上でも動きます。速さや出力の確認に使います。

## ライセンス

Apache License 2.0（`LICENSE` と `NOTICE` を参照）。chibi のモデルは simulacra-inc のもので、こちらも Apache License 2.0 です。LexiBit-Yomi の辞書とモデルは sizumita のもので、CC BY-SA 4.0 です。
