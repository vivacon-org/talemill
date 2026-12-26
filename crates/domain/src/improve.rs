//! Make, check, correct, check again: and above all, when to stop. Every loop of the
//! studio that corrects something asks here, so none can run for ever:
//!
//! - it is good enough,
//! - the same version came back, so it would only go round in circles,
//! - the last tries were no better,
//! - the number of rounds is used up,
//! - the next round would not be ready in time.
//!
//! The best version is kept, not the last one.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub rounds: usize,
    /// For all rounds together.
    pub seconds: f32,
    /// This cost or less is good enough.
    pub good: f32,
    /// So many rounds without getting better are allowed.
    pub patience: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    Good,
    Circle,
    NoBetter,
    Rounds,
    Time,
}

impl End {
    pub fn why(self) -> &'static str {
        match self {
            End::Good => "it was good enough",
            End::Circle => "the same version came back",
            End::NoBetter => "it did not get better any more",
            End::Rounds => "all tries were used up",
            End::Time => "it would have taken too long",
        }
    }
}

/// One version, for the record.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Round {
    /// How much is wrong; 0 = nothing.
    pub cost: f32,
    pub faults: Vec<String>,
    /// Since the loop began.
    pub seconds: f32,
}

/// What a loop did, to show and to keep.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub what: String,
    pub rounds: Vec<Round>,
    pub end: Option<End>,
}

impl Record {
    /// For the user: "The story: corrected 2 times, 7 problems became 1. It stopped because
    /// it did not get better any more."
    pub fn text(&self) -> String {
        let left = |r: Option<&Round>| r.map_or(0, |r| r.faults.len());
        let (first, best) = (left(self.rounds.first()), left(self.rounds.iter().min_by(|a, b| a.cost.total_cmp(&b.cost))));
        let why = self.end.map_or("somebody stopped it", End::why);
        match self.rounds.len().saturating_sub(1) {
            0 if first == 0 => format!("{}: fine at once.", self.what),
            0 => format!("{}: {first} small problem{}, not worth a correction.", self.what, if first == 1 { "" } else { "s" }),
            n => format!("{}: corrected {}, {first} problem{} became {best}. It stopped because {why}.", self.what, if n == 1 { "once".to_string() } else { format!("{n} times") }, if first == 1 { "" } else { "s" }),
        }
    }
}

pub struct Loop<T> {
    limits: Limits,
    best: Option<(f32, T)>,
    seen: Vec<u64>,
    /// Rounds since the best one.
    stale: usize,
    pub record: Record,
}

impl<T> Loop<T> {
    pub fn new(what: &str, limits: Limits) -> Self {
        Self { limits, best: None, seen: vec![], stale: 0, record: Record { what: what.into(), ..Default::default() } }
    }

    /// Looks at the next version. None = correct it and come again; otherwise it is over.
    /// "mark" tells versions apart, "seconds" is the time since the loop began.
    pub fn look(&mut self, version: T, mark: u64, cost: f32, faults: Vec<String>, seconds: f32) -> Option<End> {
        let known = self.seen.contains(&mark);
        self.seen.push(mark);
        self.record.rounds.push(Round { cost, faults, seconds });
        let better = self.best.as_ref().is_none_or(|b| cost < b.0 - 0.001);
        self.stale = if better { 0 } else { self.stale + 1 };
        if better {
            self.best = Some((cost, version));
        }
        let n = self.record.rounds.len();
        // a round takes as long as the slowest one after the first: that one made
        // everything, the others only correct
        let laps = self.record.rounds.windows(2).map(|w| w[1].seconds - w[0].seconds).fold(0.0, f32::max);
        let end = if cost <= self.limits.good {
            End::Good
        } else if known {
            End::Circle
        } else if self.stale >= self.limits.patience.max(1) {
            End::NoBetter
        } else if n >= self.limits.rounds.max(1) {
            End::Rounds
        } else if seconds + laps > self.limits.seconds {
            End::Time
        } else {
            return None;
        };
        self.record.end = Some(end);
        Some(end)
    }

