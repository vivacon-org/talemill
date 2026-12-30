//! Speaks the lines of a script. A line that was spoken once is never spoken again: it lies
//! in the cache under a name made of its words, its voice, its speed and its mood. Some voices say a
//! sentence a little differently every time: then somebody listens, and the clearest one is kept.
use crate::store::{fnv, whole};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use studio_domain::acting::Manner;
use studio_domain::album::speaks;
use studio_domain::compile::LineTiming;
use studio_domain::ports::{Choice, Listener, Speech, Voice};
use studio_domain::review::{misheard, spelled};
use studio_domain::script::{Line, Script};

/// Who speaks when neither the script nor its channel says it.
pub const TELLER: &str = "am_michael";

pub struct Narrator<'a> {
    pub voice: &'a dyn Voice,
    pub dir: PathBuf,
    /// Listens to a voice that is partly chance; None = the first take is as good as any.
    pub ear: Option<Arc<dyn Listener>>,
}

/// One thing to say.
struct Take<'a> {
    text: String,
    voice: &'a str,
    speed: f32,
    how: Manner,
    /// The language, if somebody shall listen to it.
    check: Option<&'a str>,
}

/// So much of a sentence may be misheard: about one word of a long one, which can be the listener's fault.
const CLEAR: f32 = 0.05;

/// When the voices learn to act in another way: what they said with feeling is said again.
const ACTING: u32 = 4;

impl Narrator<'_> {
    /// Every line of the script, in order, until "go_on" says no.
    pub fn speak(&self, s: &Script, go_on: &dyn Fn() -> bool) -> Result<Vec<LineTiming>> {
        std::fs::create_dir_all(&self.dir)?;
        let teller = if s.get("voice").is_empty() { TELLER } else { s.get("voice") };
        let speed: f32 = s.get("speed").parse().unwrap_or(1.0);
        let language = s.get("language");
        let all = self.voice.voices();
        let mut out = vec![];
        for (scene, line) in s.scenes.iter().flat_map(|x| x.lines.iter().map(move |l| (x, l))) {
            if !go_on() {
                bail!("stopped");
            }
            // the characters of the studio have English voices
            let voice = s.voice_of(scene, &line.who).map_or(teller, |v| in_language(&all, language, v, teller));
            let take = Take { text: line.spoken_text(), voice, speed, how: Manner::of(line), check: Some(language) };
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
            let (file, ..) = self.recorded(&Take { text: l.spoken_text(), voice, speed, how: Manner::of(l), check: None })?;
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
        // an old voice may have a new one behind its name: then everything is said again
        let voice = self.voice.today(t.voice);
        let key = format!("{:016x}", fnv(&format!("{}|{voice}|{}|{}{how}", self.voice.name(), t.speed, t.text)));
        let (name, meta) = (format!("{key}.wav"), self.dir.join(format!("{key}.json")));
        let wav = self.dir.join(&name);
        if !(wav.exists() && meta.exists()) {
            let mut sp = self.voice.act(&t.text, t.voice, t.speed, &t.how).with_context(|| t.text.clone())?;
            if let (Some(ear), Some(language)) = (self.ear.as_ref().filter(|e| e.takes() > 1 && self.voice.varies(t.voice)), t.check) {
                sp = self.clearest(ear.as_ref(), t, language, sp, &self.dir.join(format!("{key}-take.wav")))?;
            }
            whole(&wav, |f| save(f, &sp))?;
            let seconds = sp.samples.len() as f32 / sp.sample_rate as f32;
            whole(&meta, |f| Ok(std::fs::write(f, serde_json::to_string(&(seconds, &sp.words))?)?))?;
        }
        let (seconds, words) = serde_json::from_str(&std::fs::read_to_string(&meta)?)?;
        Ok((name, seconds, words))
    }

    /// Says it again until it can be understood, and answers the clearest one.
    fn clearest(&self, ear: &dyn Listener, t: &Take, language: &str, first: Speech, file: &Path) -> Result<Speech> {
        let said = |text: &str| self.voice.said(text, t.voice).unwrap_or_else(|| spelled(text));
        let want = said(&t.text);
        let mut best = (f32::MAX, first);
        for take in 0..ear.takes() {
            let new = if take == 0 { best.1.clone() } else { self.voice.again(&t.text, t.voice, t.speed, &t.how, take).with_context(|| t.text.clone())? };
            save(file, &new)?;
            // a listener that cannot listen is no reason to stop the work
            let got = match ear.transcribe(file, language) {
                Ok(got) => got,
                Err(e) => {
                    log::warn!("Nobody listened to the voice: {e:#}");
                    break;
                }
            };
            let wrong = misheard(&want, &said(&got)).0;
            if wrong < best.0 {
                best = (wrong, new);
            }
            if best.0 <= CLEAR {
                break;
            }
        }
        let _ = std::fs::remove_file(file);
        if best.0 > CLEAR && best.0 < f32::MAX {
            log::info!("Said {} times, the clearest has {:.0}% that was not understood: {}", ear.takes(), best.0 * 100.0, t.text);
        }
        Ok(best.1)
    }
}

