//! The four parts of the model: how long, what, the sound as a plan, the sound. The plan begins as noise
//! and becomes speech in a few steps. The noise is made from the words, so the same sentence always
//! sounds the same.
use crate::letters::{clean, numbers};
use anyhow::{Context, Result, anyhow, ensure};
use ort::session::{Session, SessionOutputs};
use ort::value::Tensor;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// More steps sound cleaner and take longer; the makers use eight.
const STEPS: usize = 8;
const FILES: [&str; 6] = ["duration_predictor.onnx", "text_encoder.onnx", "vector_estimator.onnx", "vocoder.onnx", "unicode_indexer.json", "tts.json"];

fn e<E: std::fmt::Display>(x: E) -> anyhow::Error {
    anyhow!("{x}")
}

struct Parts {
    length: Session,
    reader: Session,
    plan: Session,
    sound: Session,
    /// The number of every letter of Unicode; -1 = the model does not know it.
    known: Vec<i64>,
    rate: u32,
    /// Samples for one step of the plan, and how many numbers a step has.
    chunk: usize,
    depth: usize,
}

pub struct Engine {
    dir: PathBuf,
    threads: usize,
    parts: Mutex<Option<Parts>>,
}

fn json(file: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&std::fs::read(file).with_context(|| file.display().to_string())?)?)
}

/// A table of numbers with its shape.
type Table = (Vec<usize>, Vec<f32>);

fn table(out: &SessionOutputs, name: &str) -> Result<Table> {
    let (shape, data) = out[name].try_extract_tensor::<f32>().map_err(e)?;
    Ok((shape.iter().map(|d| *d as usize).collect(), data.to_vec()))
}

fn tensor(t: &Table) -> Result<Tensor<f32>> {
    Tensor::from_array((t.0.clone(), t.1.clone())).map_err(e)
}

/// How somebody sounds: a part of the file of a voice.
fn manner(v: &Value) -> Result<Table> {
    fn flat(v: &Value, out: &mut Vec<f32>) {
        match v {
            Value::Array(l) => l.iter().for_each(|x| flat(x, out)),
            v => out.push(v.as_f64().unwrap_or(0.0) as f32),
        }
    }
    let shape: Vec<usize> = v["dims"].as_array().context("this is no voice")?.iter().filter_map(|d| d.as_u64()).map(|d| d as usize).collect();
    let mut data = vec![];
    flat(&v["data"], &mut data);
    ensure!(data.len() == shape.iter().product::<usize>(), "the file of the voice is broken");
    Ok((shape, data))
}

impl Parts {
    fn load(dir: &Path, threads: usize) -> Result<Self> {
        let open = |i: usize| studio_onnx::on_processor(&dir.join(FILES[i]), threads);
        let open = &open;
        let about = json(&dir.join(FILES[5]))?;
        let n = |a: &str, b: &str| about[a][b].as_u64().map(|v| v as usize).with_context(|| format!("tts.json has no {a}.{b}"));
        let squeeze = n("ttl", "chunk_compress_factor")?;
        // side by side: the largest one takes as long as the others together
        let [length, reader, plan, sound] = std::thread::scope(|s| [0, 1, 2, 3].map(|i| s.spawn(move || open(i))).map(|t| t.join().unwrap_or_else(|_| Err(anyhow!("the voice does not start")))));
        Ok(Self {
            length: length?,
            reader: reader?,
            plan: plan?,
            sound: sound?,
            known: serde_json::from_value(json(&dir.join(FILES[4]))?)?,
            rate: n("ae", "sample_rate")? as u32,
            chunk: n("ae", "base_chunk_size")? * squeeze,
            depth: n("ttl", "latent_dim")? * squeeze,
        })
    }
}

impl Engine {
    pub fn new(dir: &Path, threads: usize) -> Self {
        Self { dir: dir.into(), threads, parts: Mutex::default() }
    }

    pub fn ready(&self) -> bool {
        FILES.iter().all(|f| self.dir.join(f).is_file())
    }

