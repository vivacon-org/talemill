//! A style, ready to draw with: colours are parsed and every question the pen
//! asks ("which colour is this outline?") has a cheap answer.
use crate::gfx::*;
use std::hash::{DefaultHasher, Hash, Hasher};
use studio_domain::style::Style;

/// What shapes are made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Medium {
    Flat,
    Clay,
    Neon,
    Water,
    Hatch,
}

#[derive(Clone)]
pub struct Look {
    pub s: Style,
    pub medium: Medium,
    pub ink: u32,
    pub paper: u32,
    pub edge: u32,
    pub stick: bool,
    pub chibi: bool,
    /// Painted places and people with real proportions, see anime/.
    pub anime: bool,
    pub caption: (u32, u32, u32),
    pub key: u64,
    tint: u32,
    tones: Option<(u32, u32)>,
    keep: Option<u32>,
    /// People and things in front of the light: (their colour, the light).
    against: Option<(u32, u32)>,
    title: Face,
    hand: Face,
    pub caption_face: Face,
    /// Letters of another language that are written in this video. A font that lacks one of them is not used:
    /// one font for the whole video looks better than two in one word.
    pub letters: String,
    /// 143.000 and not 143,000.
    pub points: bool,
}

pub fn lum(c: u32) -> f32 {
    ((c >> 16 & 255) as f32 * 0.30 + (c >> 8 & 255) as f32 * 0.59 + (c & 255) as f32 * 0.11) / 255.0
}

/// The strongest, purest version of a colour, as light has it.
pub fn vivid(c: u32) -> u32 {
    let ch = [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0);
    let (hi, lo) = (ch.iter().copied().fold(0.0, f32::max), ch.iter().copied().fold(1.0, f32::min));
    if hi < 0.02 {
        return 0x6a7bff;
    }
    // greys stay near white, colours lose their grey part
    let sat = (hi - lo) / hi;
    let cut = if sat < 0.18 { 0.0 } else { lo * 0.75 };
    let v = ch.map(|v| (((v - cut) / (hi - cut)).clamp(0.0, 1.0) * 255.0) as u32);
    v[0] << 16 | v[1] << 8 | v[2]
}

/// How alike two colours are in hue, 0-1; greys are like nothing.
fn same_hue(a: u32, b: u32, from: f32) -> f32 {
    let hue = |c: u32| {
        let [r, g, b] = [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0);
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        let d = hi - lo;
        if d < 0.02 {
            return (0.0, 0.0);
        }
        let h = if hi == r { (g - b) / d } else if hi == g { 2.0 + (b - r) / d } else { 4.0 + (r - g) / d };
        (h.rem_euclid(6.0), d / hi.max(0.01))
    };
    let ((ha, sa), (hb, _)) = (hue(a), hue(b));
    let d = (ha - hb).abs();
    let d = d.min(6.0 - d);
    clamp01((0.42 - d) / 0.2) * clamp01((sa - from) / 0.16)
}

fn face(name: &str, d: Face) -> Face {
    match name {
        "title" => Face::Title,
        "comic" => Face::Comic,
        "type" => Face::Type,
        "hand" => Face::Hand,
        "news" => Face::News,
        "tech" => Face::Tech,
        "west" => Face::West,
        "marker" => Face::Marker,
        "arcade" => Face::Arcade,
        "chalk" => Face::Chalk,
        "cinema" => Face::Cinema,
        "modern" => Face::Modern,
        "gochi" => Face::Gochi,
        _ => d,
    }
}

