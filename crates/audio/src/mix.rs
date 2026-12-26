//! Voice, music and effects -> one WAV at the loudness of the platforms.
use crate::dsp::*;
use crate::sfx;
use anyhow::{Context, Result, anyhow, bail};
use ebur128::{EbuR128, Mode};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use studio_domain::ports::{Choice, SoundLibrary, SoundMixer};
use studio_domain::storyboard::Storyboard;

/// What YouTube, TikTok and Instagram play at.
const TARGET_LUFS: f64 = -14.0;
const CEILING_DB: f32 = -2.4;
/// The curve between two samples is higher than both. This is the highest it may be here;
/// the video format adds a little, and the platforms want less than -1.
const PEAK_DB: f64 = -1.6;
const VOICE_LUFS: f64 = -17.0;

/// One track of assets/music/catalog.json.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Entry {
    title: String,
    by: String,
    about: String,
    mood: Vec<String>,
    seconds: u32,
    /// Only when the licence asks for a credit line.
    credit: String,
}

pub struct Mixer {
    music: PathBuf,
    catalog: BTreeMap<String, Entry>,
}

impl Mixer {
    pub fn load(assets: &Path) -> Result<Self> {
        let music = assets.join("music");
        let catalog = serde_json::from_slice(&std::fs::read(music.join("catalog.json"))?).context("assets/music/catalog.json")?;
        Ok(Self { music, catalog })
    }
    /// The file of a tune. For one that is not there another plays: a video must not
    /// fail because of its music. None = there is no music at all.
    fn file_for(&self, name: &str) -> Option<PathBuf> {
        let file = |k: &str| self.music.join(format!("{k}.mp3"));
        std::iter::once(name).chain(self.catalog.keys().map(String::as_str)).filter(|k| self.catalog.contains_key(*k)).map(file).find(|f| f.exists())
    }
    fn decode(&self, f: &Path) -> Result<Vec<[f32; 2]>> {
        let o = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(f).args(["-f", "f32le", "-ac", "2", "-ar", "48000", "-"]).output()?;
        let s: Vec<f32> = o.stdout.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        Ok(s.chunks_exact(2).map(|c| [c[0], c[1]]).collect())
    }
}

/// To the loudness and under the ceiling. Where the real peak is still too high the ceiling
/// comes down by that much; three rounds are more than it ever needs.
fn master(mix: &mut [[f32; 2]]) -> Result<()> {
    let mut ceil = CEILING_DB;
    for _ in 0..2 {
        let g = db((TARGET_LUFS - lufs(mix)?) as f32);
        mix.iter_mut().for_each(|s| *s = [s[0] * g, s[1] * g]);
        limit(mix, db(ceil));
    }
    for _ in 0..3 {
        let over = peak_db(mix)? - PEAK_DB;
        if over <= 0.0 {
            break;
        }
        ceil -= over as f32 + 0.05;
        limit(mix, db(ceil));
    }
    Ok(())
}

/// The highest point of the curve between the samples too.
fn peak_db(x: &[[f32; 2]]) -> Result<f64> {
    let mut m = EbuR128::new(2, SR as u32, Mode::TRUE_PEAK).map_err(|e| anyhow!("{e:?}"))?;
    m.add_frames_f32(x.as_flattened()).map_err(|e| anyhow!("{e:?}"))?;
    let p = (0..2).map(|c| m.true_peak(c)).collect::<Result<Vec<_>, _>>().map_err(|e| anyhow!("{e:?}"))?;
    Ok(20.0 * p.into_iter().fold(1e-9, f64::max).log10())
}

fn lufs(x: &[[f32; 2]]) -> Result<f64> {
    let mut m = EbuR128::new(2, SR as u32, Mode::I).map_err(|e| anyhow!("{e:?}"))?;
    let flat: Vec<f32> = x.iter().flatten().copied().collect();
    m.add_frames_f32(&flat).map_err(|e| anyhow!("{e:?}"))?;
    m.loudness_global().map_err(|e| anyhow!("{e:?}"))
}

/// Makes speech even and clear: rumble out, presence up, gentle compression.
fn polish(x: &mut [f32]) {
    let (mut hp, mut mud, mut pres) = (Biquad::highpass(75.0, 0.7), Biquad::peak(260.0, 1.0, -2.0), Biquad::peak(3600.0, 0.8, 2.5));
    let mut env = 0.0f32;
    for v in x.iter_mut() {
        let y = pres.run(mud.run(hp.run(*v)));
        let a = y.abs();
        env += (a - env) * if a > env { 0.01 } else { 0.0004 };
        let over = (env / 0.11).max(1.0);
        *v = y * over.powf(-0.45);
    }
}

