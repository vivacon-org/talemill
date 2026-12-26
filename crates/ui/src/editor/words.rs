//! Stage directions as sentences, and the pictures of things.
use super::Ed;
use crate::app::portrait;
use leptos::prelude::*;
use studio_api::domain::catalog::{self, Named};
use studio_api::domain::edit;
use studio_api::domain::script::{Args, Cue, SceneSrc};

fn find(list: &[Named], k: &str) -> String {
    list.iter().find(|x| x.0 == k).map_or(k.to_string(), |x| x.1.to_string())
}

/// The name of a thing for people: "Farmer", "Cat", the words of a card.
pub fn thing_name(sc: &SceneSrc, id: &str) -> String {
    match id {
        "all" => return "Everything".into(),
        "text" => return "The big words".into(),
        _ => {}
    }
    let kind = edit::cues(sc).find_map(|c| match c {
        Cue::Enter { id: i, kind, args } if i == id => Some((kind, args)),
        _ => None,
    });
    match kind {
        Some((k, a)) if matches!(k.as_str(), "text" | "label" | "bubble" | "sign" | "note" | "year") => {
            let t = a.get("text").cloned().unwrap_or_default();
            let short: String = t.chars().take(24).collect();
            format!("\u{201c}{}{}\u{201d}", short, if t.chars().count() > 24 { "\u{2026}" } else { "" })
        }
        Some((k, _)) => catalog::name_of(k),
        None => id.to_string(),
    }
}

/// What a cue does, as a sentence.
pub fn say(sc: &SceneSrc, c: &Cue) -> String {
    match c {
        Cue::Enter { id, args, .. } => {
            let how = match args.get("in").map(String::as_str) {
                Some("drop") => "falls from above",
                Some("walk") => "walks in",
                Some("run") => "runs in",
                Some("fade") => "fades in",
                Some("left" | "right") => "slides in",
                Some("zoom") => "zooms in",
                Some("up") => "comes from below",
                _ => "appears",
            };
            format!("{} {how}", thing_name(sc, id))
        }
        Cue::Exit { id, args } => {
            let how = args.keys().find_map(|k| catalog::LEAVES.iter().find(|l| !l.0.is_empty() && l.0 == k)).map_or("goes away".to_string(), |l| l.1.to_lowercase());
            format!("{} {how}", thing_name(sc, id))
        }
        Cue::Change { id, args } if args.contains_key("side") && args.len() == 1 => match args["side"].as_str() {
            "l" => format!("{} is dark, the right one is lit", "The left side"),
            "r" => format!("{} is dark, the left one is lit", "The right side"),
            _ => format!("{}: both sides are lit", thing_name(sc, id)),
        },
        Cue::Change { id, args } => {
            let mut v = vec![];
            for (k, x) in args {
                v.push(match k.as_str() {
                    "face" => format!("looks {}", find(catalog::FACES, x).to_lowercase()),
                    "pose" => find(catalog::POSES, x).to_lowercase(),
                    "to" => format!("goes {}", place_name(x)),
                    "s" => "changes size".into(),
                    "text" => format!("now says \u{201c}{x}\u{201d}"),
                    "hold" => if x == "0" || x == "none" { "puts it down".into() } else { format!("takes a {}", catalog::name_of(x).to_lowercase()) },
                    "opt" => format!("shows answer {x}"),
                    "go" => format!("counts down {x} seconds"),
                    "show" => "shows the right answer".into(),
                    "talk" => if x == "0" { "stops talking".into() } else { "talks".into() },
                    _ => find(catalog::EXTRAS, k).to_lowercase(),
                });
            }
            format!("{}: {}", thing_name(sc, id), v.join(", "))
        }
        Cue::Camera(a) => {
            if a.contains_key("shake") {
                "The camera shakes".into()
            } else if a.contains_key("reset") {
                "The camera goes back".into()
            } else if a.contains_key("punch") {
                "The camera jumps closer".into()
            } else if let Some(on) = a.get("on") {
                format!("The camera goes to {}", thing_name(sc, on))
            } else {
                "The camera moves".into()
            }
        }
        Cue::Sfx { name, .. } => if name == "hush" { "The music stops for a moment".into() } else { format!("Sound: {}", catalog::name_of(name).to_lowercase()) },
    }
}

fn place_name(slot: &str) -> String {
    match slot {
        "offl" => return "out on the left".into(),
        "offr" => return "out on the right".into(),
        s if s.contains(',') => return "to a new place".into(),
        _ => {}
    }
    let (x, _) = slot.split_once('.').unwrap_or((slot, ""));
    format!("to the {}", find(catalog::SPOTS, x).to_lowercase())
}

/// One sign for the kind of a cue.
pub fn sign(c: &Cue) -> &'static str {
    match c {
        Cue::Enter { .. } => "in",
        Cue::Exit { .. } => "out",
        Cue::Change { .. } => "act",
        Cue::Camera(_) => "cam",
        Cue::Sfx { .. } => "snd",
    }
}

/// Arguments as the picture server reads them.
pub fn looks(a: &Args, only: &[&str]) -> String {
    a.iter().filter(|(k, v)| only.contains(&k.as_str()) && !v.contains(' ')).map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")
}

pub const DRESS: [&str; 16] = ["wear", "top", "legs", "hat", "hair", "style", "beard", "skin", "glasses", "medals", "fat", "patch", "shorts", "mask", "num", "sleeve"];

/// The picture of something on stage as it is now.
pub fn picture(ed: Ed, kind: &str, args: &Args) -> String {
    let keys: Vec<&str> = DRESS.iter().copied().chain(["face", "pose", "color", "n"]).collect();
    let words = args.get("text").map(|t| format!("&text={}", crate::api::enc(t))).unwrap_or_default();
    portrait(kind, &looks(args, &keys), &ed.style(), 160) + &words
}

/// Everything on stage at the chosen moment: (id, kind, arguments as they are now).
pub fn on_stage(ed: Ed) -> Vec<(String, String, Args)> {
    let t = ed.t.get();
    ed.board(|s| {
        let live = s.actors.iter().filter(|a| a.kind != "dim" && a.enter <= t && a.exit.is_none_or(|e| t < e));
        live.map(|a| {
            let mut args = a.args.clone();
            for c in a.changes.iter().filter(|c| c.at <= t) {
                args.extend(c.args.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
            (a.id.clone(), a.kind.clone(), args)
        })
        .collect()
    })
    .unwrap_or_default()
}
