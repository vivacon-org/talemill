//! The story without AI. The experiment runs first; then sentences from small books
//! (packs/experiments/story-*.toml) tell what happened. A book has many parts (openings,
//! runs, reasons, twists, endings) with many ways to say every sentence. Chance picks,
//! rules judge, and the best of many tries wins. No number stands in a book: all of them
//! come from the experiment or from the data files.
use crate::data::{self, DATA};
use crate::idea::{Idea, Refusal, near, understand};
use crate::num::{Rng, seed_of};
use crate::track::{Run, Unit};
use crate::{Args, Clock, sound, words, words::capital};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};

/// A finished outline, in the format of the writer (docs/SCRIPT-FORMAT.md, "Outlines").
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Story {
    pub title: String,
    pub outline: String,
    pub experiment: &'static str,
    /// Every number that is said, as it is said, and where it comes from.
    pub numbers: Vec<(String, String)>,
    pub sources: Vec<String>,
    /// How long it will be, about.
    pub seconds: f64,
    /// What the rules did not like; empty when all is well.
    pub faults: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Part {
    pub kind: String,
    /// "air & !alive & #speed > 1.5*#m:speed"
    pub when: String,
    /// More experiments for this part, by a short name.
    pub runs: BTreeMap<String, String>,
    /// Words that are picked by chance: other = ["feather", "cat"].
    pub pick: BTreeMap<String, Vec<String>>,
    pub text: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Book {
    /// What is meant when nothing is said.
    pub normal: BTreeMap<String, String>,
    /// Orders of the parts; one is picked.
    pub plan: Vec<String>,
    pub title: Vec<String>,
    pub about: Vec<String>,
    pub tags: String,
    pub thumb: Vec<String>,
    pub sources: Vec<String>,
    /// Words that tell at once what the video is about. People decide in two seconds: the
    /// first sentence has one of them, or a name or a number of the experiment.
    pub hook: String,
    pub part: Vec<Part>,
    /// Only in the shared book: sentences that fit everywhere, hosts and sets.
    pub pool: BTreeMap<String, Vec<String>>,
}

const BOOKS: [(&str, &str); 18] = [
    ("lines", include_str!("../../../packs/experiments/story-lines.toml")),
    ("fall", include_str!("../../../packs/experiments/story-fall.toml")),
    ("side", include_str!("../../../packs/experiments/story-side.toml")),
    ("dominoes", include_str!("../../../packs/experiments/story-dominoes.toml")),
    ("throw", include_str!("../../../packs/experiments/story-throw.toml")),
    ("orbit", include_str!("../../../packs/experiments/story-orbit.toml")),
    ("bounce", include_str!("../../../packs/experiments/story-bounce.toml")),
    ("galton", include_str!("../../../packs/experiments/story-galton.toml")),
    ("chaos", include_str!("../../../packs/experiments/story-chaos.toml")),
    ("wave", include_str!("../../../packs/experiments/story-wave.toml")),
    ("race", include_str!("../../../packs/experiments/story-race.toml")),
    ("stack", include_str!("../../../packs/experiments/story-stack.toml")),
    ("cradle", include_str!("../../../packs/experiments/story-cradle.toml")),
    ("lift", include_str!("../../../packs/experiments/story-lift.toml")),
    ("tunnel", include_str!("../../../packs/experiments/story-tunnel.toml")),
    ("swing", include_str!("../../../packs/experiments/story-swing.toml")),
    ("pi", include_str!("../../../packs/experiments/story-pi.toml")),
    ("tower", include_str!("../../../packs/experiments/story-tower.toml")),
];
static LIBRARY: LazyLock<BTreeMap<&'static str, Book>> = LazyLock::new(|| BOOKS.iter().map(|(id, t)| (*id, toml::from_str(t).unwrap_or_else(|e| { log::warn!("story-{id}.toml: {e}"); Book::default() }))).collect());

/// Mistakes in the books that a reader can see without running them; for the tests.
pub fn mistakes() -> Vec<String> {
    let mut out: Vec<String> = BOOKS.iter().filter_map(|(id, t)| toml::from_str::<Book>(t).err().map(|e| format!("story-{id}.toml: {e}"))).collect();
    for (id, b) in LIBRARY.iter() {
        for p in b.part.iter().filter(|p| ["ask", "tell", "bet"].contains(&p.kind.as_str())) {
            // "(on=earth) ..." and "(on!=earth) ..." are the same line for two cases
            for l in p.text.lines().filter(|l| !l.is_empty() && !l.starts_with('[')).take(if p.text.lines().any(|l| l.starts_with('(')) && p.text.lines().nth(1).is_some_and(|l| l.starts_with('(')) { 2 } else { 1 }) {
                let l = l.trim_start_matches('^');
                let ways = l.strip_prefix('(').and_then(|x| x.split_once(") ")).map_or(l, |x| x.1);
                for w in ways.split(" / ").map(|w| w.split_inclusive(['.', '!', '?']).next().unwrap_or(w)) {
                    if !w.contains('{') && !plain(w).iter().any(|x| b.hook.split(' ').any(|h| h == x)) {
                        out.push(format!("story-{id}.toml: the first sentence does not say what it is about: {w}"));
                    }
                }
            }
        }
        // "(on!=earth)" is also true where nobody said which world: the book must say it
        let conds = b.part.iter().flat_map(|p| std::iter::once(p.when.as_str()).chain(p.text.lines().filter_map(|l| l.trim_start_matches(['^', '?']).strip_prefix('(').and_then(|x| x.split_once(')')).map(|x| x.0))));
        if !b.normal.contains_key("on") && conds.into_iter().any(|c| c.contains("on=") || c.contains("on!=")) {
            out.push(format!("story-{id}.toml: \"normal\" must say where it happens, or (on!=earth) is true on Earth"));
        }
        let lines = b.part.iter().flat_map(|p| p.text.lines().filter(|l| !l.starts_with('['))).chain(b.pool.iter().filter(|p| p.0 != "sets").flat_map(|p| p.1).map(String::as_str)).chain(b.title.iter().chain(&b.about).chain(&b.thumb).map(String::as_str));
        for l in lines {
            let outside: String = l.split('{').enumerate().map(|(i, x)| if i == 0 { x } else { x.split_once('}').map_or("", |y| y.1) }).collect();
            let cond = outside.trim_start_matches(['^', '?', ' ']).strip_prefix('(').and_then(|x| x.split_once(')')).map_or(outside.as_str(), |x| x.1);
            // these are differences and ratios of other numbers: {speed-jump} always adds up
            if ["left", "saved", "later", "lead", "faster", "high_times", "shot_times"].iter().chain(if *id == "dominoes" { &[][..] } else { &["times"][..] }).any(|n| l.contains(&format!("{{{n}}}")) || l.contains(&format!(":{n}}}"))) {
                out.push(format!("story-{id}.toml: work it out from the two numbers that are said: {l}"));
            }
            if cond.contains(|c: char| c.is_ascii_digit()) {
                out.push(format!("story-{id}.toml: a number must come from the experiment: {l}"));
            }
        }
    }
    out
}

const RATE: f64 = 3.1; // words a second, as in length.rs
const BREATH: f64 = 0.12;

/// How long the voice of the studio needs, measured on a finished video (speed 1.12):
/// "110" is three words for the ear.
fn spoken(sentences: &[String], scenes: usize) -> f64 {
    let word = |w: &str| match w.chars().filter(char::is_ascii_digit).count() { 0 | 1 => 1.0, 2 => 1.5, 3 => 3.0, _ => 5.0 };
    sentences.iter().map(|s| s.split_whitespace().map(word).sum::<f64>() / 3.9 + 0.26).sum::<f64>() + scenes as f64 * 0.35 + 0.5
}

/// The idea of a user -> a complete outline, or why not. "seed": another one tells it in
/// another way. "used": the narrations of the other videos, whose sentences are avoided.
pub fn tell(idea: &str, seed: u64, used: &[&str]) -> Result<Story, Refusal> {
    let i = understand(idea)?;
    tell_idea(&i, seed, used).ok_or_else(|| Refusal { why: "This experiment gives nothing worth telling. Try another height or another thing.".into(), ideas: near(idea, 3) })
}

pub fn tell_idea(idea: &Idea, seed: u64, used: &[&str]) -> Option<Story> {
    let several = |k: &str| idea.args.get(k).is_some_and(|v| v.contains('|'));
    let name = if idea.experiment == "fall" && (several("what") || several("on")) { "side" } else { idea.experiment };
    let book = LIBRARY.get(name)?;
    let used = Used::new(used);
    let mut cache = BTreeMap::new();
    let mut best: Option<(f64, Story)> = None;
    for k in 0..90 {
        let mut t = Teller::new(book, idea, seed.wrapping_mul(1_000_003).wrapping_add(k), &used, &mut cache)?;
        let Some((cost, story)) = t.tell() else { continue };
        if best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, story));
        }
        if best.as_ref().is_some_and(|b| b.0 <= 0.0) {
            break;
        }
    }
    best.map(|b| b.1)
}

