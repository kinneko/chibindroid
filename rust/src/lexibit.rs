//! LexiBit-Yomi (https://github.com/sizumita/lexibit-yomi) as the reader of chibi-tts, in place of chibi-yomi:
//! a port of `lexibitToLayer1` and what it uses from packages/chibi-runtime-lexibit/runtime/bridge.mjs v0.1.1
//! (Apache-2.0). Keep the two alike.
use chibi_yomi::layer1::{Layer1, layer1};
use lexibit_runtime::{Engine, Output};

const SMALL: &str = "ァィゥェォャュョヮ";
const PAUSES: &str = "\r\n、。！？!?,;:…—―「」『』（）()[]【】・→←";
const O_ROW: &str = " オ コ ゴ ソ ゾ ト ド ノ ホ ボ ポ モ ヨ ロ ヲ キョ ギョ ショ ジョ チョ ニョ ヒョ ビョ ピョ ミョ リョ フォ ウォ ヴォ ツォ クォ グォ テョ デョ フョ ";
const E_ROW: &str = " エ ケ ゲ セ ゼ テ デ ネ ヘ ベ ペ メ レ ヱ シェ ジェ チェ フェ ウェ ヴェ ツェ イェ クェ グェ キェ ギェ ニェ ヒェ ビェ ピェ ミェ リェ ";
/// Verbs whose final う is a sound of its own (思う), not a long vowel.
const VERBS_IN_OU: &str = "思う 問う 追う 沿う 襲う 覆う 装う 纏う 呪う 揃う 潤う 誘う 迷う 通う 漂う 憩う 集う 繕う 負う 請う 乞う 添う 酔う 雇う 背負う おもう まよう かよう さそう そろう のろう おそう よそう まとう うるおう ただよう つどう つくろう やとう せおう";
const VERB_STEMS: &str = "思問追沿襲覆装纏呪揃潤誘迷通漂憩集繕負請乞添酔雇";
/// Words where the sounds meet between two parts (子牛, 毛糸).
const NOT_LONG_OU: &str = "子牛 小牛 子馬 小馬 小売り 小売 小唄 小歌 小宇宙 小腕";
const NOT_LONG_EI: &str = "毛糸 手入れ 手痛い 手一杯 出入り口 出入口 寝息 寝入り 目一杯 絵入り 根入れ けいと ていれ ていたい ていっぱい でいりぐち でいり ねいき ねいり めいっぱい";

fn moras(kana: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for c in kana.chars() {
        let small = SMALL.contains(c);
        if small && open {
            out.last_mut().unwrap().push(c);
            open = false;
        } else {
            out.push(c.to_string());
            open = !small && !"ンッー".contains(c);
        }
    }
    out
}

fn in_row(row: &str, mora: &str) -> bool {
    !mora.is_empty() && row.contains(&format!(" {mora} "))
}

fn any(list: &str, test: impl Fn(&str) -> bool) -> bool {
    list.split(' ').any(test)
}

fn hiragana_only(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| ('\u{3041}'..='\u{3096}').contains(&c))
}

fn kana_or_ascii_only(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| ('\u{30a0}'..='\u{30ff}').contains(&c) || (' '..='~').contains(&c))
}

/// Whether each mora of the tokens is a long vowel written ウ or イ.
fn long_flags(out: &Output) -> Vec<bool> {
    let mut flags = Vec::new();
    let mut before: Option<(&str, usize, String)> = None;
    for t in &out.tokens {
        let surface = t.entry.surface.as_str();
        let m = moras(&t.entry.reading);
        if m.is_empty() {
            before = None;
            continue;
        }
        let foreign = kana_or_ascii_only(surface);
        let verb = any(VERBS_IN_OU, |v| surface.ends_with(v));
        let not_ou = any(NOT_LONG_OU, |w| surface.contains(w));
        let not_ei = any(NOT_LONG_EI, |w| surface.contains(w));
        for (i, cur) in m.iter().enumerate() {
            flags.push(if i == 0 {
                // でしょ|う, or a word in hiragana that was split
                before.as_ref().is_some_and(|(s, end, last)| {
                    let split = surface.starts_with('う') && hiragana_only(surface) && hiragana_only(s) && !["を", "の", "と", "も"].contains(s);
                    *end == t.start
                        && !out.phrases.iter().any(|p| p.end == *end)
                        && cur == "ウ"
                        && in_row(O_ROW, last)
                        && (surface == "う" || split)
                        && !s.chars().last().is_some_and(|c| VERB_STEMS.contains(c))
                })
            } else if foreign {
                false
            } else if cur == "ウ" && in_row(O_ROW, &m[i - 1]) {
                !(i + 1 == m.len() && verb) && !not_ou
            } else {
                cur == "イ" && in_row(E_ROW, &m[i - 1]) && !not_ei
            });
        }
        before = Some((surface, t.end, m.last().unwrap().clone()));
    }
    flags
}

fn plain(mora: &str) -> String {
    mora.chars()
        .map(|c| match c {
            'ヵ' => 'カ',
            'ヶ' => 'ガ',
            c => c,
        })
        .filter(|c| ('ァ'..='ヺ').contains(c) || *c == 'ー')
        .collect()
}

struct Phrase {
    end: usize,
    moras: Vec<String>,
    longs: Vec<bool>,
    accent: usize,
    after_pause: bool,
}

