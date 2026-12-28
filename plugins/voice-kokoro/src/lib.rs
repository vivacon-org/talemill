//! Plug: the Kokoro-82M voice (Apache-2.0) on ONNX Runtime, on this machine.
pub mod acting;
mod engine;
#[cfg(target_os = "macos")]
mod leftovers;
mod sounds;
mod timing;
mod voices;

use anyhow::Result;
use std::path::Path;
use studio_domain::acting::Manner;
use studio_domain::ports::{Choice, Speech, Voice};

pub struct Kokoro {
    reader: sounds::Reader,
    voices: voices::Voices,
    engine: engine::Engine,
}

impl Kokoro {
    pub fn load(dir: &Path, threads: usize) -> Result<Self> {
        #[cfg(target_os = "macos")]
        leftovers::remove(&std::env::temp_dir());
        Ok(Self { reader: sounds::Reader::load(dir)?, voices: voices::Voices::new(dir), engine: engine::Engine::new(&dir.join("model.onnx"), threads)? })
    }
}

impl Voice for Kokoro {
    fn name(&self) -> &str {
        "kokoro-82m"
    }

    fn rest(&self) {
        self.engine.rest();
    }

    fn voices(&self) -> Vec<Choice> {
        self.voices.list()
    }

    fn speak(&self, text: &str, voice: &str, speed: f32) -> Result<Speech> {
        self.act(text, voice, speed, &Manner::default())
    }

    fn act(&self, text: &str, voice: &str, speed: f32, how: &Manner) -> Result<Speech> {
        let sounds = self.reader.read(text, voice)?;
        let style = self.voices.style(voice, sounds.ids.len() - 2)?;
        if how.plain() {
            return Ok(timing::speech(text, &sounds, &self.engine.speak(&sounds, style, speed, |p| p)?));
        }
        let colour = acting::colour(&how.mood);
        let said = self.engine.speak(&sounds, style, speed * colour.speed, |p| acting::act(&p, &sounds, text, how))?;
        let mut speech = timing::speech(text, &sounds, &said);
        acting::tint(&mut speech.samples, speech.sample_rate as f32, &colour);
        Ok(speech)
    }
}
