//! The list of jobs: who waits, who is done, who is stopped.
use super::steps;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use studio_api::{Job, Order, Step};
use studio_domain::storyboard::Aspect;

pub enum Work {
    /// From an idea or the user's own words.
    Order(Order),
    /// Only the video, from the script as it is.
    Make { channel: String, slug: String, formats: Vec<Aspect> },
    /// The tall video with the words in the picture in another language.
    Words { channel: String, slug: String, language: String },
}

/// The two workers. The writer needs the language model, the drawer the processor.
#[derive(Clone, Copy, PartialEq)]
pub enum Hand {
    Writer,
    Drawer,
}

impl Work {
    fn hand(&self) -> Hand {
        if matches!(self, Work::Order(_)) { Hand::Writer } else { Hand::Drawer }
    }
    /// The video it is about.
    pub fn whose(&self) -> (&str, &str) {
        match self {
            Work::Order(o) => (&o.channel, &o.slug),
            Work::Make { channel, slug, .. } | Work::Words { channel, slug, .. } => (channel, slug),
        }
    }
}

struct Entry {
    job: Job,
    work: Option<Work>,
    stop: Arc<AtomicBool>,
}

/// A job that somebody took from the list.
pub struct Taken {
    pub id: u64,
    pub work: Work,
    pub stop: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct Jobs {
    list: Mutex<Vec<Entry>>,
    wake: Condvar,
    next: AtomicU64,
    /// Counts every change; the page waits for a new number.
    pub version: tokio::sync::watch::Sender<u64>,
}

impl Jobs {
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
        l.push(Entry { job: job.clone(), work: Some(work), stop: Arc::default() });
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
                return Taken { id: e.job.id, work, stop: e.stop.clone() };
            }
            l = self.wake.wait_timeout(l, Duration::from_secs(3600)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// The same job waits again, for the hand that does this.
    pub fn go_on(&self, id: u64, work: Work) {
        if let Some(e) = self.lock().iter_mut().find(|e| e.job.id == id) {
            e.work = Some(work);
        }
        self.wake.notify_all();
        self.changed();
    }

    pub fn change(&self, id: u64, f: impl FnOnce(&mut Job)) {
        if let Some(e) = self.lock().iter_mut().find(|e| e.job.id == id) {
            f(&mut e.job);
        }
        self.changed();
    }

    /// Stops a job, or removes one that is over from the list.
    pub fn stop(&self, id: u64) {
        let mut l = self.lock();
        if let Some(i) = l.iter().position(|e| e.job.id == id) {
            if l[i].job.over || l[i].work.is_some() {
                l.remove(i);
            } else {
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
}
