//! The plug-ins, played by code. The same question always gets the same answer.
use crate::picture::Picture as Image;
use crate::{fingerprint, list, sound};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};
use studio_domain::files::{self, Source, Stored};
use studio_domain::ports::*;
use studio_domain::storyboard::Storyboard;

/// Seconds for one word at normal speed: with the pauses of a script about 170 words a minute,
/// like the real voices.
pub const WORD: f32 = 0.34;
/// The tone stops before the next word.
const GAP: f32 = 0.04;
const HEAD: f32 = 0.05;
const TAIL: f32 = 0.14;
const RATE: u32 = 8000;

/// Every word takes the same time and is a quiet tone.
pub struct FakeVoice;

impl Voice for FakeVoice {
    fn name(&self) -> &str {
        "fake-voice"
    }
    fn voices(&self) -> Vec<Choice> {
        // the last one speaks Vietnamese
        [("am_michael", ""), ("af_heart", ""), ("vi_truc_ly", "vi")].map(|(v, tag)| Choice { id: v.into(), title: v.into(), tags: tag.split_whitespace().map(String::from).collect(), ..Default::default() }).into()
    }
    fn speak(&self, text: &str, voice: &str, speed: f32) -> Result<Speech> {
        let step = WORD / speed.clamp(0.5, 2.0);
        let words: Vec<(f32, f32)> = (0..text.split_whitespace().count()).map(|i| (HEAD + i as f32 * step, HEAD + (i + 1) as f32 * step - GAP)).collect();
        ensure!(!words.is_empty(), "there is nothing to say");
        // everybody has a tone of their own
        let tone = 180.0 + (fingerprint(0, voice.as_bytes()) % 12) as f32 * 20.0;
        let mut samples = vec![0f32; ((HEAD + words.len() as f32 * step + TAIL) * RATE as f32) as usize];
        for (a, b) in &words {
            for i in (a * RATE as f32) as usize..(b * RATE as f32) as usize {
                let t = i as f32 / RATE as f32;
                let soft = ((t - a) / 0.02).min((b - t) / 0.02).clamp(0.0, 1.0);
                samples[i] = (t * tone * std::f32::consts::TAU).sin() * 0.2 * soft;
            }
        }
        Ok(Speech { samples, sample_rate: RATE, words })
    }
}

/// The real mixer. Beside the sound it writes down what is said in it, for the listener.
pub struct Scribe(pub Arc<studio_audio::Mixer>);

fn said(wav: &Path) -> PathBuf {
    wav.with_extension("said")
}

impl SoundMixer for Scribe {
    fn mix(&self, b: &Storyboard, voice_dir: &Path, out: &Path) -> Result<()> {
        self.0.mix(b, voice_dir, out)?;
        Ok(std::fs::write(said(out), b.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))?)
    }
    fn credits(&self, b: &Storyboard) -> Vec<String> {
        self.0.credits(b)
    }
}

/// Hears exactly what was said, or what a test wants it to hear.
#[derive(Default)]
pub struct FakeListener {
    pub hears: Mutex<Option<String>>,
    /// How often it had to listen.
    pub times: std::sync::atomic::AtomicUsize,
    /// How often a sentence may be said until it is clear; 0 is 1 too.
    pub takes: std::sync::atomic::AtomicU32,
    /// The language it was told the last time.
    pub language: Mutex<String>,
}

impl Listener for FakeListener {
    fn takes(&self) -> u32 {
        self.takes.load(std::sync::atomic::Ordering::Relaxed).max(1)
    }
    fn transcribe(&self, wav: &Path, language: &str) -> Result<String> {
        *self.language.lock().unwrap_or_else(|e| e.into_inner()) = language.into();
        ensure!(wav.exists(), "there is no sound to hear: {}", wav.display());
        self.times.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.hears.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            return Ok(t);
        }
        std::fs::read_to_string(said(wav)).context("nobody knows this sound")
    }
}

/// The articles in tests/articles: name, address, one sentence about it, ---, text.
pub struct FakeFacts {
    pages: Vec<Page>,
}

