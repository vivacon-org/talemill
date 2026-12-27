//! Text -> the numbers of its sounds, remembering which word each one came from.
use anyhow::{Context, Result, anyhow, bail};
use misaki_rs::{G2P, Language, MToken};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

/// The model reads no more than this at once.
const MOST: usize = 510;
/// A sound that belongs to no word: the silence before and after.
pub const NOBODY: usize = usize::MAX;

pub struct Sounds {
    pub ids: Vec<i64>,
    /// For every sound the token it belongs to.
    pub owner: Vec<usize>,
    /// The sign of every sound, a space for the silence.
    pub signs: Vec<char>,
    pub tokens: Vec<MToken>,
}

impl Sounds {
    /// Part of a word: no silence, no comma.
    pub fn letter(&self, i: usize) -> bool {
        self.signs.get(i).is_some_and(|c| c.is_alphabetic() || matches!(c, 'ˈ' | 'ˌ' | 'ː'))
    }

    /// Vowels can be held.
    pub fn vowel(&self, i: usize) -> bool {
        self.signs.get(i).is_some_and(|c| "AIOQWYaeiouæɑɐɒɔəɛɜɚɪʊʌᵊᵻː".contains(*c))
    }

    /// For every token the word of the text it belongs to, by counting characters.
    pub fn words(&self, text: &str) -> Vec<Option<usize>> {
        let input: Vec<usize> = text.split_whitespace().map(|w| w.chars().count()).collect();
        let (mut w, mut used) = (0usize, 0usize);
        self.tokens
            .iter()
            .map(|t| {
                while w < input.len() && used >= input[w] {
                    used -= input[w];
                    w += 1;
                }
                used += t.text.chars().filter(|c| !c.is_whitespace()).count();
                (w < input.len()).then_some(w)
            })
            .collect()
    }
}

pub struct Reader {
    us: Mutex<G2P>,
    gb: Mutex<G2P>,
    vocab: HashMap<char, i64>,
}

impl Reader {
    pub fn load(dir: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(dir.join("tokenizer.json")).with_context(|| format!("{}: run 'studio setup' to get the voice model", dir.display()))?;
        let v: serde_json::Value = serde_json::from_str(&raw)?;
        let vocab = v["model"]["vocab"].as_object().context("tokenizer.json has no vocabulary")?;
        let vocab = vocab.iter().filter_map(|(k, v)| Some((k.chars().next()?, v.as_i64()?))).collect();
        Ok(Self { us: Mutex::new(G2P::new(Language::EnglishUS)), gb: Mutex::new(G2P::new(Language::EnglishGB)), vocab })
    }

    /// British voices ("bm_", "bf_") get British sounds.
    pub fn read(&self, text: &str, voice: &str) -> Result<Sounds> {
        let g2p = if voice.starts_with('b') { &self.gb } else { &self.us };
        let (_, tokens) = g2p.lock().map_err(|e| anyhow!("{e}"))?.g2p(text).map_err(|x| anyhow!("{x:?}"))?;
        let (mut ids, mut owner, mut signs) = (vec![0i64], vec![NOBODY], vec![' ']);
        for (i, t) in tokens.iter().enumerate() {
            let ph = t.phonemes.clone().unwrap_or_default();
            for c in ph.chars().chain(t.whitespace.chars()) {
                if let Some(id) = self.vocab.get(&c) {
                    ids.push(*id);
                    owner.push(i);
                    signs.push(c);
                }
            }
        }
        ids.push(0);
        owner.push(NOBODY);
        signs.push(' ');
        if ids.len() > MOST {
            bail!("line too long for the voice: '{text}'");
        }
        Ok(Sounds { ids, owner, signs, tokens })
    }
}
