//! libchibindroid.so: chibi-runtime's chibi-tts, read by LexiBit-Yomi or chibi-yomi (speech), and chibi-asr (recognition) for Android, through
//! the JNI of `io.github.kinneko.chibindroid.Native`. The Kotlin classes ChibiTts and ChibiAsr are the API; this is
//! their back end.
//!
//! An engine or recogniser is a handle (a Box turned into a pointer) that the Kotlin object owns and frees with its
//! close(); its calls are serialised there. A failed call throws `io.github.kinneko.chibindroid.ChibiException` and
//! returns 0 / null. Panics are caught at the boundary, so they fail the call instead of the app.
pub mod asr;
pub mod engine;
pub mod frontend;
pub mod lexibit;

use std::panic::{AssertUnwindSafe, catch_unwind};

use jni::JNIEnv;
use jni::objects::{JByteArray, JClass, JFloatArray, JObject, JString};
use jni::sys::{jfloat, jfloatArray, jint, jlong, jobjectArray, jstring};

use crate::asr::Asr;
use crate::engine::{Aligned, Engine, Reader};

const EXCEPTION: &str = "io/github/kinneko/chibindroid/ChibiException";

/// Runs `f`; on an error or a panic throws ChibiException with the reason and returns `default`.
fn guarded<'l, T>(env: &mut JNIEnv<'l>, default: T, f: impl FnOnce(&mut JNIEnv<'l>) -> Result<T, String>) -> T {
    let why = match catch_unwind(AssertUnwindSafe(|| f(env))) {
        Ok(Ok(v)) => return v,
        Ok(Err(e)) => e,
        Err(p) => {
            let m = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
            format!("panic: {}", m.unwrap_or_default())
        }
    };
    // A Java exception already pending (from a JNI call) is kept: it says more.
    if !env.exception_check().unwrap_or(false) {
        let _ = env.throw_new(EXCEPTION, why);
    }
    default
}

fn engine<'a>(handle: jlong) -> Result<&'a Engine, String> {
    if handle == 0 {
        return Err("the engine is closed".into());
    }
    Ok(unsafe { &*(handle as *const Engine) })
}

fn recogniser<'a>(handle: jlong) -> Result<&'a Asr, String> {
    if handle == 0 {
        return Err("the recogniser is closed".into());
    }
    Ok(unsafe { &*(handle as *const Asr) })
}

fn string(env: &mut JNIEnv, s: &JString) -> Result<String, String> {
    env.get_string(s).map(|s| s.into()).map_err(|e| e.to_string())
}

fn optional(env: &mut JNIEnv, s: &JString) -> Result<Option<String>, String> {
    if s.is_null() { Ok(None) } else { string(env, s).map(Some) }
}

fn bytes(env: &mut JNIEnv, a: &JByteArray) -> Result<Aligned, String> {
    let n = env.get_array_length(a).map_err(|e| e.to_string())? as usize;
    let mut v = vec![0i8; n];
    env.get_byte_array_region(a, 0, &mut v).map_err(|e| e.to_string())?;
    // i8 and u8 have the same layout.
    Ok(Aligned::copy(unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, n) }))
}

fn floats(env: &mut JNIEnv, v: &[f32]) -> Result<jfloatArray, String> {
    let a = env.new_float_array(v.len() as i32).map_err(|e| e.to_string())?;
    env.set_float_array_region(&a, 0, v).map_err(|e| e.to_string())?;
    Ok(a.into_raw())
}

fn strings(env: &mut JNIEnv, v: &[String]) -> Result<jobjectArray, String> {
    let a = env.new_object_array(v.len() as i32, "java/lang/String", JObject::null()).map_err(|e| e.to_string())?;
    for (i, s) in v.iter().enumerate() {
        let js = env.new_string(s).map_err(|e| e.to_string())?;
        env.set_object_array_element(&a, i as i32, js).map_err(|e| e.to_string())?;
    }
    Ok(a.into_raw())
}

