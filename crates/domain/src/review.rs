//! The quality check: measures a finished video against fixed targets.
use crate::hook::SECONDS;
use crate::ports::{MediaFacts, Said};
use crate::script::Script;
use crate::storyboard::{Aspect, Storyboard};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Check {
    pub group: String,
    pub name: String,
    pub value: String,
    pub target: String,
    /// 1 = fine, 0.5 = worth a look, 0 = fix it.
    pub score: f32,
    pub weight: f32,
    /// Where to look, in seconds.
    pub at: Option<f32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Report {
    pub checks: Vec<Check>,
}

/// The picture at one moment: every box drawn, in full-size pixels.
pub struct Sample {
    pub t: f32,
    pub boxes: Vec<(String, [f32; 4])>,
}

impl Report {
    pub fn score(&self) -> f32 {
        let w: f32 = self.checks.iter().map(|c| c.weight).sum();
        100.0 * self.checks.iter().map(|c| c.weight * c.score).sum::<f32>() / w.max(1.0)
    }
    fn add(&mut self, group: &str, name: &str, value: String, target: &str, score: f32, weight: f32) {
        self.checks.push(Check { group: group.into(), name: name.into(), value, target: target.into(), score, weight, at: None });
    }
    /// The moment the last check is about.
    fn at(&mut self, t: Option<f32>) {
        if let Some(c) = self.checks.last_mut().filter(|c| c.score < 0.99) {
            c.at = t;
        }
    }
    /// Every check as one sentence that says what to do: (fine, sentence, moment).
    pub fn advice(&self) -> Vec<(bool, String, Option<f32>)> {
        self.checks.iter().map(|c| (c.score >= 0.99, if c.score >= 0.99 { praise(c) } else { advice(c) }, c.at)).collect()
    }
    pub fn text(&self) -> String {
        let mut s = format!("score {:.0}/100 for the craft. Whether the story is boring is another question: studio watch asks a first viewer.\n", self.score());
        let mut last = "";
        for c in &self.checks {
            if c.group != last {
                s += &format!("\n{}\n", c.group.to_uppercase());
                last = &c.group;
            }
            let mark = if c.score >= 0.99 { "ok  " } else if c.score > 0.0 { "look" } else { "FIX " };
            s += &format!("  {mark} {:<26} {:<34} target {}\n", c.name, c.value, c.target);
        }
        s
    }
}

fn praise(c: &Check) -> String {
    let v = &c.value;
    match c.name.as_str() {
        "size" => "The picture has the right size.".into(),
        "length" => format!("The length is good: {v}."),
        "loudness" | "true peak" => return if c.name == "loudness" { "The volume is what YouTube and TikTok expect.".into() } else { "The sound never crackles.".into() },
        "black picture" => "The picture is never black.".into(),
        "frozen picture" => "The picture never freezes.".into(),
        "silence" => "There are no long silences.".into(),
        "hook" => format!("The first sentence is short and strong ({v})."),
        "sentence length" => "The sentences are easy to follow.".into(),
        "speaking pace" => format!("The voice has a good speed ({v})."),
        "sources" => format!("{v} sources are named."),
        "voice understood" => "Every word of the voice can be understood.".into(),
        "longest still moment" => "Something new happens all the time.".into(),
        "changes per minute" => "The picture is lively.".into(),
        "changes in first 3 s" => "The first three seconds catch the eye.".into(),
        "first 10 seconds" => format!("A lot happens in the first ten seconds ({v}). There most people decide whether they stay."),
        "average scene" => "The scenes have a good length.".into(),
        "text outside the frame" => "All words are inside the picture.".into(),
        "text over text" => "No words lie on top of other words.".into(),
        "text over a face" => "No words cover a face.".into(),
        "empty stage" => "There is always something to look at.".into(),
        "words you can see" => format!("The pictures show what the words say, in {v}."),
        "things in the air" => "Everything stands, lies or is held; nothing hangs in the air.".into(),
        n => format!("{n}: {v}"),
    }
}

fn advice(c: &Check) -> String {
    let v = &c.value;
    match c.name.as_str() {
        "size" => format!("The picture has the wrong size ({v}). Make the video again."),
        "length" => format!("The video is {v} long, better {}: TikTok pays from one minute on, YouTube allows ads in the middle from eight.", c.target),
        "loudness" => format!("The volume is {v}; apps expect -14. Make the video again or change the volume sliders."),
        "true peak" => "The sound may crackle. Turn the effects down a little.".into(),
        "black picture" => format!("The picture is black for {v}."),
        "frozen picture" => format!("The picture stands still for {v}. Let something happen there."),
        "silence" => format!("There is a silence of {v}. Make a pause shorter."),
        "hook" => format!("The first sentence has {v}, better {}: say the strangest thing first.", c.target),
        "sentence length" => format!("Your sentences have {v} on average, better {}.", c.target),
        "speaking pace" => format!("The voice speaks {v}, better {}. Change the speed in Sound, or the pauses.", c.target),
        "sources" => "Name at least two sources, so that people can check the facts.".into(),
        "voice understood" => format!("Some words may be hard to understand ({v}). The listener makes mistakes too, so listen yourself, and use 'Say it like this' to fix what is wrong."),
        "longest still moment" => format!("Nothing new happens for {v}. Add something there."),
        "changes per minute" => format!("Only {v} changes per minute. Add more things that move or appear."),
        "changes in first 3 s" => "Not much happens in the first three seconds. Show the most surprising thing at once.".into(),
        "first 10 seconds" => format!("Only {v} in the first ten seconds, better {}. There nine of ten people decide whether they stay.", c.target),
        "average scene" => format!("A scene lasts {v} on average, better {}: split long scenes, join very short ones.", c.target),
        "text outside the frame" => format!("Words are cut off at the edge ({v})."),
        "text over text" => format!("Words lie on top of other words ({v})."),
        "text over a face" => format!("Words cover a face ({v}). Move them."),
        "empty stage" => format!("The stage is empty for {v}. Put something there."),
        "words you can see" => format!("Only in {v} something happens that the words talk about, better {}. Let people do what is said: take, give, carry, break something.", c.target),
        "things in the air" => format!("Things hang in the air ({v}). Put them into a hand or on the ground."),
        n => format!("{n}: {v}, better {}", c.target),
    }
}

/// 1 inside [lo, hi], falling to 0 at the outer limits.
fn within(v: f32, lo: f32, hi: f32, out_lo: f32, out_hi: f32) -> f32 {
    if v >= lo && v <= hi {
        1.0
    } else if v < lo {
        ((v - out_lo) / (lo - out_lo)).clamp(0.0, 1.0) * 0.8
    } else {
        ((out_hi - v) / (out_hi - hi)).clamp(0.0, 1.0) * 0.8
    }
}

/// Every moment at which something changes in the picture, in order; the start and the end too.
pub fn events(b: &Storyboard) -> Vec<f32> {
    let mut ev: Vec<f32> = vec![0.0, b.duration];
    for s in &b.scenes {
        ev.push(s.start);
        ev.extend(s.camera.iter().map(|c| c.at));
        for a in &s.actors {
            ev.push(a.enter);
            ev.extend(a.exit);
            ev.extend(a.changes.iter().map(|c| c.at));
        }
    }
    ev.sort_by(f32::total_cmp);
    ev
}

pub fn review(script: &Script, b: &Storyboard, aspect: Aspect, m: Option<&MediaFacts>, samples: &[Sample], heard: Option<&Heard>) -> Report {
    let mut r = Report::default();
    let (w, h) = aspect.size();
    // ---- file ----
    if let Some(m) = m {
        r.add("file", "size", format!("{}x{}", m.width, m.height), &format!("{w}x{h}"), f32::from(m.width == w && m.height == h), 3.0);
        let quick = script.get("length") == "quick";
        // as long as there are pictures to see
        let own = script.get("pictures") == crate::album::OWN;
        r.add("file", "length", format!("{:.0} s", m.duration), if own { "12-180 s" } else if quick { "12-45 s" } else { "61-180 s, or 8-20 min" }, if m.duration > 480.0 { 1.0 } else if own { within(m.duration, 12.0, 180.0, 6.0, 260.0) } else if quick { within(m.duration, 12.0, 45.0, 6.0, 75.0) } else { within(m.duration, 61.0, 180.0, 45.0, 260.0) }, 2.0);
        r.add("file", "loudness", format!("{:.1} LUFS", m.loudness), "-14 +/- 1", within(m.loudness, -15.0, -13.0, -18.0, -11.0), 3.0);
        r.add("file", "true peak", format!("{:.1} dB", m.true_peak), "-1 or lower", within(m.true_peak, -30.0, -0.9, -60.0, 0.3), 2.0);
        r.add("file", "black picture", format!("{:.1} s", m.black_seconds), "0 s", within(m.black_seconds, 0.0, 0.1, -1.0, 1.0), 2.0);
        r.add("file", "frozen picture", format!("{:.1} s at most", m.longest_freeze), "under 1.2 s", within(m.longest_freeze, 0.0, 1.2, -1.0, 3.0), 2.0);
        r.add("file", "silence", format!("{:.1} s at most", m.longest_silence), "under 1.2 s", within(m.longest_silence, 0.0, 1.2, -1.0, 3.0), 1.0);
    }

    // ---- script ----
    let hook = script.scenes[0].lines.first().map_or(0, |l| l.words.iter().position(|w| w.text.ends_with(['.', '!', '?'])).map_or(l.words.len(), |p| p + 1));
    // people who talk to each other use shorter sentences than somebody who tells a story, and leave gaps
    let talks = b.scenes.iter().flat_map(|s| &s.said).any(|l| !l.who.is_empty());
    let (first, long, pace) = if talks { ((2.0, 14.0), (2.5, 13.0), (105.0, 190.0)) } else { ((4.0, 14.0), (5.0, 13.0), (150.0, 190.0)) };
    // another language has other words: every syllable of Vietnamese is one
    let tongue = crate::album::tongue(script.get("language"));
    let (first, long, pace, fast) = if tongue.code.is_empty() { (first, long, pace, 220.0) } else { ((3.0, 18.0), (4.0, 18.0), tongue.pace, tongue.pace.1 + 60.0) };
    let span = |x: (f32, f32)| format!("{}-{}", x.0, x.1);
    // the user can decide that a video begins calmly
    let hooked = !crate::hook::calm(script);
    if hooked {
        r.add("script", "hook", format!("{hook} words"), &(span(first) + " words"), within(hook as f32, first.0, first.1, 1.0, 22.0), 3.0);
    }
    let text = script.narration();
    let n: usize = text.split_whitespace().count();
    let sentences = text.matches(['.', '!', '?']).count().max(1);
    let avg = n as f32 / sentences as f32;
    r.add("script", "sentence length", format!("{avg:.1} words"), &span(long), within(avg, long.0, long.1, long.0 - 2.0, long.1 + 7.0), 2.0);
    let wpm = n as f32 / (b.words.last().map_or(1.0, |w| w.end) / 60.0);
    r.add("script", "speaking pace", format!("{wpm:.0} words/min"), &span(pace), within(wpm, pace.0, pace.1, pace.0 - 30.0, fast), 2.0);
    // a joke or an invented story claims nothing, so it needs no sources
    if !crate::truth::claims_nothing(script.get("own")) || !script.sources.is_empty() {
        r.add("script", "sources", script.sources.len().to_string(), "2 or more", match script.sources.len() { 0 => 0.0, 1 => 0.5, _ => 1.0 }, 3.0);
    }
    if let Some(heard) = heard {
        // the listener knows English best; what it does not understand in another language may be its own fault
        let (most, worst) = if tongue.code.is_empty() { (0.06, 0.20) } else { (0.10, 0.40) };
        let unclear: Vec<String> = heard.unclear.iter().take(3).map(|l| format!("\u{201c}{}\u{201d}", l.1)).collect();
        let listen = if unclear.is_empty() { String::new() } else { format!("; listen to {}", unclear.join(", ")) };
        r.add("script", "voice understood", format!("{:.0}% wrong {}{listen}", heard.wrong * 100.0, heard.words.join(" ")), &format!("under {:.0}%", most * 100.0), within(heard.wrong, 0.0, most, -1.0, worst), 3.0);
        // the first word of the first line that is not clear
        let before = heard.unclear.first().map(|u| script.scenes.iter().flat_map(|s| &s.lines).take(u.0).map(|l| l.words.len()).sum::<usize>());
        r.at(before.and_then(|n| b.words.get(n)).map(|w| w.start));
    }

    // ---- story ----
    // a talk lives from what is said; a told story lives from what is seen
    let cards = script.scenes.iter().any(|x| x.bg == "chat" || x.bg == "split" || crate::edit::cues(x).any(|c| matches!(c, crate::script::Cue::Enter { kind, .. } if kind == "quiz")));
    if !talks && !cards {
        let (seen, all) = shown(script);
        let part = seen as f32 / all.max(1) as f32;
        r.add("story", "words you can see", format!("{:.0}% of the sentences", part * 100.0), "50% or more", within(part, 0.5, 1.0, 0.1, 2.0), 4.0);
        let air = hanging(b);
        let names: Vec<&str> = air.iter().take(3).map(|x| x.1.trim_start_matches("icon:")).collect();
        r.add("story", "things in the air", if air.is_empty() { "none".into() } else { format!("{}: {}", air.len(), names.join(", ")) }, "none", (1.0 - air.len() as f32 * 0.25).clamp(0.0, 1.0), 2.0);
        r.at(air.first().map(|x| x.0));
    }

    // ---- pace ----
    let mut ev = events(b);
    let (gap, at) = ev.windows(2).map(|w| (w[1] - w[0], w[0])).fold((0.0, 0.0), |m, x| if x.0 > m.0 { x } else { m });
    r.add("pace", "longest still moment", format!("{gap:.1} s (at {at:.0} s)"), "under 3 s", within(gap, 0.0, 3.0, -1.0, 6.0), 3.0);
    r.at(Some(at));
    ev.dedup_by(|a, b| (*a - *b).abs() < 0.25);
    let per = ev.len() as f32 / (b.duration / 60.0);
    r.add("pace", "changes per minute", format!("{per:.0}"), "30 or more", within(per, 30.0, 999.0, 10.0, 1000.0), 3.0);
    let early = ev.iter().filter(|t| **t > 0.05 && **t < 3.0).count();
    if hooked {
        r.add("pace", "changes in first 3 s", early.to_string(), "2 or more", within(early as f32, 2.0, 99.0, 0.0, 100.0), 3.0);
        // nine of ten people decide in this time
        if b.duration > SECONDS + 2.0 {
            let n = ev.iter().filter(|t| **t > 0.05 && **t < SECONDS).count();
            r.add("pace", "first 10 seconds", format!("{n} changes"), "6 or more", within(n as f32, 6.0, 99.0, 1.0, 100.0), 3.0);
        }
    }
    let shot = b.duration / b.scenes.len() as f32;
    r.add("pace", "average scene", format!("{shot:.1} s"), if talks { "4-18 s" } else { "4-12 s" }, within(shot, 4.0, if talks { 18.0 } else { 12.0 }, 2.0, 26.0), 2.0);

    // ---- picture ----
    let area = |b: &[f32; 4]| ((b[2] - b[0]).max(0.0)) * ((b[3] - b[1]).max(0.0));
    let cross = |a: &[f32; 4], b: &[f32; 4]| area(&[a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]);
    let screen = [0.0, 0.0, w as f32, h as f32];
    let (mut cut, mut clash, mut hidden, mut empty) = (vec![], vec![], vec![], 0usize);
    let mut run = 0usize;
    // only living things have a face to hide
    let alive = |id: &str, t: f32| {
        let scene = b.scenes.iter().rev().find(|s| s.start <= t);
        scene.is_some_and(|s| s.actors.iter().any(|a| a.id == id && ["person", "emu", "rat", "cat", "bat", "pigeon", "dog"].contains(&a.kind.as_str())))
    };
    for s in samples {
        let texts: Vec<_> = s.boxes.iter().filter(|b| b.0.starts_with("text/") || b.0 == "caption").collect();
        let actors: Vec<_> = s.boxes.iter().filter(|b| b.0.starts_with("actor/")).collect();
        for (i, a) in texts.iter().enumerate() {
            if area(&a.1) > 0.0 && cross(&a.1, &screen) / area(&a.1) < 0.94 {
                cut.push(format!("{:.0}s {}", s.t, a.0));
            }
            for b in &texts[i + 1..] {
                if cross(&a.1, &b.1) / area(&a.1).min(area(&b.1)).max(1.0) > 0.12 {
                    clash.push(format!("{:.0}s {} x {}", s.t, a.0, b.0));
                }
            }
            for b in actors.iter().filter(|b| alive(b.0.trim_start_matches("actor/"), s.t) && area(&b.1) < 0.5 * area(&screen)) {
                // the upper third is where the face is
                let head = [b.1[0], b.1[1], b.1[2], b.1[1] + (b.1[3] - b.1[1]) * 0.33];
                if a.0 != "caption" && cross(&a.1, &head) / area(&head).max(1.0) > 0.55 {
                    hidden.push(format!("{:.0}s {} over {}", s.t, a.0, b.0));
                }
            }
        }
        // a real picture fills the stage by itself
        let photo = b.scenes.iter().rev().find(|x| x.start <= s.t).is_some_and(|x| x.bg == "photo" || crate::sky::is_drawing(&x.bg));
        let seen = photo || s.boxes.iter().any(|b| b.0 != "caption" && cross(&b.1, &screen) > 0.004 * area(&screen));
        run = if seen { 0 } else { run + 1 };
        empty = empty.max(run);
    }
    let some = |v: &Vec<String>| if v.is_empty() { "none".to_string() } else { format!("{}: {}", v.len(), { let mut u = v.clone(); u.iter_mut().for_each(|x| *x = x.replace("text/", "").replace("actor/", "")); u.dedup_by(|a, b| a.split_once(' ').map(|x| x.1.to_string()) == b.split_once(' ').map(|x| x.1.to_string())); u.truncate(4); u.join(", ") }) };
    let part = |v: &Vec<String>| (1.0 - v.len() as f32 / (samples.len().max(1) as f32 * 0.10)).max(0.0) * if v.is_empty() { 1.0 } else { 0.8 };
    let when = |v: &Vec<String>| v.first().and_then(|s| s.split('s').next()?.parse::<f32>().ok());
    r.add("picture", "text outside the frame", some(&cut), "none", part(&cut), 3.0);
    r.at(when(&cut));
    r.add("picture", "text over text", some(&clash), "none", part(&clash), 3.0);
    r.at(when(&clash));
    r.add("picture", "text over a face", some(&hidden), "none", part(&hidden), 2.0);
    r.at(when(&hidden));
    let step = samples.get(1).map_or(0.5, |s| s.t - samples[0].t);
    r.add("picture", "empty stage", format!("{:.1} s at most", empty as f32 * step), "under 2 s", within(empty as f32 * step, 0.0, 2.0, -1.0, 5.0), 2.0);
    r
}

/// In how many lines does something happen that the words talk about? A new thing, a thing in a
/// hand, somebody who comes, goes, runs or eats. A gesture while talking is not enough.
fn shown(s: &Script) -> (usize, usize) {
    use crate::script::{Args, Cue};
    const DEEDS: &[&str] = &["reach", "give", "hold", "carry", "drink", "write", "tap", "run", "walk", "sneak", "kneel", "lie", "bow", "sit", "salute", "present"];
    let deed = |a: &Args| ["hold", "holdl", "to", "hat", "s", "rot", "shake"].iter().any(|k| a.contains_key(*k)) || a.get("pose").is_some_and(|p| DEEDS.contains(&p.as_str()));
    let does = |c: &Cue| match c {
        Cue::Enter { kind, args, .. } => !matches!(kind.as_str(), "text" | "bubble" | "question" | "speed" | "label") || deed(args),
        Cue::Change { args, .. } => deed(args),
        Cue::Exit { id, .. } => !matches!(id.as_str(), "text" | "bubble" | "speed" | "question"),
        _ => false,
    };
    let (mut seen, mut all) = (0, 0);
    for x in &s.scenes {
        // a drawing or a photo is itself what the words are about
        let whole = x.bg == "photo" || x.bg == "sim" || crate::sky::is_drawing(&x.bg);
        for (i, l) in x.lines.iter().enumerate().filter(|(_, l)| !l.words.is_empty()) {
            all += 1;
            // the first line of a scene has a new picture anyway
            seen += usize::from(whole || i == 0 || l.words.iter().flat_map(|w| &w.cues).chain(&l.tail).any(does));
        }
    }
    (seen, all)
}

/// Things that have weight but hang in the air: when, and what.
fn hanging(b: &Storyboard) -> Vec<(f32, String)> {
    const NO_GROUND: &[&str] = &["paper", "dots", "rays", "blueprint", "desk", "map", "dark", "tech", "sky", "reef", "sea", "photo", "sim"];
    let heavy = |k: &str| !crate::stage::NOT_THINGS.contains(&k) && matches!(crate::acts::seat(k), crate::acts::Seat::Hand | crate::acts::Seat::Ground | crate::acts::Seat::Behind);
    let up = |a: &crate::storyboard::ActorTrack| a.args.get("at").is_some_and(|s| s.ends_with(".air") || s.ends_with(".mid") || s.ends_with(".top")) && !a.args.contains_key("on") && !a.changes.iter().any(|c| c.args.contains_key("to"));
    b.scenes.iter().filter(|s| !NO_GROUND.contains(&s.bg.as_str()) && !crate::sky::is_drawing(&s.bg)).flat_map(|s| &s.actors).filter(|a| heavy(&a.kind) && up(a)).map(|a| (a.enter, a.kind.clone())).collect()
}

pub fn plain(s: &str) -> Vec<String> {
    let w = s.replace(['-', '\u{2014}', '/'], " ").replace('%', " percent").replace("O'clock", "").replace("o'clock", "");
    digits(w.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()).filter(|w| !w.is_empty()).collect())
}

