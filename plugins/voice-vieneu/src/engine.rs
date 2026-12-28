//! The model: it reads sounds and answers with codes, twelve and a half times a second sixteen of them, and
//! another small model makes sound of the codes. Which code comes next is partly chance. The chance is made
//! from the words, so the same sentence always sounds the same.
use crate::tokens::Tokens;
use crate::words::syllables;
use anyhow::{Context, Result, anyhow, ensure};
use ort::session::{Session, SessionInputValue};
use ort::value::{DynValue, Tensor};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const RATE: u32 = 48_000;
/// How free the model is, as its makers set it.
const WARM: f32 = 0.8;
const BEST: usize = 25;
const SHARE: f32 = 0.95;
/// A code of the last five seconds is less likely to come again: it stops the voice from getting stuck.
const AGAIN: f32 = 1.2;
const MEMORY: usize = 64;
/// Codes for one look of the model that makes the sound. All at once needs six times the memory.
const LOOK: usize = 25;
const MOST: usize = 300;

pub const FILES: [&str; 12] = [
    "config.json", "tokenizer.json", "voices.json", "sea_g2p.bin", "vieneu_v3_heads.npz", "vieneu_acoustic_cached.onnx", "vieneu_prefill.onnx", "vieneu_decode_step.onnx", "vieneu_backbone_shared.data",
    "codec/moss_audio_tokenizer_decode_step.onnx", "codec/moss_audio_tokenizer_decode_shared.data", "codec/codec_browser_onnx_meta.json",
];

fn e<E: std::fmt::Display>(x: E) -> anyhow::Error {
    anyhow!("{x}")
}

pub fn json(file: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&std::fs::read(file).with_context(|| file.display().to_string())?)?)
}

/// Rows of numbers, one after the other.
struct Table {
    data: Vec<f32>,
    wide: usize,
}

impl Table {
    fn row(&self, i: usize) -> &[f32] {
        &self.data[i * self.wide..(i + 1) * self.wide]
    }
}

/// How much two rows have in common. Sixteen sums side by side, so that the processor can take them at once.
fn alike(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0.0f32; 16];
    for (a, b) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
        for i in 0..16 {
            sums[i] += a[i] * b[i];
        }
    }
    let rest = a.len() / 16 * 16;
    sums.iter().sum::<f32>() + a[rest..].iter().zip(&b[rest..]).map(|(a, b)| a * b).sum::<f32>()
}