struct Page {
    title: String,
    url: String,
    about: String,
    text: String,
}

impl FakeFacts {
    pub fn read(dir: &Path) -> Result<Self> {
        let page = |f: PathBuf| -> Result<Page> {
            let t = std::fs::read_to_string(&f)?;
            let (head, text) = t.split_once("\n---\n").with_context(|| format!("{} has no ---", f.display()))?;
            let [title, url, about] = head.lines().collect::<Vec<_>>()[..] else { bail!("{} needs three lines before ---", f.display()) };
            Ok(Page { title: title.into(), url: url.into(), about: about.into(), text: text.trim().into() })
        };
        Ok(Self { pages: list(dir).into_iter().filter(|f| f.extension().is_some_and(|e| e == "txt")).map(page).collect::<Result<_>>()? })
    }
    fn find(&self, name: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.title.eq_ignore_ascii_case(name.trim()))
    }
}

impl FactSource for FakeFacts {
    /// The article with the most of the words comes first.
    fn search(&self, words: &str) -> Result<Vec<(String, String)>> {
        let want: Vec<String> = words.to_lowercase().split_whitespace().map(String::from).collect();
        let score = |p: &Page| { let t = format!("{} {} {}", p.title, p.about, p.text).to_lowercase(); want.iter().filter(|w| t.contains(*w)).count() };
        let mut hits: Vec<(usize, &Page)> = self.pages.iter().map(|p| (score(p), p)).filter(|h| h.0 > 0).collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(hits.into_iter().take(5).map(|(_, p)| (p.title.clone(), p.about.clone())).collect())
    }
    fn titles(&self, names: &[String]) -> Result<Vec<Option<String>>> {
        Ok(names.iter().map(|n| self.find(n).map(|p| p.title.clone())).collect())
    }
    fn page(&self, name: &str) -> Result<Option<(String, String, String)>> {
        Ok(self.find(name).map(|p| (format!("Wikipedia, \"{}\" (CC BY-SA 4.0)", p.title), p.url.clone(), p.text.clone())))
    }
}

/// Two painted pictures for every question.
pub struct FakePictures;

impl PictureSource for FakePictures {
    fn find(&self, words: &str) -> Result<Vec<Picture>> {
        Ok((1..=2)
            .map(|n| Picture { id: format!("File:{words} {n}.png"), title: format!("{words} {n}"), author: "A. Painter".into(), licence: "Public domain".into(), page: "https://example.org/picture".into(), width: 600, height: 800, ..Default::default() })
            .collect())
    }
    fn fetch(&self, p: &Picture) -> Result<Vec<u8>> {
        let seed = fingerprint(0, p.id.as_bytes());
        let (w, h) = (600usize, 800usize);
        let c = |k: u64| (seed >> (k * 8)) as u8;
        // a sky, a ground and a sun: enough to see whether it stands upright and whole
        let sun = (150.0 + c(3) as f32, 200.0);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let near = (x as f32 - sun.0).hypot(y as f32 - sun.1) < 90.0;
                let sky = [c(0) / 2 + 90, c(1) / 2 + 90, 220 - (y / 5) as u8];
                rgb.extend(if near { [250, 220, 90] } else if y < 520 { sky } else { [c(4) / 3 + 40, c(5) / 3 + 70, 50] });
            }
        }
        Image { width: w, height: h, rgb }.png()
    }
    fn site(&self) -> &str {
        "https://example.org"
    }
}

/// Paints a field with somebody in the middle, in colours that come from the words.
#[derive(Default)]
pub struct FakePainter {
    /// Everything that was wanted.
    pub asked: Mutex<Vec<Wanted>>,
    /// And every picture that had to move.
    pub moved: Mutex<Vec<Moving>>,
}

