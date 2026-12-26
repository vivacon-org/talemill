//! Screenplay + word timings -> storyboard. No AI: only rules.
use crate::director;
use crate::script::{Args, Cue, Script};
use crate::storyboard::*;
use crate::style::Style;

/// The measured speech of one line.
#[derive(Debug, Clone, Default)]
pub struct LineTiming {
    pub file: String,
    pub duration: f32,
    pub words: Vec<(f32, f32)>,
}

/// Cues land a touch before the word, so the eye is ready when the ear hears it.
pub(crate) const LEAD: f32 = 0.10;
const HEAD: f32 = 0.12;
const TAIL: f32 = 0.9;

pub fn compile(script: &Script, timings: &[LineTiming], style: &Style) -> Storyboard {
    let mut b = Storyboard {
        title: script.get("title").into(),
        series: script.get("series").into(),
        meta: script.meta.clone(),
        style: style.clone(),
        ..Default::default()
    };
    let mut t = HEAD;
    let mut lines = timings.iter();
    for (si, sc) in script.scenes.iter().enumerate() {
        let start = if si == 0 { 0.0 } else { t - LEAD };
        let mut scene = Scene {
            start,
            bg: sc.bg.clone(),
            args: sc.args.clone(),
            transition: sc.args.get("cut").cloned().unwrap_or_else(|| director::transition(si, &script.scenes, style).into()),
            ..Default::default()
        };
        for c in &sc.setup {
            apply(&mut b, &mut scene, script, c, start, true);
        }
        for line in &sc.lines {
            let empty = LineTiming::default();
            let lt = lines.next().unwrap_or(&empty);
            b.voice.push(VoiceClip { at: t, file: lt.file.clone() });
            // the mouth moves while its owner speaks
            let spoken_end = t + lt.words.last().map_or(lt.duration, |w| w.1);
            let mouth = |scene: &mut Scene, at: f32, v: &str| {
                if let Some(a) = live(scene, &line.who) {
                    a.changes.push(Change { at, args: [("talk".to_string(), v.to_string())].into() });
                }
            };
            mouth(&mut scene, t + lt.words.first().map_or(0.0, |w| w.0), "1");
            scene.said.push(Said { who: line.who.clone(), text: line.caption_text(), start: t, end: spoken_end });
            let mut run = String::new();
            for (i, w) in line.words.iter().enumerate() {
                let (s, e) = lt.words.get(i).copied().unwrap_or((0.0, lt.duration));
                for c in &w.cues {
                    apply(&mut b, &mut scene, script, c, (t + s - LEAD).max(start), false);
                }
                run.push_str(&w.text);
                run.push(' ');
                let next = line.words.get(i + 1).map_or(0, |n| n.text.len());
                let breaks = w.text.ends_with(['.', ',', '!', '?', ':', ';']) || i + 1 == line.words.len() || run.len() + next > 19;
                if breaks {
                    run.clear();
                }
                b.words.push(TimedWord { text: w.text.clone(), start: t + s, end: t + e, breaks });
            }
            mouth(&mut scene, spoken_end, "0");
            for c in &line.tail {
                apply(&mut b, &mut scene, script, c, spoken_end + 0.05, false);
            }
            t += lt.duration + line.pause;
        }
        scene.end = t - LEAD;
        director::polish(&mut scene, si);
        b.scenes.push(scene);
    }
    b.duration = t + TAIL;
    if let Some(last) = b.scenes.last_mut() {
        last.end = b.duration;
    }
    director::add_sounds(&mut b);
    b.sfx.sort_by(|a, b| a.at.total_cmp(&b.at));
    if crate::shots::is_painted(style) {
        b.shots = crate::shots::shots(&b);
    }
    b
}

fn apply(b: &mut Storyboard, scene: &mut Scene, script: &Script, c: &Cue, at: f32, preset: bool) {
    match c {
        Cue::Enter { id, kind, args } => {
            let (name, mut kind, mut args) = (kind, kind.clone(), args.clone());
            // resolve the script's own characters (a cast member may extend another)
            for _ in 0..4 {
                let Some((base, base_args)) = script.cast.get(&kind) else { break };
                for (k, v) in base_args {
                    args.entry(k.clone()).or_insert_with(|| v.clone());
                }
                if base == &kind {
                    break;
                }
                kind = base.clone();
            }
            args.remove("voice"); // for the ear only
            if kind != *name && crate::shots::is_painted(&b.style) {
                // a painter is told who it is
                args.insert("cast".into(), name.clone());
            }
            // entering again replaces the one on stage, and a card replaces
            // the card that hangs in the same place
            let spot = args.get("at").cloned().unwrap_or_default();
            for old in scene.actors.iter_mut().filter(|a| a.exit.is_none()) {
                let same_place = !preset && is_card(&kind) && is_card(&old.kind) && old.args.get("at").is_some_and(|a| *a == spot);
                // one thing to read at a time: the newer words win
                let read_already = !preset && !old.preset && is_words(&kind) && is_words(&old.kind) && at - old.enter > 0.9 && !args.contains_key("keep") && !old.args.contains_key("keep");
                if old.id == *id || same_place || read_already {
                    old.exit = Some(at);
                    old.exit_args.insert("cut".into(), "1".into());
                }
            }
            scene.actors.push(ActorTrack { id: id.clone(), kind, args, enter: at, preset, ..Default::default() });
        }
        Cue::Exit { id, args } => {
            if id == "all" {
                for a in scene.actors.iter_mut().filter(|a| a.exit.is_none()) {
                    a.exit = Some(at);
                    a.exit_args = args.clone();
                }
            } else if id == "text" {
                for a in scene.actors.iter_mut().filter(|a| a.exit.is_none() && a.kind == "text") {
                    a.exit = Some(at);
                    a.exit_args = args.clone();
                }
            } else if let Some(a) = live(scene, id) {
                a.exit = Some(at);
                a.exit_args = args.clone();
            }
        }
        Cue::Change { id, args } => {
            if let Some(a) = live(scene, id) {
                a.changes.push(Change { at, args: args.clone() });
            }
        }
        Cue::Camera(args) => scene.camera.push(CameraKey { at, args: args.clone() }),
        Cue::Sfx { name, args } => {
            let gain = args.get("gain").and_then(|g| g.parse().ok()).unwrap_or(1.0);
            b.sfx.push(SfxCue { at, name: name.clone(), gain });
        }
    }
}

/// Things with words on them: only one may hang in a place at a time.
fn is_card(kind: &str) -> bool {
    matches!(kind, "text" | "year" | "label" | "tag" | "count" | "meter" | "bar" | "list" | "chart" | "newspaper" | "note" | "folder" | "scoreboard" | "bubble")
}

/// Words that are read once and then in the way.
fn is_words(kind: &str) -> bool {
    matches!(kind, "text" | "year" | "label" | "tag" | "count" | "note" | "bubble")
}

fn live<'a>(scene: &'a mut Scene, id: &str) -> Option<&'a mut ActorTrack> {
    scene.actors.iter_mut().rev().find(|a| a.id == id && a.exit.is_none())
}

pub fn arg_f(a: &Args, k: &str, d: f32) -> f32 {
    a.get(k).and_then(|v| v.parse().ok()).unwrap_or(d)
}
