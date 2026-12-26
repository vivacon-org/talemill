//! Plug: the Kokoro-82M voice (Apache-2.0) on ONNX Runtime, on this machine.
mod engine;
mod leftovers;
mod sounds;
mod timing;
mod voices;

use anyhow::Result;
use std::path::Path;
use studio_domain::ports::{Choice, Speech, Voice};

pub struct Kokoro {
    reader: sounds::Reader,
    voices: voices::Voices,
    engine: engine::Engine,
}

impl Kokoro {
    pub fn load(dir: &Path, threads: usize) -> Result<Self> {
        leftovers::remove(&std::env::temp_dir());
        Ok(Self { reader: sounds::Reader::load(dir)?, voices: voices::Voices::new(dir), engine: engine::Engine::load(&dir.join("model.onnx"), threads)? })
    }
}

impl Voice for Kokoro {
    fn name(&self) -> &str {
        "kokoro-82m"
    }

    fn voices(&self) -> Vec<Choice> {
        self.voices.list()
    }

    fn speak(&self, text: &str, voice: &str, speed: f32) -> Result<Speech> {
        let sounds = self.reader.read(text, voice)?;
        let style = self.voices.style(voice, sounds.ids.len() - 2)?;
        let said = self.engine.speak(&sounds, style, speed)?;
        Ok(timing::speech(text, &sounds, &said))
    }
}
