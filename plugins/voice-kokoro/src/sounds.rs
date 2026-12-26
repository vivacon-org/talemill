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
    pub tokens: Vec<MToken>,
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
        let (mut ids, mut owner) = (vec![0i64], vec![NOBODY]);
        for (i, t) in tokens.iter().enumerate() {
            let ph = t.phonemes.clone().unwrap_or_default();
            for c in ph.chars().chain(t.whitespace.chars()) {
                if let Some(id) = self.vocab.get(&c) {
                    ids.push(*id);
                    owner.push(i);
                }
            }
        }
        ids.push(0);
        owner.push(NOBODY);
        if ids.len() > MOST {
            bail!("line too long for the voice: '{text}'");
        }
        Ok(Sounds { ids, owner, tokens })
    }
}
