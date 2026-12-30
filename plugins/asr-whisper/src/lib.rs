//! Plug: Whisper listens to speech and writes down what it hears. The same model knows English, Vietnamese
//! and about a hundred other languages.
use anyhow::{Context, Result, anyhow};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use studio_domain::ports::Listener;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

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

/// Samples of the longest sound that it hears in one go: it has ears for 30 seconds.
const LONG: usize = 27 * 16_000;

/// Cuts a long sound where it is quiet, so that no word is in two pieces.
fn pieces(s: &[f32]) -> Vec<&[f32]> {
    const STEP: usize = 4_000;
    let (mut out, mut rest) = (vec![], s);
    while rest.len() > LONG {
        let loud = |at: usize| rest[at..at + STEP].iter().map(|v| v * v).sum::<f32>();
        let at = (LONG * 2 / 3..LONG - STEP).step_by(STEP / 4).min_by(|a, b| loud(*a).total_cmp(&loud(*b))).unwrap_or(LONG - STEP) + STEP / 2;
        out.push(&rest[..at]);
        rest = &rest[at..];
    }
    out.push(rest);
    out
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
        // with music in it, it dreams in other languages than English: it hears "subscribe to the channel" and
        // nothing else for a minute. Then it begins anew with every piece.
        if !language.is_empty() && sound.len() > LONG {
            let mut all = vec![];
            for part in pieces(&sound) {
                let mut part = part.to_vec();
                part.resize(part.len().max(17_600), 0.0);
                all.push(hear(&mut st, &part, language)?);
            }
            return Ok(all.join(" "));
        }
        hear(&mut st, &sound, language)
    }

    fn takes(&self) -> u32 {
        self.takes
    }

    fn rest(&self) {
        *self.loaded.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

fn hear(st: &mut WhisperState, sound: &[f32], language: &str) -> Result<String> {
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some(if language.is_empty() { "en" } else { language }));
    p.set_n_threads(6);
    p.set_no_context(true);
    // it hears a long film in pieces: with its own last words before the next piece it repeats one
    // sentence for minutes, once it has begun with that
    p.set_n_max_text_ctx(0);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    st.full(p, sound).map_err(|e| anyhow!("{e}"))?;
    Ok(st.as_iter().map(|s| s.to_string()).collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_sound_is_cut_where_it_is_quiet() {
        // a minute with a pause after 20 and after 41 seconds
        let s: Vec<f32> = (0..60 * 16_000).map(|i| if [20, 41].contains(&(i / 16_000)) { 0.0 } else { 0.3 }).collect();
        let cut: Vec<usize> = pieces(&s).iter().map(|p| p.len() / 16_000).collect();
        assert_eq!(cut.len(), 3);
        assert!(cut[0] == 20 && pieces(&s).iter().all(|p| p.len() <= LONG), "{cut:?}");
        assert_eq!(pieces(&s).concat(), s);
    }
}
