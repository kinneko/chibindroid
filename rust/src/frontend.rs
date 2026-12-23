//! What chibi-runtime's js/frontend.js does for a Speaker, in Rust: layer 1 of layout ja-l1-1 -> what the model reads
//! (reader.fromLayer1: unknown symbols, rule devoice-v2, the pitch values), and the text into sentences (sentences,
//! finished, shorter). A line-for-line port of chibi-runtime v0.4.0; keep the two alike.

use std::collections::{HashMap, HashSet};

pub const PAD: &str = "<pad>";
pub const BOS: &str = "<bos>";
pub const EOS: &str = "<eos>";
pub const SP: &str = "<sp>";
pub const UNK: &str = "<unk>";
const PUNCTUATION: [&str; 3] = ["_", "?", "!"];

const HIGH: u8 = 2;
const FALL: u8 = 3;
const MORA_END: [&str; 12] = ["a", "i", "u", "e", "o", "A", "I", "U", "E", "O", "N", "cl"];
const VOICELESS_ONSETS: [&str; 15] = ["k", "s", "t", "h", "p", "f", "sh", "ch", "ts", "ky", "hy", "py", "fy", "ty", "kw"];
const FRICATIVES: [&str; 6] = ["s", "sh", "h", "f", "hy", "fy"];
const FINAL: [&str; 4] = ["_", "?", "!", EOS];

fn mora_end(s: &str) -> bool {
    MORA_END.contains(&s)
}

fn pause(s: &str) -> bool {
    s == SP || s == EOS || PUNCTUATION.contains(&s)
}

/// What the model reads of an utterance.
pub struct ModelInput {
    pub symbols: Vec<String>,
    pub ids: Vec<u32>,
    pub stress: Vec<u32>,
    /// Symbols of the layer that the model does not have (read as <unk>).
    pub unknown: Vec<String>,
}

impl ModelInput {
    /// The symbols with their pitch marks, as Speaker.utterances writes them ("<bos> k a H ...").
    pub fn text(&self) -> String {
        const PITCH: [&str; 4] = ["", "L", "H", "F"];
        self.symbols.iter().zip(&self.stress).map(|(s, p)| format!("{s}{}", PITCH[*p as usize])).collect::<Vec<_>>().join(" ")
    }
}

/// reader(symbols) of frontend.js, for layer 1 only.
pub struct Frontend {
    id: HashMap<String, u32>,
    phones: HashSet<String>,
}

impl Frontend {
    /// `symbols`: the model's inventory in id order.
    pub fn new(symbols: &[String]) -> Self {
        let specials: HashSet<&str> = [PAD, BOS, EOS, SP, UNK, "_", "?", "!"].into_iter().collect();
        let id = symbols.iter().enumerate().map(|(i, s)| (s.clone(), i as u32)).collect();
        let phones = symbols.iter().filter(|s| !specials.contains(s.as_str())).cloned().collect();
        Frontend { id, phones }
    }

    fn is_phone(&self, s: &str) -> bool {
        self.phones.contains(s)
    }

    /// read.fromLayer1: layer 1 (symbols, pitch 0..3) -> what a model with `pitch_levels` pitch values reads, or None
    /// when there is nothing to pronounce.
    pub fn from_layer1(&self, layer: &[String], pitch: &[u8], pitch_levels: usize) -> Option<ModelInput> {
        let mut unknown = Vec::new();
        let named: Vec<String> = layer
            .iter()
            .map(|s| {
                if self.id.contains_key(s) {
                    s.clone()
                } else {
                    unknown.push(s.clone());
                    UNK.to_string()
                }
            })
            .collect();
        if !named.iter().any(|s| self.is_phone(s) || s == UNK) {
            return None;
        }
        Some(self.model_input(named, pitch, pitch_levels, unknown))
    }

    /// modelInput: devoiced by rule, a fall read as high by a model with three pitch values.
    fn model_input(&self, layer: Vec<String>, pitch: &[u8], pitch_levels: usize, unknown: Vec<String>) -> ModelInput {
        let stress: Vec<u32> = if pitch_levels == 4 {
            pitch.iter().map(|&s| s as u32).collect()
        } else {
            pitch.iter().map(|&s| if s == FALL { HIGH as u32 } else { s as u32 }).collect()
        };
        let symbols = self.devoice(&layer, pitch);
        let ids = symbols.iter().map(|s| self.id[s.as_str()]).collect();
        ModelInput { symbols, ids, stress, unknown }
    }

