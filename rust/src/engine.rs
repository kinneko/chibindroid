//! chibi-tts reading with LexiBit-Yomi or chibi-yomi, sentence by sentence: Speaker of chibi-runtime's js/tts.mjs, natively.
//! An Engine is used by one thread at a time (the Kotlin class serialises its calls).

use chibi_tts::model::{Model as Voice, Options};
use chibi_yomi::layer1::{Layer1, layer1};
use chibi_yomi::model::Model as Yomi;
use chibi_yomi::words::Words;

use crate::frontend::{Frontend, ModelInput, shorter};

/// The model sometimes peaks above 1.0; the whole clip is then scaled down (tts.mjs limitPeak).
const PEAK: f32 = 0.99;

/// A model file's bytes at an address aligned to 16 (the models read their weights in place), freed when dropped.
pub struct Aligned {
    ptr: *mut u8,
    len: usize,
    layout: std::alloc::Layout,
}

// The bytes are never written after they are filled.
unsafe impl Send for Aligned {}
unsafe impl Sync for Aligned {}

impl Aligned {
    fn alloc(len: usize) -> Aligned {
        let layout = std::alloc::Layout::from_size_align(len.max(1), 16).expect("layout");
        let ptr = unsafe { std::alloc::alloc(layout) };
        if ptr.is_null() {
            std::alloc::handle_alloc_error(layout);
        }
        Aligned { ptr, len, layout }
    }

    /// A copy of `bytes`.
    pub fn copy(bytes: &[u8]) -> Aligned {
        let a = Aligned::alloc(bytes.len());
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), a.ptr, bytes.len()) };
        a
    }

    /// The whole file at `path`, read straight into place.
    pub fn read(path: &str) -> Result<Aligned, String> {
        use std::io::Read;
        let mut f = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
        let len = f.metadata().map_err(|e| format!("{path}: {e}"))?.len() as usize;
        let a = Aligned::alloc(len);
        let buf = unsafe { std::slice::from_raw_parts_mut(a.ptr, len) };
        f.read_exact(buf).map_err(|e| format!("{path}: {e}"))?;
        Ok(a)
    }

    /// The bytes, for a model that is dropped before this (a field declared after the model's, see Engine).
    pub(crate) unsafe fn bytes(&self) -> &'static [u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl Drop for Aligned {
    fn drop(&mut self) {
        unsafe { std::alloc::dealloc(self.ptr, self.layout) };
    }
}

static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();

/// chibindroid's own pool for the matrix products (chibi-runtime's linear_rows splits its work over the pool it runs in),
/// made by the first call with `threads` (0: one a core); later calls keep it. The app's global rayon pool, if it has
/// one, is left alone. On a THINKLET (8 cores at 1.8 GHz), 8 threads against 4: speech the same (RTF 0.25),
/// recognition 13 % faster (0.36 against 0.41).
pub fn pool(threads: usize) -> &'static rayon::ThreadPool {
    POOL.get_or_init(|| {
        let mut b = rayon::ThreadPoolBuilder::new().thread_name(|i| format!("chibi-{i}"));
        if threads > 0 {
            b = b.num_threads(threads);
        }
        b.build().expect("thread pool")
    })
}

/// The pool's size (after the first open).
pub fn threads() -> usize {
    POOL.get().map(|p| p.current_num_threads()).unwrap_or(0)
}

/// What gives a sentence its reading and accents.
pub enum Reader {
    /// chibi-yomi with its dictionary of English words; the file is dropped after the model that reads it.
    Yomi(Box<Yomi<'static>>, Words, #[allow(dead_code)] Aligned),
    LexiBit(Box<lexibit_runtime::Engine>),
}

impl Reader {
    /// chibi-yomi's GGUF and its English word dictionary (words.tsv; None keeps the built-in words).
    pub fn yomi(model: Aligned, words: Option<&str>) -> Result<Reader, String> {
        let file = chibi_core::gguf::read(unsafe { model.bytes() }).map_err(|e| format!("chibi-yomi: {e}"))?;
        let y = Yomi::new(&file).map_err(|e| format!("chibi-yomi: {e}"))?;
        let words = match words {
            Some(tsv) => Words::parse(tsv).map_err(|e| format!("words.tsv: {e}"))?,
            None => Words::default(),
        };
        Ok(Reader::Yomi(Box::new(y), words, model))
    }

    /// LexiBit-Yomi's dictionary.lyx and model (.lbq).
    pub fn lexibit(dictionary: &[u8], model: &[u8]) -> Result<Reader, String> {
        Ok(Reader::LexiBit(Box::new(lexibit_runtime::Engine::load(dictionary, model).map_err(|e| format!("LexiBit-Yomi: {e}"))?)))
    }