impl Painter for FakePainter {
    fn name(&self) -> &str {
        "fake-painter"
    }
    fn paint(&self, w: &Wanted, go_on: &dyn Fn() -> bool) -> Result<Painted> {
        ensure!(go_on(), "stopped");
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).push(w.clone());
        let seed = fingerprint(w.seed, w.words.as_bytes());
        let c = |k: u64| (seed >> (k * 8)) as u8;
        let (width, height) = (w.width as usize / 4, w.height as usize / 4);
        let paint = |back: [u8; 3], front: [u8; 3]| {
            let inside = |x: usize, y: usize| (width * 2 / 5..width * 3 / 5).contains(&x) && y > height * 3 / 10;
            let rgb = (0..width * height).flat_map(|i| if inside(i % width, i / width) { front } else { back }).collect();
            Image { width, height, rgb }.png()
        };
        let figure = if w.large > 0 && !w.face { paint([0; 3], [255; 3])? } else { vec![] };
        Ok(Painted { picture: paint([c(0) / 2 + 60, c(1) / 2 + 60, c(2) / 2 + 60], [c(3), 40, 40])?, figure })
    }
    fn can_move(&self) -> Result<()> {
        Ok(())
    }
    /// A black, a red and a white drawing; the red one stays a little longer.
    fn moves(&self, m: &Moving, go_on: &dyn Fn() -> bool) -> Result<Moved> {
        ensure!(go_on(), "stopped");
        self.moved.lock().unwrap_or_else(|e| e.into_inner()).push(m.clone());
        let (width, height) = (m.width as usize / 4, m.height as usize / 4);
        let one = |c: [u8; 3]| Image { width, height, rgb: c.repeat(width * height) }.png();
        Ok(Moved { drawings: vec![one([0; 3])?, one([255, 0, 0])?, one([255; 3])?], shown: vec![0, 1, 1, 2] })
    }
}

/// What is known about a finished film. It is written into the file instead of the film.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Film {
    pub width: i32,
    pub height: i32,
    pub fps: u32,
    pub frames: usize,
    /// Of all frames in their order: one other point gives another number.
    pub fingerprint: u64,
    pub black: usize,
    /// Most frames in a row that are the same.
    pub still: usize,
    pub sound: Option<sound::Sound>,
    /// The words in its sound.
    pub said: String,
}

/// Name -> the file, and when it came (seconds since 1970).
type Shelf = Mutex<BTreeMap<String, (Vec<u8>, u64)>>;

/// Keeps files in a place without paths, as S3 and R2 are. Whoever builds a path from a name, instead
/// of asking for the file, finds nothing here.
#[derive(Default)]
pub struct FarFiles {
    films: Shelf,
    pictures: Arc<Shelf>,
}

