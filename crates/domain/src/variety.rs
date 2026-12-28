//! Does a channel look like a factory? YouTube does not pay for videos that look "made with a
//! template", and its spam policy names channels with "the exact same background music" across
//! many videos (docs/EARNING.md). This file remembers how every video was told, finds the
//! habits, and proposes another way for the next one. The score is our own measure; no
//! platform publishes one.
use crate::channel::Channel;
use crate::earning::alike;
use crate::kind::Kind;
use crate::review::plain;
use crate::script::Script;
use crate::tension::{self, Tool};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// Somebody sees a pattern in the videos they saw last, not in those of a year ago.
pub const LAST: usize = 10;

/// One way to do something: (id, name for the user, what the writer hears).
pub type Way = (&'static str, &'static str, &'static str);

/// The ways to tell a true story. A kind names the ones that fit it (packs/kinds, "shapes").
pub const SHAPES: [Way; 12] = [
    ("straight", "Step by step", "who, where, when; the plan; it goes wrong step by step; the end"),
    ("backwards", "The end first", "the strange end first, then back, step by step, to the small thing that started it"),
    ("riddle", "A riddle", "a question; two answers that sound right and are wrong; the true one, which is stranger"),
    ("two-sides", "Two sides", "change between two people who want the opposite, until they meet"),
    ("one-day", "One day", "one single day, hour by hour, with the clock"),
    ("one-thing", "Follow one thing", "follow a single object from hand to hand; everybody does something else with it"),
    ("recipe", "A recipe", "polite instructions for doing it yourself in 4 or 5 steps, each with a card like *STEP 2*. Every step is what really happened"),
    ("trial", "In court", "a trial: who or what is accused, the evidence against, the evidence for, and the verdict in the last scene. Only true evidence"),
    ("myth", "What everybody believes", "first what most people believe; then the one detail that does not fit; then what really happened"),
    ("numbers", "Three numbers", "three numbers from the FACTS tell everything. Each one comes first, without an explanation, and then its scenes explain it"),
    ("witness", "One small person", "follow the least important one who was really there: the clerk, the cook, the horse. Tell only what this one could see"),
    ("then-today", "Then and today", "change between that time and the same place or thing today, scene by scene"),
];

/// The ways to begin. A year is the way everybody takes, so it is known but never proposed.
pub const OPENINGS: [Way; 5] = [
    ("question", "a question", "a question that nobody can answer with yes or no"),
    ("you", "speaks to the viewer", "a sentence that puts \"you\" into the scene"),
    ("number", "a number", "a number that nobody expects, without a year"),
    ("statement", "a plain statement", "the middle of the action: somebody does something strange, and nobody knows yet why"),
    ("year", "a year", ""),
];

/// The ways to end.
pub const ENDINGS: [Way; 5] = [
    ("question", "a question", "a question that people want to answer in the comments"),
    ("you", "speaks to the viewer", "one sentence to the viewer: what to look at, or to try, tonight"),
    ("today", "what is left today", "what is left of it today"),
    ("punch", "a very short sentence", "a dry joke of at most 5 words that points back to the first scene"),
    ("quiet", "a quiet sentence", "one quiet sentence without a joke"),
];

/// What is left when nothing stands out. Nobody notices such a sentence, so it is no habit.
const PLAIN: [&str; 2] = ["statement", "quiet"];

/// How the camera is led. "lively" is what the studio always did.
pub const HANDS: [Way; 4] = [
    ("lively", "Lively", "hard close-ups between calm moments"),
    ("calm", "Calm", "slow moves towards the people, hardly a cut"),
    ("near", "Near", "close to the faces, hard cuts"),
    ("wide", "From far to near", "every scene begins with the whole place and comes nearer"),
];

fn way(all: &[Way], id: &str) -> Option<Way> {
    all.iter().find(|w| w.0 == id).copied()
}

/// What stands in the header after "shape:", as one of the known ones.
pub fn shape(said: &str) -> Option<Way> {
    let id = said.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join("-");
    way(&SHAPES, &id)
}

/// How one video was told.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Print {
    pub title: String,
    /// "" = nobody wrote it down: a video from before.
    pub shape: String,
    pub opening: &'static str,
    pub ending: &'static str,
    pub hand: String,
    /// What keeps people in it (tension.rs); "" = nobody wrote it down.
    pub tension: String,
    pub kind: String,
    pub style: String,
    pub music: String,
    /// Where it begins.
    pub place: String,
    pub first: String,
    pub words: String,
}

