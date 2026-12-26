//! The sets. Every set fills the visible rectangle `v` in world coordinates
//! (ground at y = 0), so one set works for wide and tall video.
use crate::gfx::*;
use skia_safe::{BlendMode, Rect};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use studio_domain::script::Args;

pub const NAMES: &[&str] = &[
    "outback", "farm", "city", "stadium", "road", "room", "sea", "reef", "deck", "sky", "cave", "sewer", "park", "map", "rays", "paper", "dots", "blueprint", "desk", "dark", "tech", "cellar", "roof", "split", "chat", "photo", "globe", "daylight", "orbit", "moon", "river",
    "fall", "curve", "kick", "pitch", "wave", "wheel", "double", "chance", "swing", "traffic", "birthday", "sim", "shore", "marsh",
];

type Ring = Vec<[f32; 2]>;
static WORLD: OnceLock<BTreeMap<String, Vec<Ring>>> = OnceLock::new();
static RIVERS: OnceLock<BTreeMap<String, Ring>> = OnceLock::new();

/// Every coast and border as (longitude, latitude).
pub(crate) fn lands() -> impl Iterator<Item = &'static Ring> {
    WORLD.get().into_iter().flat_map(|w| w.values()).flatten()
}

/// A river from its source to the sea.
pub(crate) fn river(name: &str) -> Option<&'static Ring> {
    RIVERS.get()?.get(name)
}

pub fn load_maps(assets: &std::path::Path) {
    let read = || -> Option<BTreeMap<String, Vec<Ring>>> { serde_json::from_slice(&std::fs::read(assets.join("maps/countries.json")).ok()?).ok() };
    WORLD.get_or_init(|| read().unwrap_or_default());
    let read = || -> Option<BTreeMap<String, Ring>> { serde_json::from_slice(&std::fs::read(assets.join("maps/rivers.json")).ok()?).ok() };
    RIVERS.get_or_init(|| read().unwrap_or_default());
}

pub struct Set<'a> {
    pub v: Rect,
    pub t: f32,
    /// How far the camera moved sideways; far layers follow it.
    pub cam: f32,
    pub args: &'a Args,
    pub tall: bool,
}

impl Set<'_> {
    pub(crate) fn has(&self, k: &str) -> bool {
        self.args.contains_key(k)
    }
    pub(crate) fn s(&self, k: &str) -> &str {
        self.args.get(k).map(String::as_str).unwrap_or("")
    }
    pub(crate) fn c(&self, k: &str, d: u32) -> u32 {
        self.args.get(k).and_then(|v| hex(v)).unwrap_or(d)
    }
    pub(crate) fn f(&self, k: &str, d: f32) -> f32 {
        self.args.get(k).and_then(|v| v.parse().ok()).unwrap_or(d)
    }
}

pub fn draw(g: &Pen, name: &str, s: &Set) {
    if g.look.anime && crate::anime::places::draw(g, name, s) {
        return;
    }
    let v = s.v;
    match name {
        "outback" | "farm" => outback(g, s, name == "farm"),
        "city" => city(g, s),
        "stadium" => stadium(g, s),
        "road" => road(g, s),
        "room" => room(g, s),
        "sea" | "deck" => sea(g, s, name == "deck"),
        "sky" => {
            sky(g, s, 0x7cc3e0, 0xd9f0ee);
            for i in 0..9 {
                let sp = 26.0 + rnd(3, i) * 60.0;
                let w = v.width() + 600.0;
                let x = v.left - 300.0 + (rnd(4, i) * w + s.t * sp + w).rem_euclid(w);
                cloud(g, x, v.top + rnd(5, i) * v.height(), 0.7 + rnd(6, i) * 1.1, CREAM);
            }
        }
        "cave" => cave(g, s),
        "reef" => reef(g, s),
        "shore" => shore(g, s),
        "marsh" => marsh(g, s),
        "sewer" => sewer(g, s),
        "park" => park(g, s),
        "map" => map(g, s),
        "rays" => {
            let (a, b) = (s.c("a", 0xf6b93b), s.c("b", 0xf8c65d));
            g.fill(&rect_of(v), a);
            let c = (0.0, -430.0);
            for i in 0..14 {
                let q = i as f32 / 14.0 * std::f32::consts::TAU + s.t * 0.06;
                let r = 2200.0;
                g.fill(&poly(&[c, (c.0 + q.cos() * r, c.1 + q.sin() * r), (c.0 + (q + 0.224).cos() * r, c.1 + (q + 0.224).sin() * r)]), b);
            }
            floor_shade(g, s);
        }
        "paper" => {
            g.fill(&rect_of(v), s.c("a", 0xf3e6cc));
            floor_shade(g, s);
        }
        "dots" => {
            g.fill(&rect_of(v), s.c("a", 0x2a9d8f));
            let c = s.c("b", 0x34ab9c);
            let step = 74.0;
            let mut y = (v.top / step).floor() * step;
            let mut row = 0;
            while y < v.bottom + step {
                let mut x = (v.left / step).floor() * step + if row % 2 == 0 { 0.0 } else { step / 2.0 };
                let k = clamp01((y - v.top) / v.height());
                while x < v.right + step {
                    g.fill(&oval(x + (s.t * 9.0) % step, y, 10.0 + 16.0 * k, 10.0 + 16.0 * k), c);
                    x += step;
                }
                y += step * 0.6;
                row += 1;
            }
            floor_shade(g, s);
        }
        "split" => split(g, s),
        "globe" | "daylight" | "orbit" | "moon" | "river" => crate::world::draw(g, name, s),
        "fall" | "curve" | "kick" | "pitch" | "wave" | "wheel" | "double" | "chance" | "swing" | "traffic" | "birthday" => crate::motion::draw(g, name, s),
        "sim" => crate::lab::draw(g, s),
        // the wall behind a phone (phone.rs) or a missing picture (photo.rs)
        "chat" | "photo" => {
            let (a, b) = (s.c("a", 0x7ec4bd), s.c("b", 0xf3d9a4));
            g.vgrad(v, a, b);
            for i in 0..16 {
                let (x, y) = (v.left + rnd(61, i) * v.width(), v.top + rnd(62, i) * v.height());
                let r = 26.0 + rnd(63, i) * 60.0;
                let p = rrect(x - r, y - r * 0.66, r * 2.0, r * 1.32, r * 0.5);
                g.filla(&p, 0xffffff, 0.20);
            }
        }
        "blueprint" => {
            g.fill(&rect_of(v), 0x24507c);
            grid(g, v, 60.0, 0x3f6e9c, 2.0);
            grid(g, v, 300.0, 0x5c8bb8, 3.5);
        }
        "tech" => {
            g.vgrad(v, s.c("a", 0x1b2440), s.c("b", 0x2d3a63));
            let step = 66.0;
            let mut y = (v.top / step).floor() * step;
            while y < v.bottom {
                let mut x = (v.left / step).floor() * step;
                while x < v.right {
                    g.fill(&oval(x, y, 3.0, 3.0), 0x46578a);
                    x += step;
                }
                y += step;
            }
            g.glow(0.0, -430.0, 760.0, 0x5f7fd0, 0.22);
        }
        "desk" => {
            g.fill(&rect_of(v), 0x7a4f35);
            for i in 0..18 {
                let y = v.top + i as f32 * v.height() / 17.0;
                g.fill(&rect(v.left, y, v.width(), v.height() / 34.0), if i % 2 == 0 { 0x74492f } else { 0x82563a });
                g.seg((v.left, y), (v.right, y), 0x5d3a26, 3.0);
            }
            g.glow(0.0, -450.0, 900.0, 0xffe2a0, 0.35);
        }
        "dark" => {
            g.fill(&rect_of(v), s.c("a", 0x231d2b));
            g.filla(&poly(&[(-90.0, v.top), (90.0, v.top), (470.0, 40.0), (-470.0, 40.0)]), 0xfff1c4, 0.13);
            g.filla(&oval(0.0, 26.0, 480.0, 70.0), 0xfff1c4, 0.24);
        }
        "cellar" => {
            bricks(g, Rect::from_ltrb(v.left, v.top, v.right, 0.0), 0x6e5a55, 0x5c4a47, 92.0);
            g.fill(&rect(v.left, 0.0, v.width(), v.bottom), 0x4b3d3b);
            g.line(&poly(&[(v.left, 0.0), (v.right, 0.0)]), INK, 6.0);
            for m in [-1.0f32, 1.0] {
                let x = m * if s.tall { 330.0 } else { 700.0 };
                for (dx, dy) in [(0.0, 0.0), (0.0, -190.0)] {
                    barrel(g, x + dx, dy - 95.0, 92.0);
                }
            }
            g.glow(0.0, v.top + 220.0, 700.0, 0xffc96b, 0.5);
        }
        "roof" => {
            sky(g, s, 0x2f3a63, 0xe79a6b);
            skyline(g, s, -60.0, 0x3b3f63, 21, 1.0);
            skyline(g, s, 60.0, 0x2c2e4c, 22, 0.7);
            g.shape(&rect(v.left - 20.0, 0.0, v.width() + 40.0, v.bottom + 40.0), 0x6b4a4a);
            let mut x = (v.left / 60.0).floor() * 60.0;
            while x < v.right {
                g.seg((x, 10.0), (x - 20.0, v.bottom), 0x5a3d3f, 5.0);
                x += 60.0;
            }
        }
        _ => g.fill(&rect_of(v), CREAM),
    }
    if s.has("night") {
        g.tint(v, 0x33407a, if g.look.anime { 0.40 } else { 0.62 }, BlendMode::Multiply);
    }
    if g.look.anime && !studio_domain::sky::is_drawing(name) {
        crate::anime::places::light(g, name, s);
    }
    if s.has("dusk") {
        g.tint(v, 0xf08a5a, 0.30, BlendMode::Multiply);
    }
    if s.has("sick") {
        g.tint(v, 0xa6c34a, 0.45, BlendMode::Multiply);
    }
    if name == "shore" {
        beacon(g, s); // light is not darkened by the night
    }
    if s.has("snow") {
        snow(g, s);
    }
    if s.has("rain") {
        for i in 0..90 {
            let k = (rnd(31, i) + s.t * (1.5 + rnd(32, i))) % 1.0;
            let x = v.left + rnd(33, i) * v.width() * 1.1;
            let y = v.top + k * v.height();
            g.linea(&poly(&[(x, y), (x - 9.0, y + 46.0)]), 0xcfe6f2, 4.0, 0.55);
        }
    }
}