/// "It lands at 101 mph." -> "it lands at # mph": two stories with other numbers are the same.
fn plain(s: &str) -> Vec<String> {
    let w = s.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()).filter(|w| !w.is_empty());
    w.map(|w| if w.starts_with(|c: char| c.is_ascii_digit()) { "#".into() } else { w }).collect()
}

/// "8.8 miles an hour" is no end of a sentence.
fn sentences(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut from = 0;
    for (i, c) in text.char_indices().filter(|x| ['.', '!', '?'].contains(&x.1)) {
        let end = i + c.len_utf8();
        if text[end..].chars().next().is_none_or(char::is_whitespace) {
            out.push(&text[from..end]);
            from = end;
        }
    }
    out.push(&text[from..]);
    out.into_iter().filter(|s| !s.trim().is_empty()).collect()
}

/// What was said before, in other videos and in this one.
#[derive(Debug, Clone, Default)]
struct Used {
    sentences: BTreeSet<String>,
    runs: BTreeSet<String>,
}

/// More words than this in a row must not come again.
pub const SAME: usize = 5;

impl Used {
    fn new(texts: &[&str]) -> Self {
        let mut u = Self::default();
        texts.iter().flat_map(|t| sentences(t)).for_each(|s| u.add(s));
        u
    }
    fn add(&mut self, sentence: &str) {
        let w = plain(sentence);
        self.runs.extend(w.windows(SAME + 1).map(|x| x.join(" ")));
        self.sentences.insert(w.join(" "));
    }
    /// 0 = new, 1 = a part of it was said, 3 = all of it.
    fn old(&self, text: &str) -> f64 {
        sentences(text).into_iter().map(plain).map(|w| {
            if w.len() > SAME && self.sentences.contains(&w.join(" ")) { 3.0 } else if w.windows(SAME + 1).any(|x| self.runs.contains(&x.join(" "))) { 1.0 } else { 0.0 }
        }).sum()
    }
}

