//! Measures a WAV file, as FFmpeg measures the finished video.
use anyhow::{Result, bail};
use std::path::Path;
use studio_audio::loudness::{lufs, peak};
use studio_basics::wav::{self, Wav};

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sound {
    pub seconds: f32,
    /// LUFS
    pub loudness: f32,
    /// dB
    pub peak: f32,
    pub longest_silence: f32,
}

pub fn measure(wav: &Path) -> Result<Sound> {
    let Wav { channels, rate, samples: x } = wav::read(wav)?;
    let (loudness, peak) = match channels {
        1 => (lufs(x.as_chunks::<1>().0, rate), peak(x.as_chunks::<1>().0)),
        2 => (lufs(x.as_chunks::<2>().0, rate), peak(x.as_chunks::<2>().0)),
        n => bail!("{n} channels: only one or two can be measured"),
    };
    // quieter than -45 dB is silence
    let (mut run, mut longest) = (0usize, 0usize);
    for f in x.chunks(channels) {
        run = if f.iter().all(|v| v.abs() < 0.0056) { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let rate = rate.max(1) as f32;
    Ok(Sound {
        seconds: x.len() as f32 / channels as f32 / rate,
        loudness: loudness as f32,
        peak: 20.0 * peak.max(1e-9).log10(),
        longest_silence: longest as f32 / rate,
    })
}