/// Two places side by side: "left" and "right" are places as in a script.
fn split(g: &Pen, s: &Set) {
    let (v, w) = (s.v, if s.tall { 1080.0 } else { 1920.0 });
    for (dir, key, tint, d) in [(-1.0f32, "left", "ca", 0x2a9d8f), (1.0, "right", "cb", 0xf28c38)] {
        let half = if dir < 0.0 { Rect::from_ltrb(v.left, v.top, 0.0, v.bottom) } else { Rect::from_ltrb(0.0, v.top, v.right, v.bottom) };
        if half.width() < 1.0 {
            continue;
        }
        let (bg, args) = studio_domain::catalog::place(if s.has(key) { s.s(key) } else { "paper" });
        // the middle of the place stands in the middle of its half
        let dx = dir * w / 4.0;
        g.inside(&rect_of(half), |g| {
            if bg != "split" {
                g.at(dx, 0.0, 0.0, 1.0, 1.0, |g| draw(g, &bg, &Set { v: half.with_offset((-dx, 0.0)), t: s.t, cam: s.cam, args: &args, tall: s.tall }));
            }
            g.tint(half, s.c(tint, d), 0.13, BlendMode::SrcOver);
        });
    }
    let bar = rect(-9.0, v.top - 10.0, 18.0, v.height() + 20.0);
    g.c.draw_path(&bar, &g.paint(CREAM));
    g.edge(&bar, CREAM, 5.0);
}

/// Cold light, a white ground (the frozen sea too), and flakes that swing as they fall.
fn snow(g: &Pen, s: &Set) {
    let v = s.v;
    g.tint(v, 0xc2d6ea, 0.55, BlendMode::Multiply);
    let edge = |lift: f32, wave: f32, seed: u32| {
        let mut p = vec![(v.left - 20.0, v.bottom + 20.0), (v.left - 20.0, lift)];
        let mut x = (v.left / 90.0).floor() * 90.0;
        while x < v.right + 90.0 {
            p.push((x, lift + (rnd(seed, ((x / 90.0) as i32 + 1000) as u32) - 0.5) * wave));
            x += 90.0;
        }
        p.push((v.right + 20.0, lift));
        p.push((v.right + 20.0, v.bottom + 20.0));
        p
    };
    // open water does not freeze: there is a boat on it
    let ground = !s.has("open");
    if ground {
        g.fill(&poly(&edge(-34.0, 26.0, 71)), 0xd5e3f0);
        g.fill(&poly(&edge(-8.0, 18.0, 72)), 0xf2f7fb);
    }
    for i in 0..if ground { 9 } else { 0 } {
        let y = 50.0 + rnd(73, i) * (v.bottom - 60.0).max(40.0);
        let x = v.left + rnd(74, i) * v.width();
        g.filla(&oval(x, y, 70.0 + rnd(75, i) * 120.0, 9.0), 0xb9cde0, 0.55);
    }
    for i in 0..110 {
        let deep = rnd(76, i);
        let k = (rnd(77, i) + s.t * (0.10 + 0.16 * deep)) % 1.0;
        let x = v.left + rnd(78, i) * v.width() + (s.t * (0.8 + deep) + i as f32).sin() * 26.0;
        let r = 3.0 + deep * 6.0;
        g.filla(&oval(x, v.top + k * v.height(), r, r), 0xffffff, 0.9);
    }
}

use skia_safe::Path;
fn rect_of(r: Rect) -> Path {
    Path::rect(r, None)
}

/// Squared paper over a set.
pub fn squares(g: &Pen, v: Rect, k: f32) {
    for (step, w, a) in [(60.0f32, 1.6, 0.16), (300.0, 2.6, 0.28)] {
        let mut x = (v.left / step).floor() * step;
        while x < v.right {
            g.linea(&poly(&[(x, v.top), (x, v.bottom)]), INK, w, a * k);
            x += step;
        }
        let mut y = (v.top / step).floor() * step;
        while y < v.bottom {
            g.linea(&poly(&[(v.left, y), (v.right, y)]), INK, w, a * k);
            y += step;
        }
    }
}

fn floor_shade(g: &Pen, s: &Set) {
    if !s.has("nofloor") {
        g.filla(&oval(0.0, 30.0, s.v.width() * 0.62, 60.0), 0x3a2140, 0.10);
    }
}

fn sky(g: &Pen, s: &Set, top: u32, low: u32) {
    if g.look.anime {
        return crate::anime::air::sky(g.c, s, &crate::anime::air::of(s), -30.0);
    }
    let v = s.v;
    let (top, low) = if s.has("night") {
        (0x5f78b8, 0xb9c4e6)
    } else if s.has("dusk") {
        (0xf2a65a, 0xffe0a6)
    } else if s.has("dawn") {
        (0x8fa8d8, 0xffd9b8)
    } else if s.has("fog") {
        (0xb9b7a4, 0xd9d3b8)
    } else if s.has("snow") {
        (0xa9bed4, 0xeaf1f6)
    } else {
        (s.c("sky", top), s.c("skylow", low))
    };
    // paper strips, not a smooth gradient
    let n = 7;
    for i in 0..n {
        let k = i as f32 / (n - 1) as f32;
        let y = v.top + (0.0 - v.top) * k * 0.98;
        let pts: Vec<_> = (0..=8).map(|j| (v.left - 40.0 + (v.width() + 80.0) * j as f32 / 8.0, y + (rnd(40 + i, j) - 0.5) * 34.0)).collect();
        let mut all = vec![(v.left - 40.0, v.bottom)];
        all.extend(pts.iter().copied());
        all.push((v.right + 40.0, v.bottom));
        g.fill(&poly(&all), mix(top, low, k));
    }
    let sun = (s.f("sunx", if s.tall { 250.0 } else { 520.0 }) + s.cam * 0.9, v.top + if s.tall { 330.0 } else { 210.0 });
    if s.has("night") {
        for i in 0..60 {
            let tw = 0.5 + 0.5 * (s.t * 2.0 + i as f32).sin();
            g.filla(&oval(v.left + rnd(50, i) * v.width(), v.top + rnd(51, i) * -v.top * 0.75, 3.5, 3.5), 0xffffff, 0.35 + 0.65 * tw);
        }
        g.glow(sun.0, sun.1, 230.0, 0xffffff, 0.35);
        g.shape(&oval(sun.0, sun.1, 66.0, 66.0), 0xfff3d1);
        g.fill(&oval(sun.0 - 18.0, sun.1 - 12.0, 13.0, 13.0), 0xe8d9ae);
        g.fill(&oval(sun.0 + 20.0, sun.1 + 18.0, 9.0, 9.0), 0xe8d9ae);
    } else if !s.has("fog") && !s.has("nosun") {
        g.glow(sun.0, sun.1, 300.0, 0xfff2b0, 0.6);
        g.shape(&oval(sun.0, sun.1, 72.0, 72.0), 0xffd45c);
    }
}

fn cloud(g: &Pen, x: f32, y: f32, k: f32, c: u32) {
    if g.look.anime {
        return; // the painted sky has its own
    }
    g.at(x, y, 0.0, k, k, |g| {
        let p = curve(&[(-120.0, 20.0), (-96.0, -22.0), (-50.0, -30.0), (-14.0, -66.0), (44.0, -48.0), (70.0, -18.0), (118.0, -6.0), (112.0, 26.0), (0.0, 32.0)], true);
        g.filla(&p.with_offset((8.0, 10.0)), 0x3a2140, 0.12);
        g.fill(&p, c);
    });
}

fn hills(g: &Pen, s: &Set, y: f32, amp: f32, seed: u32, c: u32, depth: f32) {
    let v = s.v;
    let n = 9;
    let w = v.width() + 500.0;
    let mut pts = vec![(v.left - 260.0, v.bottom)];
    let top: Vec<_> = (0..=n).map(|i| (v.left - 250.0 + w * i as f32 / n as f32 + s.cam * depth, y - rnd(seed, i) * amp)).collect();
    let c1 = curve(&top, false);
    let mut b = skia_safe::PathBuilder::new_path(&c1);
    b.line_to((v.right + 260.0, v.bottom));
    b.line_to((v.left - 260.0, v.bottom));
    b.close();
    let p = b.detach();
    pts.clear();
    g.filla(&p.with_offset((0.0, -9.0)), 0x2a1540, 0.10);
    g.fill(&p, c);
}

fn outback(g: &Pen, s: &Set, farm: bool) {
    let v = s.v;
    sky(g, s, 0x79bfd6, 0xfbe3b4);
    if !s.has("night") {
        for i in 0..3 {
            cloud(g, v.left + (rnd(8, i) * v.width() + s.t * 9.0) % v.width() + s.cam * 0.8, v.top + 240.0 + rnd(9, i) * 220.0, 0.6 + rnd(10, i) * 0.4, CREAM);
        }
    }
    // mesas
    let m = |x: f32, w: f32, h: f32, c: u32| {
        g.fill(&poly(&[(x - w, 0.0), (x - w * 0.72, -h), (x + w * 0.70, -h - 10.0), (x + w, 0.0)]), c);
        g.fill(&poly(&[(x - w * 0.79, -h * 0.72), (x - w * 0.72, -h), (x + w * 0.70, -h - 10.0), (x + w * 0.78, -h * 0.72)]), light(c, 0.12));
    };
    m(-420.0 + s.cam * 0.7, 320.0, 215.0, 0xc9774f);
    m(560.0 + s.cam * 0.7, 400.0, 150.0, 0xd38a5c);
    hills(g, s, -52.0, 50.0, 12, if farm { 0xd9a441 } else { 0xdb8f52 }, 0.5);
    let ground = if farm { 0xe3b04b } else { 0xd06f3e };
    g.fill(&rect(v.left, -34.0, v.width(), v.bottom + 40.0), ground);
    if farm {
        // rows of wheat
        for r in 0..5 {
            let y = -30.0 + r as f32 * r as f32 * 13.0;
            let k = 0.55 + r as f32 * 0.22;
            let mut x = v.left - 30.0 + (r % 2) as f32 * 14.0;
            let mut i = 0u32;
            while x < v.right + 30.0 {
                let sw = (s.t * 1.6 + x * 0.008).sin() * 7.0 * k;
                let h = (46.0 + rnd(60 + r, i) * 20.0) * k;
                g.seg((x, y), (x + sw, y - h), mix(0xb97a2b, 0xd89a35, rnd(61, i)), 5.0 * k);
                g.fill(&oval(x + sw, y - h, 5.0 * k, 13.0 * k), mix(0xf4cf6b, 0xe9b44c, rnd(62, i)));
                x += 24.0 * k;
                i += 1;
            }
        }
        g.fill(&rect(v.left, 22.0, v.width(), v.bottom), 0xc98a3e);
        // fence
        if !s.has("nofence") {
            let mut x = (v.left / 210.0).floor() * 210.0 + s.cam * 0.3;
            while x < v.right + 210.0 {
                g.shape(&cut_rect(x - 9.0, -108.0, 18.0, 128.0, x as u32, 4.0), 0x8d6a4a);
                x += 210.0;
            }
            for y in [-86.0, -50.0] {
                g.seg((v.left, y), (v.right, y + 4.0), 0x5d4a40, 3.5);
            }
        }
    } else {
        for i in 0..14 {
            let (x, y) = (v.left + rnd(20, i) * v.width(), 24.0 + rnd(21, i) * (v.bottom - 30.0));
            g.fill(&oval(x, y, 26.0 + rnd(22, i) * 50.0, 6.0 + rnd(22, i) * 8.0), if i % 2 == 0 { 0xbf6035 } else { 0xdd8350 });
        }
        for i in 0..7 {
            let x = v.left + rnd(24, i) * v.width() + s.cam * 0.2;
            let y = -22.0 + rnd(25, i) * 26.0;
            for q in -3..=3 {
                g.seg((x, y), (x + q as f32 * 11.0, y - 40.0 + (q as f32).abs() * 7.0), 0x8d8a4a, 6.0);
            }
        }
        // a gum tree
        let x = if s.tall { -420.0 } else { -800.0 } + s.cam * 0.25;
        g.limb(&curve(&[(x, 6.0), (x + 14.0, -160.0), (x - 14.0, -300.0)], false), 0xe6d8c3, 26.0);
        g.limb(&curve(&[(x + 10.0, -170.0), (x + 70.0, -270.0)], false), 0xe6d8c3, 14.0);
        for (dx, dy, r) in [(-20.0, -350.0, 96.0), (72.0, -310.0, 74.0), (-90.0, -296.0, 66.0)] {
            g.shape(&oval(x + dx, dy, r, r * 0.62), 0x6f8f52);
        }
    }
}

