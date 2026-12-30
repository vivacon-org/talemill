//! The list of jobs: who waits, who is done, who is stopped. The ledger, if there is one, gets
//! every change that matters, so the list is the same after the studio was closed.
use super::steps;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use studio_api::{Job, Mark, Order, Step};
use studio_domain::ledger::{Kept, STOPPED};
use studio_domain::plan::Ready;
use studio_domain::ports::Ledger;
use studio_domain::storyboard::Aspect;

/// A job during which the studio was closed is begun again, but not for ever: perhaps it was the
/// job that broke the studio.
const TRIES: u32 = 3;

#[derive(serde::Serialize, serde::Deserialize)]
pub enum Work {
    /// From an idea or the user's own words.
    Order(Order),
    /// Only the video, from the script as it is.
    Make { channel: String, slug: String, formats: Vec<Aspect> },
    /// The video with the words in the picture in another language.
    Words {
        channel: String,
        slug: String,
        language: String,
        #[serde(default)]
        wide: bool,
    },
    /// A Short that brings people to the video "long".
    Teaser {
        channel: String,
        slug: String,
        long: String,
        /// How it stops; "" = the writer chooses.
        #[serde(default)]
        end: String,
    },
    /// A copy of a finished video, told in another language ("" = English).
    Retell { channel: String, slug: String, language: String, formats: Vec<Aspect> },
    /// Only the pictures of a painted film; of one shot, or of all.
    Paint { channel: String, slug: String, formats: Vec<Aspect>, shot: Option<usize> },
}

/// The two workers. The writer needs the language model, the drawer the processor.
#[derive(Clone, Copy, PartialEq)]
pub enum Hand {
    Writer,
    Drawer,
}

impl Work {
    fn hand(&self) -> Hand {
        if matches!(self, Work::Order(_) | Work::Teaser { .. } | Work::Retell { .. }) { Hand::Writer } else { Hand::Drawer }
    }
    /// The video it is about.
    pub fn whose(&self) -> (&str, &str) {
        match self {
            Work::Order(o) => (&o.channel, &o.slug),
            Work::Make { channel, slug, .. } | Work::Words { channel, slug, .. } | Work::Teaser { channel, slug, .. } | Work::Retell { channel, slug, .. } | Work::Paint { channel, slug, .. } => (channel, slug),
        }
    }
}

struct Entry {
    job: Job,
    /// Waits here until a hand takes it.
    work: Option<Work>,
    /// The same as text, for the ledger.
    again: String,
    doing: bool,
    tries: u32,
    stop: Arc<AtomicBool>,
}

impl Entry {
    fn new(job: Job, work: Work) -> Self {
        Self { job, again: text(&work), work: Some(work), doing: false, tries: 0, stop: Arc::default() }
    }

    /// A job as it was when the studio was closed.
    fn again(k: Kept) -> Self {
        let mut e = Self { job: k.job, work: None, again: k.work, doing: false, tries: k.tries, stop: Arc::default() };
        if e.job.over {
            return e;
        }
        e.work = serde_json::from_str(&e.again).ok().filter(|_| !k.doing || k.tries < TRIES);
        let waits = e.work.is_some();
        for s in e.job.steps.iter_mut().filter(|s| s.mark == Mark::Doing) {
            s.mark = if waits { Mark::Waiting } else { Mark::Failed };
        }
        if !waits {
            e.job.over = true;
            e.job.error = "the studio was closed while it did this; start it again".into();
        }
        e
    }

    fn kept(&self) -> Kept {
        Kept { job: self.job.clone(), work: self.again.clone(), doing: self.doing, tries: self.tries }
    }

    /// What is worth writing down; the progress of a film changes thirty times a second.
    fn marks(&self) -> (bool, Vec<Mark>) {
        (self.job.over, self.job.steps.iter().map(|s| s.mark).collect())
    }
}

fn text(w: &Work) -> String {
    serde_json::to_string(w).unwrap_or_default()
}

/// A job that somebody took from the list.
pub struct Taken {
    pub id: u64,
    pub work: Work,
    pub stop: Arc<AtomicBool>,
}

pub struct Jobs {
    ledger: Option<Arc<dyn Ledger>>,
    list: Mutex<Vec<Entry>>,
    wake: Condvar,
    next: AtomicU64,
    /// Counts every change; the page waits for a new number.
    pub version: tokio::sync::watch::Sender<u64>,
}

