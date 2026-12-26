//! Plug: Whisper listens to the finished sound and writes down what it hears.
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};
use studio_domain::ports::Listener;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub struct Whisper {
    model: PathBuf,
}

impl Whisper {
    /// The model is only read when something has to be heard.
    pub fn new(model: &Path) -> Self {
        Self { model: model.into() }
    }
    pub fn ready(&self) -> bool {
        self.model.exists()
    }
}

impl Listener for Whisper {
    fn transcribe(&self, wav: &Path) -> Result<String> {
        let mut r = hound::WavReader::open(wav)?;
        let spec = r.spec();
        let ch = spec.channels as usize;
        let s: Vec<f32> = r.samples::<i16>().map(|v| v.map(|v| v as f32 / 32768.0)).collect::<Result<_, _>>()?;
        let mono: Vec<f32> = s.chunks_exact(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
        // 48 -> 16 kHz: average of three is enough for speech recognition
        let k = (spec.sample_rate / 16_000).max(1) as usize;
        let low: Vec<f32> = mono.chunks_exact(k).map(|c| c.iter().sum::<f32>() / k as f32).collect();
        whisper_rs::install_logging_hooks();
        let ctx = WhisperContext::new_with_params(&self.model, WhisperContextParameters::default()).map_err(|e| anyhow!("{e}"))?;
        let mut st = ctx.create_state().map_err(|e| anyhow!("{e}"))?;
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        p.set_language(Some("en"));
        p.set_n_threads(6);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_special(false);
        p.set_print_timestamps(false);
        st.full(p, &low).map_err(|e| anyhow!("{e}"))?;
        Ok(st.as_iter().map(|s| s.to_string()).collect::<Vec<_>>().join(" "))
    }
}