type Cache = BTreeMap<String, Arc<Run>>;

struct Teller<'a> {
    book: &'a Book,
    lines: &'a Book,
    rng: Rng,
    /// The experiments by name; "" is the main one.
    runs: BTreeMap<String, (Args, Arc<Run>)>,
    /// The ones that are in the story.
    shown: Vec<Args>,
    words: BTreeMap<String, String>,
    used: Used,
    old: f64,
    numbers: Vec<(String, String)>,
    cache: &'a mut Cache,
    experiment: &'static str,
}

/// "fall what=piano from=eiffel hit=5.2 beats=...": first what happens, then when.
fn text_of(a: &Args, experiment: &str) -> String {
    const LAST: [&str; 7] = ["hit", "slow", "rate", "skip", "until", "rest", "beats"];
    const FIRST: [&str; 3] = ["what", "from", "on"];
    let place = |k: &str| FIRST.iter().position(|x| *x == k).or(LAST.iter().position(|x| *x == k).map(|i| i + 9)).unwrap_or(5);
    let mut v: Vec<(&String, &String)> = a.iter().filter(|(k, _)| *k != experiment).collect();
    v.sort_by_key(|x| place(x.0));
    v.into_iter().fold(experiment.to_string(), |s, (k, v)| if v.contains(' ') { format!("{s} {k}=\"{v}\"") } else { format!("{s} {k}={v}") })
}


