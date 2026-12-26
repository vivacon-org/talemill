//! Storyboard -> film: many cores draw, one file is written.
use anyhow::{Error, Result, anyhow};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard};
use studio_domain::ports::{Artist, Encoder, Frame};
use studio_domain::storyboard::{Aspect, Storyboard};

/// Hears 0..1 and answers false to stop.
pub type Progress<'a> = &'a (dyn Fn(f32) -> bool + Sync);

/// Frames that may wait for the encoder; more would only fill the memory.
const AHEAD: usize = 120;
/// Frames in a row that one core draws. Neighbours share most of their parts, so it is quicker
/// than when ten cores need the same new part at the same moment.
const ROW: usize = 6;

/// Between the cores that draw and the one that writes. A core that is free takes the next few
/// frames; they are put into order here. (They were drawn in groups before, and every group
/// waited for the slowest core.)
#[derive(Default)]
struct Line {
    state: Mutex<State>,
    changed: Condvar,
    todo: AtomicUsize,
}

#[derive(Default)]
struct State {
    ready: BTreeMap<usize, Frame>,
    /// The frame that the file wants next.
    next: usize,
    /// Why nobody needs to go on.
    end: Option<Error>,
    over: bool,
}

impl Line {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn wait<'a>(&self, s: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed.wait(s).unwrap_or_else(|e| e.into_inner())
    }
    fn stop(&self, why: Error) {
        let mut s = self.lock();
        s.over = true;
        s.end.get_or_insert(why);
        self.changed.notify_all();
    }

    /// One core: draws whatever is next until there is nothing left.
    fn draw(&self, total: usize, one: &dyn Fn(usize) -> Result<Frame>) {
        // a core that breaks must not let the others wait for its frame
        struct Alarm<'a>(&'a Line);
        impl Drop for Alarm<'_> {
            fn drop(&mut self) {
                if std::thread::panicking() {
                    self.0.stop(anyhow!("a frame could not be drawn"));
                }
            }
        }
        let _alarm = Alarm(self);
        let rows = std::iter::from_fn(|| Some(self.todo.fetch_add(ROW, Relaxed)).filter(|i| *i < total));
        for i in rows.flat_map(|i| i..(i + ROW).min(total)) {
            let mut s = self.lock();
            while !s.over && i >= s.next + AHEAD {
                s = self.wait(s);
            }
            if s.over {
                return;
            }
            drop(s);
            match one(i) {
                Ok(f) => {
                    self.lock().ready.insert(i, f);
                    self.changed.notify_all();
                }
                Err(e) => return self.stop(e),
            }
        }
    }

    /// The next frame in the right order; None when somebody stopped.
    fn take(&self, i: usize) -> Option<Frame> {
        let mut s = self.lock();
        loop {
            if s.over {
                return None;
            }
            if let Some(f) = s.ready.remove(&i) {
                s.next = i + 1;
                drop(s);
                self.changed.notify_all();
                return Some(f);
            }
            s = self.wait(s);
        }
    }
}

pub struct FilmMaker<'a> {
    pub artist: &'a dyn Artist,
    pub encoder: &'a dyn Encoder,
    pub fps: u32,
}

/// Where a film goes, and what it looks like from outside.
pub struct Reel<'a> {
    pub dir: &'a Path,
    pub slug: &'a str,
    pub aspect: Aspect,
    /// 1 = the size the platforms want.
    pub scale: f32,
}

impl Reel<'_> {
    /// Words in another language make another file.
    fn name(&self, b: &Storyboard) -> String {
        match b.meta.get("language") {
            Some(l) => format!("{}-{l}", self.aspect.name()),
            None => self.aspect.name().to_string(),
        }
    }
    /// Encoders want even numbers.
    fn size(&self) -> (i32, i32) {
        let (w, h) = self.aspect.size();
        (((w as f32 * self.scale) as i32) & !1, ((h as f32 * self.scale) as i32) & !1)
    }
}

impl FilmMaker<'_> {
    /// The old film stays until the new one is complete.
    pub fn make(&self, r: &Reel, b: &Storyboard, wav: &Path, progress: Progress) -> Result<PathBuf> {
        let name = r.name(b);
        let (part, done) = (r.dir.join(format!(".new-{name}.mp4")), r.dir.join(format!("{}-{name}.mp4", r.slug)));
        let total = (b.duration * self.fps as f32) as usize;
        let mut sink = self.encoder.open(&part, r.size(), self.fps, Some(wav))?;
        // drawing and encoding overlap
        let line = Line::default();
        let one = |i: usize| Ok(self.encoder.pack(self.frame(b, r.aspect, i, r.scale)?));
        std::thread::scope(|s| {
            for _ in 0..rayon::current_num_threads() {
                s.spawn(|| line.draw(total, &one));
            }
            for i in 0..total {
                if i % self.fps.max(1) as usize == 0 && !progress(i as f32 / total as f32) {
                    line.stop(anyhow!("stopped"));
                }
                let Some(f) = line.take(i) else { break };
                if let Err(e) = sink.push(&f) {
                    line.stop(e);
                }
            }
        });
        if let Some(e) = line.lock().end.take() {
            return Err(e);
        }
        sink.finish()?;
        std::fs::rename(&part, &done)?;
        Ok(done)
    }

    /// Draws and throws away: for measuring the art engine.
    pub fn draw_only(&self, b: &Storyboard, aspect: Aspect, secs: f32) -> Result<usize> {
        let n = (secs * self.fps as f32) as usize;
        (0..n).into_par_iter().try_for_each(|i| self.frame(b, aspect, i, 1.0).map(|_| ()))?;
        Ok(n)
    }

    fn frame(&self, b: &Storyboard, aspect: Aspect, i: usize, scale: f32) -> Result<Frame> {
        self.artist.frame(b, aspect, i as f32 / self.fps as f32, scale)
    }
}
