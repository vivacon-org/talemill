//! A studio made of fakes. It proves with code what an AI would only guess: no model, no
//! network, no tokens, and always the same answer. Real are the art engine, the sound mixer,
//! the database, the packs and every rule between them.
pub mod case;
pub mod fakes;
pub mod picture;
pub mod sound;
pub mod writer;

use anyhow::{Context, Result};
use fakes::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak};
use studio_app::slot::Slot;
use studio_app::{Episode, Studio};
use studio_art::Theatre;
use studio_domain::channel::Channel;
use studio_domain::ports::{Artist, Files, Frame};
use studio_domain::script::{self, Args};
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_domain::style::Style;
use writer::ScriptedWriter;

/// The channel of every test.
pub const CHANNEL: &str = "test";

/// The folder of the project, for Rust tests.
pub fn project() -> PathBuf {
    let up = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    up.canonicalize().unwrap_or(up)
}

pub struct Kit {
    pub studio: Studio,
    /// What was asked, when somebody writes.
    pub writer: Option<Arc<ScriptedWriter>>,
    pub encoder: FakeEncoder,
    pub listener: Arc<FakeListener>,
    /// Films and pictures; they are in no folder.
    pub far: Arc<FarFiles>,
    // after the studio: the last one takes the folder away
    _common: Arc<Common>,
}

impl Kit {
    /// A studio in which nobody writes: the rules do everything.
    pub fn new() -> Result<Self> {
        Self::at(&project(), None)
    }
    pub fn written_by(w: ScriptedWriter) -> Result<Self> {
        Self::at(&project(), Some(w))
    }
    pub fn at(project: &Path, writer: Option<ScriptedWriter>) -> Result<Self> {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let common = Common::get(project)?;
        // its own folder, so that no test writes into output/ or .cache/ of the project
        let root = common.dir.join(format!("studio-{}", COUNT.fetch_add(1, Relaxed)));
        copy(&project.join("packs"), &root.join("packs"))?;
        link(&project.join("assets"), &root.join("assets"))?;
        let writer = writer.map(Arc::new);
        let slot = || writer.clone().map(|w| Slot::from(w as Arc<dyn studio_domain::ports::Writer>)).unwrap_or_default();
        let far = Arc::new(FarFiles::with_pictures_of(&common.pictures));
        let (encoder, listener) = (FakeEncoder::default(), Arc::new(FakeListener::default()));
        let mixer = Arc::new(studio_audio::Mixer::load(&root.join("assets"))?);
        // the real database, in memory: every studio has its own
        let db = Arc::new(ledger_sqlite::Sqlite::open(Path::new(":memory:"))?);
        let studio = Studio {
            fps: 10,
            voice: Box::new(FakeVoice),
            listener: Slot::from(listener.clone() as Arc<dyn studio_domain::ports::Listener>),
            writer: slot(),
            translator: slot(),
            facts: Slot::from(Arc::new(FakeFacts::read(&project.join("tests/articles"))?) as Arc<dyn studio_domain::ports::FactSource>),
            pictures: Slot::from(Arc::new(FakePictures) as Arc<dyn studio_domain::ports::PictureSource>),
            artist: Box::new(Shared(common.theatre.clone())),
            painter: Slot::from(Arc::new(FakePainter::default()) as Arc<dyn studio_domain::ports::Painter>),
            mixer: Arc::new(Scribe(mixer.clone())),
            sounds: mixer,
            encoder: Arc::new(encoder.clone()),
            images: Arc::new(encoder.clone()),
            meter: Arc::new(encoder.clone()),
            plugs: Box::new(FakePlugs::default()),
            clock: Default::default(),
            teller: Some(Arc::new(studio_sim::Lab)),
            library: db.clone(),
            files: far.clone(),
            ledger: Some(db),
            root,
        };
        studio.save_channel(Channel { id: CHANNEL.into(), name: "Test".into(), ..Default::default() })?;
        Ok(Self { studio, writer, encoder, listener, far, _common: common })
    }

    pub fn channel(&self) -> Result<Channel> {
        self.studio.channel(CHANNEL)
    }

    /// A script as a video of the test channel.
    pub fn open(&self, slug: &str, text: &str) -> Result<Episode> {
        self.studio.save_script(CHANNEL, slug, &script::parse(text)?)?;
        self.studio.open_video(CHANNEL, slug)
    }

    /// The same art engine, but it has drawn nothing yet.
    pub fn new_artist(&self) -> Result<Theatre> {
        Ok(Theatre::load(&self.studio.root)?.with_pictures(self.far.clone()))
    }