impl<'a> Teller<'a> {
    fn new(book: &'a Book, idea: &Idea, seed: u64, used: &Used, cache: &'a mut Cache) -> Option<Self> {
        let mut args = idea.args.clone();
        for (k, v) in &book.normal {
            args.entry(k.clone()).or_insert_with(|| v.clone());
        }
        let lines = LIBRARY.get("lines")?;
        let mut t = Self { book, lines, rng: Rng(seed), runs: BTreeMap::new(), shown: vec![], words: BTreeMap::new(), used: used.clone(), old: 0.0, numbers: vec![], cache, experiment: idea.experiment };
        t.start("", args)?;
        let host = t.any(&lines.pool.get("hosts").cloned().unwrap_or_default())?;
        t.words.insert("host".into(), host);
        Some(t)
    }

    /// One of them, by chance.
    fn any(&mut self, l: &[String]) -> Option<String> {
        if l.is_empty() { None } else { Some(l[self.rng.below(l.len())].clone()) }
    }

    /// Runs an experiment, or takes it from the ones that have run.
    fn start(&mut self, name: &str, args: Args) -> Option<()> {
        let e = crate::which(&args)?;
        let run = match self.cache.get(&crate::key(e, &args)) {
            Some(r) => r.clone(),
            None => {
                let r = crate::run(&args)?;
                self.cache.insert(crate::key(e, &args), r.clone());
                r
            }
        };
        self.runs.insert(name.into(), (args, run));
        Some(())
    }

    // ---- words and numbers ----

    /// "the piano", "on Mars": words about the thing, place or world of an experiment.
    fn word(&mut self, args: &Args, name: &str) -> Option<String> {
        let (lane, name) = match name.split_once('.') {
            Some(("b", n)) => (1, n),
            Some(("c", n)) => (2, n),
            _ => (0, name),
        };
        let pick = |key: &str, or: &str| { let l = crate::list(args, key, or); l.get(lane).or(if l.len() == 1 { l.first() } else { None }).cloned() };
        let thing = || pick("what", "piano").and_then(|w| data::thing(&w));
        let world = || pick("on", "earth").map(|w| data::world(&w));
        Some(match name {
            "a" => thing()?.say.clone(),
            "the" => thing()?.the.clone(),
            "short" => thing()?.short.clone(),
            "weight" => return self.note(thing()?.mass, Unit::Kilos, &thing()?.how, ""),
            "on" => world()?.on.clone(),
            "world" => if world()?.id == "moon" { "the Moon".into() } else { world()?.name.clone() },
            "place" => match data::place(args.get("from")?) {
                Some(p) => p.say.clone(),
                None => format!("{} up", self.note(args.get("from")?.parse().ok()?, Unit::Length, "the idea of the user", "")?),
            },
            "joke" | "punch" => {
                let l = if name == "joke" { &thing()?.joke } else { &thing()?.last };
                let fresh: Vec<String> = l.iter().filter(|j| self.used.old(j) == 0.0).cloned().collect();
                return self.any(if fresh.is_empty() { l } else { &fresh });
            }
            _ => return None,
        })
    }

    /// Writes a number as it is spoken, and remembers where it comes from.
    fn note(&mut self, v: f64, u: Unit, from: &str, way: &str) -> Option<String> {
        let s = match way {
            "" => words::say(v, u),
            "show" => words::show(v, u),
            "brief" => words::brief(v, u),
            "bare" => words::say(v, u).split(' ').next()?.to_string(),
            // a comparison people can picture
            "like" => return self.compare(v, u),
            "car" => return Some(format!("a car at {}", self.note((v * 2.0 / DATA.car.mass).sqrt(), Unit::Speed, "energy", "")?)),
            _ => return None,
        };
        self.numbers.push((s.clone(), from.to_string()));
        Some(s)
    }

    /// "twice as fast as a cheetah at full speed"
    fn compare(&mut self, v: f64, u: Unit) -> Option<String> {
        let (marks, how) = match u {
            Unit::Speed => (&DATA.speed, "fast"),
            Unit::Length => (&DATA.height, "high"),
            _ => return None,
        };
        let m = marks.iter().rev().find(|m| m.v <= v * 1.1).or(marks.first())?;
        let k = v / m.v;
        Some(match k {
            k if k < 0.9 => format!("not even as {how} as {}", m.say),
            k if k < 1.12 => format!("about as {how} as {}", m.say),
            k if k < 1.75 => format!("{} than {}", if how == "fast" { "faster" } else { "higher" }, m.say),
            k if k < 2.3 => format!("about twice as {how} as {}", m.say),
            k => format!("{} as {how} as {}", self.note(k, Unit::Times, "comparison", "")?, m.say),
        })
    }

