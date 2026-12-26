//! The voices that come with the model, and the style numbers of each.
use anyhow::{Context, Result, anyhow};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use studio_domain::ports::Choice;

/// Numbers in one style.
pub const STYLE: usize = 256;

const VOICES: [(&str, &str, &str); 11] = [
    ("am_michael", "Michael", "American man, calm storyteller"),
    ("am_puck", "Puck", "American man, young and playful"),
    ("am_fenrir", "Fenrir", "American man, strong and serious"),
    ("am_onyx", "Onyx", "American man, deep"),
    ("af_heart", "Heart", "American woman, warm and natural"),
    ("af_bella", "Bella", "American woman, lively"),
    ("af_sarah", "Sarah", "American woman, clear"),
    ("bm_george", "George", "British man, documentary"),
    ("bm_fable", "Fable", "British man, fairy tales"),
    ("bf_emma", "Emma", "British woman, friendly"),
    ("bf_isabella", "Isabella", "British woman, elegant"),
];

/// Reads a voice from the disk the first time it speaks.
pub struct Voices {
    dir: PathBuf,
    read: RwLock<HashMap<String, Arc<Vec<f32>>>>,
}

impl Voices {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.join("voices"), read: RwLock::default() }
    }

    pub fn list(&self) -> Vec<Choice> {
        let has = |v: &str| self.file(v).exists();
        VOICES.iter().filter(|v| has(v.0)).map(|v| Choice { id: v.0.into(), title: v.1.into(), about: v.2.into(), ..Default::default() }).collect()
    }

    /// The style of a voice for a text of this many sounds: a long sentence is spoken in another way.
    pub fn style(&self, voice: &str, sounds: usize) -> Result<Vec<f32>> {
        let all = self.numbers(voice)?;
        let row = sounds.min(all.len() / STYLE - 1) * STYLE;
        Ok(all[row..row + STYLE].to_vec())
    }

    fn file(&self, voice: &str) -> PathBuf {
        self.dir.join(format!("{voice}.bin"))
    }

    fn numbers(&self, voice: &str) -> Result<Arc<Vec<f32>>> {
        let broken = || anyhow!("the list of voices broke");
        if let Some(v) = self.read.read().map_err(|_| broken())?.get(voice) {
            return Ok(v.clone());
        }
        let f = self.file(voice);
        let b = std::fs::read(&f).with_context(|| format!("voice '{voice}' is not in {}", f.display()))?;
        let v: Arc<Vec<f32>> = Arc::new(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect());
        self.read.write().map_err(|_| broken())?.insert(voice.into(), v.clone());
        Ok(v)
    }
}