impl SoundMixer for Mixer {
    fn mix(&self, b: &Storyboard, voice_dir: &Path, out: &Path) -> Result<()> {
        let n = (b.duration * SR) as usize;
        let level = |k: &str| b.meta.get(k).and_then(|v| v.parse::<f32>().ok()).map_or(1.0, |v| (v / 100.0).clamp(0.0, 2.0));
        let (music_level, sound_level) = (level("music_level"), level("sound_level"));
        let mut voice = vec![0f32; n];
        for c in &b.voice {
            let mut r = hound::WavReader::open(voice_dir.join(&c.file)).with_context(|| c.file.clone())?;
            let rate = r.spec().sample_rate as f32;
            let raw: Vec<f32> = r.samples::<f32>().collect::<Result<_, _>>()?;
            let o = (c.at * SR) as usize;
            for (i, v) in resample(&raw, rate, SR).into_iter().enumerate() {
                if let Some(d) = voice.get_mut(o + i) {
                    *d += v;
                }
            }
        }
        polish(&mut voice);
        let mut mix: Vec<[f32; 2]> = voice.iter().map(|v| [*v, *v]).collect();
        let g = db((VOICE_LUFS - lufs(&mix)?) as f32);
        mix.iter_mut().for_each(|s| *s = [s[0] * g, s[1] * g]);

        // ---- effects ----
        let mut fx = vec![[0f32; 2]; n];
        let mut hush: Vec<(f32, f32)> = vec![];
        for (i, s) in b.sfx.iter().enumerate() {
            if s.name == "hush" {
                // the music stops for a moment: gain is the seconds
                hush.push((s.at, s.at + s.gain));
                continue;
            }
            let a = sfx::sound(&s.name, i as u32);
            if a.is_empty() {
                bail!("unknown sound '!{}'. Known: {}", s.name, sfx::NAMES.join(", "));
            }
            let o = (s.at.max(0.0) * SR) as usize;
            let pan = ((i * 7 % 5) as f32 - 2.0) * 0.07;
            for (j, v) in a.iter().enumerate() {
                if let Some(d) = fx.get_mut(o + j) {
                    let v = v * s.gain * 0.34 * sound_level;
                    d[0] += v * (1.0 - pan);
                    d[1] += v * (1.0 + pan);
                }
            }
        }

        // ---- music, out of the way of the voice ----
        let mut bed = vec![[0f32; 2]; n];
        let mut duck = 1.0f32;
        let mut talk = 0.0f32;
        let mut stop = 1.0f32;
        for (from, to, name) in tunes(b) {
            let Some(file) = self.file_for(&name) else { continue };
            let m = self.decode(&file)?;
            let g = db((-21.0 - lufs(&m)?) as f32) * music_level;
            let skip = b.meta.get("music_from").and_then(|v| v.parse::<f32>().ok()).filter(|_| from == 0.0).unwrap_or(0.0);
            let off = (skip * SR) as usize;
            let len = m.len().saturating_sub(off).max(1);
            let fade = (0.05 * SR) as usize;
            for i in (from * SR) as usize..((to * SR) as usize).min(n) {
                let t = i as f32 / SR;
                let v = mix[i][0].abs();
                talk = if v > 0.02 { 1.0 } else { talk - 1.0 / (0.45 * SR) }.max(0.0);
                let want = if talk > 0.0 { db(-9.0) } else { 1.0 };
                duck += (want - duck) * if want < duck { 1.0 / (0.05 * SR) } else { 1.0 / (0.30 * SR) };
                let quiet = hush.iter().any(|h| t >= h.0 && t < h.1);
                stop += (if quiet { 0.0 } else { 1.0 } - stop) * if quiet { 1.0 / (0.02 * SR) } else { 1.0 / (0.10 * SR) };
                let end = ((to - t) / 1.1).clamp(0.0, 1.0) * if from > 0.0 { ((t - from) / 0.3).min(1.0) } else { 1.0 };
                let k = i - (from * SR) as usize;
                let l = k % len;
                let s = m.get(off + l).copied().unwrap_or([0.0; 2]);
                // the loop point is faded, not cut
                let seam = ((l as f32 / fade as f32).min((len - l) as f32 / fade as f32)).min(1.0).max(if k < fade { 1.0 } else { 0.0 });
                let q = g * duck * stop * end * seam;
                bed[i] = [s[0] * q, s[1] * q];
            }
        }
        for i in 0..n {
            for c in 0..2 {
                mix[i][c] += fx[i][c] + bed[i][c];
            }
        }

        // ---- the air of the place ----
        crate::ambience::add(b, &mut mix, sound_level);

        // ---- to the target, then a look-ahead limiter ----
        master(&mut mix)?;
        let spec = hound::WavSpec { channels: 2, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(out, spec)?;
        for s in mix.iter().flatten() {
            w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16)?;
        }
        w.finalize()?;
        Ok(())
    }