fn year(w: &str) -> bool {
    w.len() == 4 && w.parse::<u32>().is_ok_and(|y| (1000..2100).contains(&y))
}

/// The sentences of a narration.
fn sentences(t: &str) -> Vec<String> {
    crate::stage::split_sentences(t).into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn opening(s: &str) -> &'static str {
    let w = plain(s);
    let has = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    match () {
        _ if s.trim_end_matches(['"', '\'']).ends_with('?') => "question",
        _ if has(&["you", "your", "yours", "imagine"]) => "you",
        _ if w.iter().any(|w| year(w)) => "year",
        _ if w.iter().take(3).any(|w| w.starts_with(|c: char| c.is_ascii_digit())) => "number",
        _ if s.is_empty() => "",
        _ => "statement",
    }
}

fn ending(s: &str) -> &'static str {
    let w = plain(s);
    let has = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    match () {
        _ if s.trim_end_matches(['"', '\'']).ends_with('?') => "question",
        _ if has(&["you", "your", "yours", "tonight"]) => "you",
        _ if has(&["today", "still", "now"]) => "today",
        _ if s.is_empty() => "",
        _ if w.len() <= 5 => "punch",
        _ => "quiet",
    }
}

impl Print {
    pub fn of(s: &Script, c: &Channel) -> Self {
        let words = s.narration();
        let all = sentences(&words);
        let or = |k: &str, other: &str| if s.get(k).is_empty() { other.to_string() } else { s.get(k).to_string() };
        let place = s.scenes.first().map(|x| x.args.get("style").or(x.args.get("show")).cloned().unwrap_or(x.bg.clone())).unwrap_or_default();
        Self {
            title: s.get("title").into(),
            shape: shape(s.get("shape")).map_or(String::new(), |w| w.0.into()),
            opening: all.first().map_or("", |s| opening(s)),
            ending: all.last().map_or("", |s| ending(s)),
            hand: or("hand", "lively"),
            tension: tension::read(s.get("tension")),
            kind: or("kind", "story"),
            style: or("style", &c.style),
            music: s.get("music").into(),
            place,
            first: all.first().cloned().unwrap_or_default(),
            words,
        }
    }

    /// Only what somebody chose: what the way of telling itself demands ("You wake up ...") is its
    /// form and no habit.
    pub fn chosen(mut self, kind: &Kind) -> Self {
        let (opening, ending) = kind.free();
        self.opening = if opening { self.opening } else { "" };
        self.ending = if ending { self.ending } else { "" };
        self
    }
}

/// Something that comes again and again in a channel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Habit {
    /// "Music"
    pub what: String,
    /// "Baltic Levity"
    pub value: String,
    /// In how many of how many videos.
    pub times: usize,
    pub of: usize,
    pub ok: bool,
    /// What to do about it; empty when nothing has to be done.
    pub advice: String,
}

/// How different the last videos of a channel are.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Variety {
    /// 0 to 100; 0 when there are too few videos to say anything.
    pub score: f32,
    pub videos: usize,
    /// The worst first.
    pub habits: Vec<Habit>,
}

/// The value that comes most often: (value, times, of how many that are known).
fn most<'a>(v: impl Iterator<Item = &'a str>) -> (String, usize, usize) {
    let all: Vec<&str> = v.filter(|x| !x.is_empty()).collect();
    let n = |x: &str| all.iter().filter(|y| **y == x).count();
    let best = all.iter().map(|x| (n(x), *x)).max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(a.1)));
    best.map_or((String::new(), 0, 0), |(k, x)| (x.to_string(), k, all.len()))
}