/// A jagged line of roofs with lit windows.
fn skyline(g: &Pen, s: &Set, y: f32, c: u32, seed: u32, depth: f32) {
    let v = s.v;
    let mut x = v.left - 200.0 + s.cam * depth;
    let mut i = 0;
    while x < v.right + 200.0 {
        let w = 110.0 + rnd(seed, i) * 120.0;
        let h = 170.0 + rnd(seed + 1, i) * 260.0;
        let style = (rnd(seed + 2, i) * 3.0) as i32;
        let top = y - h;
        g.fill(&rect(x, top, w + 2.0, h + 60.0), c);
        match style {
            0 => g.fill(&poly(&[(x - 8.0, top), (x + w / 2.0, top - 60.0), (x + w + 8.0, top)]), c),
            1 => g.fill(&rect(x + w * 0.65, top - 56.0, 22.0, 60.0), c),
            _ => {}
        }
        for a in 0..(w / 46.0) as i32 {
            for b in 0..(h / 66.0) as i32 {
                let id = i * 97 + (a * 13 + b) as u32;
                if rnd(seed + 5, id) > 0.62 {
                    g.fill(&rect(x + 17.0 + a as f32 * 46.0, top + 24.0 + b as f32 * 62.0, 17.0, 25.0), if s.has("day") { light(c, 0.25) } else { 0xffd36b });
                }
            }
        }
        x += w;
        i += 1;
    }
}

struct Era {
    walls: [u32; 4],
    roof: u32,
    win: u32,
    pave: u32,
    road: u32,
}

fn city(g: &Pen, s: &Set) {
    let v = s.v;
    let era = s.s("era");
    let (e, sk, low) = match era {
        "roman" => (Era { walls: [0xe8c391, 0xdba56b, 0xf0d9b0, 0xcf8f5c], roof: 0xb9573a, win: 0x5c3c35, pave: 0xd8c7a4, road: 0xc4b08a }, 0x7ec4dd, 0xfbe8c4),
        "hanoi" => (Era { walls: [0xf2d27a, 0xe9bf5f, 0xf6e2a8, 0xdba94d], roof: 0xa14a3a, win: 0x3f6b57, pave: 0xc9b48c, road: 0xb09a74 }, 0x9fd0c9, 0xf7ecc8),
        "1900" => (Era { walls: [0xc06a4c, 0xd9a06a, 0xa9705a, 0xe0c08a], roof: 0x54424c, win: 0xf8e6b0, pave: 0xcdb893, road: 0xb89b72 }, 0x86c1d6, 0xf6e7c6),
        "medieval" => (Era { walls: [0xf0e0bf, 0xe6cfa2, 0xf4e8cf, 0xd9bb8c], roof: 0xa8503a, win: 0xffd98a, pave: 0xb9a587, road: 0x9c8a6e }, 0x8fc3d6, 0xf6e6c4),
        "modern" => (Era { walls: [0x7fa3b8, 0xe0835f, 0x9ab6a5, 0xd9b65f], roof: 0x44485c, win: 0xfff0b8, pave: 0xb9bcc4, road: 0x686b78 }, 0x86c8e8, 0xe8f4ee),
        _ => (Era { walls: [0x8c5a4c, 0x77504a, 0xa06a55, 0x6d5a5c], roof: 0x443a48, win: 0xffdb80, pave: 0x9d948f, road: 0x7c7476 }, 0x9aa9bd, 0xe6dccb),
    };
    sky(g, s, sk, low);
    let far = mix(e.walls[1], if s.has("night") { 0x8fa0cc } else { low }, 0.6);
    skyline(g, &Set { args: &Args::from([("day".to_string(), "1".to_string())]), ..*s }, -40.0, far, 70, 0.6);
    // the near row of houses
    let mut x = v.left - 140.0 + s.cam * 0.25;
    let mut i = 0u32;
    while x < v.right + 140.0 {
        let w = 230.0 + rnd(80, i) * 90.0;
        let h = if era == "roman" { 470.0 } else { 400.0 } + rnd(81, i) * 170.0;
        let c = e.walls[(rnd(82, i) * 4.0) as usize % 4];
        g.shape(&rect(x, -h, w, h), c);
        g.fill(&rect(x + w - 26.0, -h, 24.0, h), dark(c, 0.14));
        match era {
            "modern" => g.shape(&rect(x - 6.0, -h - 14.0, w + 12.0, 20.0), e.roof),
            "roman" | "hanoi" => {
                g.shape(&poly(&[(x - 18.0, -h), (x + w * 0.12, -h - 48.0), (x + w * 0.88, -h - 48.0), (x + w + 18.0, -h)]), e.roof);
            }
            _ => {
                g.shape(&poly(&[(x - 12.0, -h), (x + w / 2.0, -h - 88.0), (x + w + 12.0, -h)]), e.roof);
                g.shape(&rect(x + w * 0.72, -h - 108.0, 34.0, 74.0), dark(c, 0.2));
                if era == "medieval" {
                    // beams: the frame of the house shows
                    let beam = 0x6b4630;
                    for k in 0..4 {
                        let y = -h + k as f32 * (h - 130.0) / 3.0;
                        g.seg((x + 4.0, y), (x + w - 4.0, y), beam, 15.0);
                    }
                    for u in [0.03, 0.5, 0.97] {
                        g.seg((x + w * u, -h), (x + w * u, -130.0), beam, 14.0);
                    }
                    let (y0, y1) = (-h + 2.0 * (h - 130.0) / 3.0, -130.0);
                    g.seg((x + 8.0, y1), (x + w * 0.24, y0), beam, 11.0);
                    g.seg((x + w - 8.0, y1), (x + w * 0.76, y0), beam, 11.0);
                }
                if era.is_empty() || era == "victorian" {
                    for k in 0..3 {
                        let q = (s.t * 0.25 + k as f32 / 3.0 + rnd(83, i)) % 1.0;
                        g.filla(&oval(x + w * 0.72 + 17.0 + q * 60.0, -h - 120.0 - q * 130.0, 16.0 + q * 34.0, 14.0 + q * 26.0), 0x6d6a72, 0.35 * (1.0 - q));
                    }
                }
            }
        }
        let cols = 2;
        for a in 0..cols {
            for b in 0..((h - 190.0) / 128.0) as i32 {
                let wx = x + w * (0.27 + 0.46 * a as f32) - 29.0;
                let wy = -h + 46.0 + b as f32 * 128.0;
                let lit = !s.has("sleeping") && (era != "roman") && rnd(84, i * 31 + (a * 7 + b) as u32) > 0.35;
                g.shape(&rect(wx, wy, 58.0, 76.0), if era == "hanoi" { 0x4b7a63 } else if lit { e.win } else { 0x4d4a5e });
                if era == "hanoi" {
                    for q in 1..5 {
                        g.seg((wx + 6.0, wy + q as f32 * 15.0), (wx + 52.0, wy + q as f32 * 15.0), 0x33584a, 3.0);
                    }
                } else if era != "roman" {
                    g.seg((wx + 29.0, wy), (wx + 29.0, wy + 76.0), INK, 4.0);
                    g.seg((wx, wy + 36.0), (wx + 58.0, wy + 36.0), INK, 4.0);
                }
                g.shape(&rect(wx - 6.0, wy + 74.0, 70.0, 11.0), light(c, 0.25));
            }
        }
        if era == "roman" {
            g.shape(&svg("M0 0 L0 -96 C0 -150 76 -150 76 -96 L76 0 Z").with_offset((x + w * 0.5 - 38.0, 0.0)), 0x5c3c35);
        } else {
            g.shape(&rect(x + w * 0.5 - 34.0, -122.0, 68.0, 122.0), [0x2f5d57, 0x7a2f35, 0x394a6d, 0x6b4a2f][(rnd(85, i) * 4.0) as usize % 4]);
            g.fill(&oval(x + w * 0.5 + 20.0, -58.0, 5.0, 5.0), 0xf0bd42);
        }
        x += w + 4.0;
        i += 1;
    }
    g.shape(&rect(v.left - 20.0, -8.0, v.width() + 40.0, 44.0), e.pave);
    g.fill(&rect(v.left, 36.0, v.width(), v.bottom), e.road);
    if era == "modern" {
        let mut x = (v.left / 200.0).floor() * 200.0;
        while x < v.right {
            g.fill(&rect(x, 116.0, 110.0, 12.0), CREAM);
            x += 200.0;
        }
    } else {
        // cobbles
        let mut y = 48.0;
        let mut r = 0u32;
        while y < v.bottom {
            let k = 0.8 + r as f32 * 0.12;
            let mut x = v.left - 40.0 + (r % 2) as f32 * 36.0 * k;
            let mut j = 0;
            while x < v.right {
                g.fill(&rrect(x, y, 58.0 * k, 21.0 * k, 9.0), mix(e.road, if rnd(90 + r, j) > 0.5 { 0xffffff } else { 0x2a1540 }, 0.10));
                x += 72.0 * k;
                j += 1;
            }
            y += 31.0 * k;
            r += 1;
        }
    }
    if matches!(era, "" | "victorian" | "1900") {
        let xs: &[f32] = if s.tall { &[-430.0, 440.0] } else { &[-850.0, 860.0] };
        for x in xs {
            let x = x + s.cam * 0.1;
            g.limb(&poly(&[(x, 20.0), (x, -330.0)]), 0x3a3540, 11.0);
            if s.has("night") || s.has("dawn") || s.has("fog") {
                g.glow(x, -366.0, 210.0, 0xffd36b, 0.75);
            }
            g.shape(&poly(&[(x - 24.0, -396.0), (x + 24.0, -396.0), (x + 17.0, -332.0), (x - 17.0, -332.0)]), 0xffe49a);
            g.shape(&poly(&[(x - 32.0, -394.0), (x, -424.0), (x + 32.0, -394.0)]), 0x3a3540);
        }
    }
}

