//! The physics engine: small experiments that are worked out, not told. An experiment
//! gives the way of every body, what happens when, and the numbers. No files, no pictures,
//! no clock of the computer and no luck: the same experiment always gives the same result.
pub mod clock;
pub mod data;
pub mod flight;
pub mod idea;
pub mod num;
mod port;
pub mod sound;
pub mod story;
pub mod swing;
pub mod touch;
pub mod track;
pub mod words;

pub use clock::Clock;
pub use idea::{Idea, Refusal, understand};
pub use port::Lab;
pub use story::{Story, tell};
pub use studio_domain::script::Args;
pub use track::{Body, Event, Pose, Run, Unit, What};

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

/// "piano|feather" -> both names.
pub fn list(a: &Args, key: &str, or: &str) -> Vec<String> {
    a.get(key).map_or(or, String::as_str).split('|').map(|s| s.trim().to_lowercase()).collect()
}

pub fn num(a: &Args, key: &str, or: f64) -> f64 {
    a.get(key).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(or)
}

pub struct Experiment {
    pub id: &'static str,
    pub name: &'static str,
    /// The arguments that change the result; all others only change the picture.
    pub keys: &'static [&'static str],
    pub run: fn(&Args) -> Run,
}

const fn e(id: &'static str, name: &'static str, keys: &'static [&'static str], run: fn(&Args) -> Run) -> Experiment {
    Experiment { id, name, keys, run }
}

pub const EXPERIMENTS: [Experiment; 16] = [
    e("fall", "Something falls, with air", &["what", "on", "from", "air", "first"], flight::fall),
    e("dominoes", "Dominoes that grow", &["n", "grow", "first", "on"], touch::dominoes),
    e("throw", "How far does it fly?", &["what", "on", "air", "speed", "angle", "first"], flight::throw),
    e("orbit", "Throw a ball around a moon", &["on", "speed"], flight::orbit),
    e("bounce", "A ball bounces until it stops", &["what", "on", "from", "air"], flight::bounce),
    e("galton", "Balls fall through pegs", &["rows", "balls", "seed"], touch::galton),
    e("chaos", "Double pendulums that start alike", &["n", "gap", "angle", "time"], swing::chaos),
    e("wave", "A row of pendulums dances", &["n", "lap", "swings", "on"], swing::wave),
    e("race", "Balls race down bent tracks", &["wide", "high", "tracks", "same"], swing::race),
    e("stack", "Blocks lean over the edge", &["n", "more"], touch::stack),
    e("cradle", "Newton's cradle", &["n", "up", "heavy", "keep", "time"], swing::cradle),
    e("lift", "The cable of the elevator breaks", &["from", "on", "jump", "cut"], flight::lift),
    e("tunnel", "A tunnel through the Earth", &["on", "to"], flight::tunnel),
    e("swing", "Small pushes on a swing", &["long", "push", "pushes", "wrong", "on"], swing::swing),
    e("pi", "Two blocks count pi", &["digits"], swing::pi),
    e("tower", "Balls on top of balls", &["from", "balls", "ideal"], swing::tower),
];

/// The experiment of a scene: "sim fall what=piano" -> fall.
pub fn which(a: &Args) -> Option<&'static Experiment> {
    EXPERIMENTS.iter().find(|e| a.contains_key(e.id))
}

/// Finished experiments, so that a picture does not work out everything again. Pictures
/// are drawn by many threads at once: the first one works, the others wait for it.
type Slot = Arc<OnceLock<Arc<Run>>>;
static DONE: Mutex<VecDeque<(String, Slot)>> = Mutex::new(VecDeque::new());
const KEEP: usize = 24;

/// What decides the result, as text.
pub fn key(e: &Experiment, a: &Args) -> String {
    e.keys.iter().filter_map(|k| a.get(*k).map(|v| format!(" {k}={v}"))).fold(e.id.to_string(), |s, x| s + &x)
}

pub fn run(a: &Args) -> Option<Arc<Run>> {
    let e = which(a)?;
    let k = key(e, a);
    let slot = {
        let mut done = DONE.lock().unwrap_or_else(|x| x.into_inner());
        match done.iter().find(|d| d.0 == k) {
            Some(d) => d.1.clone(),
            None => {
                let s = Slot::default();
                done.push_back((k, s.clone()));
                if done.len() > KEEP {
                    done.pop_front();
                }
                s
            }
        }
    };
    Some(slot.get_or_init(|| Arc::new((e.run)(a))).clone())
}

/// "fall what=cat on=moon" as arguments; for tests and for code that has no script.
pub fn args(s: &str) -> Args {
    s.split_whitespace().map(|w| w.split_once('=').map_or((w.to_string(), "1".to_string()), |(k, v)| (k.to_string(), v.trim_matches('"').to_string()))).collect()
}
