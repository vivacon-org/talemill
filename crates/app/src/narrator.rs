//! Speaks the lines of a script. A line that was spoken once is never spoken again: it lies
//! in the cache under a name made of its words, its voice, its speed and its mood.
use crate::store::{fnv, whole};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use studio_domain::acting::Manner;
use studio_domain::compile::LineTiming;
use studio_domain::ports::{Speech, Voice};
use studio_domain::script::{Line, Script};

/// Who speaks when neither the script nor its channel says it.
pub const TELLER: &str = "am_michael";

pub struct Narrator<'a> {
    pub voice: &'a dyn Voice,
    pub dir: PathBuf,
}

/// One thing to say.
struct Take<'a> {
    text: String,
    voice: &'a str,
    speed: f32,
    how: Manner,
}

/// When the voices learn to act in another way: what they said with feeling is said again.
const ACTING: u32 = 4;

impl Narrator<'_> {
    /// Every line of the script, in order, until "go_on" says no.
    pub fn speak(&self, s: &Script, go_on: &dyn Fn() -> bool) -> Result<Vec<LineTiming>> {
        std::fs::create_dir_all(&self.dir)?;
        let teller = if s.get("voice").is_empty() { TELLER } else { s.get("voice") };
        let speed: f32 = s.get("speed").parse().unwrap_or(1.0);
        let mut out = vec![];
        for (scene, line) in s.scenes.iter().flat_map(|x| x.lines.iter().map(move |l| (x, l))) {
            if !go_on() {
                bail!("stopped");
            }
            let take = Take { text: line.spoken_text(), voice: s.voice_of(scene, &line.who).unwrap_or(teller), speed, how: Manner::of(line) };
            let (file, duration, words) = self.recorded(&take)?;
            out.push(LineTiming { file, duration, words: as_shown(line, words) });
        }
        Ok(out)
    }

    /// Some lines in one voice, one after the other in one file, to hear what it can do.
    pub fn taste(&self, voice: &str, speed: f32, lines: &[Line]) -> Result<PathBuf> {
        std::fs::create_dir_all(&self.dir)?;
        let (mut all, mut rate, mut names) = (vec![], 24_000, String::new());
        for l in lines {
            let (file, ..) = self.recorded(&Take { text: l.spoken_text(), voice, speed, how: Manner::of(l) })?;
            let mut r = hound::WavReader::open(self.dir.join(&file))?;
            rate = r.spec().sample_rate;
            for v in r.samples::<f32>() {
                all.push(v?);
            }
            all.extend(std::iter::repeat_n(0.0, (l.pause * rate as f32) as usize));
            names += &file;
        }
        let out = self.dir.join(format!("taste-{:016x}.wav", fnv(&names)));
        if !out.exists() {
            whole(&out, |f| save(f, &Speech { samples: all.clone(), sample_rate: rate, words: vec![] }))?;
        }
        Ok(out)
    }

    /// The name of the sound, how long it is and the time of every word; from the cache if it is there.
    fn recorded(&self, t: &Take) -> Result<(String, f32, Vec<(f32, f32)>)> {
        // a sentence without a mood keeps the name it always had
        let how = if t.how.plain() { String::new() } else { format!("|{}{:?}|{ACTING}", t.how.mood, t.how.stress) };
        let key = format!("{:016x}", fnv(&format!("{}|{}|{}|{}{how}", self.voice.name(), t.voice, t.speed, t.text)));
        let (name, meta) = (format!("{key}.wav"), self.dir.join(format!("{key}.json")));
        let wav = self.dir.join(&name);
        if !(wav.exists() && meta.exists()) {
            let sp = self.voice.act(&t.text, t.voice, t.speed, &t.how).with_context(|| t.text.clone())?;
            whole(&wav, |f| save(f, &sp))?;
            let seconds = sp.samples.len() as f32 / sp.sample_rate as f32;
            whole(&meta, |f| Ok(std::fs::write(f, serde_json::to_string(&(seconds, &sp.words))?)?))?;
        }
        let (seconds, words) = serde_json::from_str(&std::fs::read_to_string(&meta)?)?;
        Ok((name, seconds, words))
    }
}

fn save(file: &Path, sp: &Speech) -> Result<()> {
    let spec = hound::WavSpec { channels: 1, sample_rate: sp.sample_rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(file, spec)?;
    for v in &sp.samples {
        w.write_sample(*v)?;
    }
    Ok(w.finalize()?)
}

/// A word shown as one but said as several takes all their time.
fn as_shown(line: &Line, spoken: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    if !line.words.iter().any(|w| w.say.as_deref().is_some_and(|s| s.contains(' '))) {
        return spoken;
    }
    let mut it = spoken.into_iter();
    line.words
        .iter()
        .map(|w| {
            let n = w.say.as_deref().unwrap_or(&w.text).split_whitespace().count().max(1);
            let g: Vec<_> = it.by_ref().take(n).collect();
            (g.first().map_or(0.0, |x| x.0), g.last().map_or(0.0, |x| x.1))
        })
        .collect()
}