fn stadium(g: &Pen, s: &Set) {
    let v = s.v;
    sky(g, s, 0x7fc4e0, 0xf8ebc8);
    let c = [RED, 0xf5e4c3, 0x3d7ea6, 0x5b4a5e, 0xe9b44c, 0x8a5a3b, 0x6da34d];
    for r in 0..7 {
        let y = -330.0 + r as f32 * 40.0;
        g.fill(&rect(v.left, y, v.width(), 46.0), if r % 2 == 0 { 0xb98a5e } else { 0xa97b52 });
        let mut x = v.left - 20.0 + (r % 2) as f32 * 22.0 + s.cam * (0.5 - r as f32 * 0.05);
        let mut i = 0;
        while x < v.right + 30.0 {
            let id = i + r * 200;
            let hop = if s.has("cheer") { ((s.t * 7.0 + rnd(100, id) * 6.0).sin()).max(0.0) * 13.0 } else { (s.t * 1.5 + rnd(100, id) * 6.0).sin() * 2.0 };
            let col = c[(rnd(101, id) * 7.0) as usize % 7];
            g.fill(&rrect(x - 16.0, y - 8.0 - hop, 32.0, 40.0, 12.0), col);
            g.fill(&oval(x, y - 20.0 - hop, 13.0, 14.0), crate::person::SKINS[(rnd(102, id) * 5.0) as usize % 5]);
            if rnd(103, id) > 0.55 {
                g.fill(&rect(x - 19.0, y - 32.0 - hop, 38.0, 6.0), INK);
                g.fill(&rrect(x - 11.0, y - 44.0 - hop, 22.0, 15.0, 6.0), INK);
            }
            x += 44.0;
            i += 1;
        }
    }
    for i in 0..9 {
        let x = v.left + i as f32 * v.width() / 8.0 + s.cam * 0.5;
        g.seg((x, -372.0), (x, -470.0), 0x6b4a2f, 6.0);
        let w = (s.t * 5.0 + i as f32).sin() * 7.0;
        g.shape(&curve(&[(x, -468.0), (x + 34.0, -460.0 + w), (x + 66.0, -468.0 - w), (x + 66.0, -432.0 - w), (x + 34.0, -424.0 + w), (x, -432.0)], true), c[i % 5]);
    }
    g.shape(&rect(v.left - 20.0, -62.0, v.width() + 40.0, 48.0), CREAM);
    if s.has("grass") {
        // a soccer field, mown in stripes that run away from us
        g.fill(&rect(v.left, -14.0, v.width(), v.bottom + 14.0), 0x4faa50);
        for i in -8..8 {
            let x = i as f32 * 150.0;
            g.fill(&poly(&[(x, -14.0), (x + 75.0, -14.0), (x * 2.4 + 180.0, v.bottom), (x * 2.4, v.bottom)]), 0x46994a);
        }
        g.seg((v.left, 30.0), (v.right, 30.0), CREAM, 9.0);
        return;
    }
    g.fill(&rect(v.left, -14.0, v.width(), v.bottom + 14.0), 0xc8794a);
    for y in [24.0, 92.0, 180.0, 290.0, 420.0] {
        g.seg((v.left, y), (v.right, y), 0xf3dcc0, 6.0);
    }
}

fn road(g: &Pen, s: &Set) {
    let v = s.v;
    sky(g, s, 0x8cc7da, 0xfbe6bd);
    hills(g, s, -110.0, 130.0, 14, 0xa9b86a, 0.75);
    hills(g, s, -56.0, 70.0, 15, 0x8ea556, 0.5);
    let scroll = s.f("scroll", 0.0) * s.t;
    let w = v.width() + 700.0;
    for i in 0..6 {
        let x = v.left - 300.0 + (rnd(110, i) * w - scroll * 0.5).rem_euclid(w);
        let k = 0.8 + rnd(111, i) * 0.5;
        g.limb(&poly(&[(x, -20.0), (x, -120.0 * k)]), 0x7b553c, 17.0);
        g.shape(&oval(x, -178.0 * k, 72.0 * k, 78.0 * k), 0x6b9150);
        g.fill(&oval(x + 20.0, -196.0 * k, 26.0 * k, 26.0 * k), 0x7fa55f);
    }
    g.fill(&rect(v.left, -26.0, v.width(), 60.0), 0x9cae5e);
    g.shape(&rect(v.left - 20.0, 0.0, v.width() + 40.0, v.bottom + 30.0), 0xd9b27c);
    for i in 0..26 {
        let x = v.left + (rnd(112, i) * w - scroll).rem_euclid(w) - 200.0;
        let y = 20.0 + rnd(113, i) * (v.bottom - 20.0);
        g.fill(&oval(x, y, 10.0 + rnd(114, i) * 34.0, 5.0), if i % 2 == 0 { 0xc79c66 } else { 0xe8c894 });
    }
    if s.has("dust") {
        for i in 0..16 {
            let k = (rnd(115, i) + s.t * 0.22) % 1.0;
            let x = v.left + (rnd(116, i) * w - scroll * 0.8 + k * 160.0).rem_euclid(w) - 300.0;
            g.filla(&oval(x, 20.0 - k * 190.0, 90.0 + k * 150.0, 60.0 + k * 90.0), 0xe9d2a5, 0.42 * (1.0 - k));
        }
    }
}

/// A Roman bath: arches, columns, and warm water in front of the people.
fn thermae(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0xf0d2a2, 0xd9a470);
    let step = 430.0;
    let top = if s.tall { -900.0 } else { -640.0 };
    let shift = s.cam * 0.12;
    for i in -3..=3 {
        let x = i as f32 * step + shift;
        let arch = |w: f32, up: f32| svg(&format!("M{} -40 L{} {} A{w} {w} 0 0 1 {} {} L{} -40 Z", x - w, x - w, top + 190.0 - up, x + w, top + 190.0 - up, x + w));
        g.shape(&arch(150.0, 0.0), 0xc98a58);
        let sky = arch(124.0, 0.0);
        g.shape(&sky, if s.has("night") { 0x2d3b6b } else { 0x9ad4ea });
        g.inside(&sky, |g| {
            g.fill(&oval(x - 40.0, -40.0, 210.0, 170.0), 0x8fb36a);
            g.fill(&oval(x + 120.0, -40.0, 170.0, 120.0), 0x7aa25a);
            cloud(g, x - 120.0 + (s.t * 9.0 + i as f32 * 90.0).rem_euclid(330.0), top + 250.0, 0.5, CREAM);
        });
        // a column between two arches
        let c = x + step / 2.0;
        g.shape(&rect(c - 34.0, top + 170.0, 68.0, -top - 190.0), 0xf6ead2);
        for k in [-14.0, 6.0] {
            g.linea(&crate::motion::open(&[(c + k, top + 186.0), (c + k, -34.0)]), 0xcbb48e, 5.0, 0.8);
        }
        g.shape(&rrect(c - 52.0, top + 138.0, 104.0, 38.0, 12.0), 0xf6ead2);
        g.shape(&rrect(c - 50.0, -36.0, 100.0, 36.0, 8.0), 0xf6ead2);
    }
    // a painted band with waves
    g.shape(&rect(v.left - 20.0, top + 10.0, v.width() + 40.0, 92.0), 0xb5473a);
    let mut x = (v.left / 90.0).floor() * 90.0;
    while x < v.right {
        g.line(&curve(&[(x, top + 74.0), (x + 26.0, top + 40.0), (x + 56.0, top + 46.0), (x + 50.0, top + 66.0), (x + 90.0, top + 74.0)], false), 0xf6ead2, 7.0);
        x += 90.0;
    }
    g.shape(&rect(v.left - 20.0, 0.0, v.width() + 40.0, 74.0), 0xe9d8b8);
    let mut x = (v.left / 150.0).floor() * 150.0;
    while x < v.right {
        g.seg((x, 4.0), (x - 16.0, 70.0), 0xc9b48c, 4.0);
        x += 150.0;
    }
    g.shape(&rect(v.left - 20.0, 74.0, v.width() + 40.0, v.bottom), 0x46aebc);
    for i in 0..22 {
        let y = 100.0 + (i % 11) as f32 * 58.0;
        let x = v.left + (rnd(181, i) * v.width() + s.t * (12.0 + 10.0 * rnd(182, i))).rem_euclid(v.width());
        let w = 60.0 + rnd(183, i) * 80.0;
        g.linea(&curve(&[(x, y), (x + w * 0.3, y - 9.0), (x + w * 0.6, y + 4.0), (x + w, y - 5.0)], false), 0xd8f3ef, 6.0, 0.7);
    }
    for i in 0..5 {
        let k = (rnd(184, i) + s.t * 0.09) % 1.0;
        g.filla(&oval(v.left + rnd(185, i) * v.width(), 90.0 - k * 420.0, 70.0 + k * 90.0, 40.0 + k * 46.0), 0xffffff, 0.22 * (1.0 - k));
    }
}