/// Looks at the last videos of a channel, the newest first. That all are of one kind is no habit: every
/// way of telling has one channel. What can change inside of it is what counts.
pub fn look(all: &[Print]) -> Variety {
    let all = &all[..all.len().min(LAST)];
    let mut out = Variety { videos: all.len(), ..Default::default() };
    if all.len() < 3 {
        return out;
    }
    let named = |l: &[Way], id: &str| way(l, id).map_or(id.to_string(), |w| w.1.to_string());
    // (what, most frequent, weight, the part of the videos that may share it, advice)
    let rows: [(&str, (String, usize, usize), f32, f32, &str); 8] = [
        ("Way of telling", most(all.iter().map(|p| p.shape.as_str())), 3.0, 0.34, "Let the writer choose: every new video gets another shape by itself."),
        ("First sentence", most(all.iter().map(|p| p.opening)), 2.0, 0.5, "New videos change it by themselves. In a finished one you can change it on the page Story."),
        ("Last sentence", most(all.iter().map(|p| p.ending)), 1.5, 0.5, "New videos change it by themselves. In a finished one you can change it on the page Story."),
        ("What keeps people in it", most(all.iter().map(|p| p.tension.as_str())), 1.0, 0.6, "Let the studio choose: every new video gets another one by itself."),
        ("Music", most(all.iter().map(|p| p.music.as_str())), 2.5, 0.15, "New videos change it by themselves. For a finished one, choose other music on the page Sound."),
        ("Look", most(all.iter().map(|p| p.style.as_str())), 2.0, 0.7, "Give the channel a second and a third look (Channel settings, \"Other looks\"); they take turns."),
        ("Camera", most(all.iter().map(|p| p.hand.as_str())), 1.0, 0.6, "New videos change it by themselves."),
        ("First place", most(all.iter().map(|p| p.place.as_str())), 0.5, 0.5, "Begin some of them in another place."),
    ];
    let (mut sum, mut weights) = (0.0, 0.0);
    for (what, (value, times, of), weight, share, advice) in rows {
        if of < 3 {
            if what == "Way of telling" && all.iter().any(|p| !p.words.is_empty()) {
                let value = if of == 0 { "not written down in these videos; new ones do it".into() } else { format!("known of {of} of these videos so far; new ones write it down") };
                out.habits.push(Habit { what: what.into(), value, of: all.len(), ok: true, ..Default::default() });
            }
            continue;
        }
        // once is no habit
        let same = (times - 1) as f32 / (of - 1) as f32;
        let plain = matches!(what, "First sentence" | "Last sentence") && PLAIN.contains(&value.as_str());
        let ok = plain || times <= 1 || times as f32 <= (share * of as f32).max(1.0) || (times == 2 && share > 0.2);
        // everything that is allowed is no reason for fewer points
        sum += weight * if ok { 1.0 } else { 1.0 - same };
        weights += weight;
        let value = match what {
            "Way of telling" => named(&SHAPES, &value),
            "First sentence" => named(&OPENINGS, &value),
            "Last sentence" => named(&ENDINGS, &value),
            "Camera" => named(&HANDS, &value),
            "What keeps people in it" => tension::names(&value),
            _ => value,
        };
        out.habits.push(Habit { what: what.into(), value, times, of, ok, advice: if ok { String::new() } else { advice.into() } });
    }
    // two videos that say the same are worse than any habit
    let pairs = all.iter().enumerate().flat_map(|(i, a)| all[i + 1..].iter().map(move |b| (a, b)));
    let twins = pairs.map(|(a, b)| (alike(&a.words, &b.words), a, b)).max_by(|x, y| x.0.total_cmp(&y.0));
    if let Some((k, a, b)) = twins {
        let ok = k <= 0.18;
        sum += 3.0 * if ok { 1.0 } else { 0.0 };
        weights += 3.0;
        let value = if ok { "every video says something new".into() } else { if a.title == b.title { format!("\"{}\" is there twice", a.title) } else { format!("{:.0}% of \"{}\" is also in \"{}\"", k * 100.0, a.title, b.title) } };
        out.habits.push(Habit { what: "Words".into(), value, times: if ok { 0 } else { 2 }, of: all.len(), ok, advice: if ok { String::new() } else { "Tell one of them anew.".into() } });
    }
    out.score = if weights > 0.0 { (100.0 * sum / weights).round() } else { 0.0 };
    out.habits.sort_by(|a, b| a.ok.cmp(&b.ok).then((b.times * a.of.max(1)).cmp(&(a.times * b.of.max(1)))));
    out
}

