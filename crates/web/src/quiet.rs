//! When nobody needs the studio for a while, its helpers rest and give their memory back.
use crate::Server;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// So long nothing happens before they rest.
const LONG: Duration = Duration::from_secs(180);

#[derive(Default)]
pub struct Quiet {
    /// When somebody needed something the last time; None = they rest already.
    last: Mutex<Option<Instant>>,
    /// Questions without an answer yet: a writer can think for minutes.
    open: AtomicUsize,
}

/// A question that is being answered, until it is dropped.
pub struct Asking<'a>(&'a Quiet);

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.0.used();
        self.0.open.fetch_sub(1, Relaxed);
    }
}

impl Quiet {
    fn used(&self) {
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }
    pub fn ask(&self) -> Asking<'_> {
        self.open.fetch_add(1, Relaxed);
        self.used();
        Asking(self)
    }
    /// Has it been quiet for so long? Says yes only once.
    fn begins(&self, long: Duration) -> bool {
        self.open.load(Relaxed) == 0 && self.last.lock().unwrap_or_else(|e| e.into_inner()).take_if(|t| t.elapsed() >= long).is_some()
    }
}

/// A thread of its own, for ever.
pub fn watch(s: &Server) {
    loop {
        std::thread::sleep(LONG / 9);
        if s.jobs.working() {
            s.quiet.used();
        } else if s.quiet.begins(LONG) {
            s.studio.rest();
            log::info!("nobody needs the studio now: its helpers give their memory back");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_rest_once_after_the_last_use() {
        let q = Quiet::default();
        assert!(!q.begins(Duration::ZERO), "nobody has begun yet");
        q.used();
        assert!(!q.begins(Duration::from_secs(60)) && q.begins(Duration::ZERO) && !q.begins(Duration::ZERO));
        let question = q.ask();
        assert!(!q.begins(Duration::ZERO), "somebody still waits for an answer");
        drop(question);
        assert!(q.begins(Duration::ZERO));
    }
}