fn room(g: &Pen, s: &Set) {
    let v = s.v;
    let kind = s.s("style");
    if kind == "thermae" {
        return thermae(g, s);
    }
    let (wall, wall2, floor) = match kind {
        "lab" => (0xbfd8d2, 0xb1cdc7, 0x8a9ba3),
        "office" => (0xc9b88f, 0xbfae84, 0x7a5a42),
        "palace" => (0x9c2f3f, 0x8d2838, 0x7a4b35),
        "attic" => (0xd9b98c, 0xcfae80, 0x9a6b45),
        "bedroom" => (0x7f9bb3, 0x7490a9, 0x8f6547),
        "kitchen" => (0xf0d9a8, 0xe8ce97, 0xb86f50),
        "shop" => (0x5f8f80, 0x568576, 0x84593c),
        "living" => (0xe7a977, 0xdf9f6c, 0x7a5140),
        "bath" => (0xa9d3d6, 0x9cc8cc, 0xd9dcd6),
        "cafe" => (0x9a4b3f, 0x8e4238, 0x5d3b2e),
        "hotel" => (0x2f5a52, 0x2a5049, 0x8a5a3a),
        "class" => (0xdfd3a6, 0xd6c898, 0xa87a4f),
        _ => (0xe6cfa3, 0xdec596, 0x9a6b45),
    };
    let (wall, wall2, floor) = (s.c("wall", wall), s.c("wall2", if s.has("wall") { dark(s.c("wall", wall), 0.06) } else { wall2 }), s.c("floor", floor));
    g.fill(&rect_of(v), wall);
    if matches!(kind, "attic") {
        bricks(g, Rect::from_ltrb(v.left, v.top, v.right, 0.0), wall, wall2, 110.0);
        for m in [-1.0f32, 1.0] {
            g.shape(&poly(&[(m * v.right, v.top), (m * v.right * 0.2, v.top), (m * v.right, v.top * 0.42)]), 0x7b5338);
        }
    } else if kind == "bath" || kind == "lab" {
        grid(g, Rect::from_ltrb(v.left, v.top, v.right, 0.0), 84.0, dark(wall, 0.10), 3.0);
    } else {
        let step = 120.0;
        let mut x = (v.left / step).floor() * step;
        while x < v.right {
            g.fill(&rect(x, v.top, step / 2.0, -v.top), wall2);
            if kind == "palace" {
                let mut y = (v.top / 150.0).floor() * 150.0;
                while y < -120.0 {
                    g.fill(&curve(&[(x + 30.0, y), (x + 46.0, y + 24.0), (x + 30.0, y + 50.0), (x + 14.0, y + 24.0)], true), 0xc98f3f);
                    y += 150.0;
                }
            }
            x += step;
        }
        g.shape(&rect(v.left - 20.0, -150.0, v.width() + 40.0, 150.0), dark(wall, 0.18));
        let mut x = (v.left / 170.0).floor() * 170.0 + 15.0;
        while x < v.right {
            g.line(&rect(x, -126.0, 140.0, 96.0), dark(wall, 0.34), 4.0);
            x += 170.0;
        }
    }
    // floor boards
    g.shape(&rect(v.left - 20.0, 0.0, v.width() + 40.0, v.bottom + 30.0), floor);
    for i in -14..=14 {
        g.seg((i as f32 * 110.0, 4.0), (i as f32 * 185.0, v.bottom), dark(floor, 0.18), 4.0);
    }
    g.fill(&rect(v.left, 0.0, v.width(), 14.0), dark(floor, 0.25));
    // window
    if !s.has("nowindow") && kind != "class" {
        let (x, y) = if s.tall { (-300.0 + s.cam * 0.2, -800.0) } else { (-690.0 + s.cam * 0.2, -590.0) };
        let night = s.has("night");
        g.shape(&rect(x - 14.0, y - 14.0, 248.0, 298.0), 0x7a5238);
        let gl = rect(x, y, 220.0, 270.0);
        g.shape(&gl, if night { 0x2d3b6b } else { 0xa9dcea });
        g.inside(&gl, |g| {
            if night {
                g.fill(&oval(x + 160.0, y + 62.0, 34.0, 34.0), 0xfff3d1);
            } else {
                cloud(g, x + 70.0 + (s.t * 6.0) % 160.0, y + 90.0, 0.6, CREAM);
            }
        });
        g.seg((x + 110.0, y), (x + 110.0, y + 270.0), 0x7a5238, 12.0);
        g.seg((x, y + 130.0), (x + 220.0, y + 130.0), 0x7a5238, 12.0);
        let cur = s.c("curtain", if kind == "palace" { 0xc98f3f } else { 0xd9574a });
        if !matches!(kind, "lab" | "attic" | "bath") {
            for m in [0.0, 1.0] {
                let cx = x - 34.0 + m * 232.0;
                g.shape(&curve(&[(cx - 6.0, y - 40.0), (cx + 62.0, y - 40.0), (cx + 44.0, y + 130.0), (cx + 64.0, y + 320.0), (cx - 10.0, y + 320.0)], true), cur);
            }
            g.limb(&poly(&[(x - 60.0, y - 42.0), (x + 280.0, y - 42.0)]), 0xc98f3f, 9.0);
        }
    }
    let rx = if s.tall { 330.0 } else { 690.0 } + s.cam * 0.2;
    match kind {
        "lab" => {
            shelf(g, rx, if s.tall { -780.0 } else { -520.0 }, 300.0, 121, &[TEAL, RED, YELLOW, 0x7d5ba6]);
            shelf(g, rx, if s.tall { -600.0 } else { -340.0 }, 300.0, 122, &[BLUE, 0x6da34d, RED, YELLOW]);
        }
        "shop" => {
            for (i, y) in [-420.0, -600.0, -780.0].iter().enumerate() {
                shelf(g, rx, *y, 340.0, 130 + i as u32, &[RED, CREAM, 0xe9b44c, BLUE]);
            }
        }
        "office" => {
            let y = if s.tall { -800.0 } else { -570.0 };
            g.shape(&rect(rx - 140.0, y, 280.0, 190.0), 0x7a5238);
            g.shape(&rect(rx - 124.0, y + 16.0, 248.0, 158.0), 0x8fb7b0);
            g.fill(&curve(&[(rx - 90.0, y + 120.0), (rx - 30.0, y + 50.0), (rx + 20.0, y + 90.0), (rx + 90.0, y + 40.0), (rx + 80.0, y + 140.0)], true), 0xd9c07a);
        }
        "palace" => {
            let y = if s.tall { -820.0 } else { -600.0 };
            g.shape(&rect(rx - 105.0, y, 210.0, 270.0), 0xe0a93c);
            g.shape(&rect(rx - 82.0, y + 24.0, 164.0, 222.0), 0x4c3a4a);
            g.at(rx, y + 262.0, 0.0, 0.42, 0.42, |g| {
                g.shape(&oval(0.0, -190.0, 100.0, 120.0), 0xe9b58a);
                g.shape(&curve(&[(-170.0, 0.0), (-120.0, -90.0), (120.0, -90.0), (170.0, 0.0)], true), 0x7a2f35);
                g.at(0.0, -270.0, 0.0, 1.0, 1.0, |g| crate::person::hat(g, "crown", 0, 0.0));
                for m in [-1.0, 1.0] {
                    g.fill(&oval(m * 34.0, -200.0, 12.0, 12.0), INK);
                }
            });
        }
        "cafe" => {
            // the menu, and lamps on long cords
            let y = if s.tall { -790.0 } else { -560.0 };
            g.shape(&rect(rx - 112.0, y, 224.0, 260.0), 0x7a5238);
            g.shape(&rect(rx - 96.0, y + 16.0, 192.0, 228.0), 0x2c3a35);
            g.seg((rx - 52.0, y + 52.0), (rx + 52.0, y + 52.0), 0xf2c14e, 9.0);
            for i in 0..5 {
                let ly = y + 88.0 + i as f32 * 30.0;
                g.seg((rx - 74.0, ly), (rx + 10.0 + rnd(171, i) * 26.0, ly), CREAM, 5.0);
                g.seg((rx + 52.0, ly), (rx + 74.0, ly), 0xf2c14e, 5.0);
            }
            for (i, x) in (if s.tall { vec![-60.0, 110.0] } else { vec![-300.0, 0.0, 300.0] }).into_iter().enumerate() {
                let end = if s.tall { -880.0 } else { -610.0 } + (i % 2) as f32 * 46.0;
                let x = x + s.cam * 0.14;
                g.glow(x, end + 70.0, 230.0, 0xffdf9a, 0.5);
                g.seg((x, v.top), (x, end), INK, 5.0);
                g.fill(&oval(x, end + 58.0, 24.0, 24.0), 0xfff3c4);
                g.shape(&poly(&[(x - 24.0, end), (x + 24.0, end), (x + 66.0, end + 54.0), (x - 66.0, end + 54.0)]), 0x2f7f75);
            }
        }
        "class" => {
            let (w, y, h) = if s.tall { (800.0, -850.0, 440.0) } else { (1240.0, -640.0, 370.0) };
            let x = s.cam * 0.12;
            g.shape(&rrect(x - w / 2.0 - 18.0, y - 18.0, w + 36.0, h + 36.0, 10.0), 0x8a5a3b);
            g.shape(&rect(x - w / 2.0, y, w, h), 0x2f5d4b);
            let chalk = |g: &Pen, p: &[(f32, f32)], c: u32| g.linea(&crate::motion::open(&p.iter().map(|q| (x + q.0, y + q.1)).collect::<Vec<_>>()), c, 7.0, 0.85);
            // a triangle, a curve with its slope, and a sum nobody finished
            chalk(g, &[(-w * 0.44, h * 0.8), (-w * 0.44, h * 0.34), (-w * 0.2, h * 0.8), (-w * 0.44, h * 0.8)], CREAM);
            chalk(g, &[(-w * 0.1, h * 0.2), (-w * 0.1, h * 0.84), (w * 0.2, h * 0.84)], CREAM);
            chalk(g, &(0..=16).map(|i| { let u = i as f32 / 16.0; (-w * 0.1 + u * w * 0.27, h * 0.84 - u * u * h * 0.6) }).collect::<Vec<_>>(), 0xf2c14e);
            for i in 0..4u32 {
                let ly = h * (0.26 + 0.17 * i as f32);
                chalk(g, &[(w * 0.27, ly), (w * (0.36 + 0.09 * rnd(172, i)), ly)], CREAM);
            }
            g.shape(&rect(x - w / 2.0, y + h + 16.0, w, 16.0), 0x8a5a3b);
            for (i, c) in [CREAM, 0xf2c14e, 0xe58a7b].iter().enumerate() {
                g.shape(&rrect(x - 60.0 + i as f32 * 48.0, y + h + 6.0, 34.0, 11.0, 5.0), *c);
            }
        }
        "bedroom" | "attic" | "living" => {
            let y = if s.tall { -740.0 } else { -520.0 };
            g.shape(&rect(rx - 70.0, y, 140.0, 170.0), 0x7a5238);
            g.shape(&rect(rx - 54.0, y + 16.0, 108.0, 138.0), 0xe9d9b0);
            g.fill(&oval(rx, y + 74.0, 28.0, 34.0), 0x8a5a3b);
        }
        _ => {}
    }
    if s.has("furnished") {
        crate::furniture::draw(g, kind, s.cam * 0.1, s.s("furnished") == "old", s.t);
    }
}