/// What one video has in common with the ones before it: (good, sentence for the user).
pub fn beside(this: &Print, before: &[Print]) -> Vec<(bool, String)> {
    let last = &before[..before.len().min(LAST)];
    let mut out = vec![];
    if last.is_empty() {
        return out;
    }
    if let Some(o) = last.iter().find(|o| !this.music.is_empty() && o.music == this.music) {
        out.push((false, format!("The same music plays in \"{}\". Choose other music on the page Sound.", o.title)));
    } else if !this.music.is_empty() {
        out.push((true, format!("No other of the last {} videos has this music.", last.len())));
    }
    if let Some(w) = way(&SHAPES, &this.shape) {
        let n = last.iter().take(5).filter(|o| o.shape == this.shape).count();
        out.push(if n >= 2 { (false, format!("{n} of the last {} videos are told in the same way ({}).", last.len().min(5), w.1)) } else { (true, format!("It is told in its own way: {}.", w.1)) });
    }
    if !tension::tools(&this.tension).is_empty() {
        out.push((true, format!("What keeps people in it: {}.", tension::names(&this.tension).to_lowercase())));
    }
    let near = &last[..last.len().min(4)];
    for (what, mine, theirs, names) in [("begin", this.opening, near.iter().filter(|o| o.opening == this.opening).count(), &OPENINGS), ("end", this.ending, near.iter().filter(|o| o.ending == this.ending).count(), &ENDINGS)] {
        if let Some(w) = way(names, mine).filter(|w| theirs >= 3 && !PLAIN.contains(&w.0)) {
            out.push((false, format!("{theirs} of the last {} videos {what} in the same way as this one: {}.", near.len(), w.1)));
        }
    }
    out
}

/// How the next video is told, so that it is no copy of the last ones.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recipe {
    /// To choose from, the longest unused first. The writer takes the one that fits the facts.
    pub shapes: Vec<Way>,
    pub openings: Vec<Way>,
    pub endings: Vec<Way>,
    pub hand: String,
    /// What keeps people in it, and what the user said about it: "" = the writer takes one of these.
    pub tension: Vec<Tool>,
    pub wanted: String,
    pub style: String,
    pub music: String,
    /// The first sentences of the last videos.
    pub said: Vec<String>,
    /// There are no facts: the story is made up.
    pub invented: bool,
}

/// The ones that were not used for the longest time first. "used": the newest first.
fn rested<T: Clone>(all: &[T], used: &[&str], seed: usize, id: impl Fn(&T) -> &str) -> Vec<T> {
    let mut v: Vec<(usize, usize, T)> = all
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let ago = used.iter().position(|u| *u == id(x)).unwrap_or(usize::MAX);
            // those that nobody used yet come in another order every time
            (usize::MAX - ago, (i + 1).wrapping_mul(seed | 1).wrapping_mul(2_654_435_761) >> 7 & 0xffff, x.clone())
        })
        .collect();
    v.sort_by_key(|x| (x.0, x.1));
    v.into_iter().map(|x| x.2).collect()
}