    fn credits(&self, b: &Storyboard) -> Vec<String> {
        let mut used: Vec<String> = tunes(b).into_iter().map(|t| t.2).collect();
        used.sort();
        used.dedup();
        used.iter().filter_map(|m| self.catalog.get(m)).map(|e| e.credit.clone()).filter(|c| !c.is_empty()).collect()
    }
}

impl SoundLibrary for Mixer {
    fn tunes(&self) -> Vec<Choice> {
        let have = self.catalog.iter().filter(|(k, _)| self.music.join(format!("{k}.mp3")).exists());
        have.map(|(k, e)| Choice { id: k.clone(), title: e.title.clone(), about: format!("{} ({})", e.about, e.by), tags: e.mood.clone(), seconds: e.seconds }).collect()
    }

    fn tune_file(&self, id: &str) -> Option<PathBuf> {
        self.catalog.contains_key(id).then(|| self.music.join(format!("{id}.mp3"))).filter(|f| f.exists())
    }

    fn effects(&self) -> Vec<String> {
        sfx::NAMES.iter().map(|s| s.to_string()).collect()
    }

    fn effect(&self, name: &str) -> Result<Vec<u8>> {
        let a = sfx::sound(name, 1);
        if a.is_empty() {
            bail!("there is no sound '{name}'");
        }
        let spec = hound::WavSpec { channels: 1, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut out = std::io::Cursor::new(vec![]);
        let mut w = hound::WavWriter::new(&mut out, spec)?;
        for s in &a {
            w.write_sample((s * 0.6).clamp(-1.0, 1.0).mul_add(32767.0, 0.0) as i16)?;
        }
        w.finalize()?;
        Ok(out.into_inner())
    }
}

/// Which music plays from when to when. A scene with tune=<name> changes it.
fn tunes(b: &Storyboard) -> Vec<(f32, f32, String)> {
    let mut out = vec![(0.0, b.duration, b.meta.get("music").cloned().unwrap_or_default())];
    for s in &b.scenes {
        if let Some(t) = s.args.get("tune").filter(|t| out.last().is_some_and(|l| l.2 != **t)) {
            if let Some(l) = out.last_mut() {
                l.1 = s.start;
            }
            out.push((s.start, b.duration, t.clone()));
        }
    }
    out.retain(|t| !t.2.is_empty() && t.2 != "none" && t.1 > t.0);
    out
}

fn limit(x: &mut [[f32; 2]], ceil: f32) {
    let look = (0.004 * SR) as usize;
    let need: Vec<f32> = x.iter().map(|s| (ceil / s[0].abs().max(s[1].abs()).max(1e-6)).min(1.0)).collect();
    let mut g = 1.0f32;
    let mut q: std::collections::VecDeque<usize> = Default::default();
    for i in 0..x.len() {
        let e = (i + look).min(x.len() - 1);
        if i == 0 {
            for j in 0..=e {
                while q.back().is_some_and(|b| need[*b] >= need[j]) {
                    q.pop_back();
                }
                q.push_back(j);
            }
        } else if e > i + look - 1 {
            while q.back().is_some_and(|b| need[*b] >= need[e]) {
                q.pop_back();
            }
            q.push_back(e);
        }
        while q.front().is_some_and(|f| *f < i) {
            q.pop_front();
        }
        let want = q.front().map_or(1.0, |f| need[*f]);
        g = if want < g { g + (want - g) * 0.03 } else { g + (want - g) * 0.0002 };
        let k = g.min(need[i]);
        x[i] = [x[i][0] * k, x[i][1] * k];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_peak_between_the_samples_counts_too() {
        // this tone is always measured beside its highest point
        let mut x: Vec<[f32; 2]> = (0..SR as usize * 3).map(|i| [(std::f32::consts::FRAC_PI_4 + i as f32 * std::f32::consts::FRAC_PI_2).sin() * if i % 24000 < 4000 { 1.0 } else { 0.05 }; 2]).collect();
        master(&mut x).unwrap();
        let high = x.iter().flatten().fold(0f32, |m, s| m.max(s.abs()));
        assert!(peak_db(&x).unwrap() <= PEAK_DB + 0.1, "{} dB", peak_db(&x).unwrap());
        assert!(high < db(CEILING_DB) * 0.95, "the ceiling came down: {high}");
    }
}