fn shelf(g: &Pen, x: f32, y: f32, w: f32, seed: u32, cols: &[u32]) {
    let n = (w / 52.0) as u32;
    for i in 0..n {
        let bx = x - w / 2.0 + 28.0 + i as f32 * 52.0;
        let h = 58.0 + rnd(seed, i) * 46.0;
        let c = cols[(rnd(seed + 1, i) * cols.len() as f32) as usize % cols.len()];
        g.shape(&rrect(bx - 17.0, y - h, 34.0, h, 8.0), c);
        g.shape(&rect(bx - 8.0, y - h - 18.0, 16.0, 20.0), 0x9a7a55);
        g.fill(&rect(bx - 13.0, y - h * 0.6, 26.0, 22.0), CREAM);
    }
    g.shape(&rect(x - w / 2.0 - 10.0, y, w + 20.0, 18.0), 0x7a5238);
}

fn sea(g: &Pen, s: &Set, deck: bool) {
    let v = s.v;
    if s.has("storm") {
        storm_sky(g, s);
        if !deck {
            for r in 0..6 {
                waves(g, s, -230.0 + r as f32 * 78.0, 30.0, if r % 2 == 0 { 130.0 } else { -160.0 }, mix(0x3d6474, 0x234250, r as f32 / 5.0), 1.0);
            }
            return;
        }
    } else {
        sky(g, s, 0x6fbfd8, 0xfbeac6);
        for i in 0..4 {
            let w = v.width() + 500.0;
            cloud(g, v.left - 250.0 + (rnd(141, i) * w + s.t * 14.0) % w, v.top + 200.0 + rnd(142, i) * 330.0, 0.7 + rnd(143, i) * 0.6, CREAM);
        }
    }
    let base = if deck { -190.0 } else { -60.0 };
    for r in 0..if deck { 3 } else { 7 } {
        let y = base + r as f32 * if deck { 52.0 } else { 74.0 };
        let c = mix(0x2f8f9e, 0x1f5f7a, r as f32 / 6.0);
        let off = (s.t * (18.0 + r as f32 * 8.0) * if r % 2 == 0 { 1.0 } else { -1.0 }) % 120.0;
        let mut pts = vec![(v.left - 200.0, v.bottom + 40.0)];
        let mut x = v.left - 200.0;
        while x < v.right + 200.0 {
            let k = ((x + off) / 120.0 * std::f32::consts::TAU).sin();
            pts.push((x, y + k * 11.0 + (s.t * 1.3 + r as f32).sin() * 5.0));
            x += 20.0;
        }
        pts.push((v.right + 200.0, v.bottom + 40.0));
        let p = poly(&pts);
        g.fill(&p, c);
        g.linea(&p, 0xd8f3ef, 5.0, 0.5);
    }
    if deck {
        // rail
        g.limb(&poly(&[(v.left - 20.0, -148.0), (v.right + 20.0, -148.0)]), 0x9a6b45, 20.0);
        let mut x = (v.left / 120.0).floor() * 120.0 + 30.0;
        while x < v.right {
            g.shape(&rrect(x - 12.0, -140.0, 24.0, 142.0, 9.0), 0xb07b4f);
            x += 120.0;
        }
        g.shape(&rect(v.left - 20.0, 0.0, v.width() + 40.0, v.bottom + 40.0), 0xb98556);
        for i in 0..14 {
            let y = 12.0 + (i as f32).powf(1.55) * 11.0;
            g.seg((v.left, y), (v.right, y), 0x8f6340, 4.0);
        }
        let mx = if s.tall { 420.0 } else { 800.0 } + s.cam * 0.2;
        g.shape(&rect(mx - 26.0, v.top - 20.0, 52.0, -v.top + 30.0), 0x8a5a3b);
        for i in 0..7 {
            g.seg((mx - 26.0, -120.0 - i as f32 * 150.0), (mx + 26.0, -128.0 - i as f32 * 150.0), 0xd9c08a, 13.0);
        }
        let b = (s.t * 0.9).sin() * 16.0;
        g.shape(&curve(&[(mx - 60.0, v.top + 60.0), (mx - 330.0, v.top + 90.0), (mx - 350.0 - b, v.top + 330.0), (mx - 50.0, v.top + 400.0)], true), CREAM);
    }
}

fn storm_sky(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x3c4a63, 0x8b9bab);
    for i in 0..9 {
        let w = v.width() + 700.0;
        cloud(g, v.left - 350.0 + (rnd(220, i) * w + s.t * 46.0) % w, v.top + 60.0 + rnd(221, i) * 360.0, 1.1 + rnd(222, i) * 0.9, [0x5b6880, 0x6d7a90][i as usize % 2]);
    }
}

/// One row of waves, filled down to the edge of the picture.
fn waves(g: &Pen, s: &Set, y: f32, high: f32, speed: f32, c: u32, a: f32) {
    let v = s.v;
    let off = (s.t * speed).rem_euclid(150.0);
    let mut pts = vec![(v.left - 200.0, v.bottom + 40.0)];
    let mut x = v.left - 200.0;
    while x < v.right + 200.0 {
        pts.push((x, y + ((x + off) / 150.0 * std::f32::consts::TAU).sin() * high));
        x += 18.0;
    }
    pts.push((v.right + 200.0, v.bottom + 40.0));
    let p = poly(&pts);
    g.filla(&p, c, a);
    g.linea(&p, 0xd8f3ef, 5.0, 0.55);
}

/// Where the tower stands and where it ends.
pub(crate) fn tower_at(s: &Set) -> (f32, f32) {
    (if s.tall { 235.0 } else { 560.0 } + s.cam * 0.3, if s.tall { -900.0 } else { -760.0 })
}

/// The lamp is on when it is hard to see.
pub(crate) fn lamp_on(s: &Set) -> bool {
    ["storm", "night", "dusk", "fog", "snow"].iter().any(|k| s.has(k))
}

/// The beam turns: long to the side, short towards us.
fn beacon(g: &Pen, s: &Set) {
    if !lamp_on(s) {
        return;
    }
    let (x, top) = tower_at(s);
    let y = top - 62.0;
    let far = (s.t * 0.9).cos() * 1500.0;
    for far in [far, -far] {
        g.filla(&poly(&[(x, y - 16.0), (x + far, y - 150.0), (x + far, y + 150.0), (x, y + 16.0)]), 0xfff0a8, 0.26);
    }
    g.fill(&rect(x - 38.0, top - 98.0, 76.0, 76.0), 0xffe58a);
    g.glow(x, y, 240.0, 0xfff0a8, 0.7);
}

/// A lighthouse on a rock; the people stand on the rock in front. "storm": dark sky and high waves.
fn shore(g: &Pen, s: &Set) {
    let v = s.v;
    let storm = s.has("storm");
    let dim = lamp_on(s);
    if storm {
        storm_sky(g, s);
    } else {
        // the sun is on the other side of the tower
        let mut args = s.args.clone();
        args.entry("sunx".into()).or_insert_with(|| if s.tall { "-270" } else { "-560" }.into());
        sky(g, &Set { args: &args, ..*s }, 0x6fbfd8, 0xfbeac6);
        for i in 0..3 {
            let w = v.width() + 500.0;
            cloud(g, v.left - 250.0 + (rnd(141, i) * w + s.t * 14.0) % w, v.top + 220.0 + rnd(142, i) * 300.0, 0.7 + rnd(143, i) * 0.6, CREAM);
        }
    }
    let high = if storm { 30.0 } else { 9.0 };
    for r in 0..4 {
        let c = mix(if storm { 0x3d6474 } else { 0x2f8f9e }, if storm { 0x234250 } else { 0x1f5f7a }, r as f32 / 3.0);
        waves(g, s, -250.0 + r as f32 * 62.0, high, if r % 2 == 0 { 60.0 } else { -75.0 } * if storm { 2.2 } else { 1.0 }, c, 1.0);
    }
    // the tower on its own rock
    let (x, top) = tower_at(s);
    let foot = -190.0;
    g.shape(&poly(&[(x - 250.0, -60.0), (x - 190.0, -150.0), (x - 95.0, -205.0), (x + 60.0, -212.0), (x + 170.0, -160.0), (x + 270.0, -60.0)]), 0x6f6a72);
    let side = |y: f32| lerp(62.0, 96.0, (y - top) / (foot - top));
    let tower = poly(&[(x - side(top), top), (x + side(top), top), (x + side(foot), foot), (x - side(foot), foot)]);
    g.shape(&tower, CREAM);
    g.inside(&tower, |g| {
        for i in [0.0f32, 2.0, 4.0] {
            let h = (foot - top) / 5.0;
            g.fill(&rect(x - 120.0, top + i * h, 240.0, h), 0xd9483b);
        }
        g.filla(&rect(x + 26.0, top, 120.0, foot - top), 0x2a1540, 0.14);
    });
    g.outline(&tower, INK);
    for k in [0.3f32, 0.62] {
        g.shape(&rrect(x - 17.0, lerp(top, foot, k), 34.0, 48.0, 15.0), if dim { 0xffd36b } else { 0x4d6f86 });
    }
    g.shape(&rrect(x - 24.0, foot - 78.0, 48.0, 78.0, 20.0), 0x6b4a3a);
    g.shape(&rrect(x - 88.0, top - 18.0, 176.0, 24.0, 8.0), 0x4a4450);
    g.shape(&rect(x - 44.0, top - 104.0, 88.0, 88.0), if dim { 0xffe58a } else { 0xbfe3ea });
    g.seg((x, top - 104.0), (x, top - 18.0), INK, 6.0);
    g.shape(&poly(&[(x - 60.0, top - 102.0), (x, top - 168.0), (x + 60.0, top - 102.0)]), 0xd9483b);
    // water breaks on the rock in front
    waves(g, s, -58.0, high * 0.7, 70.0, if storm { 0x2f5463 } else { 0x2a8294 }, 1.0);
    let mut rock = vec![(v.left - 40.0, v.bottom + 40.0), (v.left - 40.0, -10.0)];
    for i in 0..=11 {
        rock.push((v.left + v.width() * i as f32 / 11.0, -16.0 - rnd(223, i) * 22.0));
    }
    rock.push((v.right + 40.0, v.bottom + 40.0));
    g.shape(&poly(&rock), 0x7d7780);
    for i in 0..16 {
        let (cx, cy) = (v.left + rnd(224, i) * v.width(), 50.0 + rnd(225, i) * (v.bottom - 70.0));
        g.fill(&poly(&[(cx - 60.0, cy), (cx - 20.0, cy - 17.0), (cx + 46.0, cy - 9.0), (cx + 70.0, cy + 9.0)]), 0x6a646e);
    }
    for i in 0..7 {
        let k = (s.t * 0.55 + rnd(226, i)).fract();
        let up = (k * std::f32::consts::PI).sin();
        let cx = v.left + v.width() * (i as f32 + 0.5) / 7.0;
        for j in 0..3 {
            g.filla(&oval(cx + (j as f32 - 1.0) * 26.0, -30.0 - up * high * (2.4 + j as f32), 15.0, 13.0), 0xffffff, 0.75 * up);
        }
    }
}