fn small_number(w: &str) -> Option<u64> {
    const LOW: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    LOW.iter().position(|x| *x == w).map(|i| i as u64).or_else(|| TENS.iter().position(|x| *x == w).map(|i| i as u64 * 10 + 20))
}

/// "twenty thousand", "nineteen thirty two" and "four point two" become 20000, 1932 and 42,
/// so that a script and a transcript that write numbers differently still agree.
fn digits(words: Vec<String>) -> Vec<String> {
    let big = |w: &str| match w { "hundred" => Some(100), "thousand" => Some(1000), "million" => Some(1_000_000), _ => None };
    let (mut out, mut i) = (vec![], 0);
    while i < words.len() {
        let (mut total, mut cur, mut last, mut n) = (0u64, None::<u64>, 0u64, i);
        while n < words.len() {
            let w = words[n].as_str();
            let next = words.get(n + 1).map(String::as_str).unwrap_or("");
            if let Some(v) = small_number(w) {
                cur = Some(match cur {
                    None => v,
                    Some(c) if last == 100 || (v < 10 && (20..100).contains(&last) && last % 10 == 0) => c + v,
                    Some(c) if c < 100 => c * 100 + v,
                    _ => break,
                });
                last = v;
            } else if let Some(m) = big(w).filter(|_| cur.is_some()) {
                if m == 100 {
                    cur = cur.map(|c| c * 100);
                    last = 100;
                } else {
                    total += cur.take().unwrap_or(1) * m;
                    last = m;
                }
            } else if w == "a" && n == i && big(next).is_some() {
                cur = Some(1);
            } else if (w == "and" && last >= 100 && small_number(next).is_some()) || (w == "oh" && cur.is_some_and(|c| c < 100) && small_number(next).is_some()) {
            } else if w == "point" && cur.is_some_and(|c| c < 100) && small_number(next).is_some_and(|v| v < 10) {
                cur = cur.map(|c| c * 10 + small_number(next).unwrap_or(0));
                n += 1;
            } else if let Some(v) = w.parse::<u64>().ok().filter(|_| cur.is_none() && total == 0) {
                cur = Some(v);
                last = 1;
            } else {
                break;
            }
            n += 1;
        }
        if n > i {
            out.push((total + cur.unwrap_or(0)).to_string());
            i = n;
        } else {
            out.push(words[i].clone());
            i += 1;
        }
    }
    out
}

