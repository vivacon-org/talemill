//! What comes out of an experiment: where every body is at every moment, what happened,
//! and the numbers.
use std::collections::BTreeMap;

/// Where a body is: metres, up is positive, the turn in radians.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub turn: f64,
}

/// One body and its way. It can be asked for any moment, in any order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Body {
    /// What it is: "piano", "domino", "ball".
    pub what: String,
    /// Width and height in metres.
    pub size: (f64, f64),
    /// Seconds between two places of the way.
    pub every: f64,
    pub way: Vec<Pose>,
}

impl Body {
    pub fn new(what: &str, size: (f64, f64), every: f64) -> Self {
        Self { what: what.into(), size, every, way: vec![] }
    }
    pub fn at(&self, t: f64) -> Pose {
        let Some(last) = self.way.len().checked_sub(1) else { return Pose::default() };
        let k = (t / self.every).clamp(0.0, last as f64);
        let i = (k as usize).min(last);
        let (a, b, q) = (self.way[i], self.way[(i + 1).min(last)], k - i as f64);
        Pose { x: a.x + (b.x - a.x) * q, y: a.y + (b.y - a.y) * q, turn: a.turn + (b.turn - a.turn) * q }
    }
    /// How fast it is, in metres per second.
    pub fn speed(&self, t: f64) -> f64 {
        let end = self.way.len().saturating_sub(1) as f64 * self.every;
        let (a, b) = ((t - self.every).clamp(0.0, end), t.clamp(0.0, end));
        if b <= a {
            return 0.0;
        }
        let (p, q) = (self.at(a), self.at(b));
        (q.x - p.x).hypot(q.y - p.y) / (b - a)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Hit,
    Topple,
    Bounce,
    Break,
    Splash,
    /// Something is reached or passed.
    Pass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    pub t: f64,
    pub what: What,
    /// Which body.
    pub who: usize,
    /// 0 = hardly to be heard, 1 = as strong as it gets in this experiment.
    pub strength: f64,
}

/// What a number counts, so that it can be said in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Seconds,
    /// Metres.
    Length,
    /// Metres per second.
    Speed,
    /// Joules.
    Energy,
    Kilos,
    Count,
    /// "3.4 times"
    Times,
    Percent,
    Degrees,
}

pub type Numbers = BTreeMap<String, (f64, Unit)>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub bodies: Vec<Body>,
    /// In the order of time.
    pub events: Vec<Event>,
    pub numbers: Numbers,
    /// How long it takes, in real seconds.
    pub seconds: f64,
    /// The moment everybody waits for.
    pub moment: f64,
    /// Lines that do not move: ramps, tunnels.
    pub lines: Vec<Vec<(f64, f64)>>,
}

impl Run {
    pub fn number(&mut self, key: &str, v: f64, u: Unit) {
        self.numbers.insert(key.into(), (v, u));
    }
    pub fn get(&self, key: &str) -> f64 {
        self.numbers.get(key).map_or(0.0, |n| n.0)
    }
    pub fn event(&mut self, t: f64, what: What, who: usize, strength: f64) {
        self.events.push(Event { t, what, who, strength: strength.clamp(0.0, 1.0) });
    }
    /// All numbers of the result as bits, to prove that two runs are the same.
    pub fn print(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut add = |v: f64| h = (h ^ v.to_bits()).wrapping_mul(0x0100_0000_01b3);
        for b in &self.bodies {
            b.way.iter().for_each(|p| [p.x, p.y, p.turn].into_iter().for_each(&mut add));
        }
        self.events.iter().for_each(|e| [e.t, e.strength, e.who as f64].into_iter().for_each(&mut add));
        self.numbers.values().for_each(|n| add(n.0));
        [self.seconds, self.moment].into_iter().for_each(&mut add);
        h
    }
}