/// The numbers of a file inside the archive; it is written as NumPy does it.
fn numbers(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<Vec<f32>> {
    let mut b = vec![];
    archive.by_name(&format!("{name}.npy")).with_context(|| format!("the voice has no '{name}'"))?.read_to_end(&mut b)?;
    ensure!(b.len() > 10 && b.starts_with(b"\x93NUMPY\x01"), "'{name}' of the voice is not a table");
    let from = 10 + u16::from_le_bytes([b[8], b[9]]) as usize;
    ensure!(from <= b.len() && String::from_utf8_lossy(&b[10..from]).contains("<f4"), "'{name}' of the voice has other numbers");
    Ok(b[from..].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

/// Somebody who speaks: how they sound, and a few seconds of them as codes.
pub struct Person {
    sound: Vec<f32>,
    codes: Vec<Vec<usize>>,
}

impl Person {
    pub fn read(v: &Value) -> Result<Self> {
        let sound = v["speaker_emb"].as_array().context("this is no voice")?.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
        let codes = v["codes"].as_array().context("this is no voice")?.iter().map(|r| r.as_array().into_iter().flatten().filter_map(|c| c.as_u64()).map(|c| c as usize).collect()).collect();
        Ok(Self { sound, codes })
    }
}

/// The marks of the model for "here it begins" and the like.
struct Marks {
    style: usize,
    text: usize,
    text_end: usize,
    speech: i64,
    speech_end: usize,
    person: usize,
}

/// What a model remembers from one step to the next: the names of its inputs and what goes in there.
type Memory = Vec<(String, DynValue)>;

pub struct Engine {
    begin: Session,
    step: Session,
    fine: Session,
    sound: Session,
    /// The names of what "sound" remembers: in and out, its shape, and what it holds at first.
    keeps: Vec<(String, String, Vec<usize>, Option<i32>)>,
    pub tokens: Tokens,
    marks: Marks,
    words: Table,
    codes: Vec<Table>,
    /// Makes a place in the model from the sound of a person.
    person: [Vec<f32>; 4],
    small: f32,
    layers: usize,
    fine_layers: usize,
    fine_heads: usize,
    hidden: usize,
}

/// Splitmix64 with numbers from 0 to 1.
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// One of the likely codes. "likely" are the points of all of them, "old" the last ones.
fn choose(mut likely: Vec<f32>, old: &VecDeque<usize>, chance: &mut Chance) -> usize {
    let mut seen: Vec<usize> = old.iter().copied().collect();
    seen.sort_unstable();
    seen.dedup();
    for i in seen {
        likely[i] = if likely[i] < 0.0 { likely[i] * AGAIN } else { likely[i] / AGAIN };
    }
    let mut order: Vec<usize> = (0..likely.len()).collect();
    if order.len() > BEST {
        order.select_nth_unstable_by(BEST, |a, b| likely[*b].total_cmp(&likely[*a]));
        order.truncate(BEST);
    }
    order.sort_by(|a, b| likely[*b].total_cmp(&likely[*a]));
    let top = order.first().map_or(0.0, |i| likely[*i]);
    let mut part: Vec<f32> = order.iter().map(|i| ((likely[*i] - top) / WARM).exp()).collect();
    let all: f32 = part.iter().sum();
    let mut before = 0.0;
    for p in &mut part {
        *p /= all;
        let here = *p;
        if before >= SHARE {
            *p = 0.0;
        }
        before += here;
    }
    let mut at = chance.next() * part.iter().sum::<f32>();
    for (i, p) in order.iter().zip(&part) {
        at -= p;
        if at < 0.0 {
            return *i;
        }
    }
    order.first().copied().unwrap_or(0)
}

/// So many steps may these sounds take. After a short word the model sometimes does not stop and talks on.
fn longest(sounds: &str) -> usize {
    let (long, n) = (sounds.chars().count(), syllables(sounds).max(1));
    let most = (24 + 2 * long).min(MOST);
    if n <= 4 && long <= 24 * n { most.min(13 + 5 * (n - 1)) } else { most }
}

fn floats(shape: &[usize], data: Vec<f32>) -> Result<DynValue> {
    Ok(Tensor::from_array((shape.to_vec(), data)).map_err(e)?.into_dyn())
}

fn whole(shape: &[usize], data: Vec<i32>) -> Result<DynValue> {
    Ok(Tensor::from_array((shape.to_vec(), data)).map_err(e)?.into_dyn())
}

/// Runs a model that answers with "hidden" and then with what it wants to remember; both lists of names have
/// the same order.
fn run(model: &mut Session, input: &str, row: Vec<f32>, hidden: usize, at: Option<Vec<i64>>, memory: Memory, layers: usize) -> Result<(Vec<f32>, Memory)> {
    let n = row.len() / hidden;
    let mut feed: Vec<(Cow<str>, SessionInputValue)> = vec![(input.into(), floats(&[1, n, hidden], row)?.into())];
    if let Some(at) = at {
        feed.push(("position_ids".into(), Tensor::from_array((vec![1, at.len()], at)).map_err(e)?.into()));
    }
    feed.extend(memory.into_iter().map(|(k, v)| (k.into(), v.into())));
    let names: Vec<String> = model.outputs().iter().map(|o| o.name().to_string()).collect();
    let mut out = model.run(feed).map_err(e)?;
    let hidden = out[0].try_extract_tensor::<f32>().map_err(e)?.1.to_vec();
    let mut kept = vec![];
    for i in 0..layers {
        for (what, name) in [("past_k", names.get(1 + i)), ("past_v", names.get(1 + layers + i))] {
            kept.push((format!("{what}_{i}"), name.and_then(|n| out.remove(n)).context("the voice does not remember")?));
        }
    }
    Ok((hidden, kept))
}

impl Engine {
    pub fn load(dir: &Path, threads: usize) -> Result<Self> {
        let open = |f: &str| studio_onnx::on_processor(&dir.join(f), threads);
        let open = &open;
        let c = json(&dir.join("config.json"))?;
        let n = |k: &str| c[k].as_u64().map(|v| v as usize).with_context(|| format!("config.json has no {k}"));
        let (hidden, channels) = (n("hidden_size")?, n("n_vq")?);
        let files = ["vieneu_prefill.onnx", "vieneu_decode_step.onnx", "vieneu_acoustic_cached.onnx", FILES[9]];
        let [begin, step, fine, sound] = std::thread::scope(|s| files.map(|f| s.spawn(move || open(f))).map(|t| t.join().unwrap_or_else(|_| Err(anyhow!("the voice does not start")))));

        let mut all = zip::ZipArchive::new(std::fs::File::open(dir.join("vieneu_v3_heads.npz"))?)?;
        let words = Table { data: numbers(&mut all, "text_emb")?, wide: hidden };
        let every = numbers(&mut all, "audio_emb")?;
        ensure!(every.len() % (channels * hidden) == 0 && !every.is_empty(), "the voice has another shape");
        let codes = every.chunks_exact(every.len() / channels).map(|c| Table { data: c.to_vec(), wide: hidden }).collect();
        let person = [numbers(&mut all, "xvec_w")?, numbers(&mut all, "xvec_b")?, numbers(&mut all, "xvec_ln_w")?, numbers(&mut all, "xvec_ln_b")?];
        let small = numbers(&mut all, "xvec_ln_eps")?.first().copied().unwrap_or(1e-5);

        let meta = json(&dir.join(FILES[11]))?;
        let mut keeps = vec![];
        let shape = |v: &Value| -> Vec<usize> { v.as_array().into_iter().flatten().filter_map(|d| d.as_u64()).map(|d| d as usize).collect() };
        for t in meta["streaming_decode"]["transformer_offsets"].as_array().into_iter().flatten() {
            keeps.push((t["input_name"].clone(), t["output_name"].clone(), shape(&t["shape"]), Some(0)));
        }
        for a in meta["streaming_decode"]["attention_caches"].as_array().into_iter().flatten() {
            keeps.push((a["offset_input_name"].clone(), a["offset_output_name"].clone(), shape(&a["offset_shape"]), Some(0)));
            keeps.push((a["cached_keys_input_name"].clone(), a["cached_keys_output_name"].clone(), shape(&a["cache_shape"]), None));
            keeps.push((a["cached_values_input_name"].clone(), a["cached_values_output_name"].clone(), shape(&a["cache_shape"]), None));
            // -1 = nothing is there yet
            keeps.push((a["cached_positions_input_name"].clone(), a["cached_positions_output_name"].clone(), shape(&a["positions_shape"]), Some(-1)));
        }
        let name = |v: Value| v.as_str().unwrap_or_default().to_string();
        Ok(Self {
            begin: begin?,
            step: step?,
            fine: fine?,
            sound: sound?,
            keeps: keeps.into_iter().map(|(a, b, s, v)| (name(a), name(b), s, v)).collect(),
            tokens: Tokens::read(&json(&dir.join("tokenizer.json"))?)?,
            marks: Marks {
                style: n("default_style_token_id")?,
                text: n("text_prompt_start_token_id")?,
                text_end: n("text_prompt_end_token_id")?,
                speech: n("speech_generation_start_token_id")? as i64,
                speech_end: n("speech_generation_end_token_id")?,
                person: n("audio_ref_slot_token_id")?,
            },
            words,
            codes,
            person,
            small,
            layers: n("num_hidden_layers")?,
            fine_layers: n("local_num_hidden_layers")?,
            fine_heads: n("local_num_attention_heads")?,
            hidden,
        })
    }

    /// The place of a person in the model; it is added to every step.
    fn place(&self, p: &Person) -> Result<Vec<f32>> {
        let [w, b, wide, up] = &self.person;
        ensure!(p.sound.len() * self.hidden == w.len(), "this voice is for another model");
        let v: Vec<f32> = w.chunks_exact(p.sound.len()).zip(b).map(|(row, b)| alike(row, &p.sound) + b).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let far = (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32 + self.small).sqrt();
        Ok(v.iter().zip(wide.iter().zip(up)).map(|(x, (w, b))| (x - mean) / far * w + b).collect())
    }

    /// One step for the model: a sign, the sixteen codes that go with it, and who speaks.
    fn row(&self, sign: usize, codes: &[usize], place: &[f32], out: &mut Vec<f32>) {
        let from = out.len();
        out.extend_from_slice(self.words.row(sign));
        let row = &mut out[from..];
        for (table, c) in self.codes.iter().zip(codes) {
            row.iter_mut().zip(table.row(*c)).for_each(|(a, b)| *a += b);
        }
        row.iter_mut().zip(place).for_each(|(a, b)| *a += b);
    }

    /// Sixteen codes, one after the other; true = the sentence ends here.
    fn codes(&mut self, heard: &[f32], old: &mut [VecDeque<usize>], chance: &mut Chance) -> Result<(Vec<usize>, bool)> {
        let h = self.hidden;
        let mut input = heard.to_vec();
        input.extend_from_slice(self.words.row(self.marks.speech as usize));
        let mut memory: Memory = vec![];
        for i in 0..self.fine_layers {
            for what in ["past_k", "past_v"] {
                memory.push((format!("{what}_{i}"), floats(&[1, self.fine_heads, 0, h / self.fine_heads], vec![])?));
            }
        }
        let (first, mut memory) = run(&mut self.fine, "token_emb", input, h, Some(vec![0, 1]), memory, self.fine_layers)?;
        let ends = (0..self.words.data.len() / h).map(|i| (i, alike(&first[..h], self.words.row(i)))).max_by(|a, b| a.1.total_cmp(&b.1)).is_some_and(|x| x.0 == self.marks.speech_end);
        let mut now = first[h..].to_vec();
        let mut out = vec![];
        for channel in 0..self.codes.len() {
            if channel > 0 {
                let input = self.codes[channel - 1].row(out[channel - 1]).to_vec();
                (now, memory) = run(&mut self.fine, "token_emb", input, h, Some(vec![channel as i64 + 1]), memory, self.fine_layers)?;
            }
            let table = &self.codes[channel];
            let code = choose((0..table.data.len() / h).map(|i| alike(&now[..h], table.row(i))).collect(), &old[channel], chance);
            old[channel].push_back(code);
            if old[channel].len() > MEMORY {
                old[channel].pop_front();
            }
            out.push(code);
        }
        Ok((out, ends))
    }

    /// The sound of some sounds in words, and whether it came to its end by itself.
    pub fn speak(&mut self, sounds: &str, who: &Person, seed: u64) -> Result<(Vec<f32>, bool)> {
        let place = self.place(who)?;
        let mut input = vec![];
        let ids = self.tokens.numbers(sounds);
        let text = [self.marks.style, self.marks.text].into_iter().chain(ids.into_iter().map(|i| i as usize)).chain([self.marks.text_end]);
        let mut steps = 0;
        for sign in text {
            self.row(sign, &[], &place, &mut input);
            steps += 1;
        }
        for codes in &who.codes {
            self.row(self.marks.person, codes, &place, &mut input);
            steps += 1;
        }
        let (all, mut memory) = run(&mut self.begin, "inputs_embeds", input, self.hidden, None, vec![], self.layers)?;
        let mut heard = all[all.len() - self.hidden..].to_vec();
        let (mut chance, mut old, mut frames) = (Chance(seed), vec![VecDeque::new(); self.codes.len()], vec![]);
        let most = longest(sounds);
        let mut ends = false;
        while frames.len() < most && !ends {
            let codes;
            (codes, ends) = self.codes(&heard, &mut old, &mut chance)?;
            if !ends && frames.len() + 1 < most {
                let mut input = vec![];
                self.row(self.marks.speech as usize, &codes, &place, &mut input);
                (heard, memory) = run(&mut self.step, "inputs_embeds", input, self.hidden, Some(vec![steps + frames.len() as i64]), memory, self.layers)?;
            }
            frames.push(codes);
        }
        Ok((self.sound(&frames)?, ends))
    }

    fn sound(&mut self, frames: &[Vec<usize>]) -> Result<Vec<f32>> {
        let mut memory: Memory = vec![];
        for (name, _, shape, first) in &self.keeps {
            let n = shape.iter().product();
            memory.push((name.clone(), match first {
                Some(v) => whole(shape, vec![*v; n])?,
                None => floats(shape, vec![0.0; n])?,
            }));
        }
        let mut wave = vec![];
        for look in frames.chunks(LOOK) {
            let codes: Vec<i32> = look.iter().flatten().map(|c| *c as i32).collect();
            let mut feed: Vec<(Cow<str>, SessionInputValue)> = vec![("audio_codes".into(), whole(&[1, look.len(), self.codes.len()], codes)?.into()), ("audio_code_lengths".into(), whole(&[1], vec![look.len() as i32])?.into())];
            feed.extend(memory.drain(..).map(|(k, v)| (k.into(), v.into())));
            let mut out = self.sound.run(feed).map_err(e)?;
            let long = out["audio_lengths"].try_extract_tensor::<i32>().map_err(e)?.1.first().copied().unwrap_or(0) as usize;
            let (shape, data) = out["audio"].try_extract_tensor::<f32>().map_err(e)?;
            let sides = shape.get(1).copied().unwrap_or(1).max(1) as usize;
            let each = data.len() / sides;
            wave.extend((0..long.min(each)).map(|i| (0..sides).map(|s| data[s * each + i]).sum::<f32>() / sides as f32));
            for (name, back, ..) in &self.keeps {
                memory.push((name.clone(), out.remove(back).context("the voice does not remember")?));
            }
        }
        Ok(wave)
    }
}

pub fn missing(dir: &Path) -> Vec<PathBuf> {
    FILES.iter().map(|f| dir.join(f)).filter(|f| !f.is_file()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chance_takes_only_likely_codes_and_is_always_the_same() {
        let likely: Vec<f32> = (0..100).map(|i| if i == 7 { 9.0 } else if i == 8 { 8.5 } else { i as f32 / 100.0 }).collect();
        let many = |seed: u64, old: &[usize]| -> Vec<usize> {
            let (mut c, old) = (Chance(seed), old.iter().copied().collect());
            (0..200).map(|_| choose(likely.clone(), &old, &mut c)).collect()
        };
        let a = many(1, &[]);
        assert!(a == many(1, &[]) && a != many(2, &[]));
        assert!(a.iter().all(|c| [7, 8].contains(c)) && a.contains(&8));
        // a code that was there a moment ago comes less often
        let n = |l: &[usize]| l.iter().filter(|c| **c == 7).count();
        assert!(n(&many(1, &[7])) + 40 < n(&a), "{} {}", n(&many(1, &[7])), n(&a));
    }

    #[test]
    fn a_short_word_may_not_talk_on() {
        assert_eq!(longest("t\u{26f}aw2."), 13);
        assert!(longest(&"t\u{26f}aw2 ".repeat(12)) > 100 && longest(&"t\u{26f}aw2 ".repeat(90)) == MOST);
    }

    #[test]
    fn rows_are_compared_to_the_last_number() {
        let a: Vec<f32> = (0..37).map(|i| i as f32).collect();
        assert_eq!(alike(&a, &a), a.iter().map(|v| v * v).sum::<f32>());
    }
}
