//! The use cases of the studio. Knows only the ports, never a plug-in.
//!
//! `Studio` holds the plug-ins and is the front door for the server and the command line.
//! The work is done by small parts that get only the ports they need: `narrator` speaks,
//! `film` draws, `inspector` checks, `publisher` packs, `production` puts them together.
pub mod archive;
pub mod audience;
pub mod bench;
pub mod channels;
pub mod claims;
pub mod clock;
mod computed;
pub mod draft;
mod editor;
pub mod episode;
pub mod faults;
pub mod film;
pub mod folders;
mod hints;
mod ideas;
pub mod inspector;
pub mod kinds;
pub mod lessons;
pub mod long;
mod memory;
pub mod narrator;
mod notes;
pub mod polish;
pub mod posts;
pub mod production;
pub mod publisher;
pub mod rehearsal;
pub mod research;
pub mod sheet;
pub mod slot;
mod staging;
mod store;
pub mod story;
pub mod subtitles;
pub mod topics;
mod trash;
pub mod viewer;
mod wording;
pub mod write;

pub use episode::Episode;

use anyhow::{Result, bail, ensure};
use film::{FilmMaker, Progress, Reel, format_of};
use inspector::Inspector;
use narrator::Narrator;
use publisher::Publisher;
use slot::Slot;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use store::Workroom;
use studio_domain::compile::{LineTiming, compile};
use studio_domain::lint::Level;
use studio_domain::ports::*;
use studio_domain::review::{Report, Sample};
use studio_domain::script::Script;
use studio_domain::storyboard::{Aspect, Storyboard};

pub struct Studio {
    pub root: PathBuf,
    pub fps: u32,
    pub voice: Box<dyn Voice>,
    pub listener: Slot<dyn Listener>,
    pub writer: Slot<dyn Writer>,
    /// Writes the subtitles in other languages.
    pub translator: Slot<dyn Writer>,
    pub facts: Slot<dyn FactSource>,
    pub pictures: Slot<dyn PictureSource>,
    /// Tells what the physics engine works out, for the kinds that need no writer.
    pub teller: Option<Arc<dyn Teller>>,
    pub artist: Box<dyn Artist>,
    pub mixer: Arc<dyn SoundMixer>,
    /// The music and the effects that a script can name.
    pub sounds: Arc<dyn SoundLibrary>,
    pub encoder: Arc<dyn Encoder>,
    pub images: Arc<dyn ImageFiles>,
    pub meter: Arc<dyn Meter>,
    /// Shows and changes the plug-ins above.
    pub plugs: Box<dyn Plugs>,
    pub clock: Arc<clock::Clock>,
    /// Channels, topics, videos, subtitles and choices: what everybody shares.
    pub library: Arc<dyn Library>,
    /// Films and real pictures: what is too big for the library.
    pub files: Arc<dyn Files>,
    /// Remembers jobs, posts and numbers.
    pub ledger: Option<Arc<dyn Ledger>>,
}

/// The parts, each with the ports it needs and no others.
impl Studio {
    pub fn narrator(&self) -> Narrator<'_> {
        Narrator { voice: self.voice.as_ref(), dir: self.voice_dir() }
    }
    pub fn film_maker(&self) -> FilmMaker<'_> {
        FilmMaker { artist: self.artist.as_ref(), encoder: self.encoder.as_ref(), fps: self.fps }
    }
    pub fn inspector(&self) -> Inspector<'_> {
        Inspector { artist: self.artist.as_ref(), meter: self.meter.as_ref(), listener: self.listener.as_ref() }
    }
    pub fn publisher(&self) -> Publisher<'_> {
        Publisher { artist: self.artist.as_ref(), images: self.images.as_ref(), mixer: self.mixer.as_ref(), files: self.files.as_ref() }
    }
    fn workroom(&self) -> Result<Workroom> {
        Workroom::open(&self.root)
    }
}

/// The steps from a script to the files.
impl Studio {
    pub fn voice_dir(&self) -> PathBuf {
        self.root.join(".cache/voice")
    }

    /// Speaks every line. A line that did not change comes from the cache.
    pub fn speak(&self, s: &Script) -> Result<Vec<LineTiming>> {
        self.speak_while(s, &|| true)
    }

    /// The same, until "go_on" says no.
    pub fn speak_while(&self, s: &Script, go_on: &dyn Fn() -> bool) -> Result<Vec<LineTiming>> {
        self.narrator().speak(s, go_on)
    }