/// "before": the videos of the channel, the newest first. "tunes": the music that fits.
/// "seed": anything that is different for every video.
pub fn next(before: &[Print], channel: &Channel, kind: &Kind, tunes: &[String], seed: usize) -> Recipe {
    let used = |f: fn(&Print) -> &str| before.iter().map(f).collect::<Vec<_>>();
    let fits: Vec<Way> = kind.shapes.iter().filter_map(|s| way(&SHAPES, s)).collect();
    let looks: Vec<String> = std::iter::once(&channel.style).chain(&channel.looks).filter(|s| !s.is_empty()).cloned().collect();
    let good: Vec<Way> = OPENINGS.iter().filter(|w| !w.2.is_empty()).copied().collect();
    let (opening, ending) = kind.free();
    // a very short one is over before anything could come back
    let room = kind.words.1 > 110;
    let tension = match kind.tension.as_str() {
        _ if !ending => vec![],
        "" if room => {
            let told: Vec<&str> = before.iter().flat_map(|p| tension::tools(&p.tension)).map(|t| t.id).collect();
            rested(&tension::TOOLS, &told, seed, |t| t.id).into_iter().take(2).collect()
        }
        said => tension::tools(said),
    };
    Recipe {
        tension,
        wanted: if ending { kind.tension.clone() } else { String::new() },
        shapes: rested(&fits, &used(|p| &p.shape), seed, |w| w.0).into_iter().take(4).collect(),
        openings: if opening { rested(&good, &used(|p| p.opening), seed, |w| w.0).into_iter().take(2).collect() } else { vec![] },
        endings: if ending { rested(&ENDINGS, &used(|p| p.ending), seed, |w| w.0).into_iter().take(2).collect() } else { vec![] },
        hand: rested(&HANDS, &used(|p| &p.hand), seed, |w| w.0).first().map_or(String::new(), |w| w.0.into()),
        style: if looks.len() > 1 { rested(&looks, &used(|p| &p.style), seed, |s| s).swap_remove(0) } else { String::new() },
        music: rested(tunes, &used(|p| &p.music), seed, |s| s).into_iter().next().unwrap_or_default(),
        said: before.iter().take(4).map(|p| p.first.clone()).filter(|f| !f.is_empty()).collect(),
        invented: kind.invented(),
    }
}

impl Recipe {
    /// What the writer hears. "opens": it may choose the first sentence itself.
    pub fn ask(&self, opens: bool) -> String {
        let mut t = String::new();
        let opens = opens && !self.openings.is_empty();
        if self.shapes.is_empty() && !opens && self.endings.is_empty() {
            return t;
        }
        let ways = |l: &[Way]| l.iter().map(|w| w.2).collect::<Vec<_>>().join("; or ");
        let what = if self.invented { "this story" } else { "the FACTS" };
        let _ = writeln!(t, "\nHOW TO TELL THIS ONE. It must not look like the last videos of the channel.");
        if let Some(w) = self.shapes.first() {
            let _ = writeln!(t, "- Choose the ONE shape that fits {what} best, and add its name to the header as a line of its own, like this: shape: {}", w.0);
        }
        for w in &self.shapes {
            let _ = writeln!(t, "  {}: {}.", w.0, w.2);
        }
        if opens {
            let _ = writeln!(t, "- The first sentence is {}.", ways(&self.openings));
            if !self.said.is_empty() {
                let _ = writeln!(t, "  The last videos began with these sentences; begin in another way: {}", self.said.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(" "));
            }
        }
        if !self.endings.is_empty() {
            let _ = writeln!(t, "- The last sentence is {}. If people suffered, it is quiet.", ways(&self.endings));
        }
        t += &tension::ask(&self.tension, self.wanted.is_empty(), self.invented);
        t
    }

