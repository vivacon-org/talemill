//! Measures a WAV file, as FFmpeg measures the finished video.
use anyhow::{Result, anyhow};
use ebur128::{EbuR128, Mode};
use std::path::Path;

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
    let mut r = hound::WavReader::open(wav)?;
    let s = r.spec();
    let x: Vec<f32> = match s.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => r.samples::<i32>().map(|v| v.map(|v| v as f32 / (1i64 << (s.bits_per_sample - 1)) as f32)).collect::<Result<_, _>>()?,
    };
    let mut m = EbuR128::new(s.channels as u32, s.sample_rate, Mode::I | Mode::TRUE_PEAK).map_err(|e| anyhow!("{e:?}"))?;
    m.add_frames_f32(&x).map_err(|e| anyhow!("{e:?}"))?;
    let peak = (0..s.channels as u32).filter_map(|c| m.true_peak(c).ok()).fold(1e-9, f64::max);
    // quieter than -45 dB is silence
    let (mut run, mut longest) = (0usize, 0usize);
    for f in x.chunks(s.channels.max(1) as usize) {
        run = if f.iter().all(|v| v.abs() < 0.0056) { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let rate = s.sample_rate.max(1) as f32;
    Ok(Sound {
        seconds: x.len() as f32 / s.channels.max(1) as f32 / rate,
        loudness: m.loudness_global().map_err(|e| anyhow!("{e:?}"))? as f32,
        peak: 20.0 * peak.log10() as f32,
        longest_silence: longest as f32 / rate,
    })
}
