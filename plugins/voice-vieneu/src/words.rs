//! Words -> sounds. sea-g2p says numbers, dates and signs in words and knows how Vietnamese and English
//! words sound, also when both stand in one sentence.
use anyhow::{Context, Result};
use sea_g2p_rs::{g2p::G2PEngine, lang::vi::Normalizer, punc::apply_punc_norm};
use std::path::Path;
use studio_domain::ports::Said;

/// So many letters are said in one go. The model learned nothing longer, and its voice drifts then.
const MOST: usize = 256;

pub struct Words {
    sounds: G2PEngine,
    plain: Normalizer,
}

const ENDS: [char; 8] = [',', '.', '!', '?', ';', ':', '\u{2026}', '"'];

impl Words {
    pub fn read(dictionary: &Path) -> Result<Self> {
        let file = dictionary.to_str().context("the folder of the voice has a strange name")?;
        Ok(Self { sounds: G2PEngine::new(file).with_context(|| file.to_string())?, plain: Normalizer::new("vi", Some(file)) })
    }

    /// A text with everything written out as it is said: "20 km" -> "hai mươi ki lô mét".
    pub fn said(&self, text: &str) -> String {
        self.plain.normalize(text, false).replace("<en>", "").replace("</en>", "")
    }

    /// Every word as it is said, and how it sounds: "giơ" and "dơ" are the same for somebody who listens.
    pub fn heard(&self, text: &str) -> Vec<Said> {
        let sound = |w: &str| {
            let d = &self.sounds.dict;
            let known = d.lookup_common(w).map(|p| p.0).or(d.lookup_merged(w)).map(|p| p.to_string());
            let foreign = known.as_ref().is_none_or(|p| p.contains("<en>")) && w.chars().any(char::is_alphabetic);
            (known.map_or_else(|| self.sounds.phonemize(w), |p| p.replace("<en>", "")), foreign)
        };
        self.said(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| { let (sound, foreign) = sound(w); Said { word: w.into(), sound, foreign } }).collect()
    }

    /// What is said for one word of the script, with the sign at its end.
    pub fn word(&self, word: &str) -> String {
        let bare = word.trim_end_matches(ENDS);
        let said = self.said(bare);
        let said = said.trim_end_matches(ENDS).trim();
        format!("{}{}", if said.is_empty() { bare } else { said }, &word[bare.len()..])
    }

    /// The sounds of some sentences that are said in one go.
    pub fn sounds(&self, sentences: &[String]) -> String {
        // each sentence alone: a sign in the middle of a quote ends nothing
        let text: Vec<String> = sentences.iter().map(|s| self.plain.normalize(s, false)).collect();
        self.sounds.phonemize(&apply_punc_norm(&text.join(" ")))
    }
}

/// Which words are said in one go: as many whole sentences as the model can say well. "said" is what is
/// said for every word. A longer sentence is cut where it has a comma.
pub fn goes(sentences: &[&[String]]) -> Vec<Vec<usize>> {
    let long = |w: &[String]| w.iter().map(|w| w.chars().count() + 1).sum::<usize>();
    // how many words every go has, sentence by sentence
    let mut out: Vec<Vec<usize>> = vec![];
    let mut room = 0;
    for s in sentences {
        let n = long(s);
        if n <= room {
            room -= n;
            if let Some(l) = out.last_mut() {
                l.push(s.len());
            }
            continue;
        }
        let mut rest: &[String] = s;
        while long(rest) > MOST {
            let mut most = rest.len();
            while most > 1 && long(&rest[..most]) > MOST {
                most -= 1;
            }
            // not a few words alone at the end of it
            let comma = rest[..most].iter().rposition(|w| w.ends_with(ENDS)).map(|i| i + 1).filter(|i| *i * 3 > most);
            let cut = comma.unwrap_or(most);
            out.push(vec![cut]);
            rest = &rest[cut..];
        }
        room = MOST.saturating_sub(long(rest));
        if !rest.is_empty() {
            out.push(vec![rest.len()]);
        }
    }
    out
}

/// How many syllables these sounds have. A Vietnamese word is one; an English word has one for every group
/// of vowels, and a mark of stress behind a vowel begins another one.
pub fn syllables(sounds: &str) -> usize {
    const VOWELS: &str = "aeiouy\u{e6}\u{250}\u{251}\u{252}\u{254}\u{259}\u{258}\u{25b}\u{25c}\u{264}\u{26f}\u{275}\u{f8}\u{153}\u{289}\u{28a}\u{28c}\u{26a}\u{268}\u{25a}\u{25d}\u{1d7b}\u{1d7f}";
    sounds
        .split_whitespace()
        .filter(|w| w.contains(char::is_alphabetic))
        .map(|w| {
            let (mut groups, mut inside, mut between) = (0, false, true);
            for c in w.chars() {
                if VOWELS.contains(c) {
                    groups += usize::from(!inside && between);
                    (inside, between) = (true, false);
                } else if matches!(c, '\u{2d0}' | '\u{2c8}' | '\u{2cc}') || c.is_ascii_digit() {
                    (inside, between) = (false, between || c != '\u{2d0}' && !c.is_ascii_digit() && groups > 0);
                } else {
                    (inside, between) = (false, true);
                }
            }
            groups.max(1)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syllables_are_counted_by_their_sounds() {
        // quá, bao; sakai, create, radio
        for (sounds, n) in [("kw\u{2c8}a\u{2d0}\u{25c}", 1), ("b\u{2c8}a\u{2d0}w ,", 1), ("s\u{2c8}\u{e6}ka\u{26a}", 2), ("k\u{279}i\u{2d0}\u{2c8}e\u{26a}t", 2), ("\u{279}\u{2c8}e\u{26a}d\u{26a}\u{2cc}o\u{28a}", 3), ("", 0)] {
            assert_eq!(syllables(sounds), n, "{sounds}");
        }
    }

    #[test]
    fn whole_sentences_are_said_in_one_go() {
        let words = |n: usize| -> Vec<String> { (0..n).map(|i| if i + 1 == n { "chào.".into() } else { "chào".into() }).collect() };
        let (a, b, c) = (words(20), words(20), words(20));
        assert_eq!(goes(&[&a, &b, &c]), [vec![20, 20], vec![20]]);
        // one that is too long is cut at its comma
        let mut long = words(80);
        long[39] = "chào,".into();
        assert_eq!(goes(&[&long, &a]), [vec![40], vec![40], vec![20]]);
        assert_eq!(goes(&[&words(60)]).iter().flatten().sum::<usize>(), 60);
        assert!(goes(&[]).is_empty());
    }
}
