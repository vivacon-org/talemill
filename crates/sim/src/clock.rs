//! From the time in the video to the time in the experiment. Most experiments last two
//! seconds or an hour, a scene lasts six seconds: so the clock runs faster or slower, always
//! by a round number that the picture can show.
use crate::track::Run;
use crate::{Args, num};

/// How fast time may run: round numbers only.
const ROUND: [f64; 27] = [10.0, 12.0, 15.0, 18.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 120.0, 150.0, 180.0, 200.0, 250.0, 300.0, 350.0, 400.0, 500.0, 600.0, 800.0];

/// The next round speed that is at least this fast: 1.5, 20, 350, or 1/8.
fn round_up(rate: f64) -> f64 {
    if !(1e-9..1e9).contains(&rate) {
        return 1.0;
    }
    if rate <= 1.0 {
        // slow motion: the largest whole number that is still quick enough
        return 1.0 / (1.0 / rate * 1.001).floor().max(1.0);
    }
    let ten = 10f64.powf(rate.log10().floor());
    ROUND.iter().map(|k| k / 10.0 * ten).find(|k| *k >= rate * 0.999).unwrap_or(rate)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    /// Seconds in the scene, seconds in the experiment.
    screen: f64,
    real: f64,
    rate: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clock {
    parts: Vec<Part>,
    end: f64,
}

/// On the screen, the slow motion before the decisive moment takes this long.
const BEFORE: f64 = 1.1;
const AFTER: f64 = 0.7;

impl Clock {
    /// "hit": the second of the scene in which the decisive moment comes. "slow": how many
    /// times slower the world is just before it. "skip": where the experiment starts.
    /// "rest": how many seconds of the scene are left for what comes after.
    pub fn new(run: &Run, a: &Args) -> Self {
        let skip = num(a, "skip", 0.0).clamp(0.0, run.seconds * 0.95);
        let hit = num(a, "hit", 4.0).clamp(0.5, 60.0);
        let wait = num(a, "wait", 0.4).clamp(0.0, hit * 0.6);
        let moment = num(a, "until", run.moment).clamp(skip + 1e-6, run.seconds.max(skip + 1e-6));
        let way = moment - skip;
        let slow = num(a, "slow", 0.0);
        let mut near = 0.0;
        let mut slow_rate = 1.0;
        if slow > 0.0 {
            slow_rate = 1.0 / slow;
            near = (BEFORE.min(hit * 0.35) * slow_rate).min(way * 0.5);
        }
        let slow_time = near / slow_rate;
        let room = hit - wait - slow_time;
        // a story fixes the speed: then the sounds before the moment fit, however fast the voice is
        let main = Some(num(a, "rate", 0.0)).filter(|r| *r > 0.0).unwrap_or_else(|| round_up((way - near) / room.max(0.1)));
        // it starts a little later rather than running at an odd speed
        let begin = hit - slow_time - (way - near) / main;
        let (start, first) = (begin.max(0.0), skip + (-begin).max(0.0) * main);
        let mut parts = vec![Part { screen: 0.0, real: first, rate: 0.0 }, Part { screen: start, real: first, rate: main }];
        let mut at = Part { screen: hit, real: moment, rate: main };
        if near > 0.0 {
            parts.push(Part { screen: hit - slow_time, real: moment - near, rate: slow_rate });
            parts.push(Part { screen: hit, real: moment, rate: slow_rate });
            at = Part { screen: hit + AFTER, real: moment + AFTER * slow_rate, rate: main };
        }
        // what is left may take its own time
        let left = (run.seconds - at.real).max(0.0);
        let rest = num(a, "rest", 3.0).clamp(0.3, 60.0);
        at.rate = if a.contains_key("rest") { round_up(left / rest) } else { main };
        parts.push(at);
        Self { parts, end: run.seconds }
    }

    fn part(&self, screen: f64) -> &Part {
        self.parts.iter().rev().find(|p| p.screen <= screen).unwrap_or(&self.parts[0])
    }
    /// The time in the experiment at this second of the scene.
    pub fn at(&self, screen: f64) -> f64 {
        let p = self.part(screen.max(0.0));
        (p.real + (screen.max(0.0) - p.screen) * p.rate).min(self.end)
    }
    /// The speed of the part before the decisive moment.
    pub fn main(&self) -> f64 {
        self.parts[1].rate
    }
    /// How fast it runs: 1 = as in life, 0 = it has not begun or is over.
    pub fn rate(&self, screen: f64) -> f64 {
        if self.at(screen) >= self.end { 0.0 } else { self.part(screen.max(0.0)).rate }
    }
    /// The second of the scene in which a moment of the experiment is seen.
    pub fn screen(&self, real: f64) -> Option<f64> {
        let i = self.parts.iter().rposition(|p| p.real <= real + 1e-9 && p.rate > 0.0)?;
        (real <= self.end + 1e-9).then(|| self.parts[i].screen + (real - self.parts[i].real).max(0.0) / self.parts[i].rate)
    }
}

/// "real time", "sped up x20", "slow motion x8".
pub fn label(rate: f64) -> String {
    let n = |v: f64| if (v - v.round()).abs() < 0.01 { format!("{}", v.round()) } else { format!("{v:.1}") };
    if rate <= 0.0 {
        String::new()
    } else if (rate - 1.0).abs() < 0.01 {
        "real time".into()
    } else if rate > 1.0 {
        format!("sped up x{}", n(rate))
    } else {
        format!("slow motion x{}", n(1.0 / rate))
    }
}