    pub fn rest(&self) {
        *self.parts.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// The sound of one sentence and its sample rate. Another "chance" says it a little differently.
    pub fn speak(&self, text: &str, language: &str, voice: &str, speed: f32, chance: u64) -> Result<(Vec<f32>, u32)> {
        ensure!(self.ready(), "The Vietnamese voice is not on this computer yet. Get it under Settings, Plug-ins, Vietnamese voice.");
        let mut parts = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        if parts.is_none() {
            *parts = Some(Parts::load(&self.dir, self.threads)?);
        }
        let p = parts.as_mut().context("no model")?;
        let who = json(&self.dir.join(format!("voice_styles/{voice}.json")))?;
        let (sound, pace) = (tensor(&manner(&who["style_ttl"])?)?, tensor(&manner(&who["style_dp"])?)?);
        let text = clean(text, language);
        let ids = numbers(&text, &p.known);
        let read = tensor(&(vec![1, 1, ids.len()], vec![1.0; ids.len()]))?;
        let ids = Tensor::from_array(([1usize, ids.len()], ids)).map_err(e)?;

        let long = table(&p.length.run(ort::inputs!["text_ids" => &ids, "style_dp" => &pace, "text_mask" => &read]).map_err(e)?, "duration")?.1;
        let seconds = long.first().copied().unwrap_or(0.0).min(longest(&text)).max(0.2) / speed.clamp(0.5, 2.0);
        let meaning = tensor(&table(&p.reader.run(ort::inputs!["text_ids" => &ids, "style_ttl" => &sound, "text_mask" => &read]).map_err(e)?, "text_emb")?)?;

        let samples = (seconds * p.rate as f32) as usize;
        let steps = samples.div_ceil(p.chunk);
        let mut plan: Table = (vec![1, p.depth, steps], noise(&text, chance, p.depth * steps));
        let all = tensor(&(vec![1, 1, steps], vec![1.0; steps]))?;
        let of = tensor(&(vec![1], vec![STEPS as f32]))?;
        for i in 0..STEPS {
            let (now, at) = (tensor(&plan)?, tensor(&(vec![1], vec![i as f32]))?);
            let out = p.plan.run(ort::inputs!["noisy_latent" => &now, "text_emb" => &meaning, "style_ttl" => &sound, "latent_mask" => &all, "text_mask" => &read, "current_step" => &at, "total_step" => &of]).map_err(e)?;
            plan = table(&out, "denoised_latent")?;
        }
        let mut wave = table(&p.sound.run(ort::inputs!["latent" => &tensor(&plan)?]).map_err(e)?, "wav_tts")?.1;
        wave.truncate(samples);
        Ok((wave, p.rate))
    }
}

/// Seconds that a sentence may take at normal speed. The model sometimes plans far too many for Vietnamese,
/// and then it leaves holes in the middle and even forgets words. Measured with four voices: from 0.38
/// seconds for a syllable there are holes, up to 0.30 there are none, and below a second in all it breaks.
fn longest(text: &str) -> f32 {
    let (syllables, commas) = (text.split_whitespace().count() as f32, text.matches([',', ';', ':']).count() as f32);
    (syllables * 0.3 + commas * 0.3 + 0.5).max(1.2)
}

/// Noise that is spread like chance (Box and Muller), but always the same for the same words.
fn noise(words: &str, chance: u64, n: usize) -> Vec<f32> {
    let mut state = words.bytes().fold(0xcbf2_9ce4_8422_2325u64 ^ chance, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let mut chance = || {
        // splitmix64
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..n).map(|_| ((-2.0 * (1.0 - chance()).ln()).sqrt() * (std::f64::consts::TAU * chance()).cos()) as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_even_and_always_the_same() {
        let a = noise("Xin chào", 0, 20_000);
        let mean = a.iter().sum::<f32>() / a.len() as f32;
        let wide = a.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / a.len() as f32;
        assert!(mean.abs() < 0.03 && (wide - 1.0).abs() < 0.05, "{mean} {wide}");
        assert!(a == noise("Xin chào", 0, 20_000) && a != noise("Tạm biệt", 0, 20_000) && a != noise("Xin chào", 1, 20_000));
    }
}