/// The words of a text as they are compared: small letters, and numbers as digits.
pub fn spelled(text: &str) -> Vec<Said> {
    plain(text).into_iter().map(|w| Said { sound: w.clone(), word: w, foreign: false }).collect()
}

/// Word error rate, and the script words that were not heard.
pub fn word_errors(want: &str, got: &str) -> (f32, Vec<String>) {
    let (e, bad) = misheard(&spelled(want), &spelled(got));
    (e, bad.into_iter().map(|b| b.1).collect())
}

/// How many words of all were not heard, and which: the place of the word, and "word>what was heard".
pub fn misheard(want: &[Said], got: &[Said]) -> (f32, Vec<(usize, String)>) {
    /// What one mistake costs.
    const ONE: usize = 20;
    let (a, b) = (want, got);
    // nobody can write down a foreign name that they only hear: that is nearly right
    let differ = |i: usize, j: usize| if a[i - 1].sound == b[j - 1].sound { 0 } else if a[i - 1].foreign { 1 } else { ONE };
    // "Owney" may also be heard as two words
    let more = |i: usize| if [i.checked_sub(1), Some(i)].into_iter().flatten().filter_map(|k| a.get(k)).any(|w| w.foreign) { ONE / 4 } else { ONE };
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i * ONE;
    }
    for j in 0..=b.len() {
        d[0][j] = j * more(0);
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            d[i][j] = (d[i - 1][j - 1] + differ(i, j)).min(d[i - 1][j] + ONE).min(d[i][j - 1] + more(i));
        }
    }
    let (mut i, mut j) = (a.len(), b.len());
    let mut bad = vec![];
    while i > 0 {
        if j > 0 && d[i][j] == d[i - 1][j - 1] + differ(i, j) {
            if differ(i, j) == ONE {
                bad.push((i - 1, format!("{}>{}", a[i - 1].word, b[j - 1].word)));
            }
            i -= 1;
            j -= 1;
        } else if d[i][j] == d[i - 1][j] + ONE {
            bad.push((i - 1, format!("{}>-", a[i - 1].word)));
            i -= 1;
        } else {
            j -= 1;
        }
    }
    bad.reverse();
    (d[a.len()][b.len()] as f32 / (ONE * a.len().max(1)) as f32, bad)
}

