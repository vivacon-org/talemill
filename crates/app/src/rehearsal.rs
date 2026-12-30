//! The voice is recorded while the story is still being written. The writer waits for its
//! model, the voice needs only the processor, and a sentence that is spoken lies in the cache.
//! A sentence that is changed later was spoken for nothing; most are not.
use crate::Studio;
use crate::narrator::Narrator;
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};
use studio_domain::script::Script;

#[derive(Default)]
struct Desk {
    waiting: VecDeque<Script>,
    /// What is being spoken now is not wanted any more.
    drop: bool,
    over: bool,
}

/// Takes scripts, also unfinished ones, and never keeps anybody waiting.
#[derive(Default)]
pub struct Rehearsal {
    desk: Mutex<Desk>,
    wake: Condvar,
    /// The story will be told in another language: nobody says these words.
    silent: bool,
}

impl Rehearsal {
    /// A newer version of the same story: the old one is forgotten.
    pub fn instead(&self, s: Script) {
        if self.silent {
            return;
        }
        let mut d = self.lock();
        d.waiting.clear();
        d.waiting.push_back(s);
        d.drop = true;
        self.wake.notify_one();
    }

    /// Another story, after those that wait already.
    pub fn next(&self, s: Script) {
        if self.silent {
            return;
        }
        self.lock().waiting.push_back(s);
        self.wake.notify_one();
    }

    fn lock(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn end(&self) {
        self.lock().over = true;
        self.wake.notify_one();
    }

    /// Waits for something to say; None when the writing is over.
    fn take(&self) -> Option<Script> {
        let mut d = self.lock();
        loop {
            if d.over {
                return None;
            }
            if let Some(s) = d.waiting.pop_front() {
                d.drop = false;
                return Some(s);
            }
            d = self.wake.wait(d).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn wanted(&self) -> bool {
        let d = self.lock();
        !d.drop && !d.over
    }

    fn speak(&self, n: &Narrator) {
        while let Some(s) = self.take() {
            // a problem with the voice is told when its turn comes
            let _ = n.speak(&s, &|| self.wanted());
        }
    }
}

/// Ends the rehearsal however the work ends, also when it breaks.
struct Curtain<'a>(&'a Rehearsal);

impl Drop for Curtain<'_> {
    fn drop(&mut self) {
        self.0.end();
    }
}

impl Studio {
    /// Does the work while somebody speaks what it hands over. The voice stops at the next
    /// sentence when the work is done; what is still missing is spoken when it is needed.
    pub fn rehearse<T>(&self, work: impl FnOnce(&Rehearsal) -> T) -> T {
        self.rehearse_in("", work)
    }

    /// The same for a video in this language ("" = English). A story is written in English first, so for all
    /// others nobody speaks yet.
    pub fn rehearse_in<T>(&self, language: &str, work: impl FnOnce(&Rehearsal) -> T) -> T {
        let r = Rehearsal { silent: !language.is_empty(), ..Default::default() };
        std::thread::scope(|s| {
            s.spawn(|| r.speak(&self.narrator()));
            let _curtain = Curtain(&r);
            work(&r)
        })
    }
}
