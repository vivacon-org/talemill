//! How long the writer takes, answer by answer: to see what makes a video slow. Every answer also gets
//! a line in the log; the whole words of it only with STUDIO_LOG=debug.
use anyhow::Result;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use studio_domain::ports::Writer;

/// One answer of a writer.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Call {
    pub who: String,
    /// The first words of the question, to recognise it.
    pub what: String,
    pub seconds: f32,
    /// Until the first letter: starting, loading the model and reading the question.
    pub first: f32,
    /// Letters of the question and of the answer.
    pub read: usize,
    pub wrote: usize,
    pub failed: bool,
}

#[derive(Default)]
pub struct Clock(Mutex<Vec<Call>>);

impl Clock {
    fn add(&self, c: Call) {
        let mut l = self.0.lock().unwrap_or_else(|e| e.into_inner());
        // only the last ones matter
        if l.len() >= 500 {
            l.drain(..250);
        }
        l.push(c);
    }
    /// All answers since the last time somebody asked.
    pub fn take(&self) -> Vec<Call> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// A writer with a clock beside it.
pub struct Timed {
    pub writer: Box<dyn Writer>,
    pub clock: Arc<Clock>,
}

impl Writer for Timed {
    fn name(&self) -> &str {
        self.writer.name()
    }
    fn rest(&self) {
        self.writer.rest();
    }
    fn stop(&self) {
        self.writer.stop();
    }
    fn write(&self, system: &str, prompt: &str) -> Result<String> {
        self.write_live(system, prompt, &|_| true)
    }
    fn write_live(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.timed(prompt, system.len() + prompt.len(), seen, &|seen| self.writer.write_live(system, prompt, seen))
    }
    fn write_well(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.timed(prompt, system.len() + prompt.len(), seen, &|seen| self.writer.write_well(system, prompt, seen))
    }
    fn look(&self, system: &str, prompt: &str, pictures: &[Vec<u8>], seen: &dyn Fn(&str) -> bool) -> Result<String> {
        log::info!("writer {}: looks at {} pictures, {} KB", self.writer.name(), pictures.len(), pictures.iter().map(Vec::len).sum::<usize>() / 1024);
        self.timed(prompt, system.len() + prompt.len(), seen, &|seen| self.writer.look(system, prompt, pictures, seen))
    }
}

/// Sees a text that is growing; false = stop.
type Seen<'a> = &'a dyn Fn(&str) -> bool;

impl Timed {
    fn timed(&self, prompt: &str, read: usize, seen: Seen, ask: &dyn Fn(Seen) -> Result<String>) -> Result<String> {
        let start = Instant::now();
        let first = std::cell::Cell::new(None);
        let r = ask(&|t| {
            if first.get().is_none() && !t.is_empty() {
                first.set(Some(start.elapsed().as_secs_f32()));
            }
            seen(t)
        });
        let seconds = start.elapsed().as_secs_f32();
        let (who, what) = (self.writer.name(), prompt.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(60).collect::<String>());
        match &r {
            Ok(t) => log::info!("writer {who}: {seconds:.1} s, {read} letters read, {} written: \"{what}\"", t.len()),
            Err(e) => log::warn!("writer {who}: no answer after {seconds:.1} s to \"{what}\": {e:#}"),
        }
        log::debug!("asked:\n{prompt}\nanswered:\n{}", r.as_deref().unwrap_or("(nothing)"));
        self.clock.add(Call {
            who: who.into(),
            what,
            seconds,
            first: first.get().unwrap_or(seconds),
            read,
            wrote: r.as_ref().map_or(0, String::len),
            failed: r.is_err(),
        });
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Echo;
    impl Writer for Echo {
        fn name(&self) -> &str {
            "echo"
        }
        fn write(&self, _: &str, prompt: &str) -> Result<String> {
            anyhow::ensure!(prompt != "bad", "no");
            Ok(prompt.into())
        }
    }
    #[test]
    fn every_answer_is_timed_also_a_failed_one() {
        let clock = Arc::new(Clock::default());
        let w = Timed { writer: Box::new(Echo), clock: clock.clone() };
        assert_eq!(w.write("s", "hello").unwrap(), "hello");
        assert!(w.write("s", "bad").is_err());
        let c = clock.take();
        assert_eq!((c.len(), c[0].read, c[0].wrote, c[0].failed, c[1].failed), (2, 6, 5, false, true));
        assert!(clock.take().is_empty());
    }
}