    /// Layer 1 of a sentence in NFKC (no symbols when there is nothing to read).
    pub fn read(&self, sentence: &str) -> Result<Layer1, String> {
        match self {
            Reader::LexiBit(e) => crate::lexibit::read(e, sentence),
            Reader::Yomi(y, words, _) => {
                let (text, spans) = words.find(sentence, &Words::default());
                y.read(&text, &spans).and_then(|out| layer1(&text, &out.tokens, &out.long))
            }
        }
    }
}

pub struct Engine {
    voice: Voice<'static>,
    reader: Reader,
    frontend: Frontend,
    // Last: dropped after the model that reads it.
    _file: Aligned,
}

impl Engine {
    /// The voice model (chibi-tts GGUF) and what reads for it. `threads` sizes chibindroid's pool if this is the first open of the
    /// process (see [pool]).
    pub fn open(voice: Aligned, reader: Reader, threads: usize) -> Result<Engine, String> {
        pool(threads);
        let vfile = chibi_core::gguf::read(unsafe { voice.bytes() }).map_err(|e| format!("chibi-tts: {e}"))?;
        let v = Voice::new(&vfile).map_err(|e| format!("chibi-tts: {e}"))?;
        let frontend = Frontend::new(&v.config.symbols);
        Ok(Engine { voice: v, reader, frontend, _file: voice })
    }

    /// What the reader gives for a sentence.
    pub fn layer1(&self, sentence: &str) -> Result<Layer1, String> {
        self.reader.read(sentence)
    }

    pub fn sample_rate(&self) -> u32 {
        self.voice.config.sample_rate as u32
    }

    pub fn voices(&self) -> &[String] {
        &self.voice.config.voices
    }

    /// A sentence's utterances (one, or more where it has more phonemes than the model takes), read by the
    /// reader. `sentence` is in NFKC. A sentence the reader refuses (too long) is tried again in pieces.
    pub fn utterances(&self, sentence: &str) -> Vec<ModelInput> {
        match self.reader.read(sentence.trim()) {
            Ok(l) if l.symbols.is_empty() => Vec::new(),
            Ok(l) => self.fit(sentence, self.frontend.from_layer1(&l.symbols, &l.pitch, self.voice.config.pitch_values), |s| self.utterances(s)),
            Err(_) => shorter(sentence).iter().flat_map(|part| self.utterances(part)).collect(),
        }
    }

    /// The utterances of a reading written in kana with accent marks (' / _), as chibi-runtime's layer1() takes it;
    /// `sentence` gives the final mark. For a wake pack's reading.
    pub fn reading_utterances(&self, reading: &str, sentence: &str) -> Result<Vec<ModelInput>, String> {
        // Hiragana reads as katakana (layer1.mjs does the same; the tables are katakana).
        let kana: String = reading.chars().map(|c| if ('\u{3041}'..='\u{3096}').contains(&c) { char::from_u32(c as u32 + 0x60).unwrap() } else { c }).collect();
        let l = layer1(sentence.trim(), &kana, &[])?;
        let input = self.frontend.from_layer1(&l.symbols, &l.pitch, self.voice.config.pitch_values);
        Ok(input.filter(|i| i.ids.len() <= self.limit()).into_iter().collect())
    }

    fn limit(&self) -> usize {
        self.voice.config.max_tokens - 12
    }

    fn fit(&self, sentence: &str, input: Option<ModelInput>, again: impl Fn(&str) -> Vec<ModelInput>) -> Vec<ModelInput> {
        match input {
            None => Vec::new(),
            Some(i) if i.ids.len() <= self.limit() => vec![i],
            Some(_) => shorter(sentence).iter().flat_map(|part| again(part)).collect(),
        }
    }

    /// The samples of utterances, one after another, scaled down where they peak above PEAK. `speed` 1 is the model's
    /// own pace (0.25 to 4); `semitones` raises (or, negative, lowers) the pitch, keeping the voice's timbre.
    pub fn synthesize(&self, utterances: &[ModelInput], voice: usize, speed: f32, semitones: f32) -> Result<Vec<f32>, String> {
        if voice >= self.voices().len() {
            return Err(format!("no voice {voice}"));
        }
        // The model's pitch_shift is added to log F0.
        let pitch_shift = semitones * std::f32::consts::LN_2 / 12.0;
        let options = Options { voice, speed, pitch_shift, pitch_range: 1.0, seed: 0 };
        let mut audio = Vec::new();
        for u in utterances {
            let ids: Vec<usize> = u.ids.iter().map(|&i| i as usize).collect();
            let stress: Vec<usize> = u.stress.iter().map(|&s| s as usize).collect();
            let voice = &self.voice;
            audio.extend(pool(0).install(|| voice.synthesize(&ids, &stress, &options, None, None, Ok::<_, String>))?.audio);
        }
        let loudest = audio.iter().fold(0f32, |m, v| m.max(v.abs()));
        if loudest > PEAK {
            let k = PEAK / loudest;
            audio.iter_mut().for_each(|v| *v *= k);
        }
        Ok(audio)
    }
}
