//! Checks of chibindroid's Rust side on a host or on the device (as a plain executable). Text comes from stdin, already in NFKC.
//! <reader> is two files: LexiBit-Yomi's <dictionary.lyx> <model.lbq>, or chibi-yomi's <yomi.gguf> <words.tsv>.
//! CHIBI_THREADS sets the threads of the matrix products (default: one a core); CHIBI_SPEED (default 1) and
//! CHIBI_PITCH (semitones, default 0) the voice's pace and pitch.
//!
//!   chibi-cli describe <voice.gguf> <reader>          a line in -> its sentences and what the model reads
//!   chibi-cli speak <voice.gguf> <reader> <voice> <out.wav>   all of stdin -> one 16-bit WAV, with timings
//!   chibi-cli bench <voice.gguf> <reader> <voice>     a line a sentence -> time and real-time factor
//!   chibi-cli asr <asr.gguf> <file.wav>...      16-bit mono WAVs (any rate, resampled to 16 kHz) -> text and time
use std::io::{BufRead, Read, Write};
use std::time::Instant;

use chibindroid::asr::Asr;
use chibindroid::engine::{Aligned, Engine, Reader};
use chibindroid::frontend::{finished, sentences};

fn open(args: &[String]) -> Engine {
    let read = |p: &str| Aligned::read(p).unwrap_or_else(|e| panic!("{e}"));
    let t = Instant::now();
    let threads = std::env::var("CHIBI_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let file = |p: &str| std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let reader = if args[1].ends_with(".lyx") {
        Reader::lexibit(&file(&args[1]), &file(&args[2]))
    } else {
        Reader::yomi(read(&args[1]), Some(&String::from_utf8(file(&args[2])).expect("words.tsv")))
    };
    let e = Engine::open(read(&args[0]), reader.expect("reader"), threads).expect("open");
    eprintln!("opened in {} ms; voices {:?}; {} Hz", t.elapsed().as_millis(), e.voices(), e.sample_rate());
    e
}

fn style() -> (f32, f32) {
    let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    (env("CHIBI_SPEED", 1.0), env("CHIBI_PITCH", 0.0))
}

fn voice_index(e: &Engine, name: &str) -> usize {
    e.voices().iter().position(|v| v == name).unwrap_or_else(|| name.parse().expect("voice name or index"))
}

/// A 16-bit mono WAV file as 16 kHz samples (linear interpolation from its own rate).
fn read_wav(path: &str) -> Vec<f32> {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert!(&b[0..4] == b"RIFF" && &b[8..12] == b"WAVE", "{path}: not a WAV file");
    let (mut at, mut rate, mut data) = (12, 16000u32, &b[0..0]);
    while at + 8 <= b.len() {
        let size = u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap()) as usize;
        match &b[at..at + 4] {
            b"fmt " => {
                assert_eq!(u16::from_le_bytes([b[at + 10], b[at + 11]]), 1, "{path}: mono only");
                rate = u32::from_le_bytes(b[at + 12..at + 16].try_into().unwrap());
            }
            b"data" => data = &b[at + 8..(at + 8 + size).min(b.len())],
            _ => {}
        }
        at += 8 + size + (size & 1);
    }
    let x: Vec<f32> = data.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
    if rate == 16000 || x.is_empty() {
        return x;
    }
    let ratio = rate as f64 / 16000.0;
    (0..(x.len() as f64 / ratio) as usize).map(|i| {
        let p = i as f64 * ratio;
        let j = p as usize;
        let f = (p - j as f64) as f32;
        let (a, b) = (x[j.min(x.len() - 1)], x[(j + 1).min(x.len() - 1)]);
        a + (b - a) * f
    }).collect()
}

fn write_wav(path: &str, audio: &[f32], rate: u32) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).expect("wav"));
    let n = audio.len() as u32 * 2;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + n).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&rate.to_le_bytes()).unwrap();
    f.write_all(&(rate * 2).to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&n.to_le_bytes()).unwrap();
    for v in audio {
        f.write_all(&((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).unwrap();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("describe") if args.len() == 4 => {
            let e = open(&args[1..]);
            for line in std::io::stdin().lock().lines() {
                let line = line.unwrap();
                for s in sentences(&finished(&line)) {
                    println!("S\t{s}");
                    for u in e.utterances(&s) {
                        println!("U\t{}", u.text());
                    }
                }
                println!("E");
            }
        }
        Some("speak") if args.len() == 6 => {
            let e = open(&args[1..]);
            let v = voice_index(&e, &args[4]);
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text).unwrap();
            let mut all = Vec::new();
            for s in sentences(&finished(&text)) {
                let t = Instant::now();
                let (speed, pitch) = style();
                let audio = e.synthesize(&e.utterances(&s), v, speed, pitch).expect("synthesize");
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                let secs = audio.len() as f64 / e.sample_rate() as f64;
                eprintln!("{ms:.0} ms for {secs:.2} s (RTF {:.3}): {s}", ms / 1000.0 / secs.max(1e-9));
                all.extend(audio);
            }
            write_wav(&args[5], &all, e.sample_rate());
        }
        Some("bench") if args.len() == 5 => {
            let e = open(&args[1..]);
            let v = voice_index(&e, &args[4]);
            let (mut total_ms, mut total_s) = (0.0, 0.0);
            for line in std::io::stdin().lock().lines() {
                let s = line.unwrap();
                if s.trim().is_empty() {
                    continue;
                }
                let t = Instant::now();
                let u = e.utterances(&s);
                let read_ms = t.elapsed().as_secs_f64() * 1000.0;
                let (speed, pitch) = style();
                let audio = e.synthesize(&u, v, speed, pitch).expect("synthesize");
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                let secs = audio.len() as f64 / e.sample_rate() as f64;
                total_ms += ms;
                total_s += secs;
                println!("{ms:.0}\t{read_ms:.0}\t{secs:.2}\t{:.3}\t{s}", ms / 1000.0 / secs.max(1e-9));
            }
            println!("TOTAL\t{total_ms:.0} ms\t{total_s:.2} s\tRTF {:.3}", total_ms / 1000.0 / total_s.max(1e-9));
        }
        Some("asr") if args.len() >= 3 => {
            let threads = std::env::var("CHIBI_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            let t = Instant::now();
            let asr = Asr::open(Aligned::read(&args[1]).expect("asr model"), threads).expect("open");
            eprintln!("opened in {} ms", t.elapsed().as_millis());
            let (mut total_ms, mut total_s) = (0.0, 0.0);
            for path in &args[2..] {
                let x = read_wav(path);
                let secs = x.len() as f64 / 16000.0;
                let heard = asr.recognize(&x);
                total_ms += heard.ms;
                total_s += secs;
                println!("{:.0}\t{secs:.2}\t{:.3}\t{}\t{}\t{path}", heard.ms, heard.ms / 1000.0 / secs.max(1e-9), heard.text, heard.kana);
            }
            println!("TOTAL\t{total_ms:.0} ms\t{total_s:.2} s\tRTF {:.3}", total_ms / 1000.0 / total_s.max(1e-9));
        }
        _ => {
            eprintln!("usage: chibi-cli describe|speak|bench <voice.gguf> <reader> [voice] [out.wav] | asr <asr.gguf> <wav>...");
            std::process::exit(2);
        }
    }
}