    /// The value behind "speed", "m:speed" or "b.speed".
    fn value(&self, name: &str) -> Option<(f64, Unit)> {
        let (run, n) = name.split_once(':').unwrap_or(("", name));
        self.runs.get(run)?.1.numbers.get(n).copied()
    }

    /// What stands in curly brackets.
    fn fill(&mut self, inner: &str) -> Option<String> {
        let (name, way) = inner.split_once('|').unwrap_or((inner, ""));
        if let Some((a, b)) = name.split_once('/') {
            let ((x, _), (y, _)) = (self.value(a)?, self.value(b)?);
            let u = self.value(a)?.1;
            // it must fit the two numbers that people hear
            let s = words::times(x, y, u)?;
            self.numbers.push((s.clone(), name.to_string()));
            return Some(s);
        }
        if let Some((a, b)) = name.split_once('-') {
            let ((x, u), (y, _)) = (self.value(a)?, self.value(b)?);
            let s = words::minus(x, y, u, if way == "brief" { words::brief } else { words::say })?;
            self.numbers.push((s.clone(), name.to_string()));
            return Some(s);
        }
        if let Some((v, u)) = self.value(name) {
            return self.note(v, u, name, way);
        }
        let (run, n) = name.split_once(':').unwrap_or(("", name));
        let args = self.runs.get(run)?.0.clone();
        let w = self.words.get(name).cloned().or_else(|| self.word(&args, n))?;
        Some(if way == "loud" { w.to_uppercase() } else { w })
    }

    /// Fills in all brackets; None when something is not known here.
    fn filled(&mut self, t: &str) -> Option<String> {
        let mut out = String::new();
        let mut rest = t;
        while let Some((before, after)) = rest.split_once('{') {
            let (inner, end) = after.split_once('}')?;
            out += before;
            out += &self.fill(inner)?;
            rest = end;
        }
        out += rest;
        Some(out)
    }

    // ---- conditions ----

    fn side(&self, t: &str) -> Option<f64> {
        let t = t.trim();
        let (k, n) = t.split_once('*').map_or((1.0, t), |(k, n)| (k.trim().parse().unwrap_or(1.0), n.trim()));
        match n.strip_prefix('#') {
            Some(n) => Some(k * self.value(n)?.0),
            None => n.parse().ok(),
        }
    }
    /// The titles, texts or thumbnails that are true here: "(on!=earth) What {a} does {on}".
    fn fitting(&self, l: &[String]) -> Vec<String> {
        l.iter().filter_map(|l| match l.strip_prefix('(').and_then(|x| x.split_once(") ")) {
            Some((c, l)) => self.holds(c).then(|| l.to_string()),
            None => Some(l.clone()),
        }).collect()
    }
    fn holds(&self, c: &str) -> bool {
        c.split('&').map(str::trim).filter(|c| !c.is_empty()).all(|c| {
            if let Some((a, b)) = c.split_once('>') {
                return self.side(a).zip(self.side(b)).is_some_and(|(a, b)| a > b);
            }
            if let Some((a, b)) = c.split_once('<') {
                return self.side(a).zip(self.side(b)).is_some_and(|(a, b)| a < b);
            }
            let args = &self.runs[""].0;
            if let Some((k, v)) = c.split_once("!=") {
                return args.get(k.trim()).is_none_or(|x| x != v.trim());
            }
            if let Some((k, v)) = c.split_once('=') {
                return args.get(k.trim()).is_some_and(|x| x == v.trim());
            }
            let (want, name) = c.strip_prefix('!').map_or((true, c), |n| (false, n));
            let world = data::world(&crate::list(args, "on", "earth")[0]);
            let thing = data::thing(&crate::list(args, "what", "piano")[0]);
            let place = args.get("from").and_then(|f| data::place(f));
            want == match name {
                "air" => world.air > 0.005 && args.get("air").is_none_or(|a| a != "0"),
                "alive" => thing.is_some_and(|t| t.alive),
                "place" => place.is_some(),
                "house" => place.is_some_and(|p| ["tower", "building", "pisa"].contains(&p.shape.as_str())),
                "worlds" => args.get("on").is_some_and(|v| v.contains('|')),
                "pair" => args.get("what").is_some_and(|v| v.contains('|')),
                "three" => ["on", "what"].iter().any(|k| args.get(*k).is_some_and(|v| v.matches('|').count() > 1)),
                _ => false,
            }
        })
    }