/// Reeds with brown heads that swing in the wind.
fn reeds(g: &Pen, s: &Set, seed: u32, xs: impl Iterator<Item = f32>, y: f32, size: f32) {
    for (i, x) in xs.enumerate() {
        let i = i as u32;
        let high = size * (0.7 + 0.5 * rnd(seed, i));
        let bend = (s.t * 0.9 + i as f32 * 0.8).sin() * 12.0 + (rnd(seed + 1, i) - 0.5) * 40.0;
        let tip = (x + bend, y - high);
        g.line(&curve(&[(x, y + 14.0), (x + bend * 0.3, y - high * 0.5), tip], false), INK, 15.0);
        g.line(&curve(&[(x, y + 14.0), (x + bend * 0.3, y - high * 0.5), tip], false), [0x5f8f4a, 0x78a457][i as usize % 2], 8.0);
        if i % 3 != 1 {
            g.shape(&rrect(tip.0 - 11.0, tip.1 - 34.0, 22.0, 66.0, 11.0), 0x7a4d30);
        }
    }
}

/// A swamp: whoever stands here stands in the water.
fn marsh(g: &Pen, s: &Set) {
    let v = s.v;
    sky(g, s, 0x9dc4c0, 0xf0ecc9);
    hills(g, s, -210.0, 70.0, 230, 0x8fae9a, 0.5);
    hills(g, s, -160.0, 46.0, 231, 0x6b9070, 0.35);
    g.fill(&rect(v.left, -150.0, v.width(), v.bottom + 160.0), 0x5f9c94);
    for i in 0..26 {
        let y = -138.0 + (i as f32 / 26.0).powf(1.7) * (v.bottom + 130.0);
        let w = 70.0 + 130.0 * rnd(232, i);
        let x = v.left + (rnd(233, i) * v.width() + s.t * 9.0).rem_euclid(v.width());
        g.linea(&curve(&[(x - w, y), (x, y - 5.0), (x + w, y)], false), 0xd3eee2, 5.0, 0.4);
    }
    let n = if s.tall { 11 } else { 22 };
    reeds(g, s, 234, (0..n).map(|i| v.left + v.width() * (i as f32 + rnd(236, i)) / n as f32 + s.cam * 0.2), -128.0, 230.0);
    for i in 0..6 {
        let (x, y) = (v.left + v.width() * rnd(237, i), 90.0 + rnd(238, i) * (v.bottom - 130.0).max(60.0));
        g.shape(&oval(x, y + (s.t + i as f32).sin() * 3.0, 58.0, 19.0), 0x5b9a55);
        if i % 3 == 0 {
            g.shape(&oval(x + 8.0, y - 14.0, 17.0, 14.0), 0xf3a6b8);
        }
    }
    // mist
    for i in 0..4 {
        let x = v.left + (rnd(239, i) * (v.width() + 800.0) + s.t * 16.0).rem_euclid(v.width() + 800.0) - 400.0;
        g.filla(&oval(x, -170.0 - 40.0 * rnd(240, i), 380.0, 26.0), 0xffffff, 0.22);
    }
}

/// What stands in front of the people.
pub fn front(g: &Pen, name: &str, s: &Set) {
    if name != "marsh" {
        return;
    }
    let v = s.v;
    let mut top = vec![];
    let mut x = v.left - 20.0;
    while x < v.right + 40.0 {
        top.push((x, -62.0 + ((x + s.t * 40.0) / 95.0).sin() * 6.0));
        x += 16.0;
    }
    let edge = curve(&top, false);
    top.push((v.right + 40.0, 26.0));
    top.push((v.left - 20.0, 26.0));
    g.filla(&poly(&top), 0x5f9c94, 0.86);
    g.linea(&edge, 0xe4f6ee, 5.0, 0.7);
    let k = if s.tall { 1.0 } else { 1.7 };
    reeds(g, s, 242, [-505.0, -455.0, 470.0, 515.0].into_iter().map(|x| x * k), 40.0, 330.0);
    if s.has("night") {
        g.tint(Rect::from_ltrb(v.left, -80.0, v.right, 26.0), 0x33407a, 0.5, BlendMode::Multiply);
    }
}

/// Under water: light from above, plants that swing, fish and bubbles.
fn reef(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x4cc3d9, 0x155a86);
    for i in 0..5 {
        let x = v.left + v.width() * (0.1 + 0.2 * i as f32) + (s.t * 0.35 + i as f32).sin() * 34.0;
        g.filla(&poly(&[(x - 26.0, v.top - 20.0), (x + 60.0, v.top - 20.0), (x - 90.0, 40.0), (x - 270.0, 40.0)]), 0xffffff, 0.08 + 0.04 * (s.t * 0.8 + i as f32 * 1.7).sin());
    }
    // hills far away, then plants, then the sand
    let far = s.cam * 0.2;
    for i in 0..7 {
        let x = v.left - 60.0 + (v.width() + 120.0) * i as f32 / 6.0 + far;
        g.fill(&oval(x, 10.0, 330.0 + 120.0 * rnd(190, i), 190.0 + 230.0 * rnd(191, i)), 0x2479a0);
    }
    let many = if s.tall { 9 } else { 15 };
    for i in 0..many {
        let x = v.left + v.width() * (i as f32 + 0.2 + 0.6 * rnd(192, i)) / many as f32 + s.cam * 0.08;
        let high = 130.0 + 240.0 * rnd(193, i);
        let swing = |k: f32| (s.t * 1.1 + i as f32 * 0.9 + k * 2.2).sin() * 30.0 * k;
        let c = [0x3f9d6b, 0x2f8a78, 0xe0705f, 0xd98a3d][i as usize % 4];
        let line: Vec<(f32, f32)> = (0..=5).map(|j| { let k = j as f32 / 5.0; (x + swing(k), 6.0 - high * k) }).collect();
        g.line(&curve(&line, false), INK, 30.0);
        g.line(&curve(&line, false), c, 19.0);
        if i % 4 > 1 {
            // coral has arms
            for (j, side) in [(2usize, -1.0f32), (3, 1.0)] {
                let (px, py) = line[j];
                let arm = curve(&[(px, py), (px + side * 34.0, py - 26.0), (px + side * 40.0, py - 74.0)], false);
                g.line(&arm, INK, 26.0);
                g.line(&arm, c, 15.0);
            }
        }
    }
    let mut lo = vec![(v.left - 30.0, v.bottom + 30.0), (v.left - 30.0, -14.0)];
    for i in 0..=12 {
        lo.push((v.left + v.width() * i as f32 / 12.0, -12.0 - rnd(194, i) * 16.0));
    }
    lo.push((v.right + 30.0, v.bottom + 30.0));
    g.shape(&poly(&lo), 0xe8cf9a);
    for i in 0..26 {
        g.fill(&oval(v.left + rnd(195, i) * v.width(), 40.0 + rnd(196, i) * (v.bottom - 60.0), 16.0 + 22.0 * rnd(197, i), 9.0), 0xcfae74);
    }
    // small fish cross behind the actors
    for i in 0..6 {
        let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
        let wide = v.width() + 300.0;
        let k = (rnd(198, i) * wide + s.t * (46.0 + 40.0 * rnd(199, i))).rem_euclid(wide);
        let x = if dir > 0.0 { v.left - 150.0 + k } else { v.right + 150.0 - k };
        let y = (if s.tall { -1050.0 } else { -700.0 }) + rnd(200, i) * 420.0 + (s.t * 1.4 + i as f32).sin() * 14.0;
        let c = [0xffc93c, 0xff7b54, 0xf7e9c8][i as usize % 3];
        let tail = (s.t * 9.0 + i as f32).sin() * 8.0;
        g.shape(&poly(&[(x - dir * 26.0, y), (x - dir * 58.0, y - 22.0 + tail), (x - dir * 58.0, y + 22.0 + tail)]), c);
        g.shape(&oval(x, y, 74.0, 42.0), c);
        g.fill(&oval(x + dir * 20.0, y - 5.0, 9.0, 9.0), INK);
    }
    for i in 0..14 {
        let k = (rnd(201, i) + s.t * (0.05 + 0.05 * rnd(202, i))) % 1.0;
        let r = 8.0 + 16.0 * rnd(203, i);
        g.linea(&oval(v.left + rnd(204, i) * v.width() + (s.t * 2.0 + i as f32).sin() * 10.0, -10.0 + k * (v.top + 10.0), r * 2.0, r * 2.0), 0xffffff, 4.0, 0.7);
    }
}

fn cave(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x3a2f4a, 0x6d5464);
    g.glow(0.0, -420.0, 760.0, 0xf2b26b, 0.35);
    for (seed, c, k) in [(150, 0x54425c, 1.0), (152, 0x3d3048, 0.7)] {
        let mut top = vec![(v.left - 30.0, v.top - 30.0)];
        let n = if s.tall { 9 } else { 15 };
        for i in 0..=n {
            let x = v.left - 20.0 + (v.width() + 40.0) * i as f32 / n as f32;
            top.push((x, v.top + if i % 2 == 0 { 60.0 } else { 150.0 + rnd(seed, i) * 260.0 } * k));
        }
        top.push((v.right + 30.0, v.top - 30.0));
        g.shape(&poly(&top), c);
    }
    let mut lo = vec![(v.left - 30.0, v.bottom + 30.0), (v.left - 30.0, -20.0)];
    for i in 0..=12 {
        lo.push((v.left + v.width() * i as f32 / 12.0, -10.0 - rnd(155, i) * 34.0));
    }
    lo.push((v.right + 30.0, v.bottom + 30.0));
    g.shape(&poly(&lo), 0x6f5a5a);
}