    /// Script -> storyboard, without a complaint about mistakes: for previews.
    pub fn board(&self, e: &Episode) -> Result<Storyboard> {
        Ok(compile(&e.script, &self.speak(&e.script)?, &e.style))
    }

    /// Script -> storyboard, saved next to the video.
    pub fn plan(&self, e: &Episode) -> Result<Storyboard> {
        let bad: Vec<_> = self.lint(e).into_iter().filter(|f| f.level == Level::Error).map(|f| f.message).collect();
        if !bad.is_empty() {
            bail!("{}:\n  {}", e.slug, bad.join("\n  "));
        }
        let b = self.board(e)?;
        self.keep_board(e, &b)?;
        Ok(b)
    }

    pub fn keep_board(&self, e: &Episode, b: &Storyboard) -> Result<()> {
        self.files.write(&e.file("storyboard.json"), &serde_json::to_vec(b)?)
    }

    /// The sound of a storyboard, as a file of this computer.
    pub fn sound_to(&self, b: &Storyboard, wav: &Path) -> Result<()> {
        self.mixer.mix(b, &self.voice_dir(), wav)
    }

    /// One film with its sound, and nothing else. Answers its name.
    pub fn render(&self, e: &Episode, b: &Storyboard, aspect: Aspect, scale: f32, progress: Progress) -> Result<String> {
        let room = self.workroom()?;
        let (wav, name) = (room.file("sound.wav"), e.film(&format_of(aspect, b)));
        self.sound_to(b, &wav)?;
        let film = self.film_maker().make(&Reel { dir: room.dir(), slug: &e.slug, aspect, scale }, b, &wav, progress)?;
        self.files.put(&name, &film)?;
        Ok(name)
    }

    /// Everything around the video: captions, thumbnails, upload text.
    pub fn package(&self, e: &Episode, b: &Storyboard) -> Result<()> {
        self.publisher().package(e, b, &self.workroom()?)?;
        self.package_languages(e, b)
    }

    /// Frames side by side, to look at a video in one glance.
    pub fn sheet(&self, b: &Storyboard, aspect: Aspect, times: &[f32], cols: usize, scale: f32, out: &Path) -> Result<()> {
        self.images.save_image(&sheet::sheet(self.artist.as_ref(), b, aspect, times, cols, scale)?, out)
    }

    /// Measures the finished file and samples the picture twice a second.
    pub fn check(&self, e: &Episode, b: &Storyboard, aspect: Aspect) -> Result<Report> {
        Ok(self.check_all(e, b, &[aspect])?.remove(0))
    }

    /// Tall and wide have the same sound, so it is listened to only once.
    pub fn check_all(&self, e: &Episode, b: &Storyboard, aspects: &[Aspect]) -> Result<Vec<Report>> {
        let (i, room) = (self.inspector(), self.workroom()?);
        // FFmpeg and the listener want files of this computer
        let here = |name: String| {
            let to = room.file(name.rsplit('/').next().unwrap_or(&name));
            ensure!(self.files.take(&name, &to)?, "{name} is not there: make the video first");
            Ok(to)
        };
        let films = aspects.iter().map(|a| i.film(&here(e.film(a.name()))?)).collect::<Result<Vec<_>>>()?;
        let heard = i.heard(&here(e.file("sound.wav"))?)?;
        aspects
            .iter()
            .zip(films)
            .map(|(a, film)| {
                let r = i.judge(&e.script, b, *a, &film, heard.as_deref())?;
                self.keep_report(e, *a, &r)?;
                Ok(r)
            })
            .collect()
    }

    fn keep_report(&self, e: &Episode, a: Aspect, r: &Report) -> Result<()> {
        self.files.write(&e.file(&format!("report-{}.txt", a.name())), r.text().as_bytes())?;
        self.files.write(&e.file(&format!("report-{}.json", a.name())), &serde_json::to_vec_pretty(r)?)
    }

    /// The same review without a finished video: only script, pace and picture.
    pub fn check_plan(&self, e: &Episode, b: &Storyboard, aspect: Aspect) -> Result<Report> {
        self.inspector().plan(&e.script, b, aspect)
    }

    pub(crate) fn samples(&self, b: &Storyboard, aspect: Aspect) -> Result<Vec<Sample>> {
        self.inspector().samples(b, aspect)
    }
}
