//! chibi-asr: one utterance of 16 kHz audio -> text, as chibi-runtime's Recognizer.recognize does (the model adds its
//! own silence on both sides, decodes with its beam search and rescores the candidates).
use std::time::Instant;

use chibi_asr::model::Model;

use crate::engine::{Aligned, pool};

pub struct Asr {
    model: Model<'static>,
    // Last: dropped after the model that reads it.
    _file: Aligned,
}

/// What was recognised, and how long it took.
pub struct Heard {
    /// The text chosen (chibi-runtime's `sel`).
    pub text: String,
    /// The reading in katakana, and the CTC head's own text, for the logs.
    pub kana: String,
    pub ctc: String,
    pub ms: f64,
}

impl Asr {
    /// The chibi-asr GGUF file. `threads` as Engine::open.
    pub fn open(model: Aligned, threads: usize) -> Result<Asr, String> {
        pool(threads);
        let file = chibi_core::gguf::read(unsafe { model.bytes() }).map_err(|e| format!("chibi-asr: {e}"))?;
        let m = Model::new(&file).map_err(|e| format!("chibi-asr: {e}"))?;
        Ok(Asr { model: m, _file: model })
    }

    /// 16 kHz mono samples in -1..1.
    pub fn recognize(&self, samples: &[f32]) -> Heard {
        let t = Instant::now();
        let now = || t.elapsed().as_secs_f64() * 1000.0;
        let model = &self.model;
        let out = pool(0).install(|| model.recognize(samples, &now));
        Heard { text: out.sel, kana: out.kana, ctc: out.ctc, ms: t.elapsed().as_secs_f64() * 1000.0 }
    }
}