    /// Writes down in the header how this video is told. What stands there already stays.
    pub fn dress(&self, outline: &str) -> String {
        let Some((head, body)) = outline.split_once("\n---") else { return outline.to_string() };
        let told = head.lines().find_map(|l| l.strip_prefix("shape:")).and_then(shape);
        // the line of the writer stays where it is, in our spelling; an unknown shape goes
        let mut lines: Vec<String> = head.lines().filter_map(|l| if l.starts_with("shape:") { told.map(|w| format!("shape: {}", w.0)) } else { Some(l.to_string()) }).collect();
        let has = |lines: &[String], k: &str| lines.iter().any(|l| l.strip_prefix(k).is_some_and(|r| r.starts_with(':')));
        let said = |k: &str| head.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')).unwrap_or("").trim().to_string();
        // what the writer says about a thing is only true when it really comes back
        let thing = Some(said("thing")).filter(|t| tension::scenes_with(body, t) >= tension::TIMES).unwrap_or_default();
        let tools = if self.wanted.is_empty() { tension::tools(&said("tension")).into_iter().take(1).filter(|t| t.id != "thing" || !thing.is_empty()).map(|t| t.id).collect() } else { self.wanted.clone() };
        lines.retain(|l| !l.starts_with("tension:") && !l.starts_with("thing:"));
        let thing = if tools.contains("thing") { thing } else { String::new() };
        for (k, v) in [("tension", tools.as_str()), ("thing", &thing), ("hand", self.hand.as_str()), ("style", &self.style), ("music", &self.music), ("ambience", "yes")] {
            if !v.is_empty() && !has(&lines, k) {
                lines.push(format!("{k}: {v}"));
            }
        }
        format!("{}\n---{body}", lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(title: &str, music: &str, shape: &str, words: &str) -> Print {
        let s = crate::script::parse(&format!("title: {title}\nmusic: {music}\nshape: {shape}\n---\n== city\n{words}\n")).unwrap();
        Print::of(&s, &Channel::default())
    }

    #[test]
    fn knows_how_a_story_begins_and_ends() {
        for (s, want) in [("Who pays a man to catch rats?", "question"), ("You wake up at 5.", "you"), ("In 1932, Australia went to war with birds.", "year"), ("20,000 birds ate the wheat.", "number"), ("A man wanted a photo from the sky.", "statement")] {
            assert_eq!(opening(s), want, "{s}");
        }
        for (s, want) in [("Which one would you take?", "question"), ("Look at your ketchup tonight.", "you"), ("The bridge still stands.", "today"), ("The birds won.", "punch"), ("Nobody ever found the man who had built the first one.", "quiet")] {
            assert_eq!(ending(s), want, "{s}");
        }
    }

    #[test]
    fn a_factory_gets_few_points_and_a_colourful_channel_many() {
        let same: Vec<Print> = (0..8).map(|i| told(&format!("V{i}"), "one-tune", "straight", &format!("In 19{i}2 the war number{i} began. Nobody{i} was proud{i}."))).collect();
        let v = look(&same);
        assert!(v.score < 45.0, "{v:?}");
        assert!(!v.habits[0].ok && v.habits.iter().any(|h| h.what == "Music" && h.times == 8 && !h.ok));
        let first = ["Who did it?", "You wake up.", "20 men wait.", "A king runs."];
        let mixed: Vec<Print> = (0..8).map(|i| Print { style: ["a", "b", "c"][i % 3].into(), kind: ["story", "photos"][i % 2].into(), hand: HANDS[i % 4].0.into(), place: format!("p{i}"), ..told(&format!("V{i}"), &format!("tune{i}"), SHAPES[i].0, &format!("{} {}", first[i % 4], ["Really?", "Look at your shoe.", "It still stands.", "He won."][i % 4])) }).collect();
        let v = look(&mixed);
        assert!(v.score > 95.0, "{v:?}");
        assert_eq!(look(&mixed[..2]).score, 0.0, "two videos have no habits");
    }

    #[test]
    fn the_form_of_a_channel_is_no_habit() {
        let you = Kind { id: "you-are-there".into(), ..Default::default() };
        let days: Vec<Print> = (0..4).map(|i| told(&format!("Day {i}"), &format!("tune{i}"), SHAPES[i].0, &format!("You wake up as job{i}. The boss{i} never found the key{i} again."))).collect();
        let bad = |v: &[Print]| look(v).habits.into_iter().filter(|h| !h.ok).map(|h| h.what).collect::<Vec<_>>();
        assert_eq!(bad(&days), ["First sentence", "Look", "Camera", "First place"], "as if it were a told story");
        let own: Vec<Print> = days.into_iter().map(|p| p.chosen(&you)).collect();
        let v = look(&own);
        assert_eq!(bad(&own), ["Look", "Camera", "First place"], "{v:?}");
        assert!(v.habits.iter().any(|h| h.what == "Last sentence" && h.times == 4 && h.ok), "a quiet sentence is what is left when nothing stands out: {v:?}");
        // the ends that somebody notices still count, and the next video gets another one
        let jokes: Vec<Print> = own.iter().map(|p| Print { ending: "punch", ..p.clone() }).collect();
        assert!(bad(&jokes).contains(&"Last sentence".to_string()));
        let r = next(&jokes, &Channel::default(), &you, &[], 3);
        assert!(r.openings.is_empty() && r.endings.len() == 2 && r.endings.iter().all(|w| w.0 != "punch"));
        let ask = r.ask(true);
        assert!(ask.contains("The last sentence is") && !ask.contains("shape") && !ask.contains("The first sentence"), "{ask}");
        let talk = Kind { play: "talk".into(), ..Default::default() };
        assert_eq!(next(&jokes, &Channel::default(), &talk, &[], 3).ask(true), "");
    }

    #[test]
    fn the_next_one_is_told_in_another_way() {
        let kind = Kind { shapes: SHAPES.iter().map(|s| s.0.to_string()).collect(), ..Default::default() };
        let tunes: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        let channel = Channel { style: "sticker".into(), looks: vec!["papercut".into()], ..Default::default() };
        let mut before: Vec<Print> = vec![];
        for i in 0..12usize {
            let r = next(&before, &channel, &kind, &tunes, i * 7 + 3);
            assert_eq!((r.shapes.len(), r.openings.len()), (4, 2));
            for p in before.iter().take(8) {
                assert!(r.shapes.iter().all(|s| s.0 != p.shape), "{} was used a short time ago", p.shape);
            }
            if let Some(p) = before.first() {
                assert!(r.music != p.music && r.style != p.style && r.hand != p.hand);
            }
            assert!(before.iter().take(2).all(|p| p.music != r.music));
            let words = if i % 2 == 0 { "Who did it? Nobody knows it." } else { "You wake up. It still stands." };
            before.insert(0, Print { hand: r.hand, style: r.style, ..told("x", &r.music, r.shapes[0].0, words) });
        }
    }

    #[test]
    fn the_header_remembers_it() {
        let r = Recipe { hand: "calm".into(), music: "a".into(), style: "papercut".into(), ..Default::default() };
        let t = r.dress("title: X\nshape: Two Sides\nmusic: mine\n---\n[city] you\nHello.\n");
        assert_eq!(t, "title: X\nshape: two-sides\nmusic: mine\nhand: calm\nstyle: papercut\nambience: yes\n---\n[city] you\nHello.\n");
        assert_eq!(r.dress(&t), t, "a second time changes nothing");
        assert!(!r.dress("title: X\nshape: banana\n---\nHi.").contains("shape"));
    }

    #[test]
    fn says_what_a_video_shares_with_the_last_ones() {
        let old = [told("Old", "tune", "riddle", "Who did it? He won."), told("Older", "b", "riddle", "Who was it? He won.")];
        let n = beside(&told("New", "tune", "riddle", "Who is it? Nobody knows."), &old);
        assert!(n.iter().filter(|x| !x.0).count() == 2 && n[0].1.contains("\"Old\""), "{n:?}");
        assert!(beside(&told("New", "c", "trial", "A man runs."), &old).iter().all(|x| x.0));
    }
}