/// The kana with the marks that layer1() takes (トーキョーニ/イコー), empty when there is nothing to read.
pub fn marked(out: &Output) -> String {
    let chars: Vec<char> = out.text.chars().collect();
    let mut pause: Vec<bool> = chars.iter().map(|c| PAUSES.contains(*c)).collect();
    for t in out.tokens.iter().filter(|t| t.kind == "pause") {
        if t.entry.surface.contains(|c| PAUSES.contains(c)) {
            (t.start..t.end.min(pause.len())).for_each(|i| pause[i] = true);
        }
    }
    let flags = long_flags(out);
    let clean: Vec<Vec<String>> = out.phrases.iter().map(|p| p.moras.iter().map(|m| plain(m)).filter(|m| !m.is_empty()).collect()).collect();
    let known = flags.len() == clean.iter().map(Vec::len).sum::<usize>();
    let mut at = 0;
    let mut phrases: Vec<Phrase> = Vec::new();
    for (p, moras) in out.phrases.iter().zip(clean) {
        if moras.is_empty() {
            continue;
        }
        let longs: Vec<bool> = (at..at + moras.len()).map(|i| known && flags[i]).collect();
        at += moras.len();
        let after_pause = phrases.last().is_some_and(|b| (b.end..p.start).any(|i| pause.get(i) == Some(&true)));
        let mut accent = p.accent.min(moras.len());
        // A ー at the start belongs to the phrase before; layer1 takes none without a vowel before it.
        let lead = moras.iter().take_while(|m| *m == "ー").count();
        accent = accent.saturating_sub(lead);
        if let Some(b) = phrases.last_mut().filter(|b| !after_pause && b.moras.iter().any(|m| m != "ッ" && m != "ー")) {
            b.moras.extend_from_slice(&moras[..lead]);
            b.longs.extend_from_slice(&longs[..lead]);
        }
        let mut q = Phrase { end: p.end, moras: Vec::new(), longs: Vec::new(), accent, after_pause };
        let mut vowel = false;
        for (m, l) in moras.into_iter().zip(longs).skip(lead) {
            if m == "ー" && !vowel {
                if q.accent > q.moras.len() {
                    q.accent -= 1;
                }
                continue;
            }
            vowel |= m != "ッ" && m != "ー";
            q.moras.push(m);
            q.longs.push(l);
        }
        if !q.moras.is_empty() {
            q.accent = q.accent.min(q.moras.len());
            phrases.push(q);
        }
    }
    let mut s = String::new();
    for (i, p) in phrases.iter().enumerate() {
        if i > 0 {
            s.push(if p.after_pause { '_' } else { '/' });
        }
        let n = p.moras.len();
        // A fall after the last mora has nothing to fall onto before a pause.
        let last = phrases.get(i + 1).is_none_or(|q| q.after_pause);
        let accent = if p.accent == n && n > 1 && last { 0 } else { p.accent };
        for j in 0..n {
            s.push_str(if j > 0 && p.longs[j] && p.moras[j - 1] != "ッ" { "ー" } else { &p.moras[j] });
            if j + 1 == accent {
                s.push('\'');
            }
        }
    }
    s
}

/// Layer 1 of a sentence in NFKC; no symbols when there is nothing to read.
pub fn read(engine: &Engine, sentence: &str) -> Result<Layer1, String> {
    let m = marked(&engine.read(sentence)?);
    if m.is_empty() { Ok(Layer1 { symbols: Vec::new(), pitch: Vec::new() }) } else { layer1(sentence, &m, &[]) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lexibit_runtime::{Arc, Entry, Phrase};

    /// An output with a token (surface, reading) and an accent for each phrase of one token.
    fn output(text: &str, words: &[(&str, &str, usize)]) -> Output {
        let (mut tokens, mut phrases) = (Vec::new(), Vec::new());
        let mut at = 0;
        for &(surface, reading, accent) in words {
            let start = at + text.chars().skip(at).collect::<String>().split(surface).next().unwrap().chars().count();
            let end = start + surface.chars().count();
            at = end;
            let entry = Entry { surface: surface.into(), reading: reading.into(), accent, join: 0, cost: 0, context: 0 };
            tokens.push(Arc { start, end, entry, kind: "dict", score: 0. });
            phrases.push(Phrase { start, end, reading: reading.into(), moras: moras(reading), accent, pitch: Vec::new() });
        }
        Output { text: text.into(), reading: String::new(), accents: Vec::new(), boundaries: Vec::new(), pitch: Vec::new(), unknowns: Vec::new(), phrases, tokens }
    }

    #[test]
    fn splits_moras() {
        assert_eq!(moras("キョウッテンョ"), ["キョ", "ウ", "ッ", "テ", "ン", "ョ"]);
    }

    #[test]
    fn marks_long_vowels_accents_and_pauses() {
        assert_eq!(marked(&output("東京に行こう", &[("東京に", "トウキョウニ", 0), ("行こう", "イコウ", 2)])), "トーキョーニ/イコ'ー");
        assert_eq!(marked(&output("先生、雨", &[("先生", "センセイ", 3), ("雨", "アメ", 1)])), "センセ'ー_ア'メ");
        // a fall at the very end is dropped before a pause, and kept before another phrase
        assert_eq!(marked(&output("橋、橋橋", &[("橋", "ハシ", 2), ("橋", "ハシ", 2), ("橋", "ハシ", 2)])), "ハシ_ハシ'/ハシ");
    }

    #[test]
    fn keeps_vowels_that_are_not_long() {
        assert_eq!(marked(&output("思う", &[("思う", "オモウ", 2)])), "オモ'ウ");
        assert_eq!(marked(&output("毛糸", &[("毛糸", "ケイト", 0)])), "ケイト");
        assert_eq!(marked(&output("ソウル", &[("ソウル", "ソウル", 1)])), "ソ'ウル");
    }

    #[test]
    fn drops_what_has_no_vowel() {
        assert_eq!(marked(&output("ー", &[("ー", "ー", 0)])), "");
        assert_eq!(marked(&output("ーえ", &[("ーえ", "ーエ", 2)])), "エ'");
        assert_eq!(marked(&output("。", &[])), "");
    }
}