    pub fn best_so_far(&self) -> Option<&(f32, T)> {
        self.best.as_ref()
    }

    /// The best version, its cost and what happened.
    pub fn best(self) -> Option<(f32, T, Record)> {
        let r = self.record;
        self.best.map(|(c, t)| (c, t, r))
    }
}

/// Tells texts apart.
pub fn mark(t: &str) -> u64 {
    t.split_whitespace().flat_map(|w| w.bytes().chain([b' '])).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: Limits = Limits { rounds: 4, seconds: 100.0, good: 0.5, patience: 2 };

    /// Plays costs one after the other; the letter is the version.
    fn run(l: Limits, plays: &[(char, f32)], lap: f32) -> (Option<End>, usize, char) {
        let mut x = Loop::new("Test", l);
        for (i, (c, cost)) in plays.iter().enumerate() {
            if let Some(e) = x.look(*c, *c as u64, *cost, vec![], (i + 1) as f32 * lap) {
                let n = x.record.rounds.len();
                return (Some(e), n, x.best().unwrap().1);
            }
        }
        (None, plays.len(), x.best().unwrap().1)
    }

    #[test]
    fn every_reason_to_stop() {
        assert_eq!(run(L, &[('a', 0.0)], 1.0), (Some(End::Good), 1, 'a'));
        assert_eq!(run(L, &[('a', 5.0), ('b', 0.4)], 1.0), (Some(End::Good), 2, 'b'));
        assert_eq!(run(L, &[('a', 5.0), ('b', 4.0), ('a', 5.0)], 1.0), (Some(End::Circle), 3, 'b'), "the best is kept, not the last");
        assert_eq!(run(L, &[('a', 5.0), ('b', 6.0), ('c', 5.0)], 1.0), (Some(End::NoBetter), 3, 'a'));
        assert_eq!(run(L, &[('a', 9.0), ('b', 8.0), ('c', 7.0), ('d', 6.0), ('e', 0.0)], 1.0), (Some(End::Rounds), 4, 'd'));
        assert_eq!(run(L, &[('a', 9.0), ('b', 8.0), ('c', 7.0)], 40.0), (Some(End::Time), 2, 'b'), "a third round would end at 120");
        assert_eq!(run(L, &[('a', 9.0), ('b', 8.0)], 1.0).0, None);
    }

    #[test]
    fn no_loop_runs_for_ever() {
        // whatever the costs do, it ends within the rounds
        for seed in 0..500u64 {
            let mut x = Loop::new("Test", Limits { rounds: 7, seconds: 1e9, good: 0.0, patience: 99 });
            let mut r = seed;
            let mut n = 0;
            loop {
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                n += 1;
                if x.look((), r, 1.0 + (r >> 40) as f32, vec![], n as f32).is_some() {
                    break;
                }
            }
            assert!(n <= 7);
        }
    }

    #[test]
    fn limits_of_zero_still_end() {
        assert_eq!(run(Limits { rounds: 0, seconds: 0.0, good: 0.0, patience: 0 }, &[('a', 3.0)], 1.0).0, Some(End::Rounds));
    }

    #[test]
    fn says_what_it_did() {
        let mut x = Loop::new("The story", L);
        x.look('a', 1, 7.0, vec!["too long".into()], 1.0);
        x.look('b', 2, 0.25, vec![], 2.0);
        assert_eq!(x.record.text(), "The story: corrected once, 1 problem became 0. It stopped because it was good enough.");
        let mut x = Loop::new("The facts", L);
        x.look('a', 1, 0.0, vec![], 1.0);
        assert_eq!(x.record.text(), "The facts: fine at once.");
        assert_eq!(mark("a  b\n"), mark("a b"));
        assert_ne!(mark("a b"), mark("ab"));
    }
}