    /// The files that are kept for a video.
    pub fn kept(&self, e: &Episode) -> Vec<String> {
        let all = self.far.list(&e.place).unwrap_or_default();
        all.iter().filter_map(|f| f.name.strip_prefix(&format!("{}/", e.place)).map(String::from)).collect()
    }
    pub fn has(&self, e: &Episode, file: &str) -> bool {
        self.kept(e).iter().any(|f| f == file)
    }
    /// One of them.
    pub fn read(&self, e: &Episode, file: &str) -> Result<Vec<u8>> {
        self.far.read(&e.file(file))?.with_context(|| format!("{file} is not there"))
    }

    /// Every file in a folder of this studio, with the folders before it.
    pub fn files(&self, folder: &str) -> Vec<String> {
        fn walk(d: &Path, out: &mut Vec<PathBuf>) {
            for f in list(d) {
                if f.is_dir() { walk(&f, out) } else { out.push(f) }
            }
        }
        let (dir, mut out) = (self.studio.root.join(folder), vec![]);
        walk(&dir, &mut out);
        out.iter().filter_map(|f| f.strip_prefix(&dir).ok()?.to_str().map(String::from)).collect()
    }
}

/// A question that no test expected must not be lost, also where the studio goes on without
/// an answer.
impl Drop for Kit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.studio.root);
        let lost = self.writer.as_ref().map(|w| w.unexpected()).unwrap_or_default();
        if !lost.is_empty() && !std::thread::panicking() {
            panic!("the writer was asked something that the test does not know:\n{}", lost.join("\n---\n"));
        }
    }
}

/// What all studios of a program share: one art engine is enough, it keeps many pictures.
struct Common {
    project: PathBuf,
    dir: PathBuf,
    theatre: Arc<Theatre>,
    pictures: Arc<FarFiles>,
}

impl Common {
    fn get(project: &Path) -> Result<Arc<Self>> {
        static NOW: Mutex<Weak<Common>> = Mutex::new(Weak::new());
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = now.upgrade().filter(|c| c.project == project) {
            return Ok(c);
        }
        let dir = std::env::temp_dir().join(format!("video-studio-test-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed)));
        std::fs::create_dir_all(&dir)?;
        for d in ["packs", "assets"] {
            link(&project.join(d), &dir.join(d))?;
        }
        let pictures = Arc::new(FarFiles::default());
        let c = Arc::new(Self { project: project.into(), theatre: Arc::new(Theatre::load(&dir)?.with_pictures(pictures.clone())), pictures, dir });
        *now = Arc::downgrade(&c);
        Ok(c)
    }
}

impl Drop for Common {
    fn drop(&mut self) {
        // links are removed, not what they lead to
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct Shared(Arc<Theatre>);

impl Artist for Shared {
    fn rest(&self) {
        self.0.rest();
    }
    fn frame(&self, b: &Storyboard, a: Aspect, t: f32, scale: f32) -> Result<Frame> {
        self.0.frame(b, a, t, scale)
    }
    fn vocabulary(&self) -> (Vec<String>, Vec<String>) {
        self.0.vocabulary()
    }
    fn thumbnail(&self, b: &Storyboard, a: Aspect, scale: f32) -> Result<Frame> {
        self.0.thumbnail(b, a, scale)
    }
    fn portrait(&self, kind: &str, args: &Args, style: &Style, size: u32) -> Result<Vec<u8>> {
        self.0.portrait(kind, args, style, size)
    }
    fn jpeg(&self, f: &Frame, quality: u32) -> Result<Vec<u8>> {
        self.0.jpeg(f, quality)
    }
}

/// What is in a folder, always in the same order.
pub fn list(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
    v.sort();
    v
}

/// The packs are copied, not linked: a test may save a style.
fn copy(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for f in list(from) {
        let new = to.join(f.file_name().unwrap_or_default());
        if f.is_dir() { copy(&f, &new)? } else { std::fs::copy(&f, &new).map(|_| ())? }
    }
    Ok(())
}

fn link(from: &Path, to: &Path) -> Result<()> {
    #[cfg(unix)]
    std::os::unix::fs::symlink(from, to).with_context(|| to.display().to_string())?;
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(from, to).with_context(|| to.display().to_string())?;
    Ok(())
}

/// A number for some bytes: the same bytes give the same number, on every computer.
pub fn fingerprint(before: u64, bytes: &[u8]) -> u64 {
    // eight at a time: a frame has millions
    let mut c = bytes.chunks_exact(8);
    let h = c.by_ref().fold(before ^ 0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from_le_bytes(b.try_into().unwrap_or_default())).wrapping_mul(0x0100_0000_01b3).rotate_left(23));
    c.remainder().iter().fold(h, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
}
