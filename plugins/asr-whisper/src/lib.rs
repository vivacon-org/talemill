//! Plug: Whisper listens to speech and writes down what it hears. The same model knows English, Vietnamese
//! and about a hundred other languages.
use anyhow::{Context, Result, anyhow};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use studio_domain::ports::Listener;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub struct Whisper {
    model: PathBuf,
    /// So often a sentence may be said until it is clear.
    takes: u32,
    /// It stays for the next sentence, until nobody needs it for a while.
    loaded: Mutex<Option<WhisperContext>>,
}

impl Whisper {
    /// The model is only read when something has to be heard.
    pub fn new(model: &Path, takes: u32) -> Self {
        Self { model: model.into(), takes, loaded: Mutex::default() }
    }
    pub fn ready(&self) -> bool {
        self.model.exists()
    }
}

/// One channel with 16,000 samples a second.
fn low(wav: &Path) -> Result<Vec<f32>> {
    let mut r = hound::WavReader::open(wav).with_context(|| wav.display().to_string())?;
    let spec = r.spec();
    let s: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => r.samples::<i16>().map(|v| v.map(|v| v as f32 / 32768.0)).collect::<Result<_, _>>()?,
    };
    let ch = spec.channels.max(1) as usize;
    let mono: Vec<f32> = s.chunks_exact(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
    // the average of all samples that become one is enough for recognizing speech
    let step = spec.sample_rate as f32 / 16_000.0;
    let n = (mono.len() as f32 / step) as usize;
    Ok((0..n)
        .map(|i| {
            let (from, to) = ((i as f32 * step) as usize, (((i + 1) as f32 * step) as usize).min(mono.len()));
            let part = &mono[from..to.max(from + 1)];
            part.iter().sum::<f32>() / part.len() as f32
        })
        .collect())
}

impl Listener for Whisper {
    fn transcribe(&self, wav: &Path, language: &str) -> Result<String> {
        let mut sound = low(wav)?;
        // a very short sound confuses it
        sound.resize(sound.len().max(17_600), 0.0);
        whisper_rs::install_logging_hooks();
        let mut loaded = self.loaded.lock().unwrap_or_else(|e| e.into_inner());
        if loaded.is_none() {
            *loaded = Some(WhisperContext::new_with_params(&self.model, WhisperContextParameters::default()).map_err(|e| anyhow!("{e}"))?);
        }
        let mut st = loaded.as_ref().context("no model")?.create_state().map_err(|e| anyhow!("{e}"))?;
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        p.set_language(Some(if language.is_empty() { "en" } else { language }));
        p.set_n_threads(6);
        p.set_no_context(true);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_special(false);
        p.set_print_timestamps(false);
        st.full(p, &sound).map_err(|e| anyhow!("{e}"))?;
        Ok(st.as_iter().map(|s| s.to_string()).collect::<Vec<_>>().join(" "))
    }

    fn takes(&self) -> u32 {
        self.takes
    }

    fn rest(&self) {
        *self.loaded.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}
