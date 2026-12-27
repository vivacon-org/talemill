//! What code can correct in a staged video before it is drawn. For a check that is not
//! fine it proposes changes of the script, the best first. It does not judge them: the
//! caller measures again and keeps only what is really better (app/polish.rs).
use crate::edit::{Moment, at, at_mut, entry_args, split_scene};
use crate::hook::SECONDS;
use crate::review::{Check, events};
use crate::script::{Args, Cue, Script};
use crate::storyboard::{ActorTrack, Storyboard};

pub struct Idea {
    /// For the user: what was changed.
    pub what: String,
    pub script: Script,
    /// It claims that something moves at these moments; the pictures must prove it.
    pub moves: Vec<f32>,
}

/// Where a word stands in the script, and when it is said.
struct Place {
    scene: usize,
    line: usize,
    word: usize,
    at: f32,
}

fn places(s: &Script, b: &Storyboard) -> Vec<Place> {
    let all = s.scenes.iter().enumerate().flat_map(|(scene, sc)| sc.lines.iter().enumerate().flat_map(move |(line, l)| (0..l.words.len()).map(move |word| (scene, line, word))));
    all.zip(&b.words).map(|((scene, line, word), w)| Place { scene, line, word, at: w.start }).collect()
}

fn args(list: &[(&str, &str)]) -> Args {
    list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Who stands there at this moment and can react.
fn there(b: &Storyboard, scene: usize, t: f32) -> Vec<&ActorTrack> {
    let on = |a: &&ActorTrack| a.enter <= t && a.exit.is_none_or(|e| e > t + 0.4) && !a.args.contains_key("on");
    b.scenes.get(scene).map(|s| s.actors.iter().filter(on).collect()).unwrap_or_default()
}

/// Poses that fit nearly every sentence. A wrong feeling would be worse than no movement,
/// so faces stay as they are.
const CALM: [&str; 6] = ["think", "point", "hips", "present", "cross", "pointup"];

/// The camera moves of the script in one scene: when, and whether it is near after it.
fn cameras(s: &Script, b: &Storyboard, spots: &[Place], scene: usize) -> Vec<(f32, bool)> {
    let near = |list: &[Cue]| {
        list.iter().rev().find_map(|c| match c {
            Cue::Camera(a) => Some(a.get("zoom").and_then(|z| z.parse::<f32>().ok()).is_some_and(|z| z > 1.05)),
            _ => None,
        })
    };
    let first = near(&s.scenes[scene].setup).map(|n| (b.scenes[scene].start, n));
    first.into_iter().chain(spots.iter().filter(|p| p.scene == scene).filter_map(|p| Some((p.at, near(at(&s.scenes[scene], Moment::Word(p.line, p.word)))?)))).collect()
}

/// Lets something happen near a moment: somebody moves, or the camera does. "way" counts up
/// through the possibilities. None: there is nothing that could move.
fn stir(s: &mut Script, b: &Storyboard, spots: &[Place], t: f32, way: usize) -> Option<f32> {
    let p = spots.iter().min_by(|x, y| (x.at - t).abs().total_cmp(&(y.at - t).abs()))?;
    let here = there(b, p.scene, p.at);
    // a gesture that the script asked for needs its time
    let free = |a: &&&ActorTrack| !a.changes.iter().any(|c| c.at > p.at - 0.9 && c.at < p.at + 0.7 && !c.args.contains_key("talk"));
    let people: Vec<&&ActorTrack> = here.iter().filter(|a| a.kind == "person").filter(free).collect();
    let beasts: Vec<&&ActorTrack> = here.iter().filter(|a| ["emu", "rat", "cat", "bat", "pigeon", "dog"].contains(&a.kind.as_str())).filter(free).collect();
    let mut ways: Vec<Cue> = vec![];
    if let Some(a) = people.get(way / 2 % people.len().max(1)) {
        let now = a.changes.iter().rev().find(|c| c.at <= p.at && c.args.contains_key("pose")).map(|c| &c.args).unwrap_or(&a.args).get("pose").map(String::as_str).unwrap_or("stand");
        // somebody who sits, lies or runs goes on doing that
        if !["sit", "lie", "kneel", "run", "walk", "sleep", "slump", "hold", "give", "drink", "write"].contains(&now) && !a.args.contains_key("bust") {
            let pose = (0..CALM.len()).map(|i| CALM[(p.scene + p.word + way + i) % CALM.len()]).find(|x| *x != now).unwrap_or("think");
            ways.push(Cue::Change { id: a.id.clone(), args: args(&[("pose", pose)]) });
        }
    } else if let Some(a) = beasts.first() {
        ways.push(Cue::Change { id: a.id.clone(), args: args(&[("hop", "1")]) });
    }
    // two camera moves one after the other make the picture restless
    let cams = cameras(s, b, spots, p.scene);
    if !cams.iter().any(|c| c.0 > p.at - 2.5 && c.0 < p.at + 1.5) {
        let near = cams.iter().rev().find(|c| c.0 <= p.at).is_some_and(|c| c.1);
        ways.push(Cue::Camera(match here.as_slice() {
            _ if near => args(&[("reset", "1")]),
            // only somebody who is alone may fill the picture: the others would fall out of it
            [a] if a.kind == "person" => args(&[("zoom", "1.2"), ("on", &a.id)]),
            // a photo or an empty place: slowly
            [] => args(&[("zoom", "1.1"), ("dur", "2.5")]),
            _ => args(&[("zoom", "1.1")]),
        }));
    }
    if ways.is_empty() {
        return None;
    }
    let cue = ways.swap_remove(way % ways.len());
    let list = at_mut(&mut s.scenes[p.scene], Moment::Word(p.line, p.word))?;
    // the script has said already what happens here
    let same = |c: &Cue| match (c, &cue) {
        (Cue::Camera(_), Cue::Camera(_)) => true,
        (Cue::Change { id, .. } | Cue::Enter { id, .. } | Cue::Exit { id, .. }, Cue::Change { id: new, .. }) => id == new,
        _ => false,
    };
    if list.iter().any(same) {
        return None;
    }
    list.push(cue);
    Some(p.at)
}

/// The same video with something new at each of these moments.
fn stirred(s: &Script, b: &Storyboard, times: &[f32], way: usize, what: String) -> Option<Idea> {
    let mut script = s.clone();
    let spots = places(s, b);
    let moves: Vec<f32> = times.iter().enumerate().filter_map(|(i, t)| stir(&mut script, b, &spots, *t, way + i)).collect();
    (!moves.is_empty()).then_some(Idea { what, script, moves })
}

/// "3: 72s n82 over b, ..." -> 72 s, n82
fn first_thing(value: &str) -> Option<(f32, String)> {
    let mut w = value.split_once(": ")?.1.split_whitespace();
    Some((w.next()?.trim_end_matches('s').parse().ok()?, w.next()?.trim_end_matches(',').to_string()))
}

/// Ways to correct what this check complains about. None for things that code cannot know.
pub fn ideas(s: &Script, b: &Storyboard, c: &Check) -> Vec<Idea> {
    let mut out = vec![];
    match c.name.as_str() {
        "changes in first 3 s" => {
            for (way, at) in [[1.1, 2.2], [0.8, 1.9], [1.5, 2.6]].iter().enumerate() {
                out.extend(stirred(s, b, at, way, "Something happens in the first three seconds.".into()));
            }
        }
        "first 10 seconds" => {
            let mut ev: Vec<f32> = events(b).into_iter().filter(|t| *t < SECONDS).collect();
            ev.dedup_by(|a, b| (*a - *b).abs() < 0.25);
            ev.push(SECONDS);
            let mut gaps: Vec<(f32, f32)> = ev.windows(2).map(|w| (w[1] - w[0], (w[0] + w[1]) / 2.0)).collect();
            gaps.sort_by(|a, b| b.0.total_cmp(&a.0));
            let more = 7usize.saturating_sub(ev.iter().filter(|t| **t > 0.05).count() - 1).clamp(1, 4);
            let at: Vec<f32> = gaps.iter().take(more).map(|g| g.1).collect();
            for way in 0..3 {
                out.extend(stirred(s, b, &at, way, "More happens in the first ten seconds.".into()));
            }
        }
        "longest still moment" => {
            let ev = events(b);
            let (gap, from) = ev.windows(2).map(|w| (w[1] - w[0], w[0])).fold((0.0, 0.0), |m, x| if x.0 > m.0 { x } else { m });
            for (way, part) in [(0, 0.5), (1, 0.5), (2, 0.4), (3, 0.6)] {
                out.extend(stirred(s, b, &[from + gap * part], way, format!("Something new happens at {}.", clock(from + gap * part))));
            }
        }
        "changes per minute" => {
            let mut ev = events(b);
            ev.dedup_by(|a, b| (*a - *b).abs() < 0.25);
            let more = (b.duration / 60.0 * 30.0).ceil() as usize + 1 - ev.len().min((b.duration / 60.0 * 30.0) as usize);
            let mut gaps: Vec<(f32, f32)> = ev.windows(2).map(|w| (w[1] - w[0], (w[0] + w[1]) / 2.0)).collect();
            gaps.sort_by(|a, b| b.0.total_cmp(&a.0));
            let at: Vec<f32> = gaps.iter().take(more).map(|g| g.1).collect();
            for way in 0..2 {
                out.extend(stirred(s, b, &at, way, format!("{} more movements.", at.len())));
            }
        }
        "speaking pace" => {
            let words = b.words.len() as f32;
            let slow = words / (b.words.last().map_or(1.0, |w| w.end) / 60.0) < 160.0;
            for k in if slow { [0.7, 0.45] } else { [1.4, 1.8] } {
                let mut script = s.clone();
                for l in script.scenes.iter_mut().flat_map(|x| &mut x.lines).filter(|l| l.pause > 0.15) {
                    // the pause before the joke is the joke: a long one stays a long one
                    let least: f32 = if l.pause >= 0.5 { 0.4 } else { 0.12 };
                    l.pause = ((l.pause * k).max(least.min(l.pause)) * 100.0).round() / 100.0;
                }
                out.push(Idea { what: if slow { "Shorter pauses.".into() } else { "Longer pauses.".into() }, script, moves: vec![] });
            }
        }
        "text over a face" | "text over text" | "text outside the frame" => {
            let Some((t, id)) = first_thing(&c.value) else { return out };
            let Some(scene) = b.scenes.iter().rposition(|x| x.start <= t) else { return out };
            let old = s.scenes.get(scene).map(|x| x.clone()).and_then(|mut x| entry_args(&mut x, &id).cloned());
            let Some(at) = old.and_then(|a| a.get("at").cloned()) else { return out };
            for new in ["c.top", "l.top", "r.top", "c.air", "l.air", "r.air", "c.mid", "l.mid", "r.mid", "c.low"].into_iter().filter(|n| *n != at) {
                let mut script = s.clone();
                if let Some(a) = entry_args(&mut script.scenes[scene], &id) {
                    a.insert("at".into(), new.into());
                }
                out.push(Idea { what: format!("The words at {} have a better place.", clock(t)), script, moves: vec![] });
            }
        }
        "average scene" => {
            // the longest one becomes two
            let long = (0..s.scenes.len().min(b.scenes.len())).filter(|i| s.scenes[*i].lines.len() > 1).max_by(|x, y| (b.scenes[*x].end - b.scenes[*x].start).total_cmp(&(b.scenes[*y].end - b.scenes[*y].start)));
            if let Some(i) = long {
                let mut script = s.clone();
                split_scene(&mut script, i, s.scenes[i].lines.len().div_ceil(2));
                out.push(Idea { what: "A long scene is now two.".into(), script, moves: vec![] });
            }
        }
        _ => {}
    }
    out
}

fn clock(t: f32) -> String {
    format!("{}:{:02}", t as u32 / 60, t as u32 % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::{LineTiming, compile};
    use crate::script::parse;
    use crate::storyboard::Aspect;
    use crate::style::Style;

    /// Words of half a second each.
    fn board(s: &Script) -> Storyboard {
        let t: Vec<LineTiming> = s.scenes.iter().flat_map(|x| &x.lines).map(|l| LineTiming { duration: l.words.len() as f32 * 0.5, words: (0..l.words.len()).map(|i| (i as f32 * 0.5, i as f32 * 0.5 + 0.4)).collect(), ..Default::default() }).collect();
        compile(s, &t, &Style::default())
    }

    fn check<'a>(s: &Script, b: &Storyboard, name: &str) -> Check {
        crate::review::review(s, b, Aspect::Tall, None, &[], None).checks.into_iter().find(|c| c.name == name).unwrap()
    }

    const QUIET: &str = "title: T\nown: 1\nmusic: none\ncast: bob = person\n---\n== farm\n@ bob#a l pose=hips\nOne two three four five six seven eight nine ten eleven twelve.\n";

    #[test]
    fn a_quiet_opening_gets_two_movements() {
        let s = parse(QUIET).unwrap();
        let b = board(&s);
        let c = check(&s, &b, "changes in first 3 s");
        assert!(c.score < 0.99, "{c:?}");
        let i = ideas(&s, &b, &c).remove(0);
        assert_eq!(i.moves.len(), 2);
        let new = board(&i.script);
        assert!(check(&i.script, &new, "changes in first 3 s").score > 0.99);
        // the words are the same, and the script can still be read
        assert_eq!(i.script.narration(), s.narration());
        assert_eq!(parse(&crate::script::print(&i.script)).unwrap().scenes[0].lines, i.script.scenes[0].lines);
    }

    #[test]
    fn the_camera_leaves_nobody_out_and_does_not_hurry() {
        let cams = |s: &Script| crate::script::print(s).matches("cam ").count();
        let tried = |text: &str| {
            let s = parse(text).unwrap();
            let b = board(&s);
            let c = check(&s, &b, "changes in first 3 s");
            ideas(&s, &b, &c)
        };
        for i in tried(&QUIET.replace("cast: bob = person", "cast: bob = person, eve = person").replace("pose=hips", "pose=hips\n@ eve#b r")) {
            assert!(!crate::script::print(&i.script).contains("cam on="), "two people: the camera shows both");
        }
        for i in tried(&QUIET.replace("@ bob#a l pose=hips\n", "")) {
            assert_eq!(cams(&i.script), 1, "an empty place gets one slow move, not two");
        }
    }

    #[test]
    fn a_pause_gets_shorter_but_the_one_before_the_joke_stays() {
        let s = parse(&QUIET.replace("twelve.", "twelve. (1.0)\nAnd now a joke that is a little longer than usual.  (0.3)")).unwrap();
        let b = board(&s);
        let c = Check { group: "script".into(), name: "speaking pace".into(), value: String::new(), target: String::new(), score: 0.5, weight: 2.0, at: None };
        let i = ideas(&s, &b, &c).remove(1);
        let p: Vec<f32> = i.script.scenes[0].lines.iter().map(|l| l.pause).collect();
        assert_eq!(p, [0.45, 0.14]);
    }

    #[test]
    fn words_over_a_face_look_for_another_place() {
        let s = parse(&QUIET.replace("One two", "One {\"BIG\" id=n1 l.mid} two")).unwrap();
        let b = board(&s);
        let c = Check { group: "picture".into(), name: "text over a face".into(), value: "2: 1s n1 over a, 2s n1 over a".into(), target: String::new(), score: 0.5, weight: 2.0, at: Some(1.0) };
        let all = ideas(&s, &b, &c);
        assert!(all.len() > 5);
        assert!(crate::script::print(&all[0].script).contains("c.top"));
    }

    #[test]
    fn what_code_cannot_know_stays() {
        let s = parse(QUIET).unwrap();
        let c = Check { group: "script".into(), name: "sources".into(), value: "0".into(), target: String::new(), score: 0.0, weight: 3.0, at: None };
        assert!(ideas(&s, &board(&s), &c).is_empty());
    }
}