    /// Rule devoice-v2 (chibi_tts.text.devoice).
    fn devoice(&self, symbols: &[String], stress: &[u8]) -> Vec<String> {
        struct Mora {
            onset: Vec<String>,
            end: usize,
            pitch: u8,
            after: String,
        }
        let mut morae: Vec<Mora> = Vec::new();
        let mut onset: Vec<String> = Vec::new();
        for (i, s) in symbols.iter().enumerate() {
            if pause(s) {
                if let Some(last) = morae.last_mut() {
                    if last.after.is_empty() || last.after == SP {
                        last.after = s.clone();
                    }
                }
                continue;
            }
            if mora_end(s) {
                morae.push(Mora { onset: std::mem::take(&mut onset), end: i, pitch: stress[i], after: String::new() });
            } else if self.is_phone(s) {
                onset.push(s.clone());
            }
        }
        let mut out = symbols.to_vec();
        let mut done = vec![false; morae.len()];
        let voiceless = |s: Option<&String>| s.is_some_and(|s| VOICELESS_ONSETS.contains(&s.as_str()));
        let candidate = |out: &[String], m: &Mora| (out[m.end] == "i" || out[m.end] == "u") && voiceless(m.onset.last());
        let can_go = |out: &[String], k: usize| {
            let m = &morae[k];
            if FINAL.contains(&m.after.as_str()) || k + 1 == morae.len() {
                return m.onset.last().is_some_and(|s| s == "s") && out[m.end] == "u";
            }
            let next = &morae[k + 1];
            m.pitch != FALL && symbols[next.end] != "cl" && voiceless(next.onset.first())
        };
        let mut k = 0;
        while k < morae.len() {
            if !candidate(&out, &morae[k]) || (k > 0 && done[k - 1]) || !can_go(&out, k) {
                k += 1;
                continue;
            }
            if k + 1 < morae.len() {
                let next = &morae[k + 1];
                if !FINAL.contains(&morae[k].after.as_str())
                    && next.onset.first().is_some_and(|s| FRICATIVES.contains(&s.as_str()))
                    && candidate(&out, next)
                    && can_go(&out, k + 1)
                {
                    done[k + 1] = true;
                    k += 2;
                    continue;
                }
            }
            done[k] = true;
            k += 1;
        }
        for (j, m) in morae.iter().enumerate() {
            if done[j] {
                out[m.end] = out[m.end].to_uppercase();
            }
        }
        out
    }
}

const ENDS: &str = "。．！？!?…";
const OPENING: &str = "「『（(【〈《“‘";
const CLOSING: &str = "」』）)】〉》\"'”’";

fn space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

/// [\p{L}\p{N}] of the JavaScript.
fn word_char(c: char) -> bool {
    c.is_alphanumeric()
}

/// A full-width ． between two digits (１．５) is a decimal point, not the end of a sentence.
fn decimal_point(chars: &[char], i: usize) -> bool {
    chars[i] == '．' && i > 0 && i + 1 < chars.len() && chars[i - 1].is_numeric() && chars[i + 1].is_numeric()
}

/// Sentences end after 。！？ (or ． ! ? …) outside brackets, together with the closing brackets and marks right after
/// them; line breaks end one too.
pub fn sentences(text: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for line in text.split(['\r', '\n']).filter(|l| !l.is_empty()) {
        // line.replace(/[\s﻿]+/g, " ").trim()
        let mut collapsed = String::new();
        let mut in_space = false;
        for c in line.chars() {
            if space(c) {
                if !in_space {
                    collapsed.push(' ');
                }
                in_space = true;
            } else {
                collapsed.push(c);
                in_space = false;
            }
        }
        let chars: Vec<char> = collapsed.trim_matches(space).chars().collect();
        let mut current = String::new();
        let mut depth = 0usize;
        let mut ended = false;
        for (i, &c) in chars.iter().enumerate() {
            if ended && (CLOSING.contains(c) || ENDS.contains(c)) {
                parts.last_mut().unwrap().push(c);
                continue;
            }
            ended = false;
            current.push(c);
            if OPENING.contains(c) {
                depth += 1;
            } else if CLOSING.contains(c) && depth > 0 {
                depth -= 1;
            } else if ENDS.contains(c) && depth == 0 && !decimal_point(&chars, i) {
                parts.push(std::mem::take(&mut current));
                ended = true;
            }
        }
        if !current.trim_matches(space).is_empty() {
            parts.push(current);
        }
    }
    let mut merged: Vec<String> = Vec::new();
    for part in parts {
        if !merged.is_empty() && !part.chars().any(word_char) {
            merged.last_mut().unwrap().push_str(&part);
        } else {
            merged.push(part);
        }
    }
    merged.into_iter().filter(|p| p.chars().any(word_char)).map(|p| p.trim_matches(space).to_string()).collect()
}

/// 。 is added when the text ends without a final mark.
pub fn finished(text: &str) -> String {
    let body = text.trim_end_matches(space);
    if body.is_empty() {
        return text.to_string();
    }
    let chars: Vec<char> = body.chars().collect();
    let mut end = chars.len();
    while end > 0 && CLOSING.contains(chars[end - 1]) {
        end -= 1;
    }
    if end > 0 && "。．！？!?…、，,".contains(chars[end - 1]) {
        text.to_string()
    } else {
        format!("{body}。")
    }
}

/// Smaller pieces: after 、 and the like, else two halves by characters.
pub fn shorter(text: &str) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        current.push(c);
        if "、，,；;：:".contains(c) {
            pieces.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    if pieces.len() > 1 {
        return pieces;
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 {
        return Vec::new();
    }
    let half = chars.len().div_ceil(2);
    vec![chars[..half].iter().collect(), chars[half..].iter().collect()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_sentences() {
        assert_eq!(sentences("今日は。明日は？「行こう！」と言った。"), vec!["今日は。", "明日は？", "「行こう！」と言った。"]);
        assert_eq!(sentences("行こう！」ね"), vec!["行こう！」", "ね"]);
        assert_eq!(sentences("１．５倍です。"), vec!["１．５倍です。"]);
        assert_eq!(sentences("a\n\nb"), vec!["a", "b"]);
        assert_eq!(sentences("はい。……"), vec!["はい。……"]);
    }

    #[test]
    fn finishes() {
        assert_eq!(finished("はい"), "はい。");
        assert_eq!(finished("はい。"), "はい。");
        assert_eq!(finished("「はい」"), "「はい」。");
        assert_eq!(finished("「はい！」"), "「はい！」");
        assert_eq!(finished("  "), "  ");
    }

    #[test]
    fn shortens() {
        assert_eq!(shorter("あ、い、う"), vec!["あ、", "い、", "う"]);
        assert_eq!(shorter("あいう"), vec!["あい", "う"]);
        assert!(shorter("あ").is_empty());
    }
}
