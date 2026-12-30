//! The technical input of the renderer: everything timed, nothing left to decide.
use crate::script::Args;
use crate::shots::Shot;
use crate::style::Style;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Storyboard {
    pub title: String,
    pub series: String,
    pub meta: Args,
    /// The look, with every value in it.
    pub style: Style,
    pub duration: f32,
    pub scenes: Vec<Scene>,
    pub words: Vec<TimedWord>,
    pub voice: Vec<VoiceClip>,
    pub sfx: Vec<SfxCue>,
    /// The pictures of a painted film; they stay the same when the captions get another language.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shots: Vec<Shot>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub start: f32,
    pub end: f32,
    pub bg: String,
    pub args: Args,
    pub transition: String,
    pub actors: Vec<ActorTrack>,
    pub camera: Vec<CameraKey>,
    /// What is said, line by line: for captions in the colour of the speaker
    /// and for messages on a phone.
    #[serde(default)]
    pub said: Vec<Said>,
}

impl Scene {
    /// Whom the camera follows at this moment, and how near it is.
    pub fn camera_at(&self, t: f32) -> (Option<&str>, f32) {
        let (mut whom, mut near) = (None, 1.0);
        for k in self.camera.iter().filter(|k| k.at <= t) {
            if let Some(z) = k.args.get("zoom").and_then(|z| z.parse().ok()) {
                if !k.args.contains_key("auto") {
                    whom = k.args.get("on").map(String::as_str).filter(|id| self.actors.iter().any(|a| a.id == *id && a.enter <= k.at + 0.05));
                    near = z;
                } else if whom.is_none() {
                    near = z;
                }
            }
            if k.args.contains_key("reset") {
                (whom, near) = (None, 1.0);
            }
        }
        // what must be seen whole is never shown from near
        let whole = self.bg == "chat" || self.actors.iter().any(|a| a.kind == "quiz") || !crate::catalog::knobs(&self.bg, "").is_empty();
        if whole { (None, 1.0) } else { (whom, near) }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Said {
    /// The one who speaks; empty = the storyteller.
    pub who: String,
    pub text: String,
    pub start: f32,
    pub end: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ActorTrack {
    pub id: String,
    pub kind: String,
    pub args: Args,
    pub enter: f32,
    pub exit: Option<f32>,
    pub exit_args: Args,
    /// True when the actor is on stage as the scene opens (no entrance).
    pub preset: bool,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub at: f32,
    pub args: Args,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CameraKey {
    pub at: f32,
    pub args: Args,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TimedWord {
    pub text: String,
    pub start: f32,
    pub end: f32,
    /// The caption breaks after this word.
    pub breaks: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VoiceClip {
    pub at: f32,
    pub file: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SfxCue {
    pub at: f32,
    pub name: String,
    pub gain: f32,
}

impl Storyboard {
    /// Do the words stand in the picture while they are said? Usually only in a tall video: whoever watches a
    /// wide one has a player that shows them.
    pub fn captions(&self, format: Aspect) -> bool {
        match self.meta.get("captions").map(String::as_str) {
            Some("off") => false,
            Some("on") => true,
            _ => format == Aspect::Tall,
        }
    }

    /// The moment and the words of the thumbnail: `2.5 "WE LOST|TO BIRDS"`, or `auto "..."`
    /// for the moment at which there is most to see.
    pub fn thumb(&self) -> (f32, String) {
        let spec = self.meta.get("thumb").map_or("", |s| s.trim());
        let (at, text) = spec.split_once(' ').map_or((spec, ""), |(a, t)| (a, t.trim()));
        let t = match at.parse::<f32>() {
            // "20 YEARS|LEFT" is no moment: behind a moment stand quotation marks
            Ok(t) if text.is_empty() || text.starts_with('"') => t,
            Err(_) if at == "auto" => self.best_moment(),
            _ if spec.is_empty() => self.duration * 0.3,
            _ => return (self.best_moment(), spec.trim_matches('"').to_string()),
        };
        (t, text.trim_matches('"').to_string())
    }

    /// A strong face, a thing in the hand, not too many people, no other words in the way. When the
    /// video is about an animal, people want to see it.
    fn best_moment(&self) -> f32 {
        let about = ["title", "about", "tags"].map(|k| self.meta.get(k).map_or("", String::as_str)).join(" ").replace(',', " ");
        let mut best = (f32::MIN, self.duration * 0.3);
        // the end is not given away
        let scenes = &self.scenes[..if self.scenes.len() > 3 { self.scenes.len() - 1 } else { self.scenes.len() }];
        for s in scenes {
            let changes = s.actors.iter().flat_map(|a| std::iter::once(a.enter).chain(a.changes.iter().map(|c| c.at)));
            for t in std::iter::once(s.start + 0.3).chain(changes).map(|t| t + 0.7).filter(|t| *t > s.start + 0.6 && *t < s.end - 0.1) {
                let (mut score, mut living, mut hero) = (-0.6 * t / self.duration.max(1.0), 0, false);
                for a in s.actors.iter().filter(|a| a.enter <= t && a.exit.is_none_or(|e| e > t)) {
                    let now = |k: &str| a.changes.iter().rev().filter(|c| c.at <= t).find_map(|c| c.args.get(k)).or_else(|| a.args.get(k)).map_or("", String::as_str);
                    let beast = crate::stage::is_beast(&a.kind);
                    if a.kind == "person" || beast {
                        living += 1;
                        score += match now("face") {
                            "shock" | "yell" | "crazy" | "angry" => 2.0,
                            "grin" | "sick" | "dead" | "sus" | "smug" => 1.3,
                            "sad" | "worried" | "proud" | "tired" => 0.8,
                            _ => 0.0,
                        };
                        hero |= crate::stage::speaks_of(&about, &a.kind);
                        score += f32::from(beast) + if matches!(now("hold"), "" | "0" | "none") { 0.0 } else { 1.5 };
                    } else if a.kind == "text" || a.kind == "bubble" || crate::catalog::CARDS.iter().any(|c| c.0 == a.kind) {
                        score -= 1.5;
                    } else {
                        score += 1.0;
                    }
                }
                score -= match living { 0 => 3.0, 1 | 2 => 0.0, _ => 1.0 };
                // more than any two faces
                score += if hero { 8.0 } else { 0.0 };
                if score > best.0 {
                    best = (score, t);
                }
            }
        }
        best.1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aspect {
    Wide,
    Tall,
}

impl Aspect {
    pub fn size(self) -> (i32, i32) {
        match self {
            Aspect::Wide => (1920, 1080),
            Aspect::Tall => (1080, 1920),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Aspect::Wide => "wide",
            Aspect::Tall => "tall",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumbnail_shows_the_strongest_moment() {
        let args = |l: &[(&str, &str)]| -> Args { l.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
        let king = |enter: f32, changes: Vec<Change>| ActorTrack { id: "a".into(), kind: "person".into(), enter, changes, ..Default::default() };
        let scene = |start: f32, a: ActorTrack| Scene { start, end: start + 5.0, actors: vec![a], ..Default::default() };
        let crown = Change { at: 7.0, args: args(&[("face", "shock"), ("hold", "icon:crown")]) };
        let mut b = Storyboard { duration: 10.0, scenes: vec![scene(0.0, king(0.0, vec![])), scene(5.0, king(5.0, vec![crown]))], ..Default::default() };
        b.meta.insert("thumb".into(), "auto \"BAD|KING\"".into());
        assert_eq!(b.thumb(), (7.7, "BAD|KING".into()));
        b.meta.insert("thumb".into(), "2.5 \"BAD|KING\"".into());
        assert_eq!(b.thumb().0, 2.5);
        for text in ["20 YEARS|LEFT", "\"BAD|KING\"", "OUT|OF 5?"] {
            b.meta.insert("thumb".into(), text.into());
            assert_eq!(b.thumb(), (7.7, text.trim_matches('"').into()));
        }
    }

    #[test]
    fn the_animal_of_the_title_is_on_the_thumbnail() {
        let actor = |id: &str, kind: &str, face: &str| ActorTrack { id: id.into(), kind: kind.into(), args: [("face".to_string(), face.to_string()), ("hold".into(), "icon:coin".into())].into(), ..Default::default() };
        let scene = |start: f32, actors| Scene { start, end: start + 5.0, actors, ..Default::default() };
        let loud = vec![actor("a", "person", "shock"), actor("b", "person", "yell")];
        let quiet = vec![ActorTrack { args: Args::default(), ..actor("c", "dog", "") }];
        let mut b = Storyboard { duration: 10.0, scenes: vec![scene(0.0, loud), scene(5.0, quiet)], ..Default::default() };
        b.meta.insert("thumb".into(), "auto \"BANNED\"".into());
        assert!(b.thumb().0 < 5.0);
        b.meta.insert("title".into(), "One Order to Stop This Dog".into());
        assert!(b.thumb().0 > 5.0);
        b.meta.insert("title".into(), "Now the Boss Wants Him Gone".into());
        b.meta.insert("tags".into(), "mail, Owney the dog, trains".into());
        assert!(b.thumb().0 > 5.0);
    }

    fn key(at: f32, args: &[(&str, &str)]) -> CameraKey {
        CameraKey { at, args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }

    #[test]
    fn the_camera_follows_until_it_goes_back() {
        let cat = ActorTrack { id: "cat".into(), ..Default::default() };
        let mut s = Scene { actors: vec![cat], camera: vec![key(1.0, &[("on", "cat"), ("zoom", "1.5")]), key(2.0, &[("auto", "1"), ("zoom", "1.1")]), key(3.0, &[("reset", "1")])], ..Default::default() };
        assert_eq!(s.camera_at(0.5), (None, 1.0));
        assert_eq!(s.camera_at(2.5), (Some("cat"), 1.5));
        assert_eq!(s.camera_at(3.0), (None, 1.0));
        s.bg = "chat".into();
        assert_eq!(s.camera_at(2.5), (None, 1.0));
    }
}