impl Default for Jobs {
    fn default() -> Self {
        // a page that has seen nothing yet says 0, and gets its first answer at once
        Self { ledger: None, list: Mutex::default(), wake: Condvar::new(), next: AtomicU64::new(0), version: tokio::sync::watch::Sender::new(1) }
    }
}

impl Jobs {
    /// Goes on where the studio was closed.
    pub fn open(ledger: Arc<dyn Ledger>) -> Result<Self> {
        let (kept, last) = (ledger.jobs()?, ledger.last_job()?);
        let list: Vec<Entry> = kept.into_iter().map(Entry::again).collect();
        let q = Self { ledger: Some(ledger), next: AtomicU64::new(last), list: Mutex::new(list), ..Default::default() };
        for e in q.lock().iter().filter(|e| e.tries > 0) {
            q.write_down(e);
        }
        Ok(q)
    }

    /// A video is worth more than the note about it: when this fails, the work goes on.
    fn write_down(&self, e: &Entry) {
        if let Some(Err(x)) = self.ledger.as_ref().map(|l| l.keep_job(&e.kept())) {
            log::warn!("job {} could not be written down: {x:#}", e.job.id);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn changed(&self) {
        self.version.send_modify(|v| *v += 1);
    }
    pub fn all(&self) -> Vec<Job> {
        self.lock().iter().map(|e| e.job.clone()).collect()
    }
    pub fn busy(&self, channel: &str, slug: &str) -> bool {
        self.lock().iter().any(|e| !e.job.over && e.job.channel == channel && e.job.slug == slug)
    }

    pub fn add(&self, work: Work, title: &str) -> Job {
        let (channel, slug) = work.whose();
        let steps = steps::of(&work).into_iter().map(|n| Step { name: n.into(), ..Default::default() }).collect();
        let job = Job { id: self.next.fetch_add(1, Relaxed) + 1, channel: channel.into(), slug: slug.into(), title: title.into(), steps, ..Default::default() };
        let mut l = self.lock();
        let e = Entry::new(job.clone(), work);
        self.write_down(&e);
        log::info!("job {}: \"{}\" is on the list, {} before it", job.id, job.title, l.iter().filter(|e| !e.job.over).count());
        l.push(e);
        // finished ones are only history
        while l.len() > 40 {
            let Some(i) = l.iter().position(|e| e.job.over) else { break };
            l.remove(i);
        }
        drop(l);
        self.wake.notify_all();
        self.changed();
        job
    }

    /// Waits for the next job of this hand.
    pub fn take(&self, hand: Hand) -> Taken {
        let mut l = self.lock();
        loop {
            if let Some(e) = l.iter_mut().find(|e| e.work.as_ref().is_some_and(|w| w.hand() == hand))
                && let Some(work) = e.work.take()
            {
                (e.doing, e.tries) = (true, e.tries + 1);
                self.write_down(e);
                log::info!("job {}: begins with \"{}\" ({}/{}){}", e.job.id, e.job.title, e.job.channel, e.job.slug, if e.tries > 1 { format!(", try {}", e.tries) } else { String::new() });
                return Taken { id: e.job.id, work, stop: e.stop.clone() };
            }
            l = self.wake.wait_timeout(l, Duration::from_secs(3600)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// The same job waits again, for the hand that does this.
    pub fn go_on(&self, id: u64, work: Work) {
        if let Some(e) = self.lock().iter_mut().find(|e| e.job.id == id) {
            (e.again, e.doing, e.tries) = (text(&work), false, 0);
            e.work = Some(work);
            self.write_down(e);
        }
        self.wake.notify_all();
        self.changed();
    }

    /// A chapter of a long video is written: whoever does this job again goes on after it.
    pub fn ready(&self, id: u64, chapter: Ready) {
        if let Some(e) = self.lock().iter_mut().find(|e| e.job.id == id)
            && let Ok(Work::Order(mut o)) = serde_json::from_str(&e.again)
        {
            o.ready.push(chapter);
            e.again = text(&Work::Order(o));
            self.write_down(e);
        }
    }

    /// Does a job that failed once more. What it finished the first time is not done again.
    pub fn again(&self, id: u64) -> Result<Job> {
        let mut l = self.lock();
        let i = l.iter().position(|e| e.job.id == id).context("this note is not there any more")?;
        ensure!(l[i].job.over && !l[i].job.error.is_empty(), "this is being made already");
        ensure!(!l.iter().any(|e| !e.job.over && (&e.job.channel, &e.job.slug) == (&l[i].job.channel, &l[i].job.slug)), "this video is already being made");
        let e = &mut l[i];
        e.work = Some(serde_json::from_str(&e.again).ok().context("the studio does not know any more what this was; order it again")?);
        (e.job.over, e.job.error, e.job.progress) = (false, String::new(), 0.0);
        (e.doing, e.tries, e.stop) = (false, 0, Arc::default());
        for s in e.job.steps.iter_mut().filter(|s| s.mark != Mark::Done) {
            s.mark = Mark::Waiting;
        }
        self.write_down(e);
        log::info!("job {id}: \"{}\" is tried again", e.job.title);
        let job = e.job.clone();
        drop(l);
        self.wake.notify_all();
        self.changed();
        Ok(job)
    }

    pub fn change(&self, id: u64, f: impl FnOnce(&mut Job)) {
        if let Some(e) = self.lock().iter_mut().find(|e| e.job.id == id) {
            let before = e.marks();
            f(&mut e.job);
            e.doing &= !e.job.over;
            if e.marks() != before {
                self.write_down(e);
            }
        }
        self.changed();
    }

    /// Some job is being done now.
    pub fn working(&self) -> bool {
        self.lock().iter().any(|e| e.doing)
    }
    /// Something of this channel waits or is being done.
    pub fn works_for(&self, channel: &str) -> bool {
        self.lock().iter().any(|e| !e.job.over && e.job.channel == channel)
    }
    /// The channel is deleted: what it did is no longer in the list.
    pub fn forget(&self, channel: &str) {
        self.lock().retain(|e| !e.job.over || e.job.channel != channel);
        self.changed();
    }

    /// Stops a job, or removes one that is over from the list.
    pub fn stop(&self, id: u64) {
        let mut l = self.lock();
        if let Some(i) = l.iter().position(|e| e.job.id == id) {
            if l[i].job.over || l[i].work.is_some() {
                let mut e = l.remove(i);
                if !e.job.over {
                    (e.job.over, e.job.error) = (true, STOPPED.into());
                    self.write_down(&e);
                }
                if let Some(Err(x)) = self.ledger.as_ref().map(|l| l.hide_job(id)) {
                    log::warn!("job {id} is still in the list: {x:#}");
                }
            } else {
                log::info!("job {id}: somebody stops it");
                l[i].stop.store(true, Relaxed);
            }
        }
        drop(l);
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(slug: &str) -> Work {
        Work::Make { channel: "c".into(), slug: slug.into(), formats: vec![Aspect::Tall] }
    }

    #[test]
    fn each_hand_takes_its_own_work_in_order() {
        let q = Jobs::default();
        q.add(make("one"), "One");
        q.add(Work::Order(Order { channel: "c".into(), slug: "two".into(), ..Default::default() }), "Two");
        q.add(make("three"), "Three");
        assert_eq!(q.take(Hand::Writer).work.whose(), ("c", "two"));
        let one = q.take(Hand::Drawer);
        assert_eq!(one.work.whose(), ("c", "one"));
        // the story is written: the same job waits for the drawer, after those before it
        let two = q.all()[1].id;
        q.go_on(two, make("two"));
        assert_eq!(q.take(Hand::Drawer).id, two);
        assert!(q.busy("c", "one") && !q.busy("c", "four"));
        // a job that runs is told to stop; one that waits is only taken away
        q.stop(one.id);
        assert!(one.stop.load(Relaxed) && q.all().len() == 3);
        q.stop(q.all()[2].id);
        assert_eq!(q.all().len(), 2);
    }

    /// A ledger in a folder that is taken away afterwards.
    struct Room(std::path::PathBuf);
    impl Room {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("studio-queue-{}-{name}", std::process::id())))
        }
        /// Opens the studio (again).
        fn open(&self) -> Jobs {
            Jobs::open(Arc::new(ledger_sqlite::Sqlite::open(&self.0.join("studio.db")).unwrap())).unwrap()
        }
    }
    impl Drop for Room {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn order(slug: &str) -> Work {
        Work::Order(Order { channel: "c".into(), slug: slug.into(), idea: "an \"idea\"".into(), ..Default::default() })
    }
    fn marks(q: &Jobs, i: usize) -> Vec<Mark> {
        q.all()[i].steps.iter().map(|s| s.mark).collect()
    }

    #[test]
    fn a_closed_studio_goes_on_where_it_was() {
        let r = Room::new("again");
        {
            let q = r.open();
            q.add(make("done"), "Done");
            q.add(order("half"), "Half");
            q.add(make("waits"), "Waits");
            q.add(make("gone"), "Gone");
            let d = q.take(Hand::Drawer);
            q.change(d.id, |j| (j.over, j.seconds) = (true, 9.0));
            let h = q.take(Hand::Writer);
            q.change(h.id, |j| (j.steps[0].mark, j.steps[1].mark) = (Mark::Done, Mark::Doing));
            q.stop(4);
        }
        let q = r.open();
        assert_eq!(q.all().iter().map(|j| (j.id, j.over)).collect::<Vec<_>>(), [(1, true), (2, false), (3, false)], "what the user took away does not come back");
        assert_eq!(q.all()[0].seconds, 9.0);
        assert_eq!(marks(&q, 1)[..2], [Mark::Done, Mark::Waiting]);
        let half = q.take(Hand::Writer);
        assert!(matches!(&half.work, Work::Order(o) if o.idea == "an \"idea\""));
        assert_eq!(q.take(Hand::Drawer).work.whose(), ("c", "waits"));
        // a number that was used is not used again
        assert_eq!(q.add(make("new"), "New").id, 5);
    }

    #[test]
    fn a_job_that_breaks_the_studio_is_not_begun_for_ever() {
        let r = Room::new("breaks");
        r.open().add(make("bad"), "Bad");
        for n in 0..TRIES {
            let q = r.open();
            assert!(!q.all()[0].over, "try {n}");
            let t = q.take(Hand::Drawer);
            q.change(t.id, |j| j.steps[0].mark = Mark::Doing);
        }
        let q = r.open();
        assert!(q.all()[0].over && q.all()[0].error.contains("closed"));
        assert_eq!(marks(&q, 0)[0], Mark::Failed);
        assert!(!q.busy("c", "bad"));
        // and it stays like this
        assert!(r.open().all()[0].over);
    }

    #[test]
    fn a_story_that_is_written_is_not_written_again() {
        let r = Room::new("written");
        {
            let q = r.open();
            let id = q.add(order("two"), "Two").id;
            q.take(Hand::Writer);
            q.go_on(id, make("two"));
        }
        let q = r.open();
        let t = q.take(Hand::Drawer);
        assert!(matches!(t.work, Work::Make { .. }));
    }

    #[test]
    fn a_job_that_failed_goes_on_after_what_is_ready() {
        let r = Room::new("retry");
        let id = {
            let q = r.open();
            let id = q.add(order("long"), "Long").id;
            assert!(q.again(id).is_err(), "it did not fail");
            q.take(Hand::Writer);
            for n in ["one", "two"] {
                q.ready(id, Ready { slug: n.into(), topic: n.to_uppercase(), ..Default::default() });
            }
            q.change(id, |j| (j.steps[0].mark, j.steps[1].mark, j.over, j.error) = (Mark::Done, Mark::Failed, true, "no answer".into()));
            id
        };
        // also when the studio was closed in between
        let q = r.open();
        let j = q.again(id).unwrap();
        assert!(!j.over && j.error.is_empty() && q.busy("c", "long"));
        assert_eq!(marks(&q, 0)[..2], [Mark::Done, Mark::Waiting]);
        assert!(q.again(id).is_err(), "not twice at the same time");
        let t = q.take(Hand::Writer);
        assert!(matches!(&t.work, Work::Order(o) if o.ready.iter().map(|x| x.slug.as_str()).collect::<Vec<_>>() == ["one", "two"]));
        assert!(q.again(99).is_err());
        assert!(*r.open().version.borrow() > 0, "a new page does not wait for its first list");
    }
}