    // ---- parts ----

    /// One way to say this line, as new as possible.
    fn sentence(&mut self, line: &str) -> Option<String> {
        let mut ways: Vec<String> = vec![];
        for w in line.split(" / ").map(str::trim) {
            match w.strip_prefix('@') {
                Some(p) => ways.extend(self.lines.pool.get(p).into_iter().flatten().cloned()),
                None => ways.push(w.to_string()),
            }
        }
        // shuffled, then the first one that is new
        for i in (1..ways.len()).rev() {
            ways.swap(i, self.rng.below(i + 1));
        }
        let mut best: Option<(f64, String, usize)> = None;
        for w in ways {
            let before = self.numbers.len();
            let Some(s) = self.filled(&w) else { self.numbers.truncate(before); continue };
            let s = words::capitals(&s);
            let old = self.used.old(&s.replace(['^', '*'], " "));
            if best.as_ref().is_none_or(|b| old < b.0) {
                let mine = self.numbers.len() - before;
                if let Some(b) = &best {
                    self.numbers.drain(before - b.2..before);
                }
                best = Some((old, s, mine));
                if old == 0.0 {
                    break;
                }
            } else {
                self.numbers.truncate(before);
            }
        }
        let (old, s, _) = best?;
        self.old += old;
        for x in sentences(&s.replace(['^', '*'], " ")) {
            self.used.add(x);
        }
        Some(s)
    }

    /// Can this part be told here? Its experiments run first.
    fn ready(&mut self, p: &Part) -> bool {
        let easy = |c: &&str| !c.contains(':');
        let first: Vec<&str> = p.when.split('&').filter(easy).collect();
        if !self.holds(&first.join("&")) {
            return false;
        }
        for (k, l) in &p.pick {
            let main = self.runs[""].0.clone();
            let free: Vec<String> = l.iter().filter(|x| !main.values().any(|v| v.split('|').any(|v| v == x.as_str()))).cloned().collect();
            let Some(w) = self.any(&free) else { return false };
            self.words.insert(k.clone(), w);
        }
        for (name, what) in &p.runs {
            let main = self.runs[""].0.clone();
            let text = what.split('{').enumerate().map(|(i, x)| match x.split_once('}').filter(|_| i > 0) {
                Some((k, rest)) => main.get(k).or(self.words.get(k)).cloned().unwrap_or_default() + rest,
                None => x.to_string(),
            }).collect::<String>();
            let args: Args = crate::args(&text).into_iter().filter(|(_, v)| !v.is_empty()).collect();
            if self.start(name, args).is_none() {
                return false;
            }
        }
        self.holds(&p.when)
    }