/// What a listener understood of a whole video.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Heard {
    /// The part of the words that was not understood, and which.
    pub wrong: f32,
    pub words: Vec<String>,
    /// The sentences that somebody should listen to: the number of the line, from 0, and its words.
    pub unclear: Vec<(usize, String)>,
}

/// So many words of a line may be misheard before somebody should listen to it.
const UNCLEAR: f32 = 0.25;

/// "said" says for every line of the script how its words sound; "got" is what was heard of all.
pub fn listened(script: &Script, said: &dyn Fn(&str) -> Vec<Said>, got: &str) -> Heard {
    let lines: Vec<(String, Vec<Said>)> = script.scenes.iter().flat_map(|s| &s.lines).map(|l| (l.caption_text(), said(&l.spoken_text()))).collect();
    let all: Vec<Said> = lines.iter().flat_map(|l| l.1.clone()).collect();
    let (wrong, bad) = misheard(&all, &said(got));
    let mut from = 0;
    let mut unclear = vec![];
    for (i, (text, words)) in lines.iter().enumerate() {
        let n = bad.iter().filter(|b| (from..from + words.len()).contains(&b.0)).count();
        if n > 1 && n as f32 > words.len() as f32 * UNCLEAR {
            unclear.push((i, text.clone()));
        }
        from += words.len();
    }
    Heard { wrong, words: bad.into_iter().map(|b| b.1).collect(), unclear }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_word_errors() {
        let (e, bad) = word_errors("The emus won, basically.", "the emus one basically");
        assert!((e - 0.25).abs() < 0.001);
        assert_eq!(bad, ["won>1"]);
    }
    #[test]
    fn words_that_sound_the_same_are_heard_right() {
        let said = |t: &str| t.split(' ').map(|w| Said { word: w.into(), sound: w.replace("gi", "d"), foreign: w == "Owney" }).collect::<Vec<_>>();
        assert_eq!(misheard(&said("người giơ súng"), &said("người dơ súng")), (0.0, vec![]));
        let (e, bad) = misheard(&said("người giơ súng"), &said("người xuống"));
        assert!(e > 0.6 && bad == [(1, "giơ>-".into()), (2, "súng>xuống".into())], "{bad:?}");
        // a foreign name is written as it sounds, but it has to be there
        let (e, bad) = misheard(&said("chú Owney ngủ"), &said("chú one ngủ"));
        assert!(e < 0.02 && bad.is_empty(), "{e} {bad:?}");
        assert!(misheard(&said("chú Owney ngủ"), &said("chú ô nây ngủ")).0 < 0.11);
        assert_eq!(misheard(&said("chú Owney ngủ"), &said("chú ngủ")).1, [(1, "Owney>-".into())]);
    }
    #[test]
    fn the_line_that_nobody_understands_is_named() {
        let s = crate::script::parse("title: T\nlanguage: vi\n---\n== street\nMột hai ba bốn.\nNăm sáu bảy tám.\n").unwrap();
        let h = listened(&s, &spelled, "Một hai ba bốn. Nam sau bảy tám.");
        assert_eq!((h.words.len(), h.unclear.clone()), (2, vec![(1, "Năm sáu bảy tám.".to_string())]));
        assert!(listened(&s, &spelled, "Một hai ba bốn. Năm sáu bảy tắm.").unclear.is_empty(), "one word alone is no reason to worry");
    }
    #[test]
    fn numbers_agree_however_they_are_written() {
        for (a, b) in [
            ("Twenty thousand emus", "20,000 emus"),
            ("two thousand five hundred bullets", "2,500 bullets"),
            ("in nineteen thirty two they", "in 1932 they"),
            ("nineteen oh four", "1904"),
            ("more than a thousand emus", "more than 1,000 emus"),
            ("twenty million dollars", "20 million dollars"),
            ("four point two volts", "4.2 volts"),
            ("eighty percent", "80%"),
            ("one hundred and five", "105"),
        ] {
            assert_eq!(word_errors(a, b).0, 0.0, "{a} / {b}");
        }
    }
}