fn new_string(env: &mut JNIEnv, s: &str) -> Result<jstring, String> {
    env.new_string(s).map(|s| s.into_raw()).map_err(|e| e.to_string())
}

fn handle<T>(v: T) -> jlong {
    Box::into_raw(Box::new(v)) as jlong
}

// ---- Speech ----

/// ttsOpen(voice, yomi: ByteArray, words: String?, threads): Long
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsOpen<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, voice: JByteArray<'l>, yomi: JByteArray<'l>, words: JString<'l>, threads: jint,
) -> jlong {
    guarded(&mut env, 0, |env| {
        let v = bytes(env, &voice)?;
        let y = bytes(env, &yomi)?;
        let w = optional(env, &words)?;
        Ok(handle(Engine::open(v, Reader::yomi(y, w.as_deref())?, threads.max(0) as usize)?))
    })
}

/// ttsOpenFiles(voicePath, yomiPath: String, wordsPath: String?, threads): Long — reads the files natively, so the
/// models never pass through the Java heap.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsOpenFiles<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, voice: JString<'l>, yomi: JString<'l>, words: JString<'l>, threads: jint,
) -> jlong {
    guarded(&mut env, 0, |env| {
        let v = Aligned::read(&string(env, &voice)?)?;
        let y = Aligned::read(&string(env, &yomi)?)?;
        let w = match optional(env, &words)? {
            Some(p) => Some(std::fs::read_to_string(&p).map_err(|e| format!("{p}: {e}"))?),
            None => None,
        };
        Ok(handle(Engine::open(v, Reader::yomi(y, w.as_deref())?, threads.max(0) as usize)?))
    })
}

/// ttsOpenLexiBit(voice, dictionary, model: ByteArray, threads): Long
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsOpenLexiBit<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, voice: JByteArray<'l>, dictionary: JByteArray<'l>, model: JByteArray<'l>, threads: jint,
) -> jlong {
    guarded(&mut env, 0, |env| {
        let v = bytes(env, &voice)?;
        let d = env.convert_byte_array(&dictionary).map_err(|e| e.to_string())?;
        let m = env.convert_byte_array(&model).map_err(|e| e.to_string())?;
        Ok(handle(Engine::open(v, Reader::lexibit(&d, &m)?, threads.max(0) as usize)?))
    })
}

/// ttsOpenLexiBitFiles(voicePath, dictionaryPath, modelPath: String, threads): Long
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsOpenLexiBitFiles<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, voice: JString<'l>, dictionary: JString<'l>, model: JString<'l>, threads: jint,
) -> jlong {
    guarded(&mut env, 0, |env| {
        let v = Aligned::read(&string(env, &voice)?)?;
        let mut read = |s: &JString| {
            let p = string(env, s)?;
            std::fs::read(&p).map_err(|e| format!("{p}: {e}"))
        };
        let (d, m) = (read(&dictionary)?, read(&model)?);
        Ok(handle(Engine::open(v, Reader::lexibit(&d, &m)?, threads.max(0) as usize)?))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsClose<'l>(_: JNIEnv<'l>, _: JClass<'l>, h: jlong) {
    if h != 0 {
        drop(unsafe { Box::from_raw(h as *mut Engine) });
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsSampleRate<'l>(mut env: JNIEnv<'l>, _: JClass<'l>, h: jlong) -> jint {
    guarded(&mut env, 0, |_| Ok(engine(h)?.sample_rate() as jint))
}

/// The voices' names, by the index the synthesis takes.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsVoices<'l>(mut env: JNIEnv<'l>, _: JClass<'l>, h: jlong) -> jobjectArray {
    guarded(&mut env, std::ptr::null_mut(), |env| {
        let names = engine(h)?.voices().to_vec();
        strings(env, &names)
    })
}

/// The text's sentences, as chibi-runtime's Speaker splits it: sentences(finished(text)).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_sentences<'l>(mut env: JNIEnv<'l>, _: JClass<'l>, text: JString<'l>) -> jobjectArray {
    guarded(&mut env, std::ptr::null_mut(), |env| {
        let t = string(env, &text)?;
        strings(env, &frontend::sentences(&frontend::finished(&t)))
    })
}

/// One sentence (NFKC) -> samples at the sample rate; empty if there is nothing to read.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsSynth<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, h: jlong, sentence: JString<'l>, voice: jint, speed: jfloat, semitones: jfloat,
) -> jfloatArray {
    guarded(&mut env, std::ptr::null_mut(), |env| {
        let e = engine(h)?;
        let s = string(env, &sentence)?;
        let audio = e.synthesize(&e.utterances(&s), voice.max(0) as usize, speed, semitones)?;
        floats(env, &audio)
    })
}

