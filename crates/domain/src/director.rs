//! The automatic director: rules an editor applies without thinking, so a
//! script only has to say what is special.
use crate::script::{Args, SceneSrc};
use crate::storyboard::*;
use crate::style::Style;

pub fn transition<'a>(i: usize, scenes: &[SceneSrc], style: &'a Style) -> &'a str {
    if i == 0 {
        return "none";
    }
    if scenes[i].bg == scenes[i - 1].bg {
        return "cut";
    }
    if style.cuts.is_empty() { "cut" } else { &style.cuts[i % style.cuts.len()] }
}

/// Keeps the picture alive: no more than this many seconds without a change.
const MAX_STILL: f32 = 2.8;

pub fn polish(scene: &mut Scene, index: usize) {
    experiment(scene);
    let mut events: Vec<f32> = vec![scene.start, scene.end];
    events.extend(scene.camera.iter().map(|c| c.at));
    for a in &scene.actors {
        events.push(a.enter);
        events.extend(a.exit);
        events.extend(a.changes.iter().filter(|c| !(c.args.len() == 1 && c.args.contains_key("talk"))).map(|c| c.at));
    }
    events.sort_by(f32::total_cmp);
    let still: Vec<(f32, f32)> = events.windows(2).map(|w| (w[0], w[1])).filter(|(a, b)| b - a > MAX_STILL).collect();
    for (n, (a, b)) in still.into_iter().enumerate() {
        let steps = ((b - a) / MAX_STILL).floor() as i32;
        for s in 1..=steps {
            let at = a + (b - a) * s as f32 / (steps + 1) as f32;
            let mut args = Args::new();
            let zoom = if (index + n + s as usize) % 2 == 0 { "1.14" } else { "1.04" };
            args.insert("zoom".into(), zoom.into());
            args.insert("auto".into(), "1".into());
            scene.camera.push(CameraKey { at, args });
        }
    }
    scene.camera.sort_by(|a, b| a.at.total_cmp(&b.at));
}

/// The sounds of an experiment, "-0.4 tick 0.4|0 crash 1 !": seconds before or after its
/// decisive moment, name, loudness, and "!" when the picture shakes.
fn beats(s: &Scene) -> Vec<(f32, &str, f32, bool)> {
    let num = |t: Option<&str>| t.and_then(|t| t.parse::<f32>().ok());
    let hit = num(s.args.get("hit").map(String::as_str)).unwrap_or(0.0);
    let all = s.args.get("beats").map_or("", String::as_str);
    let read = |b| { let mut w = str::split_whitespace(b); Some((s.start + hit + num(w.next())?, w.next()?, num(w.next())?, w.next().is_some())) };
    all.split('|').filter_map(read).filter(|b| b.0 >= s.start && b.0 < s.end).collect()
}

/// The voice decides when an experiment comes to its moment: at the word with {cam moment}.
fn experiment(scene: &mut Scene) {
    if let Some(i) = scene.camera.iter().position(|c| c.args.contains_key("moment")) {
        let at = scene.camera.remove(i).at - scene.start;
        scene.args.insert("hit".into(), format!("{at:.2}"));
    }
    let shakes: Vec<f32> = beats(scene).into_iter().filter(|b| b.3).map(|b| b.0).collect();
    scene.camera.extend(shakes.into_iter().map(|at| CameraKey { at, args: [("shake".to_string(), "1".to_string())].into() }));
}

/// Quiet sounds for things that move, unless the script already put one there.
pub fn add_sounds(b: &mut Storyboard) {
    let mut auto: Vec<SfxCue> = vec![];
    let told: Vec<SfxCue> = b.scenes.iter().flat_map(|s| beats(s).into_iter().map(|(at, name, gain, _)| SfxCue { at, name: name.into(), gain })).collect();
    b.sfx.extend(told);
    for (i, s) in b.scenes.iter().enumerate() {
        let snd = match s.transition.as_str() {
            "slide" => "slide",
            "tear" => "paper",
            "whip" => "whoosh",
            "iris" => "whoosh",
            _ => "",
        };
        if i > 0 && !snd.is_empty() {
            auto.push(SfxCue { at: s.start - 0.12, name: snd.into(), gain: 0.5 });
        }
        for a in s.actors.iter().filter(|a| !a.preset && !a.args.contains_key("quiet")) {
            let name = match (a.kind.as_str(), a.args.get("in").map(String::as_str)) {
                ("text", _) if a.args.contains_key("stamp") => "stamp",
                ("stamp", _) => "stamp",
                ("text" | "label" | "sign", _) => "tick",
                ("bubble", _) => "pop",
                ("count", _) => "count",
                (_, Some("drop")) => "thud",
                (_, Some("pop")) => "pop",
                (_, Some("fade")) => "",
                _ => "swish",
            };
            if !name.is_empty() {
                auto.push(SfxCue { at: a.enter, name: name.into(), gain: 0.45 });
            }
        }
        for c in &s.camera {
            if c.args.contains_key("shake") {
                auto.push(SfxCue { at: c.at, name: "boom".into(), gain: 0.6 });
            }
        }
    }
    for a in auto {
        // an explicit sound within a tenth of a second wins; repeats are dropped
        if !b.sfx.iter().any(|s| (s.at - a.at).abs() < 0.12) {
            b.sfx.push(a);
        }
    }
}