    /// The scenes of a part: "[tag]" and the text.
    fn part(&mut self, p: &Part, out: &mut Vec<(String, Vec<String>)>) {
        for l in p.text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if l.starts_with('[') {
                let sets = self.lines.pool.get("sets").cloned().unwrap_or_default();
                let free: Vec<String> = sets.iter().filter(|s| !out.iter().any(|o| o.0.starts_with(&format!("[{s}]")))).cloned().collect();
                let set = self.any(&free).unwrap_or_default();
                let mut tag = l.replace("{set}", &set);
                for (name, (args, _)) in &self.runs {
                    let experiment = crate::which(args).map_or("", |e| e.id);
                    tag = tag.replace(&format!("{{{}}}", if name.is_empty() { "main" } else { name }), &text_of(args, experiment));
                }
                let Some(tag) = self.filled(&tag) else { continue };
                out.push((tag, vec![]));
                continue;
            }
            let (mark, l) = l.strip_prefix('^').filter(|_| l.starts_with("^(")).map_or((false, l), |l| (true, l));
            let (maybe, l) = l.strip_prefix("? ").map_or((false, l), |l| (true, l));
            let (cond, l) = l.strip_prefix('(').and_then(|x| x.split_once(") ")).unwrap_or(("", l));
            if (maybe && self.rng.unit() < 0.4) || !self.holds(cond) {
                continue;
            }
            // "^" in front of a line is for every way to say it
            let (mark, l) = l.strip_prefix('^').map_or((mark, l), |l| (true, l));
            if let (Some(s), Some(scene)) = (self.sentence(l), out.last_mut()) {
                scene.1.push(if mark { format!("^{s}") } else { s });
            }
        }
    }

    fn tell(&mut self) -> Option<(f64, Story)> {
        let plan = self.any(if self.book.plan.is_empty() { &self.lines.plan } else { &self.book.plan })?;
        let mut told: BTreeSet<usize> = BTreeSet::new();
        let mut scenes: Vec<(String, Vec<String>)> = vec![];
        for kind in plan.split_whitespace() {
            let mut n: Vec<usize> = (0..self.book.part.len()).filter(|i| self.book.part[*i].kind == kind && !told.contains(i)).collect();
            for i in (1..n.len()).rev() {
                n.swap(i, self.rng.below(i + 1));
            }
            let book = self.book;
            let Some(i) = n.into_iter().find(|i| self.ready(&book.part[*i])) else { continue };
            told.insert(i);
            let names: Vec<String> = book.part[i].runs.keys().cloned().chain([String::new()]).collect();
            self.shown.extend(names.iter().filter_map(|n| self.runs.get(n)).map(|r| r.0.clone()));
            self.part(&book.part[i], &mut scenes);
        }
        scenes.retain(|s| !s.1.is_empty());
        self.judge(scenes)
    }

    // ---- the whole ----

    /// Seconds from the start of a scene to every sentence, and to the end.
    fn times(text: &[String]) -> Vec<f64> {
        let mut t = 0.1;
        let mut out = vec![t];
        for s in text {
            t += s.split_whitespace().count() as f64 / RATE + BREATH;
            out.push(t);
        }
        out
    }

    /// Fits an experiment to its sentences: its moment comes with the word after "^".
    fn stage(&self, tag: &str, text: &[String]) -> String {
        let inner = tag.trim_start_matches('[').split(']').next().unwrap_or("");
        let mut a = crate::args(inner);
        let Some(run) = crate::run(&a) else { return tag.to_string() };
        a.remove("sim");
        let times = Self::times(text);
        let end = times.last().copied().unwrap_or(4.0);
        let hit = text.iter().enumerate().find_map(|(i, s)| s.split_once('^').map(|(b, _)| times[i] + b.split_whitespace().count() as f64 / RATE)).unwrap_or(end * 0.72).max(0.8);
        a.insert("hit".into(), format!("{hit:.1}"));
        // "near": only the last moments, in real time
        if a.remove("near").is_some() {
            let moment = crate::num(&a, "until", run.moment);
            a.insert("skip".into(), format!("{:.2}", (moment - hit).max(0.0)));
        }
        if !a.contains_key("rest") {
            a.insert("rest".into(), format!("{:.1}", (end - hit - 0.4).max(0.8)));
        }
        let clock = Clock::new(&run, &a);
        a.entry("rate".into()).or_insert_with(|| format!("{}", clock.main()));
        let clock = Clock::new(&run, &a);
        let beats = sound::write(&sound::beats(&a, &run, &clock, end), hit);
        if !beats.is_empty() {
            a.insert("beats".into(), beats);
        }
        let experiment = crate::which(&a).map_or("", |e| e.id);
        format!("[sim {}]", text_of(&a, experiment))
    }

    /// Joins everything and gives every fault a price.
    fn judge(&mut self, scenes: Vec<(String, Vec<String>)>) -> Option<(f64, Story)> {
        let mut faults: Vec<(f64, String)> = vec![];
        let sentences: Vec<String> = scenes.iter().flat_map(|s| &s.1).flat_map(|t| sentences(t).into_iter().map(|x| x.replace('^', "").trim().to_string())).filter(|s| !s.is_empty()).collect();
        let len = |s: &String| s.split_whitespace().count();
        let words: usize = sentences.iter().map(len).sum();
        let seconds = spoken(&sentences, scenes.len());
        // platforms pay from 61 seconds on, and some voices are faster than others
        if !(70.0..=93.0).contains(&seconds) {
            faults.push((1.0 + (seconds - 81.0).abs() / 10.0, format!("it lasts {seconds:.0} seconds")));
        }
        let hook = sentences.first().map_or(0, len);
        if !(4..=14).contains(&hook) {
            faults.push((3.0, format!("the first sentence has {hook} words")));
        }
        for s in sentences.iter().filter(|s| len(s) > 15) {
            faults.push((0.5, format!("too long: {s}")));
        }
        let middle = words as f64 / sentences.len().max(1) as f64;
        if !(5.0..=12.5).contains(&middle) {
            faults.push((2.0, format!("{middle:.1} words in a sentence")));
        }
        if self.old > 0.0 {
            faults.push((self.old, "some words were used before".into()));
        }
        // three sentences that begin alike sound like a list
        let mut heads: BTreeMap<String, usize> = BTreeMap::new();
        sentences.iter().for_each(|s| *heads.entry(plain(s).into_iter().take(1).collect()).or_default() += 1);
        for (h, n) in heads.iter().filter(|h| *h.1 > 5 && !["the", "it", "a", "#"].contains(&h.0.as_str())) {
            faults.push((0.2, format!("{n} sentences begin with \"{h}\"")));
        }

        let mut titles: Vec<String> = vec![];
        for t in self.fitting(&self.book.title) {
            let before = self.numbers.len();
            match self.filled(&t).map(|t| capital(&t)).filter(|t| t.chars().count() < 45) {
                Some(t) => titles.push(t),
                None => self.numbers.truncate(before),
            }
        }
        let title = self.any(&titles)?;
        let about = self.fitting(&self.book.about);
        let about = self.any(&about).and_then(|t| self.filled(&t)).map(|t| capital(&t)).unwrap_or_default();
        let thumbs: Vec<String> = self.fitting(&self.book.thumb).iter().filter_map(|t| self.filled(t)).map(|t| t.to_uppercase()).filter(|t| t.split('|').all(|x| x.chars().count() < 19) && t.split_once('|').is_none_or(|(a, b)| a != b)).collect();
        let thumb = self.any(&thumbs)?;
        let tags = self.book.tags.clone();
        let tags = self.filled(&tags).unwrap_or_default().to_lowercase();

        let sources = self.sources();
        let mut out = format!("title: {title}\nabout: {about}\ntags: {tags}\nthumb: {thumb}\n");
        for s in &sources {
            out += &format!("source: {s}\n");
        }
        out += "---\n";
        let mut body = vec![];
        for (tag, text) in &scenes {
            let tag = if tag.starts_with("[sim ") { self.stage(tag, text) } else { tag.clone() };
            // the mark must stand in front of a word, not alone
            body.push(format!("{tag}\n{}", text.join(" ").replace('^', if tag.starts_with("[sim ") { "{cam moment} " } else { "" }).replace("  ", " ")));
        }
        out += &body.join("\n\n");
        out.push('\n');
        let cost = faults.iter().map(|f| f.0).sum();
        Some((cost, Story { title, outline: out, experiment: self.experiment, numbers: self.numbers.clone(), sources, seconds, faults: faults.into_iter().map(|f| f.1).collect() }))
    }

    /// The articles behind the numbers of all experiments of this story.
    fn sources(&self) -> Vec<String> {
        let mut names: Vec<&str> = vec![];
        for args in &self.shown {
            names.extend(args.get("what").into_iter().flat_map(|w| w.split('|')).filter_map(data::thing).flat_map(|t| t.source.split('|')));
            names.extend(args.get("from").and_then(|p| data::place(p)).into_iter().flat_map(|p| p.source.split('|')));
            names.extend(args.get("on").into_iter().flat_map(|w| w.split('|')).flat_map(|w| data::world(w).source.split('|')));
        }
        names.extend(self.book.sources.iter().map(String::as_str));
        let mut out: Vec<String> = vec![];
        for n in names.into_iter().filter(|n| !n.is_empty()) {
            let s = format!("Wikipedia, \"{n}\" (CC BY-SA 4.0) https://en.wikipedia.org/wiki/{}", link(n));
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out.push("Own calculation: the physics engine of Video Studio (docs/PHYSICS.md)".into());
        out
    }
}

/// "Vesna Vulović" -> "Vesna_Vulovi%C4%87"
fn link(n: &str) -> String {
    n.replace(' ', "_").bytes().map(|b| if b.is_ascii() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// A seed from a text, so that the same idea in the same video is told in the same way.
pub fn seed(text: &str) -> u64 {
    seed_of(text)
}