impl FarFiles {
    /// An empty store with the same pictures as another one: studios share their art engine, and that
    /// looks for pictures in one place.
    pub fn with_pictures_of(other: &Self) -> Self {
        Self { pictures: other.pictures.clone(), ..Default::default() }
    }
    fn shelf(&self, name: &str) -> Result<MutexGuard<'_, BTreeMap<String, (Vec<u8>, u64)>>> {
        files::steps(name)?;
        let s = if name.split('/').next() == Some(files::PICTURES) { &self.pictures } else { &self.films };
        Ok(s.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// Is it this file, or a file in this folder? "a/emu" is not the folder of "a/emu-war/1.mp4".
fn within(name: &str, folder: &str) -> bool {
    name.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

impl Files for FarFiles {
    fn put(&self, name: &str, file: &Path) -> Result<()> {
        self.write(name, &std::fs::read(file).with_context(|| file.display().to_string())?)
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<()> {
        ensure!(files::steps(name)? > 1, "'{name}' is a folder");
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        self.shelf(name)?.insert(name.into(), (bytes.into(), now));
        Ok(())
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.shelf(name)?.get(name).map(|f| f.0.clone()))
    }
    fn take(&self, name: &str, to: &Path) -> Result<bool> {
        let Some(bytes) = self.read(name)? else { return Ok(false) };
        std::fs::write(to, bytes)?;
        Ok(true)
    }
    fn list(&self, folder: &str) -> Result<Vec<Stored>> {
        Ok(self.shelf(folder)?.iter().filter(|f| f.0 != folder && within(f.0, folder)).map(|(n, f)| Stored { name: n.clone(), bytes: f.0.len() as u64, changed: f.1 }).collect())
    }
    fn rename(&self, folder: &str, to: &str) -> Result<()> {
        ensure!(files::steps(folder)? > 1 && files::steps(to)? > 1, "that is too much at once");
        ensure!(self.list(to)?.is_empty(), "there are files in {to} already");
        let mut all = self.shelf(folder)?;
        for old in all.keys().filter(|n| *n != folder && within(n, folder)).cloned().collect::<Vec<_>>() {
            let f = all.remove(&old).unwrap_or_default();
            all.insert(format!("{to}{}", &old[folder.len()..]), f);
        }
        Ok(())
    }
    fn remove(&self, name: &str) -> Result<()> {
        ensure!(files::steps(name)? > 1, "'{name}' is too much at once");
        self.shelf(name)?.retain(|n, _| !within(n, name));
        Ok(())
    }
    fn source(&self, name: &str, save_as: Option<&str>) -> Result<Option<Source>> {
        let there = self.shelf(name)?.contains_key(name);
        Ok(there.then(|| Source::Link(format!("{}/{name}{}", self.site(), save_as.map(|n| format!("?as={n}")).unwrap_or_default()))))
    }
    fn site(&self) -> &str {
        "https://far.example.org"
    }
}

/// Counts and measures instead of encoding.
#[derive(Default, Clone)]
pub struct FakeEncoder {
    films: Arc<Mutex<Vec<(PathBuf, Film)>>>,
    images: Arc<Mutex<Vec<(PathBuf, (i32, i32))>>>,
}

impl FakeEncoder {
    /// The finished films, in the order in which they were made.
    pub fn films(&self) -> Vec<Film> {
        self.films.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|f| f.1.clone()).collect()
    }
    /// The saved pictures: name of the file, and size.
    pub fn images(&self) -> Vec<(String, (i32, i32))> {
        self.images.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|i| (i.0.file_name().unwrap_or_default().to_string_lossy().into(), i.1)).collect()
    }
}

struct Sink {
    out: PathBuf,
    film: Film,
    last: u64,
    run: usize,
    films: Arc<Mutex<Vec<(PathBuf, Film)>>>,
}

impl Encoder for FakeEncoder {
    fn open(&self, out: &Path, (width, height): (i32, i32), fps: u32, audio: Option<&Path>) -> Result<Box<dyn FrameSink>> {
        ensure!(width % 2 == 0 && height % 2 == 0, "a video needs even sizes, not {width}x{height}");
        if let Some(a) = audio {
            ensure!(a.exists(), "the sound is missing: {}", a.display());
        }
        std::fs::write(out, "not finished")?;
        // the sound is gone when the film is measured
        let film = Film { width, height, fps, sound: audio.map(sound::measure).transpose()?, said: audio.and_then(|a| std::fs::read_to_string(said(a)).ok()).unwrap_or_default(), ..Default::default() };
        Ok(Box::new(Sink { out: out.into(), film, last: 0, run: 0, films: self.films.clone() }))
    }
}

impl ImageFiles for FakeEncoder {
    /// A small PNG, whatever the name of the file says.
    fn save_image(&self, f: &Frame, out: &Path) -> Result<()> {
        std::fs::write(out, Image::small(f, 180).png()?)?;
        self.images.lock().unwrap_or_else(|e| e.into_inner()).push((out.into(), (f.width, f.height)));
        Ok(())
    }
    /// The writer of the tests sees nothing anyway.
    fn smaller(&self, picture: &[u8], _: u32) -> Result<Vec<u8>> {
        Ok(picture.to_vec())
    }
}

impl FakeEncoder {
    fn film(file: &Path) -> Result<Film> {
        serde_json::from_slice(&std::fs::read(file).with_context(|| file.display().to_string())?).context("this film was not finished")
    }
}

impl Meter for FakeEncoder {
    /// Not the sound itself: the listener only needs the words.
    fn sound(&self, film: &Path, wav: &Path) -> Result<()> {
        std::fs::write(said(wav), Self::film(film)?.said)?;
        Ok(std::fs::write(wav, "the sound of a film")?)
    }
    fn probe(&self, file: &Path) -> Result<MediaFacts> {
        let f = Self::film(file)?;
        let s = f.sound.clone().unwrap_or_default();
        let secs = |n: usize| n as f32 / f.fps.max(1) as f32;
        Ok(MediaFacts {
            duration: secs(f.frames),
            width: f.width,
            height: f.height,
            loudness: s.loudness,
            true_peak: s.peak,
            black_seconds: secs(f.black),
            longest_freeze: secs(f.still),
            longest_silence: s.longest_silence,
        })
    }
}

impl FrameSink for Sink {
    fn push(&mut self, f: &Frame) -> Result<()> {
        ensure!((f.width, f.height) == (self.film.width, self.film.height), "a frame has another size than the film: {}x{}", f.width, f.height);
        ensure!(f.rgba.len() == (f.width * f.height * 4) as usize, "a frame is not complete");
        let one = fingerprint(0, &f.rgba);
        self.run = if self.film.frames > 0 && one == self.last { self.run + 1 } else { 0 };
        self.last = one;
        self.film.still = self.film.still.max(self.run);
        self.film.black += usize::from(f.rgba.chunks_exact(4).all(|p| p[0].max(p[1]).max(p[2]) < 20));
        self.film.fingerprint = fingerprint(self.film.fingerprint, &one.to_le_bytes());
        self.film.frames += 1;
        Ok(())
    }
    fn finish(self: Box<Self>) -> Result<()> {
        let Self { out, film, films, .. } = *self;
        std::fs::write(&out, serde_json::to_vec_pretty(&film)?)?;
        films.lock().unwrap_or_else(|e| e.into_inner()).push((out, film));
        Ok(())
    }
}

/// A list of parts that can be read and changed; nothing happens behind it.
pub struct FakePlugs {
    parts: Mutex<Vec<Part>>,
}

impl Default for FakePlugs {
    fn default() -> Self {
        let plug = |id: &str| Plug { id: id.into(), name: id.into(), cost: "free".into(), fields: vec![Field { id: "model".into(), name: "Model".into(), value: "small".into(), ..Default::default() }], ..Default::default() };
        let part = |id: &str, optional: bool| Part { id: id.into(), name: id.into(), chosen: "fake".into(), optional, plugs: vec![plug("fake"), plug("other")], ..Default::default() };
        Self { parts: Mutex::new(vec![part("writer", true), part("translator", true), part("facts", true), part("pictures", true), part("listener", true), part("voice", false), part("encoder", false)]) }
    }
}

impl Plugs for FakePlugs {
    fn parts(&self) -> Vec<Part> {
        self.parts.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn choose(&self, part: &str, plug: &str) -> Result<()> {
        let mut l = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        let p = l.iter_mut().find(|p| p.id == part).context("there is no such part")?;
        ensure!(plug == "none" && p.optional || p.plugs.iter().any(|x| x.id == plug), "'{plug}' cannot do this");
        p.chosen = plug.into();
        Ok(())
    }
    fn set(&self, plug: &str, field: &str, value: &str) -> Result<()> {
        let mut l = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        let mut n = 0;
        for f in l.iter_mut().flat_map(|p| &mut p.plugs).filter(|p| p.id == plug).flat_map(|p| &mut p.fields).filter(|f| f.id == field) {
            f.value = value.into();
            n += 1;
        }
        ensure!(n > 0, "there is no such setting");
        Ok(())
    }
    fn test(&self, part: &str, plug: &str) -> Result<String> {
        ensure!(self.parts().iter().any(|p| p.id == part && p.plugs.iter().any(|x| x.id == plug)), "there is nothing to test");
        Ok("It works.".into())
    }
    fn fetch(&self, _: &str) -> Result<()> {
        bail!("this plug-in has nothing to download")
    }
}