/// A reading in kana with accent marks (' / _) -> samples; `sentence` gives the final mark (。？！).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsSynthReading<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, h: jlong, reading: JString<'l>, sentence: JString<'l>, voice: jint, speed: jfloat,
    semitones: jfloat,
) -> jfloatArray {
    guarded(&mut env, std::ptr::null_mut(), |env| {
        let e = engine(h)?;
        let r = string(env, &reading)?;
        let s = string(env, &sentence)?;
        let audio = e.synthesize(&e.reading_utterances(&r, &s)?, voice.max(0) as usize, speed, semitones)?;
        floats(env, &audio)
    })
}

/// What the model reads of a sentence, an utterance a line ("<bos> k a H ..."), for diagnostics.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_ttsDescribe<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, h: jlong, sentence: JString<'l>,
) -> jstring {
    guarded(&mut env, std::ptr::null_mut(), |env| {
        let e = engine(h)?;
        let s = string(env, &sentence)?;
        let text = e.utterances(&s).iter().map(|u| u.text()).collect::<Vec<_>>().join("\n");
        new_string(env, &text)
    })
}

/// The size of chibindroid's thread pool (0 before the first open).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_threads<'l>(_: JNIEnv<'l>, _: JClass<'l>) -> jint {
    engine::threads() as jint
}

// ---- Recognition ----

/// asrOpen(model: ByteArray, threads): Long
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_asrOpen<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, model: JByteArray<'l>, threads: jint,
) -> jlong {
    guarded(&mut env, 0, |env| {
        let m = bytes(env, &model)?;
        Ok(handle(Asr::open(m, threads.max(0) as usize)?))
    })
}

/// asrOpenFile(path: String, threads): Long
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_asrOpenFile<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, path: JString<'l>, threads: jint,
) -> jlong {
    guarded(&mut env, 0, |env| {
        let m = Aligned::read(&string(env, &path)?)?;
        Ok(handle(Asr::open(m, threads.max(0) as usize)?))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_asrClose<'l>(_: JNIEnv<'l>, _: JClass<'l>, h: jlong) {
    if h != 0 {
        drop(unsafe { Box::from_raw(h as *mut Asr) });
    }
}

/// 16 kHz mono samples -> [text, kana, ctc, milliseconds].
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kinneko_chibindroid_Native_asrRecognize<'l>(
    mut env: JNIEnv<'l>, _: JClass<'l>, h: jlong, samples: JFloatArray<'l>,
) -> jobjectArray {
    guarded(&mut env, std::ptr::null_mut(), |env| {
        let asr = recogniser(h)?;
        let n = env.get_array_length(&samples).map_err(|e| e.to_string())? as usize;
        let mut x = vec![0f32; n];
        env.get_float_array_region(&samples, 0, &mut x).map_err(|e| e.to_string())?;
        let heard = asr.recognize(&x);
        strings(env, &[heard.text, heard.kana, heard.ctc, format!("{:.0}", heard.ms)])
    })
}
