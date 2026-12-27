//! Plug: the voices of Supertonic 3 on ONNX Runtime, on this machine. They speak the languages that
//! Kokoro cannot; the studio uses them for Vietnamese. The model reads letters, so it needs no
//! dictionary of sounds. It may earn money (Open RAIL-M); its licence wants the description of a
//! video to say that a computer speaks, and the studio writes that by itself.
mod engine;
mod letters;
mod numbers;
mod timing;

use anyhow::Result;
use std::path::Path;
use studio_domain::acting::Manner;
use studio_domain::ports::{Choice, Speech, Voice};

/// What the studio calls it, the file of the voice, its name, how its makers describe it, and the moods
/// of pictures for which it is the first choice.
const VOICES: [(&str, &str, &str, &str, &str); 10] = [
    ("vi_f2", "F2", "Linh", "Vietnamese woman, bright and playful", "funny exciting"),
    ("vi_f5", "F5", "Hoa", "Vietnamese woman, kind and gentle", "warm sad"),
    ("vi_f4", "F4", "Trang", "Vietnamese woman, confident", ""),
    ("vi_f1", "F1", "Mai", "Vietnamese woman, calm and a little lower", ""),
    ("vi_f3", "F3", "Hương", "Vietnamese woman, clear like the news", ""),
    ("vi_m1", "M1", "Nam", "Vietnamese man, lively", ""),
    ("vi_m5", "M5", "Sơn", "Vietnamese man, warm storyteller", ""),
    ("vi_m4", "M4", "Khoa", "Vietnamese man, soft and young", ""),
    ("vi_m2", "M2", "Hùng", "Vietnamese man, deep and serious", "mysterious scary"),
    ("vi_m3", "M3", "Quân", "Vietnamese man, sure of himself", ""),
];

/// The language of the voices, as it stands in their tags and in a script ("language: vi").
pub const LANGUAGE: &str = "vi";

/// Seconds of silence between two sentences of one text.
const PAUSE: f32 = 0.32;
/// So often a sentence is said if it came out with a hole.
const TRIES: u64 = 3;

pub struct Supertonic {
    engine: engine::Engine,
}

impl Supertonic {
    /// Nothing is read before somebody speaks.
    pub fn new(dir: &Path, threads: usize) -> Self {
        Self { engine: engine::Engine::new(dir, threads) }
    }
    /// All its files are there.
    pub fn ready(&self) -> bool {
        self.engine.ready()
    }
    pub fn knows(voice: &str) -> bool {
        VOICES.iter().any(|v| v.0 == voice)
    }
}

/// Feeling, as far as this model can show it: how fast somebody speaks.
fn pace(mood: &str) -> f32 {
    match mood {
        "excited" | "angry" | "panic" => 1.07,
        "joy" | "wow" | "playful" => 1.04,
        "sad" | "warm" | "calm" => 0.93,
        _ => 1.0,
    }
}

impl Voice for Supertonic {
    fn name(&self) -> &str {
        "supertonic-3"
    }

    fn rest(&self) {
        self.engine.rest();
    }

    fn voices(&self) -> Vec<Choice> {
        if !self.ready() {
            return vec![];
        }
        VOICES.iter().map(|v| Choice { id: v.0.into(), title: v.2.into(), about: v.3.into(), tags: std::iter::once(LANGUAGE).chain(v.4.split_whitespace()).map(String::from).collect(), ..Default::default() }).collect()
    }

    fn speak(&self, text: &str, voice: &str, speed: f32) -> Result<Speech> {
        self.act(text, voice, speed, &Manner::default())
    }

    fn act(&self, text: &str, voice: &str, speed: f32, how: &Manner) -> Result<Speech> {
        let file = VOICES.iter().find(|v| v.0 == voice).unwrap_or(&VOICES[0]).1;
        // every word with what is said for it: "2" is shown, "hai" is spoken
        let words: Vec<String> = text.split_whitespace().map(numbers::spoken).collect();
        let speed = speed * pace(&how.mood);
        // the model plans one sentence well and several badly
        let mut all: Option<Speech> = None;
        for sentence in timing::sentences(&words) {
            let mut best: Option<Speech> = None;
            for chance in 0..TRIES {
                let (samples, rate) = self.engine.speak(&sentence.join(" "), LANGUAGE, file, speed, chance)?;
                let s = timing::speech(samples, rate, sentence);
                let good = timing::whole(&s);
                if good || best.is_none() {
                    best = Some(s);
                }
                if good {
                    break;
                }
            }
            all = match (all, best) {
                (Some(a), Some(b)) => Some(timing::join(a, b, PAUSE / speed.max(0.5))),
                (a, b) => a.or(b),
            };
        }
        all.ok_or_else(|| anyhow::anyhow!("there is nothing to say"))
    }
}