fn sewer(g: &Pen, s: &Set) {
    let v = s.v;
    bricks(g, v, 0x5d6b5e, 0x4f5c52, 100.0);
    let r = if s.tall { 470.0 } else { 640.0 };
    let arch = svg(&format!("M{} 0 L{} -330 C{} {} {} {} {} -330 L{} 0 Z", -r, -r, -r, -330.0 - r * 1.05, r, -330.0 - r * 1.05, r, r));
    g.shape(&arch, 0x2c332f);
    g.inside(&arch, |g| {
        g.glow(0.0, -330.0, r, 0xc9d98a, 0.25);
        for i in 1..5 {
            let k = 1.0 - i as f32 * 0.17;
            g.at(0.0, -40.0, 0.0, k, k, |g| g.linea(&arch, 0x6f7f6c, 9.0, 0.8 - i as f32 * 0.13));
        }
    });
    g.shape(&rect(v.left - 20.0, -6.0, v.width() + 40.0, 40.0), 0x76857a);
    g.fill(&rect(v.left, 34.0, v.width(), v.bottom), 0x4a5145);
    for i in 0..12 {
        let x = v.left + (rnd(160, i) * v.width() + s.t * 34.0) % v.width();
        g.fill(&oval(x, 60.0 + rnd(161, i) * (v.bottom - 70.0), 50.0 + rnd(162, i) * 50.0, 6.0), 0x66705c);
    }
}

fn park(g: &Pen, s: &Set) {
    let v = s.v;
    sky(g, s, 0x8ccbe4, 0xf4efcf);
    skyline(g, &Set { args: &Args::from([("day".to_string(), "1".to_string())]), ..*s }, -120.0, 0xb9c4c9, 170, 0.7);
    hills(g, s, -96.0, 40.0, 171, 0x86ad62, 0.4);
    g.fill(&rect(v.left, -60.0, v.width(), v.bottom + 70.0), 0x7aa557);
    let xs: &[f32] = if s.tall { &[-450.0, 430.0] } else { &[-840.0, -480.0, 560.0, 850.0] };
    for (i, x) in xs.iter().enumerate() {
        let x = x + s.cam * 0.25;
        g.limb(&poly(&[(x, -30.0), (x + 6.0, -230.0)]), 0x7b553c, 28.0);
        for (dx, dy, r) in [(-50.0, -290.0, 96.0), (54.0, -300.0, 100.0), (0.0, -390.0, 108.0)] {
            g.shape(&oval(x + dx, dy, r, r * 0.86), if i % 2 == 0 { 0x5c8f4e } else { 0x6a9c50 });
        }
    }
    g.shape(&curve(&[(v.left - 60.0, 10.0), (0.0, -6.0), (v.right + 60.0, 12.0), (v.right + 60.0, 130.0), (0.0, 150.0), (v.left - 60.0, 130.0)], true), 0xe3cf9f);
}

/// The world, or a part: lon= lat= span= (degrees across), hl=Country,
/// pin="lon,lat,Name" (several with '|').
fn map(g: &Pen, s: &Set) {
    let v = s.v;
    g.fill(&rect_of(v), s.c("sea", 0x8fc3cf));
    let empty = BTreeMap::new();
    let world = WORLD.get().unwrap_or(&empty);
    let (lon, lat) = (s.f("lon", 0.0), s.f("lat", 20.0));
    let span = s.f("span", 120.0) * if s.has("from") { lerp(s.f("from", 120.0) / s.f("span", 120.0), 1.0, smooth(s.t / 1.5)) } else { 1.0 };
    let k = v.width().min(1300.0) / span;
    let cy = -430.0;
    let sq = lat.to_radians().cos().max(0.3);
    let at = |a: f32, b: f32| ((a - lon) * k * sq, cy - (b - lat) * k);
    for i in -6..=6 {
        let y = cy + i as f32 * 150.0;
        let pts: Vec<_> = (0..=20).map(|j| (v.left + v.width() * j as f32 / 20.0, y + (j as f32 * 1.6 + s.t).sin() * 7.0)).collect();
        g.linea(&curve(&pts, false), 0xffffff, 3.0, 0.22);
    }
    let hl: Vec<&str> = s.s("hl").split('|').map(str::trim).collect();
    let mut land = vec![];
    for (name, rings) in world {
        for r in rings {
            // on a map of the whole world, land must not jump from one edge to the other
            let mut last = r.first().map_or(0.0, |p| p[0]);
            let pts: Vec<_> = r.iter().map(|p| {
                let x = if span > 150.0 { p[0] - ((p[0] - last) / 360.0).round() * 360.0 } else { p[0] };
                last = x;
                at(x, p[1])
            }).collect();
            if !pts.iter().any(|p| p.0 > v.left - 80.0 && p.0 < v.right + 80.0 && p.1 > v.top - 80.0 && p.1 < v.bottom + 80.0) {
                continue;
            }
            land.push((hl.contains(&name.as_str()), poly(&pts)));
        }
    }
    for (_, p) in &land {
        g.filla(&p.with_offset((9.0, 11.0)), 0x2a3a50, 0.28);
    }
    for (h, p) in land.iter().filter(|l| !l.0).chain(land.iter().filter(|l| l.0)) {
        g.fill(p, if *h { s.c("hlc", 0xe8894a) } else { 0xf1e2bd });
        g.line(p, INK, if *h { 5.0 } else { 2.5 });
    }
    // rivers grow from the source to the sea
    // the Nile has two beginnings
    let list = s.s("river").replace("nile", "nile|bluenile").replace("bluenile|bluenile", "bluenile");
    let mut names = vec![];
    for (i, (id, r)) in list.split('|').filter_map(|n| Some((n.trim(), river(n.trim())?))).enumerate() {
        let pts: Vec<_> = r.iter().map(|p| at(p[0], p[1])).collect();
        let k = smooth((s.t - 0.5 - i as f32 * 0.45) / 2.2);
        if k > 0.0 {
            let part = curve(&pts[..((pts.len() as f32 * k) as usize).clamp(2, pts.len())], false);
            g.linea(&part, 0xffffff, 19.0, 0.75);
            g.line(&part, 0x1f7fd0, 11.0);
            g.shape(&oval(pts[0].0, pts[0].1, 15.0, 15.0), 0xffffff);
        }
        if k > 0.7 && !s.has("plain") {
            names.push((pts[(pts.len() as f32 * if id == "bluenile" { 0.35 } else { 0.66 }) as usize], studio_domain::sky::river_name(id), clamp01((k - 0.7) / 0.15)));
        }
    }
    for ((x, y), name, k) in names {
        let w = g.text_width(&name, Face::Title, 42.0) + 34.0;
        g.at(x, y - 58.0, 0.0, k, k, |g| {
            g.shape(&rrect(-w / 2.0, -32.0, w, 60.0, 15.0), 0xffffff);
            g.text(&name, 0.0, 13.0, Face::Title, 42.0, 0x155f9e, Align::Center);
        });
    }
    for (i, p) in s.s("pin").split('|').filter(|p| !p.is_empty()).enumerate() {
        let q: Vec<&str> = p.splitn(3, ',').collect();
        if let [a, b, name] = q[..] {
            let (x, y) = at(a.trim().parse().unwrap_or(0.0), b.trim().parse().unwrap_or(0.0));
            let kk = out_bounce((s.t - 0.35 - i as f32 * 0.25) / 0.5);
            if kk > 0.0 {
                g.fill(&oval(x, y, 15.0, 6.0), INK);
                g.at(x, y - (1.0 - kk) * 420.0, 0.0, 1.0, 1.0, |g| {
                    g.shape(&svg("M0 0 C-14 -36 -44 -52 -44 -86 C-44 -142 44 -142 44 -86 C44 -52 14 -36 0 0 Z"), RED);
                    g.shape(&oval(0.0, -88.0, 17.0, 17.0), CREAM);
                });
                let w = g.text_width(name, Face::Title, 46.0) + 40.0;
                g.at(x, y + 50.0, -2.0, 1.0, 1.0, |g| {
                    g.shape(&cut_rect(-w / 2.0, -36.0, w, 66.0, 9, 4.0), CREAM);
                    g.text(name, 0.0, 14.0, Face::Title, 46.0, INK, Align::Center);
                });
            }
        }
    }
}

fn grid(g: &Pen, v: Rect, step: f32, c: u32, w: f32) {
    let mut x = (v.left / step).floor() * step;
    while x < v.right {
        g.seg((x, v.top), (x, v.bottom), c, w);
        x += step;
    }
    let mut y = (v.top / step).floor() * step;
    while y < v.bottom {
        g.seg((v.left, y), (v.right, y), c, w);
        y += step;
    }
}

fn bricks(g: &Pen, v: Rect, a: u32, b: u32, w: f32) {
    g.fill(&rect_of(v), b);
    let h = w * 0.42;
    let mut y = (v.top / h).floor() * h;
    let mut r = 0u32;
    while y < v.bottom {
        let mut x = (v.left / w).floor() * w - if r % 2 == 0 { 0.0 } else { w / 2.0 };
        let mut i = 0;
        while x < v.right {
            g.fill(&rrect(x + 4.0, y + 4.0, w - 8.0, h - 8.0, 5.0), mix(a, if rnd(r, i) > 0.5 { 0xffffff } else { 0x2a1540 }, rnd(r + 7, i) * 0.10));
            x += w;
            i += 1;
        }
        y += h;
        r += 1;
    }
}

fn barrel(g: &Pen, x: f32, y: f32, r: f32) {
    g.shape(&oval(x, y, r, r), 0x9a6b45);
    for i in -2..=2 {
        let q = i as f32 * r * 0.36;
        let h = (r * r - q * q).max(0.0).sqrt() - 4.0;
        g.seg((x + q, y - h), (x + q, y + h), 0x7b5338, 4.0);
    }
    g.line(&oval(x, y, r * 0.93, r * 0.93), 0x55565f, 9.0);
    g.line(&oval(x, y, r, r), INK, 5.0);
    g.shape(&oval(x, y + r * 0.45, 9.0, 9.0), 0x4b3d3b);
}
