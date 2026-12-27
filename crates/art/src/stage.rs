//! Where things stand, and the state of an actor at one moment.
use crate::gfx::*;
use skia_safe::Rect;
use studio_domain::script::Args;
use studio_domain::storyboard::{ActorTrack, Aspect};

/// World coordinates: x = 0 is the middle, y = 0 the ground, up is negative.
#[derive(Clone, Copy)]
pub struct Stage {
    pub aspect: Aspect,
    pub w: f32,
    pub h: f32,
    /// Where the ground line is on the screen.
    pub ground: f32,
    /// People stand around a phone: beside it, or in tall video in front of it.
    pub phone: bool,
    /// Two sides, with names at the top.
    pub split: bool,
    /// People of the anime look: slim, with small heads.
    pub anime: bool,
    /// The picture for the list of videos: nobody speaks, so no place is kept for captions.
    pub cover: bool,
}

impl Stage {
    pub fn new(aspect: Aspect) -> Self {
        let (w, h) = aspect.size();
        let ground = match aspect {
            Aspect::Wide => 900.0,
            Aspect::Tall => 1290.0,
        };
        Self { aspect, w: w as f32, h: h as f32, ground, phone: false, split: false, anime: false, cover: false }
    }
    /// The stage of a style.
    pub fn of(aspect: Aspect, look: &crate::look::Look) -> Self {
        Self { anime: look.anime, ..Self::new(aspect) }
    }
    /// How much larger than in the script people are drawn.
    pub fn person(&self) -> f32 {
        (if self.tall() { 1.16 } else { 1.12 }) * if self.anime { crate::anime::SIZE } else { 1.0 }
    }
    pub fn tall(&self) -> bool {
        self.aspect == Aspect::Tall
    }
    pub fn view(&self) -> Rect {
        Rect::from_ltrb(-self.w / 2.0, -self.ground, self.w / 2.0, self.h - self.ground)
    }
    /// "l", "r.air", "0.3,-0.5" -> world position.
    pub fn slot(&self, s: &str) -> (f32, f32) {
        studio_domain::catalog::slot(self.tall(), s)
    }
}

/// An actor's arguments at time t, with what they were before, to blend.
pub struct State<'a> {
    pub track: &'a ActorTrack,
    /// Seconds since it entered.
    pub t: f32,
    /// Seconds in the video.
    pub now: f32,
    pub args: Args,
    pub speed: f32,
    pub seed: u32,
    pub tall: bool,
}

impl<'a> State<'a> {
    pub fn new(track: &'a ActorTrack, now: f32, tall: bool) -> Self {
        let mut args = track.args.clone();
        for c in track.changes.iter().filter(|c| c.at <= now) {
            args.extend(c.args.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        Self { track, t: now - track.enter, now, args, speed: 0.0, seed: hash(&track.id), tall }
    }
    pub fn has(&self, k: &str) -> bool {
        self.args.get(k).is_some_and(|v| v != "0" && v != "off")
    }
    pub fn s(&self, k: &str, d: &'a str) -> &str {
        self.args.get(k).map(String::as_str).unwrap_or(d)
    }
    pub fn f(&self, k: &str, d: f32) -> f32 {
        self.args.get(k).and_then(|v| v.parse().ok()).unwrap_or(d)
    }
    pub fn color(&self, k: &str, d: u32) -> u32 {
        self.args.get(k).and_then(|v| hex(v)).unwrap_or(d)
    }
    /// The value of a key before its last change, and how far (0..1) the
    /// change has come after dur seconds.
    pub fn step(&self, k: &str, dur: f32) -> (Option<&'a str>, f32) {
        let mut prev = self.track.args.get(k).map(String::as_str);
        let mut before = None;
        let mut at = None;
        for c in self.track.changes.iter().filter(|c| c.at <= self.now) {
            if let Some(v) = c.args.get(k) {
                before = prev;
                prev = Some(v);
                at = Some(c.at);
            }
        }
        match at {
            Some(a) => (before, clamp01((self.now - a) / dur)),
            None => (None, 1.0),
        }
    }
    /// When a key was last set, in video seconds.
    pub fn since(&self, k: &str) -> f32 {
        self.track.changes.iter().rev().filter(|c| c.at <= self.now).find(|c| c.args.contains_key(k)).map_or(self.track.enter, |c| c.at)
    }
    /// A number that glides to its new value.
    pub fn glide(&self, k: &str, d: f32, dur: f32) -> f32 {
        let cur = self.f(k, d);
        let (prev, p) = self.step(k, dur);
        if p >= 1.0 { cur } else { lerp(prev.and_then(|v| v.parse().ok()).unwrap_or(d), cur, smooth(p)) }
    }
}
