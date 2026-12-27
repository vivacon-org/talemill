//! What a running job tells the page, and how the page stops it.
use super::queue::{Jobs, Taken};
use super::steps;
use anyhow::{Result, ensure};
use studio_domain::ledger::STOPPED;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use studio_api::{Job, Mark, Step};
use studio_app::audience::Audience;
use studio_app::production::Watch;
use studio_app::rehearsal::Rehearsal;
use studio_domain::plan::Ready;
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
    /// The last note in the log, without its numbers.
    logged: Mutex<String>,
}

fn open<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl<'a> Desk<'a> {
    pub fn new(jobs: &'a Jobs, t: &Taken) -> Self {
        Self { jobs, id: t.id, stop: t.stop.clone(), began: Mutex::new(Instant::now()), shown: Mutex::new(Instant::now()), aside: Mutex::default(), logged: Mutex::default() }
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

    /// Notes in the log, but not every "3 of 40" of the same thing.
    fn log(&self, text: &str) {
        let kind: String = text.chars().filter(|c| !c.is_ascii_digit()).collect();
        let mut last = open(&self.logged);
        if *last != kind {
            *last = kind;
            log::info!("job {}: {text}", self.id);
        }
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
                if s.name != name {
                    log::info!("job {}: {}: done after {}", self.id, s.name, time(took));
                }
            }
            let at = j.steps.iter().position(|s| s.name == name).unwrap_or(0);
            for (i, s) in j.steps.iter_mut().enumerate().filter(|(_, s)| aside != Some(s.name.as_str())) {
                s.mark = if i < at { Mark::Done } else if i == at { Mark::Doing } else { Mark::Waiting };
            }
        });
        self.log(name);
        Ok(())
    }

    /// Starts a step that not every job has; when it is new, it comes before the films.
    pub fn extra(&self, name: &'static str) -> Result<()> {
        self.change(|j| {
            if !j.steps.iter().any(|s| s.name == name) {
                let at = j.steps.iter().position(|s| steps::is_drawing(&s.name)).unwrap_or(j.steps.len());
                j.steps.insert(at, Step { name: name.into(), ..Default::default() });
            }
        });
        self.step(name)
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
        self.log(&format!("{name}: {text}"));
        self.change(|j| {
            if let Some(s) = j.steps.iter_mut().find(|s| s.name == name) {
                s.note = text.into();
            }
        });
        self.wanted()
    }

    pub fn note(&self, text: &str) -> bool {
        if !text.is_empty() {
            self.log(text);
            self.change(|j| {
                if let Some(s) = j.steps.iter_mut().find(|s| s.mark == Mark::Doing) {
                    s.note = text.into();
                }
            });
        }
        self.wanted()
    }

    /// The story as it grows.
    pub fn typed(&self, text: &str) -> bool {
        let mut shown = open(&self.shown);
        if shown.elapsed() > BLINK {
            *shown = Instant::now();
            self.change(|j| j.text = text.to_string());
        }
        self.wanted()
    }

    /// The writing is done; the drawing is a job for the other hand. Only now it is sure how long the
    /// video is, and so which format it has.
    pub fn written(&self, formats: &[Aspect]) {
        let took = self.lap();
        self.change(|j| {
            if let Some(at) = j.steps.iter().position(|s| steps::is_drawing(&s.name)) {
                j.steps.retain(|s| !steps::is_drawing(&s.name));
                j.steps.splice(at..at, formats.iter().map(|a| Step { name: steps::drawing(*a).into(), ..Default::default() }));
            }
            j.text.clear();
            j.progress = 0.0;
            j.seconds += took;
            for x in j.steps.iter_mut().filter(|x| x.mark == Mark::Doing) {
                x.mark = Mark::Done;
                x.seconds += took;
            }
            log::info!("job {}: the writing is done after {}", self.id, time(j.seconds));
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
            let at = j.steps.iter().find(|s| s.mark == Mark::Failed).map_or("", |s| s.name.as_str());
            match error.as_str() {
                "" => log::info!("job {}: \"{}\" is ready after {}", self.id, j.title, time(j.seconds)),
                STOPPED => log::info!("job {}: \"{}\" was stopped after {}", self.id, j.title, time(j.seconds)),
                e => log::error!("job {}: \"{}\" failed after {} at \"{at}\": {e}", self.id, j.title, time(j.seconds)),
            }
            j.text.clear();
            j.progress = 0.0;
            j.error = error;
        });
    }
}

/// 75.0 -> "1:15"
fn time(seconds: f32) -> String {
    let s = seconds.round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Watch for Desk<'_> {
    fn painting(&self, what: &str, done: usize, all: usize) -> bool {
        let mut new = true;
        self.change(|j| new = !j.steps.iter().any(|s| s.name == steps::PAINT && s.mark == Mark::Doing));
        if new && self.extra(steps::PAINT).is_err() {
            return false;
        }
        self.change(|j| j.progress = done as f32 / all.max(1) as f32);
        self.note_at(steps::PAINT, &if what.is_empty() { format!("{all} pictures") } else { format!("{} of {all}: {what}", done + 1) })
    }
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
    fn kept(&self, chapter: Ready) {
        self.desk.jobs.ready(self.desk.id, chapter);
    }
}

#[cfg(test)]
mod tests {
    use super::super::queue::{Hand, Work};
    use super::*;

    #[test]
    fn the_painting_is_a_step_before_the_films() {
        let q = Jobs::default();
        let id = q.add(Work::Make { channel: "c".into(), slug: "one".into(), formats: vec![Aspect::Tall] }, "One").id;
        let d = Desk::new(&q, &q.take(Hand::Drawer));
        d.step(steps::VOICE).unwrap();
        assert!(d.painting("the rower in the boat", 3, 12) && d.painting("a white lighthouse", 4, 12));
        let job = || q.all().into_iter().find(|j| j.id == id).unwrap();
        let names = |j: &Job| j.steps.iter().map(|s| (s.name.clone(), s.mark)).collect::<Vec<_>>();
        let j = job();
        assert_eq!(names(&j)[..3], [(steps::VOICE.to_string(), Mark::Done), (steps::PAINT.to_string(), Mark::Doing), (steps::drawing(Aspect::Tall).to_string(), Mark::Waiting)]);
        assert_eq!((j.steps[1].note.as_str(), (j.progress * 12.0).round()), ("5 of 12: a white lighthouse", 4.0));
        d.drawing(Aspect::Tall).unwrap();
        assert_eq!(names(&job())[1..3].iter().map(|n| n.1).collect::<Vec<_>>(), [Mark::Done, Mark::Doing]);
        q.stop(id);
        assert!(!d.painting("more", 5, 12), "stop ends the painting");
    }
}