/// A voice that speaks this language, for a character whose own voice does not: always the same one, a woman for
/// a woman, and not the one of the storyteller.
fn in_language<'a>(all: &'a [Choice], language: &str, voice: &'a str, teller: &str) -> &'a str {
    let Some(own) = all.iter().find(|v| v.id == voice).filter(|v| !speaks(v, language)) else { return voice };
    let woman = |v: &Choice| v.about.contains("woman");
    let others: Vec<&Choice> = all.iter().filter(|v| speaks(v, language) && v.id != teller).collect();
    let like: Vec<&Choice> = others.iter().copied().filter(|v| woman(v) == woman(own)).collect();
    let list = if like.is_empty() { others } else { like };
    if list.is_empty() { voice } else { &list[(fnv(voice) % list.len() as u64) as usize].id }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    /// The longer the sound, the clearer it is: every take has one word more.
    struct Mumbler;
    impl Voice for Mumbler {
        fn name(&self) -> &str {
            "mumbler"
        }
        fn voices(&self) -> Vec<Choice> {
            vec![]
        }
        fn speak(&self, text: &str, voice: &str, speed: f32) -> Result<Speech> {
            self.again(text, voice, speed, &Manner::default(), 0)
        }
        fn varies(&self, voice: &str) -> bool {
            voice != "sure"
        }
        fn again(&self, text: &str, _: &str, _: f32, _: &Manner, take: u32) -> Result<Speech> {
            Ok(Speech { samples: vec![0.1; (take as usize + 2) * 1000], sample_rate: 1000, words: vec![(0.0, 1.0); text.split_whitespace().count()] })
        }
        fn today(&self, voice: &str) -> String {
            if voice == "old" { "new".into() } else { voice.into() }
        }
    }
    struct Ear(u32, AtomicUsize);
    impl Listener for Ear {
        fn transcribe(&self, wav: &Path, language: &str) -> Result<String> {
            assert_eq!(language, "vi");
            self.1.fetch_add(1, Relaxed);
            let n = hound::WavReader::open(wav)?.duration() as usize / 1000;
            Ok("một hai ba bốn".split(' ').take(n).collect::<Vec<_>>().join(" "))
        }
        fn takes(&self) -> u32 {
            self.0
        }
    }

    #[test]
    fn a_character_speaks_the_language_of_the_video() {
        let v = |id: &str, about: &str, tag: &str| Choice { id: id.into(), about: about.into(), tags: vec![tag.into()], ..Default::default() };
        let all = [v("am", "American man", ""), v("bf", "British woman", ""), v("an", "Vietnamese man", "vi"), v("lan", "Vietnamese woman", "vi"), v("binh", "Vietnamese man", "vi")];
        assert_eq!([in_language(&all, "vi", "am", "an"), in_language(&all, "vi", "bf", "an"), in_language(&all, "vi", "lan", "an")], ["binh", "lan", "lan"]);
        assert_eq!([in_language(&all, "", "am", "bf"), in_language(&all, "", "binh", "bf"), in_language(&all, "vi", "nobody", "an")], ["am", "am", "nobody"]);
    }

    #[test]
    fn what_is_not_clear_is_said_again() {
        let dir = std::env::temp_dir().join(format!("studio-narrator-{}", std::process::id()));
        let say = |takes: u32, voice: &str| {
            let _ = std::fs::remove_dir_all(&dir);
            let ear = Arc::new(Ear(takes, AtomicUsize::new(0)));
            let n = Narrator { voice: &Mumbler, dir: dir.clone(), ear: Some(ear.clone()) };
            let s = studio_domain::script::parse(&format!("title: T\nlanguage: vi\nvoice: {voice}\n---\n== street\nMột hai ba bốn.\n")).unwrap();
            let long = n.speak(&s, &|| true).unwrap()[0].duration;
            // from the cache nobody has to listen
            n.speak(&s, &|| true).unwrap();
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "only the sound and its times are kept");
            (long, ear.1.load(Relaxed))
        };
        // the third take has all four words, so nobody needs a fourth
        assert_eq!(say(5, "x"), (4.0, 3));
        assert_eq!(say(2, "x"), (3.0, 2));
        // switched off, or a voice that says everything in one way
        assert_eq!((say(1, "x"), say(5, "sure")), ((2.0, 0), (2.0, 0)));
        // an old name is said by its new voice, and shares its sounds
        say(1, "old");
        let file = |v: &str| Narrator { voice: &Mumbler, dir: dir.clone(), ear: None }.recorded(&Take { text: "Một".into(), voice: v, speed: 1.0, how: Manner::default(), check: None }).unwrap().0;
        assert_eq!(file("old"), file("new"));
        assert_ne!(file("old"), file("x"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