impl Look {
    /// The look of a video. The user's own pictures get no dark corners: they have their own light.
    pub fn of(b: &studio_domain::storyboard::Storyboard) -> Self {
        let mut look = Self::new(&b.style);
        if b.meta.get("pictures").is_some_and(|p| p == studio_domain::album::OWN) {
            look.s.vignette = 0.0;
        }
        if b.meta.get("language").is_some_and(|l| !l.is_empty()) {
            let args = b.scenes.iter().flat_map(|s| std::iter::once(&s.args).chain(s.actors.iter().flat_map(|a| std::iter::once(&a.args).chain(a.changes.iter().map(|c| &c.args)))));
            let texts = args.flat_map(|a| a.values()).chain([&b.title]).chain(b.meta.get("thumb"));
            let own: std::collections::BTreeSet<char> = texts.flat_map(|t| t.chars()).filter(|c| !c.is_ascii() && c.is_alphabetic()).flat_map(|c| c.to_lowercase().chain(c.to_uppercase())).collect();
            look.letters = own.into_iter().collect();
            look.points = b.meta.get("language").is_some_and(|l| l == "vi");
            let mut k = DefaultHasher::new();
            (look.key, &look.letters, look.points).hash(&mut k);
            look.key = k.finish();
        }
        look
    }
    /// From one line of big words to the next, compared with English: capital letters have marks above them.
    pub fn leading(&self) -> f32 {
        if self.letters.is_empty() { 1.0 } else { 1.2 }
    }
    pub fn new(s: &Style) -> Self {
        let h = |v: &str, d: u32| hex(v).unwrap_or(d);
        let mut k = DefaultHasher::new();
        format!("{s:?}").hash(&mut k);
        Self {
            ink: h(&s.ink, INK),
            paper: h(&s.paper, CREAM),
            edge: h(&s.edge_color, CREAM),
            stick: s.figure == "stick",
            chibi: s.figure == "chibi",
            anime: s.figure == "anime",
            medium: match s.medium.as_str() {
                "clay" => Medium::Clay,
                "neon" => Medium::Neon,
                "water" => Medium::Water,
                "hatch" => Medium::Hatch,
                _ => Medium::Flat,
            },
            tones: match s.tones.as_slice() {
                [a, b, ..] => Some((h(a, INK), h(b, CREAM))),
                _ => None,
            },
            keep: hex(&s.keep),
            against: None,
            caption: (h(&s.caption, CREAM), h(&s.caption_now, YELLOW), h(&s.caption_edge, INK)),
            tint: h(&s.tint, 0xc8a06a),
            title: face(&s.title_font, Face::Title),
            hand: face(&s.hand_font, Face::Hand),
            caption_face: face(&s.caption_font, Face::Title),
            letters: String::new(),
            points: false,
            key: k.finish(),
            s: s.clone(),
        }
    }
    /// The look of people and things, when it is not the look of the place.
    pub fn front(&self) -> Option<Self> {
        (self.s.silhouette > 0.0).then(|| {
            let light = self.tones.map_or(self.paper, |t| t.1);
            Self { against: Some((self.ink, light)), key: self.key ^ 1, ..self.clone() }
        })
    }
    /// Filmed instead of drawn: real pictures fill the screen, people stand against the light.
    pub fn filmed(&self) -> bool {
        self.s.family == "documentary"
    }
    /// Light things are drawn dark, and dark things light, like a hologram.
    pub fn turned(&self) -> bool {
        self.tones.is_some_and(|t| lum(t.0) > lum(t.1) + 0.2)
    }
    /// Pictures made of blocks, too big for small letters.
    pub fn blocks(&self) -> bool {
        self.s.pixel > 8 && !self.s.cell.is_empty()
    }
    /// Drawn as a shadow.
    pub fn shadow(&self) -> bool {
        self.against.is_some()
    }
    /// A colour as it would be without paper: for media that make their own shades.
    pub fn tone(&self, c: u32) -> u32 {
        self.graded(c)
    }
    /// Lines that are only there to divide a shape: soft media do without them.
    pub fn soft(&self) -> bool {
        matches!(self.medium, Medium::Clay | Medium::Neon) || self.against.is_some()
    }
    /// A style where shapes are drawn on paper instead of being solid.
    pub fn drawn(&self) -> bool {
        self.s.fill < 0.7
    }
    pub fn face(&self, f: Face) -> Face {
        match f {
            Face::Title => self.title,
            Face::Hand => self.hand,
            _ => f,
        }
    }
    /// Saturation, light and tint; the part that has nothing to do with paper.
    fn grade(&self, c: u32) -> u32 {
        let v = self.graded(c);
        let Some((a, b)) = self.tones else { return v };
        let toned = mix(a, b, lum(v).powf(0.9));
        match self.keep {
            Some(k) => mix(toned, mix(k, v, 0.35), same_hue(c, k, self.s.keep_from)),
            None => toned,
        }
    }
    fn graded(&self, c: u32) -> u32 {
        let s = &self.s;
        if s.saturation == 1.0 && s.light == 1.0 && s.tint_strength == 0.0 {
            return c;
        }
        let l = lum(c);
        let ch = |sh: u32| {
            let v = (c >> sh & 255) as f32 / 255.0;
            let t = (self.tint >> sh & 255) as f32 / 255.0;
            let v = l + (v - l) * s.saturation;
            // the tint colours the greys: dark stays dark, light stays light
            let toned = if l < 0.5 { t * l * 2.0 } else { t + (1.0 - t) * (l - 0.5) * 2.0 };
            let v = v + (toned - v) * s.tint_strength;
            let v = v.clamp(0.0, 1.0).powf(1.0 / s.light.max(0.1));
            ((v * 255.0).round() as u32) << sh
        };
        ch(16) | ch(8) | ch(0)
    }
    /// The colour of a filled shape.
    pub fn fill(&self, c: u32) -> u32 {
        if let Some((shape, light)) = self.against {
            // only what is white shows the light through; the rest is nearly black
            let holes = if c == 0xffffff { 0.92 } else { 0.0 };
            return mix(mix(shape, mix(shape, light, lum(self.graded(c))), 1.0 - self.s.silhouette.min(1.0) + 0.10), light, holes);
        }
        if c == INK {
            return self.ink;
        }
        let c = self.grade(c);
        if self.s.fill >= 0.999 { c } else { mix(self.paper, c, self.s.fill) }
    }
    /// The colour of a line or a letter: always visible on the paper.
    pub fn mark(&self, c: u32) -> u32 {
        if let Some((shape, light)) = self.against {
            return mix(shape, light, 0.42);
        }
        if c == INK {
            return self.ink;
        }
        let c = self.grade(c);
        if !self.drawn() {
            return c;
        }
        if (lum(c) - lum(self.paper)).abs() < 0.32 { self.ink } else { c }
    }
    pub fn outline(&self, c: u32) -> u32 {
        if let Some((shape, light)) = self.against {
            return mix(shape, light, 0.30);
        }
        if self.medium == Medium::Neon {
            return if c == INK { self.ink } else { vivid(self.grade(c)) };
        }
        if self.s.own_outline <= 0.0 { self.ink } else { mix(self.ink, dark(self.fill(c), 0.42), self.s.own_outline) }
    }
}
