//! Which sound belongs to what happens, and when it is heard in the scene.
use crate::track::{Run, What};
use crate::{Args, Clock, which};

#[derive(Debug, Clone, PartialEq)]
pub struct Beat {
    /// Seconds in the scene.
    pub at: f64,
    pub sound: &'static str,
    pub gain: f64,
    /// The picture shakes.
    pub shake: bool,
}

/// No more than this many sounds a second, or it is noise.
const GAP: f64 = 0.09;
/// And no more than this many in a scene.
const MOST: f64 = 28.0;

pub fn beats(a: &Args, run: &Run, clock: &Clock, until: f64) -> Vec<Beat> {
    let Some(e) = which(a) else { return vec![] };
    let mut out: Vec<Beat> = vec![];
    let gap = if run.events.len() as f64 > MOST * 2.0 { GAP.max(until / MOST) } else { GAP };
    for x in &run.events {
        let Some(at) = clock.screen(x.t).filter(|t| *t < until) else { continue };
        let what = run.bodies.get(x.who).map_or("", |b| b.what.as_str());
        let (sound, gain) = match (e.id, x.what) {
            ("fall", What::Break) => ("splat", 0.8),
            ("fall", _) if what == "piano" => ("crash", 1.0),
            ("fall", _) if x.strength < 0.3 => ("tap", 0.6),
            ("fall", _) => ("thud", 0.9),
            ("throw", _) => ("thud", 0.5),
            ("dominoes", What::Topple) => (if x.strength < 0.6 { "tick" } else { "thud" }, 0.35 + 0.4 * x.strength),
            ("dominoes", _) => ("boom", 1.0),
            ("bounce", _) => ("boing", 0.6 * x.strength),
            ("galton", _) => ("tick", 0.18),
            ("chaos", _) => ("whoosh", 0.25),
            ("wave", _) => ("ding", 0.6),
            ("race", _) => ("ding", x.strength),
            ("stack", What::Pass) => ("slide", 0.5),
            ("stack", What::Topple) => ("whoosh", 0.4),
            ("stack", _) => ("crash", 0.8),
            ("cradle", _) => ("tick", x.strength),
            ("lift", What::Break) => ("snap", 1.0),
            ("lift", What::Hit) => ("crash", 1.0),
            ("lift", _) => ("boing", 0.6),
            ("tunnel", _) => ("whoosh", 0.6),
            ("swing", _) => ("swish", 0.4),
            ("pi", _) => ("tick", 0.5),
            ("tower", What::Bounce) => ("boing", 0.7 * x.strength),
            ("tower", _) => ("pop", 0.7),
            _ => ("ding", 0.5),
        };
        // what the sound library has
        let sound = match sound { "splat" => "splash", "snap" => "gun", s => s };
        if gain < 0.05 {
            continue;
        }
        if let Some(last) = out.last_mut().filter(|l| at - l.at < gap) {
            if gain > last.gain {
                (last.sound, last.gain) = (sound, gain);
            }
            continue;
        }
        let heavy = x.strength > 0.45 && matches!(x.what, What::Hit | What::Break) && matches!(e.id, "fall" | "dominoes" | "stack" | "lift") && !(e.id == "lift" && x.what == What::Break);
        out.push(Beat { at, sound, gain, shake: heavy });
    }
    out
}

/// "-0.4 tick 0.4|0 crash 1 !": how the beats stand in a script (see director.rs), counted
/// from the decisive moment.
pub fn write(b: &[Beat], hit: f64) -> String {
    b.iter().map(|b| format!("{:.2} {} {:.2}{}", b.at - hit, b.sound, b.gain, if b.shake { " !" } else { "" })).collect::<Vec<_>>().join("|")
}
