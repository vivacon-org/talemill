//! What a running job tells the page, and how the page stops it.
use super::queue::{Jobs, Taken};
use super::steps;
use anyhow::{Result, ensure};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use studio_api::{Job, Mark, Step};
use studio_app::audience::Audience;
use studio_app::production::Watch;
use studio_app::rehearsal::Rehearsal;
use studio_domain::script::Script;
use studio_domain::storyboard::Aspect;

/// Four times a second is enough for the eye.
const BLINK: Duration = Duration::from_millis(250);

pub struct Desk<'a> {
    jobs: &'a Jobs,
    pub id: u64,
    stop: Arc<AtomicBool>,
    /// When the step that is being done began.
    began: Mutex<Instant>,
    /// When the growing text was shown the last time.
    shown: Mutex<Instant>,
    /// A step that is done beside the others.
    aside: Mutex<Option<&'static str>>,
}

fn open<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl<'a> Desk<'a> {
    pub fn new(jobs: &'a Jobs, t: &Taken) -> Self {
        Self { jobs, id: t.id, stop: t.stop.clone(), began: Mutex::new(Instant::now()), shown: Mutex::new(Instant::now()), aside: Mutex::default() }
    }

    fn change(&self, f: impl FnOnce(&mut Job)) {
        self.jobs.change(self.id, f);
    }

    /// Nobody said stop.
    pub fn wanted(&self) -> bool {
        !self.stop.load(Relaxed)
    }
    pub fn go_on(&self) -> Result<()> {
        ensure!(self.wanted(), "stopped");
        Ok(())
    }

    /// Seconds since the step began; the next one begins now.
    fn lap(&self) -> f32 {
        std::mem::replace(&mut *open(&self.began), Instant::now()).elapsed().as_secs_f32()
    }

    /// Starts a step; the ones before it are done.
    pub fn step(&self, name: &str) -> Result<()> {
        self.go_on()?;
        let took = self.lap();
        let aside = *open(&self.aside);
        self.change(|j| {
            j.progress = 0.0;
            j.seconds += took;
            for s in j.steps.iter_mut().filter(|s| s.mark == Mark::Doing && aside != Some(s.name.as_str())) {
                s.seconds += took;
            }
            let at = j.steps.iter().position(|s| s.name == name).unwrap_or(0);
            for (i, s) in j.steps.iter_mut().enumerate().filter(|(_, s)| aside != Some(s.name.as_str())) {
                s.mark = if i < at { Mark::Done } else if i == at { Mark::Doing } else { Mark::Waiting };
            }
        });
        Ok(())
    }

    /// Does a step while the others go on. Its time is its own.
    pub fn beside<T>(&self, name: &'static str, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        *open(&self.aside) = Some(name);
        self.change(|j| {
            if !j.steps.iter().any(|s| s.name == name) {
                let at = j.steps.iter().position(|s| s.mark == Mark::Doing).map_or(j.steps.len(), |i| i + 1);
                j.steps.insert(at, Step { name: name.into(), ..Default::default() });
            }
            for s in j.steps.iter_mut().filter(|s| s.name == name) {
                s.mark = Mark::Doing;
            }
        });
        let r = work();
        self.change(|j| {
            for s in j.steps.iter_mut().filter(|s| s.name == name) {
                s.mark = Mark::Done;
                s.seconds += start.elapsed().as_secs_f32();
            }
        });
        *open(&self.aside) = None;
        r
    }

    pub fn note_at(&self, name: &str, text: &str) -> bool {
        self.change(|j| {
            if let Some(s) = j.steps.iter_mut().find(|s| s.name == name) {
                s.note = text.into();
            }
        });
        self.wanted()
    }

    pub fn note(&self, text: &str) -> bool {
        if !text.is_empty() {
            self.change(|j| {
                if let Some(s) = j.steps.iter_mut().find(|s| s.mark == Mark::Doing) {
                    s.note = text.into();
                }
            });
        }
        self.wanted()
    }

    /// The story as it grows.
    fn typed(&self, text: &str) -> bool {
        let mut shown = open(&self.shown);
        if shown.elapsed() > BLINK {
            *shown = Instant::now();
            self.change(|j| j.text = text.to_string());
        }
        self.wanted()
    }

    /// The writing is done; the drawing is a job for the other hand.
    pub fn written(&self) {
        let took = self.lap();
        self.change(|j| {
            j.text.clear();
            j.progress = 0.0;
            j.seconds += took;
            for x in j.steps.iter_mut().filter(|x| x.mark == Mark::Doing) {
                x.mark = Mark::Done;
                x.seconds += took;
            }
        });
    }

    /// The job is over; "" = everything went well.
    pub fn over(&self, error: String) {
        let took = self.lap();
        self.change(|j| {
            for s in &mut j.steps {
                if s.mark == Mark::Doing {
                    s.seconds += took;
                }
                if s.mark == Mark::Doing || error.is_empty() {
                    s.mark = if error.is_empty() { Mark::Done } else { Mark::Failed };
                }
            }
            j.over = true;
            j.seconds += took;
            j.text.clear();
            j.progress = 0.0;
            j.error = error;
        });
    }
}

impl Watch for Desk<'_> {
    fn drawing(&self, a: Aspect) -> Result<()> {
        self.step(steps::drawing(a))
    }
    fn progress(&self, p: f32) -> bool {
        self.change(|j| j.progress = p);
        self.wanted()
    }
    fn checking(&self) -> Result<()> {
        self.step(steps::CHECK)
    }
}

/// Shows the writing on the page, and lets the voice begin with what is written.
pub struct Telling<'a> {
    pub desk: &'a Desk<'a>,
    pub voice: &'a Rehearsal,
    /// Turns the text of the writer into something that can be spoken; None if it cannot yet.
    pub stage: &'a dyn Fn(&str) -> Option<Script>,
}

impl Audience for Telling<'_> {
    fn note(&self, what: &str) -> bool {
        self.desk.note(what)
    }
    fn typed(&self, text: &str) -> bool {
        self.desk.typed(text)
    }
    fn scenes(&self, text: &str) {
        if let Some(s) = (self.stage)(text) {
            self.voice.instead(s);
        }
    }
    fn part(&self, script: &Script) {
        self.voice.next(script.clone());
    }
}
