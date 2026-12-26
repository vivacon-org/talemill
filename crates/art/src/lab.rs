//! The laboratory: experiments of crates/sim as moving drawings. The engine says where every
//! body is; here is only what it looks like. The clock in the picture is the clock of the
//! experiment, and when it runs faster or slower than ours, the picture says so.
use crate::backgrounds::Set;
use crate::gfx::*;
use crate::stage::State;
use crate::world::{self, arrow};
use skia_safe::Rect;
use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use studio_domain::script::Args;
use studio_domain::storyboard::ActorTrack;
use studio_sim::{Clock, Run, Unit, What, clock, data, words};

/// Colours of bodies that are told apart.
const SIDES: [u32; 4] = [0xff7d5c, 0x4f8fe8, 0x7be0a5, YELLOW];
const NIGHT: u32 = 0x171d3a;
const STEEL: u32 = 0xc3ccd8;
const WOOD: u32 = 0xd79a5b;

struct Lab<'a> {
    s: &'a Set<'a>,
    run: Arc<Run>,
    clock: Clock,
    /// The time in the experiment.
    now: f64,
}

type P = (f32, f32);

fn f(v: f64) -> f32 {
    v as f32
}

thread_local! {
    /// Where the words and the figures of the last drawing lie, in pixels of the picture.
    static BOXES: RefCell<Vec<(String, [f32; 4])>> = const { RefCell::new(vec![]) };
}

/// For the review: it finds words over words and words outside of the picture.
pub fn boxes() -> Vec<(String, [f32; 4])> {
    BOXES.take()
}

/// "r": left, top, width, height.
fn mark(g: &Pen, name: String, r: (f32, f32, f32, f32)) {
    let r = g.c.local_to_device_as_3x3().map_rect(Rect::from_xywh(r.0, r.1, r.2, r.3)).0;
    BOXES.with_borrow_mut(|b| b.push((name, [r.left, r.top, r.right, r.bottom])));
}

/// A label. It never touches the side of the picture: 4 of 100 parts stay free.
fn tag(g: &Pen, words: &str, x: f32, y: f32, size: f32, c: u32) {
    let m = g.c.local_to_device_as_3x3();
    let half = g.text_width(words, Face::Title, size) / 2.0 + size * 0.4;
    let whole = g.c.base_layer_size().width as f32;
    let (now, k) = (m.map_rect(Rect::from_xywh(x - half, y, half * 2.0, 1.0)).0, m.scale_x().abs().max(1e-4));
    let free = whole * 0.04;
    let move_by = if now.width() > whole - 2.0 * free { 0.0 } else { (free - now.left).max(0.0) - (now.right - whole + free).max(0.0) };
    let x = x + move_by / k;
    mark(g, format!("text/{words}"), (x - half, y - size * 0.72, half * 2.0, size * 1.42));
    world::tag(g, words, x, y, size, c);
}

/// A mark of a ruler: large enough for a phone, and with the same free edge as all writing.
/// "x" is where the mark begins; the words stand to the right of it.
fn height(g: &Pen, words: &str, x: f32, y: f32) {
    let size = 42.0;
    let m = g.c.local_to_device_as_3x3();
    let half = g.text_width(words, Face::Title, size) / 2.0;
    let free = (g.c.base_layer_size().width as f32 * 0.045 - m.map_point((x, y)).x).max(0.0) / m.scale_x().abs().max(1e-4);
    g.linea(&crate::motion::open(&[(x, y), (x + free.max(20.0) - 8.0, y)]), 0xffffff, 7.0, 0.95);
    let cx = x + free.max(20.0) + 6.0 + half;
    mark(g, format!("text/{words}"), (cx - half, y - 20.0, half * 2.0, 40.0));
    g.outlined(words, cx, y + 15.0, Face::Title, size, 0xffffff, INK, 9.0);
}

/// Small words without a plate; still large enough for a phone.
fn small(g: &Pen, words: &str, x: f32, y: f32) {
    let size = 38.0;
    let w = g.text_width(words, Face::Title, size);
    mark(g, format!("text/{words}"), (x - w / 2.0, y - 28.0, w, 34.0));
    g.outlined(words, x, y, Face::Title, size, 0xffffff, INK, 9.0);
}

pub fn draw(g: &Pen, s: &Set) {
    BOXES.take();
    let Some((run, id)) = studio_sim::run(s.args).zip(studio_sim::which(s.args).map(|e| e.id)) else {
        return wall(g, s, NIGHT, 0x2c3a66);
    };
    let clock = Clock::new(&run, s.args);
    let l = &Lab { s, now: clock.at(f64::from(s.t)), run, clock };
    match id {
        "fall" if l.run.bodies.len() == 1 => chase(g, l),
        "fall" => panels(g, l),
        "dominoes" => dominoes(g, l),
        "throw" => throw(g, l),
        "orbit" => orbit(g, l),
        "bounce" => bounce(g, l),
        "galton" => galton(g, l),
        "chaos" => chaos(g, l),
        "wave" => wave(g, l),
        "race" => race(g, l),
        "stack" => stack(g, l),
        "cradle" => cradle(g, l),
        "lift" => lift(g, l),
        "tunnel" => tunnel(g, l),
        "swing" => swing(g, l),
        "pi" => blocks(g, l),
        _ => tower(g, l),
    }
}

impl Lab<'_> {
    fn n(&self, key: &str) -> f64 {
        self.run.get(key)
    }
    fn tall(&self) -> bool {
        self.s.tall
    }
    /// One value for tall and one for wide video.
    fn tw(&self, tall: f32, wide: f32) -> f32 {
        if self.s.tall { tall } else { wide }
    }
    /// Seconds in the video since a moment of the experiment; below zero before it.
    fn since(&self, real: f64) -> f32 {
        self.clock.screen(real).map_or(-1.0, |t| self.s.t - f(t))
    }
    /// When something first happened to a body.
    fn when(&self, who: usize, what: &[What]) -> Option<f64> {
        self.run.events.iter().find(|e| e.who == who && what.contains(&e.what)).map(|e| e.t)
    }
    fn arg(&self, key: &str, or: &str) -> Vec<String> {
        studio_sim::list(self.s.args, key, or)
    }
    fn world(&self, i: usize) -> &'static data::World {
        let on = self.arg("on", "earth");
        data::world(&on[i.min(on.len() - 1)])
    }
}

// ---- what every experiment needs ----

/// A calm wall with a square grid.
fn wall(g: &Pen, s: &Set, top: u32, bottom: u32) {
    let v = s.v;
    g.vgrad(v, top, bottom);
    let step = 90.0;
    let (mut x, mut y) = ((v.left / step).floor() * step, (v.top / step).floor() * step);
    while x < v.right {
        g.linea(&crate::motion::open(&[(x, v.top), (x, v.bottom)]), 0xffffff, 2.0, 0.06);
        x += step;
    }
    while y < v.bottom {
        g.linea(&crate::motion::open(&[(v.left, y), (v.right, y)]), 0xffffff, 2.0, 0.06);
        y += step;
    }
}

/// The top of the picture: how fast time runs, the stopwatch, and one more number.
fn head(g: &Pen, l: &Lab, right: Option<&str>) {
    let rate = l.clock.rate(f64::from(l.s.t));
    let y = l.tw(-1112.0, -800.0);
    let words = clock::label(rate);
    if !words.is_empty() {
        let c = if rate < 0.99 { 0x7be0a5 } else if rate > 1.01 { 0xffa98f } else { CREAM };
        tag(g, &words, 0.0, y, 36.0, c);
    }
    let y = l.tw(-1012.0, -712.0);
    let x = l.tw(-470.0, -800.0);
    watch(g, x + 44.0, y, l.now);
    let time = words::show(l.now, Unit::Seconds);
    mark(g, "text/clock".into(), (x, y - 46.0, 104.0 + g.text_width(&time, Face::Title, 58.0), 90.0));
    // it grows to the right, so it never runs into the watch
    g.outlined(&time, x + 104.0 + g.text_width(&time, Face::Title, 58.0) / 2.0, y + 20.0, Face::Title, 58.0, 0xffffff, INK, 12.0);
    if let Some(t) = right {
        let size = l.tw(46.0, 50.0);
        let w = g.text_width(t, Face::Title, size) + size * 0.8;
        tag(g, t, l.tw(480.0, 800.0) - w / 2.0, y, size, CREAM);
    }
}

fn watch(g: &Pen, x: f32, y: f32, t: f64) {
    g.shape(&rrect(x - 9.0, y - 58.0, 18.0, 20.0, 5.0), STEEL);
    g.shape(&oval(x, y, 42.0, 42.0), STEEL);
    g.fill(&oval(x, y, 32.0, 32.0), CREAM);
    let q = f(t.rem_euclid(1.0)) * TAU - PI / 2.0;
    g.seg((x, y), (x + q.cos() * 25.0, y + q.sin() * 25.0), RED, 6.0);
}

fn soil(w: &data::World) -> (u32, u32) {
    (hex(&w.sky).unwrap_or(0x8fd0ee), hex(&w.ground).unwrap_or(0x7db05e))
}

/// Sky and ground of a world in a part of the picture.
fn land(g: &Pen, l: &Lab, w: &data::World, r: Rect, floor: f32, seed: u32) {
    let (sky, ground) = soil(w);
    g.inside(&rect(r.left, r.top, r.width(), r.height()), |g| {
        g.vgrad(r, sky, light(sky, if w.air > 0.0 { 0.55 } else { 0.08 }));
        if w.air <= 0.0 {
            stars(g, r, l.s.t, seed);
        } else {
            for i in 0..4 {
                let (a, b) = (rnd(seed + 5, i), rnd(seed + 6, i));
                g.filla(&rrect(r.left + a * r.width() - 120.0 + l.s.t * 6.0, r.top + (0.1 + b * 0.5) * (floor - r.top), 190.0 + 120.0 * b, 38.0, 19.0), 0xffffff, 0.35);
            }
        }
        // far hills
        let far = mix(ground, sky, 0.45);
        let hill: Vec<P> = (0..=8).map(|i| (r.left - 20.0 + (r.width() + 40.0) * i as f32 / 8.0, floor - 16.0 - 70.0 * rnd(seed, i))).collect();
        let mut all = hill.clone();
        all.extend([(r.right + 40.0, floor + 60.0), (r.left - 40.0, floor + 60.0)]);
        g.fill(&poly(&all), far);
        g.shape(&rect(r.left - 20.0, floor, r.width() + 40.0, r.bottom - floor + 40.0), ground);
        dents(g, w, r, floor, seed);
    });
}

fn stars(g: &Pen, r: Rect, t: f32, seed: u32) {
    for i in 0..(r.width() * r.height() / 26_000.0) as u32 {
        let (x, y) = (r.left + rnd(seed + 71, i) * r.width(), r.top + rnd(seed + 72, i) * r.height());
        let k = 1.6 + rnd(73, i) * 2.6;
        g.filla(&oval(x, y, k, k), 0xffffff, 0.4 + 0.35 * (t * (0.6 + rnd(74, i)) + i as f32).sin().abs());
    }
}

/// Craters or tufts in the ground.
fn dents(g: &Pen, w: &data::World, r: Rect, floor: f32, seed: u32) {
    for k in 0..12 {
        let (x, y) = (r.left + rnd(seed + 8, k) * r.width(), floor + 46.0 + rnd(seed + 9, k) * (r.bottom - floor));
        let big = 22.0 + rnd(seed + 10, k) * 40.0;
        g.filla(&oval(x, y, big, big * 0.32), 0x1a1420, if w.air > 0.2 { 0.10 } else { 0.18 });
    }
}

/// Dust that flies up where something came down.
fn puff(g: &Pen, x: f32, y: f32, t: f32, size: f32, c: u32) {
    if !(0.0..1.6).contains(&t) {
        return;
    }
    let k = 0.3 + 0.7 * out_cubic(t / 1.2);
    for i in 0..14 {
        let q = -PI * (i as f32 + 0.5) / 14.0;
        let d = size * (0.5 + 1.1 * rnd(31, i)) * k;
        let r = size * (0.13 + 0.16 * rnd(32, i)) * (0.2 + k);
        g.filla(&oval(x + q.cos() * d, y + q.sin() * d * 0.6 + r * 0.3, r, r), c, 0.75 * (1.0 - t / 1.6));
    }
}

fn star(x: f32, y: f32, r: f32) -> skia_safe::Path {
    let pts: Vec<P> = (0..10).map(|i| (i as f32 * PI / 5.0 - PI / 2.0, if i % 2 == 0 { r } else { r * 0.45 })).map(|(q, r)| (x + q.cos() * r, y + q.sin() * r)).collect();
    poly(&pts)
}

fn dashes(g: &Pen, a: P, b: P, c: u32, w: f32, alpha: f32) {
    let n = ((b.0 - a.0).hypot(b.1 - a.1) / 30.0).max(1.0) as i32;
    let at = |k: f32| (lerp(a.0, b.0, k), lerp(a.1, b.1, k));
    for i in 0..n {
        g.linea(&crate::motion::open(&[at(i as f32 / n as f32), at((i as f32 + 0.55) / n as f32)]), c, w, alpha);
    }
}

fn trace(g: &Pen, pts: &[P], c: u32, w: f32, alpha: f32) {
    if pts.len() > 1 {
        g.linea(&crate::motion::open(pts), c, w, alpha);
    }
}

/// A line that grows with its digits, for the number everybody waits for.
fn answer(g: &Pen, words: &str, x: f32, y: f32, size: f32, t: f32, c: u32) {
    if t > 0.0 {
        let k = out_back(t / 0.3);
        g.at(x, y, 0.0, k.max(0.05), k.max(0.05), |g| tag(g, words, 0.0, 0.0, size, c));
    }
}

/// A person, "h" pixels tall, feet at (x, y). "arms": 0 = down, 1 = up in the air.
fn person(g: &Pen, x: f32, y: f32, h: f32, shirt: u32, arms: f32, turn: f32) {
    let k = h / 260.0;
    mark(g, "figure/person".into(), (x - h * 0.2, y - h, h * 0.4, h));
    g.at(x, y, turn, k, k, |g| {
        for d in [-1.0, 1.0] {
            g.limb(&curve(&[(d * 20.0, -96.0), (d * 24.0, -48.0), (d * 26.0, -8.0)], false), 0x3b4a7a, 27.0);
            let up = arms * 118.0;
            g.limb(&curve(&[(d * 36.0, -160.0), (d * (62.0 + 8.0 * arms), -126.0 - up * 0.5), (d * (60.0 + 34.0 * arms), -88.0 - up)], false), shirt, 23.0);
        }
        g.shape(&rrect(-42.0, -182.0, 84.0, 102.0, 30.0), shirt);
        g.shape(&oval(0.0, -218.0, 44.0, 44.0), 0xf0c39c);
        g.shape(&svg("M-45 -222 C-48 -276 48 -276 45 -222 C30 -242 -24 -244 -45 -222 Z"), 0x5a3b28);
        for d in [-1.0, 1.0] {
            g.fill(&oval(d * 15.0, -214.0, 5.0, 7.0), INK);
        }
        g.fill(&oval(0.0, -194.0, 7.0 + arms * 3.0, 3.0 + arms * 8.0), 0x8a2f2f);
    });
}

/// Something from the data file, its middle at (x, y), about "size" pixels large.
fn thing(g: &Pen, l: &Lab, id: &str, at: P, size: f32, turn: f32) {
    let icon = data::thing(id).map_or("", |t| t.icon.as_str());
    let (x, y) = at;
    mark(g, format!("figure/{id}"), (x - size * 0.42, y - size * 0.42, size * 0.84, size * 0.84));
    let deg = turn.to_degrees();
    let ball = |g: &Pen, c: u32, more: &dyn Fn(&Pen)| {
        g.at(x, y, deg, size / 200.0, size / 200.0, |g| {
            let p = oval(0.0, 0.0, 100.0, 100.0);
            g.shape(&p, c);
            g.inside(&p, more);
        });
        // the light does not turn with the ball
        g.filla(&oval(x - size * 0.16, y - size * 0.2, size * 0.13, size * 0.1), 0xffffff, 0.45);
    };
    match (id, icon) {
        ("piano", _) => g.at(x, y, deg, size / 260.0, size / 260.0, piano),
        ("person", _) => g.at(x, y, 0.0, size / 230.0, size / 230.0, |g| faller(g, l.s.t, 1.0)),
        ("parachutist", _) => g.at(x, y, 4.0 * (l.s.t * 1.7).sin(), size / 330.0, size / 330.0, |g| {
            for d in [-120.0, -50.0, 50.0, 120.0] {
                g.linea(&crate::motion::open(&[(d, -40.0), (0.0, 96.0)]), CREAM, 5.0, 0.95);
            }
            let top = svg("M-150 -36 C-150 -190 150 -190 150 -36 C112 -62 88 -62 50 -36 C24 -58 -24 -58 -50 -36 C-88 -62 -112 -62 -150 -36 Z");
            g.shape(&top, 0xe4483b);
            g.inside(&top, |g| g.fill(&svg("M-50 -36 C-46 -190 46 -190 50 -36 C24 -58 -24 -58 -50 -36 Z"), CREAM));
            person(g, 0.0, 176.0, 104.0, TEAL, 1.0, 0.0);
        }),
        ("cat", _) => {
            let track = ActorTrack { args: Args::from([("pose".into(), "stand".into()), ("face".into(), "shock".into())]), ..Default::default() };
            let sway = 7.0 * (l.s.t * 5.0).sin();
            g.at(x, y, sway, size / 300.0, size / 300.0, |g| g.at(0.0, 96.0, 0.0, 1.0, 1.0, |g| crate::animals::cat(g, &State::new(&track, l.s.t, l.tall()))));
        }
        ("bowling", _) => ball(g, 0x39407a, &|g| {
            for p in [(-20.0, -34.0), (22.0, -38.0), (4.0, 2.0)] {
                g.fill(&oval(p.0, p.1, 13.0, 15.0), 0x171a33);
            }
        }),
        ("golfball", _) => ball(g, 0xffffff, &|g| {
            for i in 0..19 {
                let (a, r) = if i == 0 { (0.0, 0.0) } else if i < 7 { (i as f32 * TAU / 6.0, 38.0) } else { (i as f32 * TAU / 12.0, 76.0) };
                g.fill(&oval(a.cos() * r, a.sin() * r, 10.0, 10.0), 0xc9d2de);
            }
        }),
        ("superball", _) => ball(g, 0xe0489a, &|g| {
            g.line(&svg("M-90 -30 C-30 -80 20 20 90 -30"), YELLOW, 26.0);
            g.line(&svg("M-90 40 C-30 -10 20 90 90 40"), 0x5fd0e0, 22.0);
        }),
        ("watermelon", _) => ball(g, 0x4f9e48, &|g| {
            for d in [-60.0f32, -20.0, 20.0, 60.0] {
                g.line(&curve(&[(d * 0.4, -110.0), (d * 1.3, 0.0), (d * 0.4, 110.0)], false), 0x2c6a35, 15.0);
            }
        }),
        ("tennisball", _) => ball(g, 0xd6e84a, &|g| {
            g.line(&curve(&[(-110.0, -56.0), (-34.0, -30.0), (-34.0, 30.0), (-110.0, 56.0)], false), 0xffffff, 11.0);
            g.line(&curve(&[(110.0, -56.0), (34.0, -30.0), (34.0, 30.0), (110.0, 56.0)], false), 0xffffff, 11.0);
        }),
        ("ball", _) => ball(g, SIDES[1], &|g| g.fill(&oval(40.0, 40.0, 90.0, 60.0), 0x3a73c4)),
        (_, name) => match g.pack.get(name) {
            Some(p) => {
                let track = ActorTrack::default();
                let sway = if id == "feather" { 0.5 * (l.s.t * 2.6).sin() } else { 0.0 };
                g.at(x, y, deg + sway.to_degrees(), size / p.w, size / p.h, |g| g.at(0.0, p.h / 2.0, 0.0, 1.0, 1.0, |g| p.draw(g, &State::new(&track, l.s.t, l.tall()))));
            }
            None => ball(g, SIDES[0], &|_| {}),
        },
    }
}

/// A grand piano, seen from the side of the keys; its middle is the origin.
fn piano(g: &Pen) {
    let black = 0x2e2a3a;
    for x in [-104.0, 96.0] {
        g.shape(&poly(&[(x - 11.0, 40.0), (x + 11.0, 40.0), (x + 6.0, 112.0), (x - 6.0, 112.0)]), dark(black, 0.2));
        g.shape(&oval(x, 116.0, 9.0, 9.0), YELLOW);
    }
    // the open lid
    g.shape(&poly(&[(-126.0, -24.0), (-96.0, -112.0), (104.0, -128.0), (128.0, -24.0)]), light(black, 0.12));
    g.fill(&poly(&[(-104.0, -30.0), (-80.0, -98.0), (88.0, -110.0), (108.0, -30.0)]), 0xb98142);
    for i in 0..9 {
        let k = i as f32 / 8.0;
        g.seg((lerp(-90.0, 92.0, k), -32.0), (lerp(-70.0, 80.0, k), -94.0 - 12.0 * k), YELLOW, 3.0);
    }
    g.shape(&rrect(-134.0, -30.0, 268.0, 74.0, 12.0), black);
    g.shape(&rrect(-122.0, 4.0, 244.0, 30.0, 4.0), CREAM);
    for i in 1..14 {
        let x = -122.0 + i as f32 * 244.0 / 14.0;
        g.seg((x, 6.0), (x, 32.0), INK, 2.5);
        if ![3, 7, 10].contains(&i) {
            g.fill(&rect(x - 5.0, 5.0, 10.0, 16.0), INK);
        }
    }
}

/// Somebody in the air: arms and legs wave about.
fn faller(g: &Pen, t: f32, fear: f32) {
    let q = (t * 9.0).sin() * 14.0 * fear;
    for d in [-1.0, 1.0] {
        g.limb(&curve(&[(d * 24.0, 40.0), (d * 62.0, 66.0 + q * d), (d * 78.0, 116.0 - q)], false), 0x3b4a7a, 29.0);
        g.limb(&curve(&[(d * 40.0, -32.0), (d * 84.0, -50.0 - q), (d * 112.0, -104.0 + q * d)], false), 0xe8894a, 25.0);
        g.fill(&oval(d * 112.0, -108.0 + q * d, 13.0, 13.0), 0xf0c39c);
    }
    g.shape(&rrect(-46.0, -58.0, 92.0, 112.0, 34.0), 0xe8894a);
    g.shape(&oval(0.0, -98.0, 50.0, 50.0), 0xf0c39c);
    // the hair stands up in the wind
    g.shape(&svg("M-52 -104 L-56 -160 L-30 -138 L-14 -176 L6 -140 L30 -172 L36 -136 L58 -154 L52 -104 C30 -128 -26 -130 -52 -104 Z"), 0x5a3b28);
    for d in [-1.0, 1.0] {
        g.shape(&oval(d * 18.0, -98.0, 11.0, 13.0), 0xffffff);
        g.fill(&oval(d * 18.0, -95.0, 4.5, 5.0), INK);
    }
    g.fill(&oval(0.0, -70.0, 10.0, 6.0 + 9.0 * fear), 0x8a2f2f);
}

// ---- falling ----

/// Heights near the ground are drawn large and far ones small, as if the camera came closer
/// and closer: this many pixels for "m" metres.
struct Lens {
    near: f64,
    far: f64,
}

impl Lens {
    fn px(&self, m: f64) -> f32 {
        f(self.near * self.far * (1.0 + m.max(0.0) / self.far).ln())
    }
}

const RULER: [f64; 15] = [5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 300.0, 500.0, 1000.0, 2000.0, 3000.0, 5000.0, 10_000.0, 20_000.0, 30_000.0];

/// One body falls and the camera falls with it.
fn chase(g: &Pen, l: &Lab) {
    let (v, w) = (l.s.v, l.world(0));
    let body = &l.run.bodies[0];
    let h = l.n("height");
    let up = body.at(l.now).y;
    let lens = Lens { near: (900.0 / h).max(34.0), far: 20.0 };
    let size = l.tw(250.0, 210.0);
    let (rest, eye) = (l.tw(-140.0, -110.0), l.tw(-640.0, -430.0));
    // the camera follows until the ground comes into the picture
    let floor = (eye + size * 0.5 + lens.px(up)).max(rest);
    let y = |m: f64| floor - lens.px(m);
    let mid = y(up) - size * 0.5;
    let (sky, ground) = soil(w);
    let thin = clamp01(f((up - 6000.0) / 30_000.0));
    g.vgrad(v, mix(sky, NIGHT, thin), light(mix(sky, 0x2c3a66, thin), if w.air > 0.0 { 0.5 } else { 0.06 }));
    if w.air <= 0.0 || thin > 0.5 {
        stars(g, v, l.s.t, 3);
    }
    if w.air > 0.0 {
        for i in 0..60u32 {
            let cy = floor - 330.0 - i as f32 * 210.0;
            if cy > v.top - 90.0 && cy < v.bottom + 90.0 {
                let k = 0.7 + 0.8 * rnd(23, i);
                let cx = v.left + rnd(24, i) * v.width();
                g.filla(&rrect(cx - 130.0 * k, cy, 260.0 * k, 52.0 * k, 26.0 * k), 0xffffff, 0.55);
                g.filla(&oval(cx - 20.0 * k, cy, 70.0 * k, 46.0 * k), 0xffffff, 0.55);
            }
        }
    }
    let place = l.s.args.get("from").map_or(data::place("eiffel"), |p| data::place(p));
    building(g, l, place, h, &y);
    // the wind runs past: the faster, the longer
    let speed = body.speed(l.now);
    let rate = l.clock.rate(f64::from(l.s.t));
    let hit = l.since(l.n("time"));
    if hit < 0.0 && rate > 0.0 {
        let k = clamp01(f(speed) / 40.0);
        for i in 0..16 {
            let x = v.left + rnd(7, i) * v.width() * 0.72;
            let run = l.s.t * (900.0 + 900.0 * rnd(5, i)) * if rate < 1.0 { 0.25 } else { 1.0 };
            let yy = v.bottom - (run + rnd(6, i) * 2300.0).rem_euclid(v.height() + 300.0);
            g.linea(&crate::motion::open(&[(x, yy), (x, yy + 60.0 + 150.0 * k)]), 0xffffff, 6.0, 0.5 * k);
        }
    }
    // the ground, with somebody who should not stand there
    if floor < v.bottom + 200.0 {
        g.shape(&rect(v.left - 20.0, floor, v.width() + 40.0, v.bottom - floor + 60.0), ground);
        dents(g, w, Rect::from_ltrb(v.left, floor, v.right, v.bottom), floor, 4);
        let px = f(lens.near) * 1.75;
        let step = smooth((hit + 1.6) / 0.9) * 60.0;
        // beside a table a person would be larger than the picture
        if px < 420.0 {
            person(g, l.tw(-250.0, -330.0) - step, floor + 6.0, px.max(74.0), 0x5f9ea0, if hit > -1.6 { 1.0 } else { 0.1 }, 0.0);
        }
    }
    for m in RULER.iter().filter(|m| **m < h * 1.02) {
        let yy = y(*m);
        if yy > v.top && yy < floor - 30.0 {
            let x = l.tw(-540.0, -960.0);
            if yy > l.tw(-920.0, -630.0) && yy < l.tw(76.0, 140.0) {
                height(g, &words::brief(*m, Unit::Length), x, yy);
            }
        }
    }
    let id = body.what.as_str();
    let turn = f(body.at(l.now).turn);
    let broken = matches!(id, "egg" | "watermelon");
    if hit < 0.0 {
        let shiver = if rate > 0.0 { 5.0 * (l.s.t * 31.0).sin() * clamp01(f(speed) / 60.0) } else { 6.0 * (l.s.t * 3.0).sin() };
        thing(g, l, id, (shiver, mid), size, turn);
    } else {
        landed(g, l, id, (0.0, floor), size, turn, hit, broken);
    }
    puff(g, 0.0, floor, hit, l.tw(330.0, 380.0), mix(ground, 0xe8d8bc, 0.75));
    let pace = words::show(if hit < 0.0 { speed } else { l.n("speed") }, Unit::Speed);
    head(g, l, Some(&pace));
    if w.id == "jupiter" && l.s.t < 60.0 {
        small(g, "Jupiter has no ground. We built one.", 0.0, l.tw(-920.0, -640.0));
    }
    if hit > 0.15 {
        let x = l.tw(0.0, -385.0);
        answer(g, &words::show(l.n("speed"), Unit::Speed), x, l.tw(-800.0, -560.0), l.tw(74.0, 66.0), hit - 0.15, YELLOW);
        answer(g, &format!("after {}", words::show(l.n("time"), Unit::Seconds)), x, l.tw(-680.0, -450.0), 52.0, hit - 0.55, CREAM);
    }
}

/// What is left on the ground.
#[allow(clippy::too_many_arguments)]
fn landed(g: &Pen, l: &Lab, id: &str, at: P, size: f32, turn: f32, t: f32, broken: bool) {
    let (x, y) = at;
    let alive = data::thing(id).is_some_and(|x| x.alive);
    let soft = l.n("speed") < 8.0;
    let hole = size * if soft { 0.0 } else { 0.8 };
    if hole > 0.0 {
        g.filla(&oval(x, y + 14.0, hole * 1.12, hole * 0.26), 0x1a1420, 0.35);
        g.fill(&oval(x, y + 14.0, hole * 0.92, hole * 0.2), dark(soil(l.world(0)).1, 0.62));
        for i in 0..7 {
            let q = i as f32 * PI / 6.0;
            g.seg((x + q.cos() * hole * 1.0, y + 16.0 + q.sin() * hole * 0.24), (x + q.cos() * hole * (1.25 + 0.3 * rnd(3, i)), y + 16.0 + q.sin() * hole * (0.36 + 0.1 * rnd(4, i))), INK, 6.0);
        }
    }
    let squash = 1.0 - 0.35 * (-t * 9.0).exp() * (t * 26.0).cos();
    if soft {
        g.at(x, y, 0.0, 2.0 - squash, squash, |g| thing(g, l, id, (0.0, -size * 0.5), size, turn));
    } else if broken {
        let c = if id == "egg" { YELLOW } else { 0xe4483b };
        for i in 0..18 {
            let q = -PI * rnd(41, i);
            let d = size * (0.4 + 1.3 * rnd(42, i)) * out_cubic(t / 0.5);
            let fall = (t * 1.6).min(1.0).powi(2) * size * 0.7;
            let r = size * (0.04 + 0.07 * rnd(43, i));
            g.shape(&oval(x + q.cos() * d, (y + q.sin() * d + fall).min(y + 30.0 * rnd(44, i)), r, r * 0.8), if i % 4 == 0 { CREAM } else { c });
        }
    } else if alive {
        // nobody is hurt here: a white flag comes out of the hole
        let k = out_back((t - 1.0) / 0.4);
        if t > 1.0 {
            let top = y - 150.0 * k;
            g.seg((x, y + 8.0), (x, top), 0x8a5a3b, 11.0);
            let b = (l.s.t * 6.0).sin() * 9.0;
            g.shape(&curve(&[(x, top), (x + 60.0, top + b), (x + 112.0, top - b), (x + 112.0, top + 66.0 - b), (x + 60.0, top + 66.0 + b), (x, top + 66.0)], true), 0xffffff);
        }
    } else {
        let deep = if id == "piano" { 0.24 } else { 0.18 };
        g.inside(&rect(x - size * 2.0, y - size * 3.0, size * 4.0, size * 3.0 + 20.0), |g| {
            g.at(x, y + size * deep, 0.0, 2.0 - squash, squash, |g| thing(g, l, id, (0.0, -size * 0.5), size, 0.28));
        });
        if id == "piano" {
            // the keys leave first
            for i in 0..12 {
                let q = -PI * (0.1 + 0.8 * rnd(51, i));
                let far = 560.0 * (0.5 + rnd(52, i)) * t;
                let (kx, ky) = (x + q.cos() * far, y + q.sin() * far * 1.7 + 900.0 * t * t);
                if ky < y + 20.0 {
                    g.at(kx, ky, t * 400.0 * (rnd(53, i) - 0.5), 1.0, 1.0, |g| g.shape(&rrect(-11.0, -34.0, 22.0, 68.0, 4.0), if i % 3 == 0 { INK } else { CREAM }));
                }
            }
        }
    }
}

/// What it fell from, on the right side.
fn building(g: &Pen, l: &Lab, place: Option<&data::Place>, h: f64, y: &dyn Fn(f64) -> f32) {
    let v = l.s.v;
    let shape = place.map_or("sky", |p| p.shape.as_str());
    let (x0, x1) = (l.tw(300.0, 480.0), v.right + 30.0);
    let floor = y(0.0);
    let steps = |every: f64| (0..=(h / every) as usize).map(move |i| i as f64 * every);
    let seen = |m: f64| y(m) > v.top - 400.0 && y(m) < v.bottom + 400.0;
    match shape {
        "tower" => {
            // half of the width of the Eiffel Tower at a height
            let iron = 0x8a5f4a;
            let half = |m: f64| 6.0 + 200.0 * f(1.0 - m / h).powf(2.4);
            let c = l.tw(470.0, 720.0);
            let rows: Vec<f64> = steps(h / 26.0).collect();
            for r in rows.windows(2).filter(|r| seen(r[0]) || seen(r[1])) {
                let (a, b) = ((half(r[0]), y(r[0])), (half(r[1]), y(r[1])));
                for d in [-1.0, 1.0] {
                    g.seg((c + d * a.0, a.1), (c + d * b.0, b.1), iron, 20.0);
                }
                g.seg((c - a.0, a.1), (c + b.0, b.1), iron, 8.0);
                g.seg((c + a.0, a.1), (c - b.0, b.1), iron, 8.0);
                g.seg((c - b.0, b.1), (c + b.0, b.1), iron, 11.0);
            }
        }
        "building" | "pisa" => {
            let (wallc, glass) = if shape == "pisa" { (0xf0e4cb, 0x9a8468) } else { (0x6f7fa8, 0xffe6a0) };
            let top = y(h).max(v.top - 60.0);
            g.shape(&rect(x0, top, x1 - x0, floor - top), wallc);
            // far away, only every second, fourth, eighth row of windows is drawn
            let first = if shape == "pisa" { 7.0 } else { 4.0 };
            let mut m = 0.0;
            while m < h - first {
                let mut every = first;
                while y(m) - y(m + every) < 30.0 {
                    every *= 2.0;
                }
                let (a, b) = (y(m), y(m + every));
                m += every;
                let high = (a - b) * 0.55;
                if b > v.bottom + 40.0 || a < v.top - 40.0 {
                    continue;
                }
                for i in 0..5 {
                    let x = x0 + 26.0 + i as f32 * (x1 - x0) / 4.6;
                    let lit = shape == "pisa" || rnd(9, i + (m * 3.0) as u32) > 0.4;
                    g.fill(&rrect(x, b + high * 0.45, 46.0, high, if shape == "pisa" { 22.0 } else { 4.0 }), if lit { glass } else { dark(wallc, 0.3) });
                }
                g.linea(&crate::motion::open(&[(x0, a), (x1, a)]), INK, 4.0, 0.3);
            }
        }
        "cliff" => {
            let rock = mix(soil(l.world(0)).1, 0x6d625c, 0.6);
            let top = y(h).max(v.top - 200.0);
            let n = 24;
            let mut p: Vec<P> = (0..=n).map(|i| lerp(top, floor + 10.0, i as f32 / n as f32)).enumerate().map(|(i, yy)| (x0 + 90.0 * rnd(13, (((yy - floor) / 170.0) as i32 as u32).wrapping_add(i as u32 % 2)), yy)).collect();
            p.extend([(x1, floor + 10.0), (x1, top)]);
            g.shape(&poly(&p), rock);
            for i in 0..40u32 {
                let yy = floor - i as f32 * 130.0;
                if yy > top && yy < v.bottom {
                    g.linea(&curve(&[(x0 + 120.0, yy), (x0 + 180.0 + 60.0 * rnd(14, i), yy + 24.0), (x1, yy + 6.0)], false), INK, 6.0, 0.25);
                }
            }
        }
        _ => {}
    }
}

/// Two or three falls side by side: everything is to scale, so the race is fair.
fn panels(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let n = l.run.bodies.len();
    let wide = v.width() / n as f32;
    let (top, floor) = (l.tw(-770.0, -500.0), l.tw(-130.0, -100.0));
    let h = l.n("height");
    let (what, on, air) = (l.arg("what", "piano"), l.arg("on", "earth"), l.arg("air", "1"));
    for (i, b) in l.run.bodies.iter().enumerate() {
        let x0 = v.left + wide * i as f32;
        let x = x0 + wide / 2.0;
        let w = l.world(i);
        let vacuum = data::World { air: 0.0, sky: "232a4a".into(), ..w.clone() };
        let empty = air.get(i.min(air.len() - 1)).is_some_and(|a| a == "0");
        land(g, l, if empty { &vacuum } else { w }, Rect::from_xywh(x0, v.top, wide + 1.0, v.height()), floor, 11 * i as u32);
        let p = ["", "b.", "c."][i];
        let end = l.n(&format!("{p}time"));
        let size = (wide * 0.42).min(l.tw(210.0, 190.0));
        let y = |t: f64| lerp(floor, top, f(b.at(t).y / h)) - size * 0.5;
        // where it was before: equal times, growing gaps
        let every = l.run.seconds / 14.0;
        let mut k = 0.0;
        while k < l.now.min(end) {
            g.filla(&oval(x, y(k), 10.0, 10.0), 0xffffff, 0.8);
            k += every;
        }
        let hit = l.since(end);
        if hit < 0.0 {
            thing(g, l, &b.what, (x, y(l.now)), size, f(b.at(l.now).turn));
        } else {
            let squash = 1.0 - 0.3 * (-hit * 9.0).exp() * (hit * 26.0).cos();
            g.at(x, floor + 4.0, 0.0, 2.0 - squash, squash, |g| thing(g, l, &b.what, (0.0, -size * 0.5), size, 0.0));
            puff(g, x, floor, hit, size, CREAM);
        }
        let name = if on.len() > 1 { w.name.clone() } else if air.len() > 1 { if empty { "NO AIR".into() } else { "WITH AIR".into() } } else { data::thing(&what[i.min(what.len() - 1)]).map_or(String::new(), |t| t.short.clone()) };
        tag(g, &name.to_uppercase(), x, l.tw(-1026.0, -706.0), if n > 2 { 36.0 } else { 46.0 }, SIDES[i]);
        let words = words::show(l.now.min(end), Unit::Seconds);
        if hit < 0.0 {
            tag(g, &words, x, floor + 60.0, 48.0, CREAM);
        } else {
            answer(g, &words, x, floor + 60.0, 62.0, hit, YELLOW);
            answer(g, &words::brief(l.n(&format!("{p}speed")), Unit::Speed), x, floor + 146.0, 44.0, hit - 0.3, CREAM);
        }
        if i > 0 {
            g.seg((x0, v.top), (x0, v.bottom), CREAM, 10.0);
        }
    }
    let y = l.tw(-1112.0, -800.0);
    let words = clock::label(l.clock.rate(f64::from(l.s.t)));
    let high = words::show(h, Unit::Length);
    tag(g, &if words.is_empty() { high } else { format!("{high} · {words}") }, 0.0, y, 36.0, CREAM);
}

// ---- dominoes ----

fn dominoes(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let run = &l.run;
    let n = run.bodies.len();
    let floor = l.tw(-110.0, -110.0);
    let room = l.tw(700.0, 460.0);
    // the camera looks at the one that is falling and moves back as they grow
    let mut focus = 0.0f32;
    for i in 0..n {
        if let Some(t) = l.when(i, &[What::Topple]) {
            let next = run.events.iter().find(|e| e.who == i + 1 && e.what == What::Topple).map_or(t + 0.8, |e| e.t);
            if l.now >= t {
                focus = i as f32 + clamp01(f((l.now - t) / (next - t).max(0.05)));
            }
        }
    }
    let last = run.bodies[n - 1].size.1;
    let still = l.n("fell") < 2.0;
    let focus = if still { 0.6 } else { (focus + 0.8).min(n as f32 - 1.0) };
    let grow = f(l.n("grow"));
    let tall = f(l.n("first")) * grow.powf(focus);
    let scale = room / tall * 0.74;
    let x_at = |k: f32| { let i = (k as usize).min(n - 1); let j = (i + 1).min(n - 1); lerp(f(run.bodies[i].way[0].x), f(run.bodies[j].way[0].x), k.fract()) };
    // at the end there must be room for the largest to lie down
    let cx = x_at(focus) + tall * (0.05 + 0.5 * clamp01(focus - (n as f32 - 2.0)));
    let to = |x: f64, y: f64| ((f(x) - cx) * scale, floor - f(y) * scale);
    wall(g, l.s, 0x2f6f86, 0x9ed0c0);
    g.shape(&rect(v.left - 20.0, floor, v.width() + 40.0, v.bottom - floor + 60.0), 0xe9c98f);
    // boards of the floor tell how far away the camera is
    let board = 10f32.powf((260.0 / scale).log10().ceil());
    let mut k = ((v.left / scale + cx) / board).floor();
    while (k * board - cx) * scale < v.right {
        let x = (k * board - cx) * scale;
        g.linea(&crate::motion::open(&[(x, floor + 6.0), (x * 1.25, v.bottom)]), INK, 4.0, 0.16);
        k += 1.0;
    }
    // things everybody knows, behind the row
    let behind = |m: f32| f(run.bodies[n - 1].way[0].x) + m;
    let man = 1.75 * scale;
    if man < 900.0 && man > 20.0 && !still {
        person(g, (behind(f(last) * 1.22) - cx) * scale, floor, man, 0xe8894a, clamp01(l.since(run.moment) + 1.2), 0.0);
    }
    if !still && tall < 0.35 {
        let mug = 0.095 * scale;
        let x = (0.0 - cx) * scale - mug * 1.9;
        g.shape(&rrect(x, floor - mug, mug * 0.84, mug, mug * 0.1), 0xe8f0ee);
        g.line(&curve(&[(x, floor - mug * 0.8), (x - mug * 0.34, floor - mug * 0.5), (x, floor - mug * 0.22)], false), 0xe8f0ee, mug * 0.11);
    }
    for (i, b) in run.bodies.iter().enumerate() {
        let p = b.at(l.now);
        let (x, y) = to(p.x, p.y);
        let (bw, bh) = (f(b.size.0) * scale, f(b.size.1) * scale);
        if x + bh < v.left || x - bh > v.right || bh < 1.0 {
            continue;
        }
        let c = [0xe4483b, 0xf28c38, YELLOW, 0x5a9e4b, TEAL, 0x4f8fe8, 0x7d5ba6][i % 7];
        g.at(x, y, -f(p.turn).to_degrees(), 1.0, 1.0, |g| {
            g.shape(&rrect(-bw / 2.0, -bh / 2.0, bw, bh, bw * 0.16), c);
            g.fill(&rect(-bw * 0.36, -bh * 0.02, bw * 0.72, bh * 0.03), dark(c, 0.35));
            g.filla(&rrect(-bw * 0.36, -bh * 0.44, bw * 0.2, bh * 0.36, bw * 0.08), 0xffffff, 0.35);
        });
    }
    let hit = l.since(l.when(n - 1, &[What::Hit]).unwrap_or(1e9));
    puff(g, (f(run.bodies[n - 1].way[0].x + last * 0.6) - cx) * scale, floor, hit, 420.0, 0xfdf0d0);
    let now = run.events.iter().filter(|e| e.what == What::Topple && e.t <= l.now).count();
    head(g, l, Some(&words::show(run.bodies[now.clamp(1, n) - 1].size.1, Unit::Length)));
    let y = l.tw(-890.0, -610.0);
    if still {
        let t = l.since(run.moment) - 0.8;
        answer(g, "and that was it", 0.0, y, 62.0, t, YELLOW);
    } else if now > 0 {
        tag(g, &format!("number {now}"), 0.0, y, 56.0, if now == n { YELLOW } else { CREAM });
    }
}

// ---- throwing ----

/// A step for a ruler: 1, 2 or 5 with zeros, so that about "n" fit.
fn step_of(all: f64, n: f64) -> f64 {
    let raw = all / n;
    let ten = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|k| k * ten).find(|k| *k >= raw).unwrap_or(ten * 10.0)
}

fn throw(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let n = l.run.bodies.len();
    let (top, bottom) = (l.tw(-1290.0, -900.0), l.tw(10.0, 10.0));
    let far = ["", "b.", "c."].iter().map(|p| l.n(&format!("{p}far"))).fold(0.0, f64::max);
    let high = ["", "b.", "c."].iter().map(|p| l.n(&format!("{p}high"))).fold(0.0, f64::max);
    let (left, right) = (l.tw(-440.0, -780.0), l.tw(400.0, 740.0));
    let head_room = l.tw(250.0, if n > 2 { 212.0 } else { 150.0 });
    let row = (bottom - top - head_room) / n as f32;
    // both ways use the same scale, or it would be cheating
    let k = ((right - left) / f(far)).min((row - l.tw(170.0, 142.0)) / f(high));
    for (i, b) in l.run.bodies.iter().enumerate() {
        let p = ["", "b.", "c."][i];
        let w = l.world(i);
        let y0 = if i == 0 { v.top } else { top + head_room + row * i as f32 };
        let y1 = if i + 1 == n { v.bottom } else { top + head_room + row * (i + 1) as f32 };
        let floor = top + head_room + row * (i + 1) as f32 - if i + 1 == n { 0.0 } else { 64.0 };
        land(g, l, w, Rect::from_ltrb(v.left, y0, v.right, y1 + 1.0), floor, 17 * i as u32 + 2);
        let every = step_of(far, f64::from(f(far) * k / 200.0));
        let mut m = every;
        while m < far * 1.01 {
            let x = left + f(m) * k;
            g.linea(&crate::motion::open(&[(x, floor), (x, floor + 22.0)]), INK, 5.0, 0.6);
            small(g, &words::brief(m, Unit::Length), x, floor + 53.0);
            m += every;
        }
        let end = l.n(&format!("{p}time"));
        let at = |t: f64| { let q = b.at(t); (left + f(q.x) * k, floor - f(q.y) * k) };
        let t = l.now.min(end);
        let way: Vec<P> = (0..=80).map(|j| at(t * j as f64 / 80.0)).collect();
        trace(g, &way, SIDES[i], 9.0, 0.95);
        person(g, left - 26.0, floor + 4.0, (row * 0.38).min(118.0), 0xe8894a, clamp01(1.0 - l.since(0.02).max(0.0) * 2.0), if l.now > 0.0 { 8.0 } else { -14.0 });
        let hit = l.since(end);
        let q = at(t);
        thing(g, l, &b.what, (q.0, q.1 - 22.0), 60.0, f(b.at(t).turn) * 0.25);
        puff(g, q.0, floor, hit, 90.0, CREAM);
        tag(g, &w.name.to_uppercase(), l.tw(-400.0, right - 60.0), floor - row + if i == 0 { l.tw(190.0, 185.0) } else { l.tw(124.0, 108.0) }, 40.0, SIDES[i]);
        if hit > 0.0 {
            let words = words::show(l.n(&format!("{p}far")), Unit::Length);
            let half = g.text_width(&words, Face::Title, 56.0) / 2.0 + 30.0;
            // beside the ball, on the side where there is room
            let x = if q.0 + 50.0 + half * 2.0 < right + l.tw(90.0, 160.0) { q.0 + 50.0 + half } else { q.0 - 50.0 - half };
            answer(g, &words, x, floor - 62.0, 56.0, hit, YELLOW);
        }
        if i > 0 {
            g.seg((v.left, y0), (v.right, y0), CREAM, 10.0);
        }
    }
    head(g, l, Some(&format!("start: {}", words::brief(l.n("start"), Unit::Speed))));
}

fn orbit(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let w = l.world(0);
    g.vgrad(v, 0x101528, 0x2a2f55);
    stars(g, v, l.s.t, 9);
    let (cx, cy, r) = (0.0, l.tw(-520.0, -370.0), l.tw(310.0, 225.0));
    let radius = l.n("radius");
    let (_, ground) = soil(w);
    let ball = oval(cx, cy, r, r);
    g.shape(&ball, ground);
    g.inside(&ball, |g| {
        g.filla(&oval(cx + r * 0.5, cy + r * 0.35, r, r), 0x1a1420, 0.22);
        for i in 0..13 {
            let (q, d) = (rnd(81, i) * TAU, r * rnd(82, i).sqrt() * 0.92);
            let c = r * (0.05 + 0.12 * rnd(83, i));
            g.filla(&oval(cx + q.cos() * d, cy + q.sin() * d, c, c * 0.85), 0x1a1420, 0.2);
        }
    });
    tag(g, &w.name.to_uppercase(), cx, cy + 14.0, 46.0, CREAM);
    // somebody on top, much too large, with a good arm
    let at = |p: studio_sim::Pose| (cx + f(p.x / radius) * r, cy - f(p.y / radius) * r);
    let near = |p: P| { let d = (p.0 - cx).hypot(p.1 - cy); let k = (d + 16.0) / d; (cx + (p.0 - cx) * k, cy + (p.1 - cy) * k) };
    person(g, cx, cy - r + 4.0, 104.0, 0xe8894a, clamp01(1.0 - l.since(1.0).max(0.0) * 1.5), 0.0);
    let n = l.run.bodies.len();
    for (i, b) in l.run.bodies.iter().enumerate() {
        let p = ["", "b.", "c."][i];
        let fell = l.run.numbers.contains_key(&format!("{p}far"));
        let end = if fell { l.n(&format!("{p}time")) } else { l.run.seconds };
        let t = l.now.min(end);
        let way: Vec<P> = (0..=120).map(|j| near(at(b.at(t * f64::from(j) / 120.0)))).collect();
        trace(g, &way, SIDES[i], 8.0, 0.9);
        let q = *way.last().unwrap_or(&(cx, cy));
        g.shape(&oval(q.0, q.1, 17.0, 17.0), SIDES[i]);
        let gone = l.run.numbers.contains_key(&format!("{p}gone"));
        let words = if fell { "falls down" } else if gone { "never comes back" } else { "comes back around" };
        let y = l.tw(-85.0, -70.0) - (n - 1 - i) as f32 * 0.0 + i as f32 * l.tw(74.0, 0.0);
        let x = l.tw(0.0, (i as f32 - (n as f32 - 1.0) / 2.0) * 520.0);
        let known = l.since(if fell { end } else { l.n("lap") * if gone { 0.35 } else { 1.0 } });
        let text = if known > 0.0 { format!("{}: {words}", words::brief(l.n(&format!("{p}speed")), Unit::Speed)) } else { words::brief(l.n(&format!("{p}speed")), Unit::Speed) };
        tag(g, &text, x, y, l.tw(46.0, 40.0), SIDES[i]);
    }
    head(g, l, None);
}

// ---- bouncing ----

fn bounce(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let n = l.run.bodies.len();
    let h = l.n("height");
    let bottom = l.tw(60.0, 40.0);
    let start = l.tw(-930.0, -640.0);
    let row = (bottom - start) / n as f32;
    wall(g, l.s, 0x35315c, 0x7d72ac);
    let (left, right) = (l.tw(-450.0, -780.0), l.tw(450.0, 780.0));
    let on = l.arg("on", "earth");
    for (i, b) in l.run.bodies.iter().enumerate() {
        let floor = start + row * (i + 1) as f32 - 74.0;
        let k = (row - 190.0) / f(h);
        let p = ["", "b.", "c."][i];
        g.shape(&rect(v.left - 20.0, floor, v.width() + 40.0, if i + 1 == n { v.bottom - floor + 40.0 } else { 74.0 }), if n > 1 { mix(0xe9c98f, SIDES[i], 0.25) } else { 0xe9c98f });
        // the whole story as one line, from left to right
        let x = |t: f64| lerp(left, right, f(t / l.run.seconds));
        let end = l.now.min(b.every * (b.way.len() - 1) as f64);
        let at = |t: f64| (x(t), floor - f(b.at(t).y) * k);
        let pts = (end / l.run.seconds * 1400.0) as usize + 2;
        let way: Vec<P> = (0..=pts).map(|j| at(end * j as f64 / pts as f64)).collect();
        trace(g, &way, [SIDES[0], YELLOW, SIDES[2]][i], 5.0, 0.85);
        dashes(g, (left - 40.0, floor - f(h) * k), (right + 40.0, floor - f(h) * k), 0xffffff, 4.0, 0.6);
        let size = l.tw(84.0, 78.0);
        let q = at(end);
        // it is flat for a moment when it touches the ground
        let near = clamp01(1.0 - f(b.at(end).y) / 0.05) * clamp01(f(b.speed(end)) / 3.0);
        g.at(q.0, q.1, 0.0, 1.0 + 0.25 * near, 1.0 - 0.3 * near, |g| thing(g, l, &b.what, (0.0, -size / 2.0), size, f(end) * 4.0));
        let count = l.run.events.iter().filter(|e| e.who == i && e.t <= l.now).count();
        let name = if on.len() > 1 { l.world(i).name.clone() } else { data::thing(&b.what).map_or(String::new(), |t| t.short.clone()) };
        let done = l.now >= l.n(&format!("{p}time")) - 1e-6;
        tag(g, &format!("{}: {count} bounces", name.to_uppercase()), l.tw(200.0, 480.0), floor - row + 150.0, l.tw(44.0, 42.0), if done { YELLOW } else { CREAM });
    }
    head(g, l, None);
}

// ---- the board with pegs ----

fn galton(g: &Pen, l: &Lab) {
    let run = &l.run;
    let rows = l.n("rows");
    let gap = 0.04;
    let (floor, bottom) = (l.n("floor"), l.n("bottom"));
    let (top, end) = (l.tw(-910.0, -745.0), l.tw(10.0, 60.0));
    let k = (end - top) / f(0.075 - bottom);
    let cx = l.tw(0.0, -160.0);
    let to = |x: f64, y: f64| (cx + f(x) * k, top + f(0.075 - y) * k);
    wall(g, l.s, 0x24506a, 0x3f8f97);
    let half = (rows / 2.0 + 0.5) * gap + 0.012;
    let (a, b) = (to(-half, 0.07), to(half, bottom));
    g.shape(&rrect(a.0 - 22.0, a.1 - 12.0, b.0 - a.0 + 44.0, b.1 - a.1 + 44.0, 26.0), WOOD);
    g.fill(&rrect(a.0, a.1 + 8.0, b.0 - a.0, b.1 - a.1 - 4.0, 12.0), 0xfff4dc);
    // the funnel
    for d in [-1.0, 1.0] {
        let (p, q) = (to(d * half * 0.7, 0.074), to(d * 0.02, 0.045));
        g.seg(p, q, 0x8a5a3b, 12.0);
    }
    for p in run.lines.iter().filter_map(|l| l.first()) {
        if p.0.abs() < half {
            let q = to(p.0, p.1);
            g.fill(&oval(q.0, q.1, f(0.004) * k + 1.0, f(0.004) * k + 1.0), 0x5b6b8a);
        }
    }
    for i in 0..=(rows as usize + 1) {
        let x = (i as f64 - rows / 2.0 - 0.5) * gap;
        g.seg(to(x, floor - 0.004), to(x, bottom), 0x8a5a3b, 7.0);
    }
    let r = f(0.0125) * k;
    for (i, b) in run.bodies.iter().enumerate() {
        // before it is let go, nobody sees it
        if l.now < i as f64 * 0.1 + 0.02 {
            break;
        }
        let p = b.at(l.now);
        let q = to(p.x, p.y);
        let c = SIDES[i % 4];
        if p.y > floor { g.shape(&oval(q.0, q.1, r, r), c) } else { g.fill(&oval(q.0, q.1, f(b.size.0) * k * 0.5, r.min(f(b.size.0) * k * 0.62)), c) }
    }
    let mut full = vec![0usize; rows as usize + 1];
    for e in run.events.iter().filter(|e| e.t <= l.now) {
        let x = run.bodies[e.who].at(run.seconds).x;
        full[((x / gap + rows / 2.0).round().max(0.0) as usize).min(rows as usize)] += 1;
    }
    let sum: usize = full.iter().sum();
    let done = l.since(run.moment);
    if done > 0.2 {
        // the curve of the formula over the pile of the experiment
        let pitch = l.n("pitch");
        let n = rows as i32;
        let part = |i: i32| (1..=i).fold(1.0, |c, j| c * f64::from(n - j + 1) / f64::from(j)) / 2f64.powi(n);
        let pts: Vec<P> = (0..=n).map(|i| to((f64::from(i) - rows / 2.0) * gap, bottom + part(i) * l.n("balls") / 3.0 * pitch)).collect();
        let k = smooth((done - 0.2) / 0.9);
        let c = curve(&pts, false);
        g.inside(&rect(a.0, a.1, (b.0 - a.0) * k, 3000.0), |g| {
            g.line(&c, INK, 15.0);
            g.line(&c, RED, 8.0);
        });
    }
    if done > 0.0 {
        for (i, c) in full.iter().enumerate() {
            let q = to((i as f64 - rows / 2.0) * gap, bottom);
            mark(g, format!("text/{c}"), (q.0 - 12.0, q.1 + 46.0, 24.0, 30.0));
            g.outlined(&c.to_string(), q.0, q.1 + 76.0, Face::Title, 40.0, 0xffffff, INK, 9.0);
        }
    }
    head(g, l, Some(&format!("{sum} balls")));
}

// ---- pendulums ----

fn rainbow(k: f32) -> u32 {
    let c = [0xff5d5d, 0xffa14f, 0xffd84f, 0x7be07b, 0x4fc8e8, 0x6d8cff, 0xc77dff];
    let x = clamp01(k) * 6.0;
    mix(c[x as usize % 7], c[(x as usize + 1).min(6)], x.fract())
}

fn chaos(g: &Pen, l: &Lab) {
    let run = &l.run;
    let n = run.bodies.len() / 2;
    wall(g, l.s, 0x1b1f3f, 0x3a3f73);
    let (cx, cy, k) = (0.0, l.tw(-560.0, -390.0), l.tw(228.0, 168.0));
    let to = |x: f64, y: f64| (cx + f(x) * k, cy - f(y) * k);
    let colour = |i: usize| if n == 2 { [SIDES[0], 0x5fd0ff][i] } else { rainbow(i as f32 / (n - 1) as f32) };
    // the way of the last seconds glows behind the tips
    for i in 0..n {
        let tip = &run.bodies[i * 2 + 1];
        let long = if n > 6 { 0.5 } else { 1.5 };
        for j in 0..10 {
            let (a, b) = (l.now - long * f64::from(j + 1) / 10.0, l.now - long * f64::from(j) / 10.0);
            if b > 0.0 {
                let pts: Vec<P> = (0..=6).map(|q| tip.at((a + (b - a) * f64::from(q) / 6.0).max(0.0))).map(|p| to(p.x, p.y)).collect();
                trace(g, &pts, colour(i), 8.0, 0.8 * (1.0 - j as f32 / 10.0));
            }
        }
    }
    for i in (0..n).rev() {
        let (a, b) = (run.bodies[i * 2].at(l.now), run.bodies[i * 2 + 1].at(l.now));
        let (p, q) = (to(a.x, a.y), to(b.x, b.y));
        let thin = if n > 6 { 5.0 } else { 12.0 };
        g.seg((cx, cy), p, if n > 6 { colour(i) } else { STEEL }, thin);
        g.seg(p, q, if n > 6 { colour(i) } else { STEEL }, thin);
        let r = if n > 6 { 13.0 } else { 26.0 };
        g.shape(&oval(p.0, p.1, r * 0.7, r * 0.7), colour(i));
        g.shape(&oval(q.0, q.1, r, r), colour(i));
    }
    g.shape(&oval(cx, cy, 16.0, 16.0), CREAM);
    let far = if n == 2 {
        let (a, b) = (run.bodies[1].at(l.now), run.bodies[3].at(l.now));
        Some(format!("apart: {}", words::brief((a.x - b.x).hypot(a.y - b.y), Unit::Length)))
    } else {
        Some(format!("{n} pendulums"))
    };
    head(g, l, far.as_deref());
    let late = l.since(run.moment);
    if late > 0.0 && late < 2.4 && n == 2 {
        answer(g, "two different stories", 0.0, l.tw(-20.0, -10.0), 54.0, late, YELLOW);
    }
}

fn wave(g: &Pen, l: &Lab) {
    let run = &l.run;
    let n = run.bodies.len();
    wall(g, l.s, 0x232750, 0x5a4a86);
    let (left, right) = (l.tw(-410.0, -640.0), l.tw(410.0, 640.0));
    let top = l.tw(-880.0, -610.0);
    let k = l.tw(2100.0, 1350.0);
    g.shape(&rrect(left - 60.0, top - 26.0, right - left + 120.0, 36.0, 12.0), WOOD);
    let at = |i: usize| {
        let p = run.bodies[i].at(l.now);
        let x = lerp(left, right, i as f32 / (n - 1) as f32);
        // they swing towards us and away: drawn as down and up
        (x, (x + f(p.x) * k * 0.16, top - f(p.y) * k + f(p.x) * k * 0.95))
    };
    let line: Vec<P> = (0..n).map(|i| at(i).1).collect();
    g.linea(&curve(&line, false), 0xffffff, 7.0, 0.35);
    for i in 0..n {
        let (x, q) = at(i);
        g.linea(&crate::motion::open(&[(x, top + 8.0), q]), CREAM, 3.5, 0.8);
        let c = rainbow(i as f32 / (n - 1) as f32);
        g.shape(&oval(q.0, q.1, l.tw(27.0, 26.0), l.tw(27.0, 26.0)), c);
        g.filla(&oval(q.0 - 8.0, q.1 - 9.0, 7.0, 6.0), 0xffffff, 0.6);
    }
    head(g, l, Some(&format!("{n} pendulums")));
}

fn cradle(g: &Pen, l: &Lab) {
    let run = &l.run;
    let n = run.bodies.len();
    wall(g, l.s, 0x35506e, 0x8fb7c9);
    let k = l.tw(1640.0, 1250.0);
    let top = l.tw(-800.0, -590.0);
    let mid = (n as f64 - 1.0) * 0.02;
    let to = |x: f64, y: f64| (f(x - mid) * k, top - f(y) * k);
    let table = top + 0.36 * k;
    g.shape(&rect(l.s.v.left - 20.0, table, l.s.v.width() + 40.0, l.s.v.bottom - table + 40.0), WOOD);
    let w = f(mid + 0.075) * k;
    for d in [-1.0, 1.0] {
        g.seg((d * w, top), (d * w, table), 0x6b7690, 16.0);
    }
    g.seg((-w, top), (w, top), 0x6b7690, 16.0);
    let heavy = l.s.args.contains_key("heavy");
    let up = l.n("up") as usize;
    for (i, b) in run.bodies.iter().enumerate() {
        let p = b.at(l.now);
        let q = to(p.x, p.y);
        let r = 0.02 * k * if heavy && i < up { 1.22 } else { 1.0 };
        let hang = to(i as f64 * 0.04, 0.0).0;
        g.linea(&crate::motion::open(&[(hang, top), q]), CREAM, 4.0, 0.9);
        let c = if heavy && i < up { 0xe0a84a } else { STEEL };
        g.shape(&oval(q.0, q.1, r, r), c);
        g.filla(&oval(q.0 - r * 0.3, q.1 - r * 0.35, r * 0.28, r * 0.22), 0xffffff, 0.8);
    }
    let last = run.events.iter().rev().find(|e| e.t <= l.now);
    if let Some(e) = last {
        let t = l.since(e.t);
        let q = to((up as f64 - 0.5) * 0.04, -0.3);
        if t < 0.3 {
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                let r = 50.0 + t * 260.0;
                g.linea(&crate::motion::open(&[(q.0 + a.cos() * r, q.1 + a.sin() * r), (q.0 + a.cos() * (r + 34.0), q.1 + a.sin() * (r + 34.0))]), YELLOW, 8.0, 1.0 - t / 0.3);
            }
        }
    }
    let count = run.events.iter().filter(|e| e.t <= l.now).count();
    head(g, l, Some(&format!("{count} knock{}", if count == 1 { "" } else { "s" })));
    let t = l.since(run.moment) - 0.35;
    if t > 0.0 && t < 3.0 {
        answer(g, &format!("{up} in, {} out", l.n("out")), 0.0, table + 110.0, 64.0, t, YELLOW);
    }
}

fn swing(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let (tall, on) = (l.tall(), l.arg("on", "earth"));
    let long = l.n("long");
    let names = if on.len() > 1 { [l.world(0).name.to_uppercase(), l.world(1).name.to_uppercase()] } else { ["IN THE RHYTHM".into(), "OUT OF RHYTHM".into()] };
    for i in 0..2 {
        let (r, cx, bar, k) = if tall {
            let y0 = if i == 0 { v.top } else { -440.0 };
            (Rect::from_ltrb(v.left, y0, v.right, if i == 0 { -439.0 } else { v.bottom }), 0.0, if i == 0 { -910.0 } else { -350.0 }, 120.0)
        } else {
            let x0 = if i == 0 { v.left } else { 0.0 };
            (Rect::from_xywh(x0, v.top, v.width() / 2.0, v.height()), if i == 0 { -450.0 } else { 450.0 }, -500.0, 142.0)
        };
        let reach = f(long) * k;
        let floor = bar + reach + 46.0;
        land(g, l, l.world(i), r, floor, 5 + i as u32);
        g.inside(&rect(r.left, r.top, r.width(), r.height()), |g| {
            for d in [-1.0, 1.0] {
                g.seg((cx + d * 60.0, bar), (cx + d * 130.0, floor + 6.0), 0x8a5a3b, 17.0);
            }
            let b = &l.run.bodies[i];
            let turn = f(b.at(l.now).turn);
            // the widest swing so far
            let best = (0..200).map(|j| b.at(l.now * f64::from(j) / 200.0).turn.abs()).fold(0.0, f64::max);
            let arc: Vec<P> = (0..=30).map(|j| (j as f32 / 15.0 - 1.0) * f(best)).map(|a| (cx + a.sin() * reach, bar + a.cos() * reach)).collect();
            trace(g, &arc, SIDES[i], 12.0, 0.55);
            let seat = (cx + turn.sin() * reach, bar + turn.cos() * reach);
            g.seg((cx - 70.0, bar), (cx + 70.0, bar), 0x8a5a3b, 19.0);
            g.at(cx, bar, -turn.to_degrees(), 1.0, 1.0, |g| {
                for d in [-24.0, 24.0] {
                    g.seg((d, 0.0), (d, reach), CREAM, 5.0);
                }
                g.shape(&rrect(-42.0, reach - 6.0, 84.0, 14.0, 6.0), RED);
                person(g, 0.0, reach + 30.0, 128.0, SIDES[i], 0.35, 0.0);
            });
            let pushes: Vec<f64> = l.run.events.iter().filter(|e| e.who == i && e.t <= l.now).map(|e| e.t).collect();
            // the hand that pushes
            if let Some(t) = pushes.last().map(|t| l.since(*t)).filter(|t| *t < 0.35) {
                let x = seat.0 - 100.0 + 40.0 * out_cubic(t / 0.2);
                arrow(g, (x - 90.0, seat.1 - 40.0), (x, seat.1 - 40.0), YELLOW, 17.0);
            }
            // under the ground line, where nobody swings
            let y = floor + if tall { 50.0 } else { 120.0 };
            tag(g, &names[i], if tall { -330.0 } else { cx }, if tall { y } else { -640.0 }, if tall { 36.0 } else { 44.0 }, SIDES[i]);
            tag(g, &format!("{:.0}°", best.to_degrees()), cx, y, l.tw(54.0, 68.0), if l.now >= l.run.moment { YELLOW } else { CREAM });
            let n = pushes.len().min(l.n("pushes") as usize);
            small(g, &format!("{n} push{}", if n == 1 { "" } else { "es" }), cx + l.tw(240.0, 0.0), y + l.tw(12.0, 86.0));
        });
        if i > 0 {
            if tall { g.seg((v.left, r.top), (v.right, r.top), CREAM, 10.0) } else { g.seg((0.0, v.top), (0.0, v.bottom), CREAM, 10.0) }
        }
    }
    let words = clock::label(l.clock.rate(f64::from(l.s.t)));
    if !words.is_empty() {
        tag(g, &words, 0.0, l.tw(-1112.0, -800.0), 36.0, CREAM);
    }
}

// ---- races and piles ----

fn race(g: &Pen, l: &Lab) {
    let run = &l.run;
    let same = l.s.has("same");
    wall(g, l.s, 0x2a5b52, 0x8fc7a4);
    let wide = f(l.n("wide"));
    let k = l.tw(860.0, 1080.0) / wide;
    let high = run.lines.iter().flatten().map(|p| p.1).fold(0.0, f64::max);
    let low = run.lines.iter().flatten().map(|p| p.1).fold(9.0, f64::min);
    let mid = l.tw(-560.0, -390.0);
    let to = |p: &(f64, f64)| ((f(p.0) - wide / 2.0) * k, mid - f(p.1 - (high + low) / 2.0) * k);
    let names = l.arg("tracks", "line|best|steep");
    let order: Vec<f64> = { let mut t: Vec<f64> = run.events.iter().map(|e| e.t).collect(); t.sort_by(f64::total_cmp); t };
    for (i, line) in run.lines.iter().enumerate() {
        let pts: Vec<P> = line.iter().step_by(20).map(to).collect();
        let c = if same { CREAM } else { SIDES[i] };
        g.line(&crate::motion::open(&pts), INK, 21.0);
        g.line(&crate::motion::open(&pts), c, 13.0);
    }
    // the finish
    if let Some(p) = run.lines.first().and_then(|x| x.last()) {
        let q = to(p);
        g.seg((q.0 + 20.0, q.1 + 26.0), (q.0 + 20.0, q.1 - 150.0), CREAM, 9.0);
        for i in 0..8 {
            g.fill(&rect(q.0 + 24.0 + (i % 4) as f32 * 17.0, q.1 - 150.0 + (i / 4) as f32 * 17.0 , 17.0, 17.0), if (i % 4 + i / 4) % 2 == 0 { INK } else { CREAM });
            g.fill(&rect(q.0 + 24.0 + (i % 4) as f32 * 17.0, q.1 - 116.0 + (i / 4) as f32 * 17.0 , 17.0, 17.0), if (i % 4 + i / 4) % 2 == 0 { INK } else { CREAM });
        }
    }
    for (i, b) in run.bodies.iter().enumerate() {
        let p = b.at(l.now);
        let q = to(&(p.x, p.y));
        let r = 30.0;
        g.at(q.0, q.1 - r - 6.0, f(p.turn).to_degrees() * -1.0, 1.0, 1.0, |g| {
            g.shape(&oval(0.0, 0.0, r, r), SIDES[i]);
            g.fill(&oval(0.0, -r * 0.5, r * 0.26, r * 0.26), CREAM);
        });
        let end = run.events.iter().find(|e| e.who == i).map_or(run.seconds, |e| e.t);
        let hit = l.since(end);
        if !same {
            let place = order.iter().position(|t| *t == end).unwrap_or(0) + 1;
            let name = match names[i].as_str() { "line" => "straight", "best" => "deep curve", "steep" => "steep, then flat", _ => "quarter circle" };
            let words = if hit > 0.0 { format!("{place}. {name}: {:.2} s", end) } else { name.to_string() };
            let y = l.tw(-250.0, -90.0) + if l.tall() { i as f32 * 88.0 } else { 0.0 };
            let x = l.tw(0.0, (i as f32 - (run.bodies.len() as f32 - 1.0) / 2.0) * 560.0);
            tag(g, &words, x, y, l.tw(50.0, 40.0), if hit > 0.0 && place == 1 { YELLOW } else { SIDES[i] });
        }
    }
    if same {
        let hit = l.since(run.moment) - 0.1;
        answer(g, &format!("all at {:.2} s", l.n("quick")), 0.0, l.tw(-200.0, -80.0), 66.0, hit, YELLOW);
    }
    head(g, l, None);
}

fn stack(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let run = &l.run;
    let n = run.bodies.len();
    wall(g, l.s, 0x6a4a6e, 0xe0a58f);
    let wide = l.n("wide");
    let k = (l.tw(560.0, 420.0) / (n as f32 * 0.06)).min(l.tw(1850.0, 1500.0));
    let (edge, top) = (l.tw(-60.0, -100.0), l.tw(-300.0, -170.0));
    let to = |x: f64, y: f64| (edge + f(x) * k, top - f(y) * k);
    let table = WOOD;
    g.shape(&rect(v.left - 20.0, top, edge - v.left + 20.0, 44.0), table);
    g.shape(&rect(edge - 150.0, top + 44.0, 56.0, v.bottom - top), dark(table, 0.18));
    dashes(g, (edge, top - n as f32 * 0.06 * k - 130.0), (edge, v.bottom), 0xffffff, 6.0, 0.7);
    for (i, b) in run.bodies.iter().enumerate().rev() {
        let p = b.at(l.now);
        let (x, y) = to(p.x, p.y);
        let (bw, bh) = (f(b.size.0) * k, f(b.size.1) * k);
        let c = [0xe4483b, 0xf28c38, YELLOW, 0x5a9e4b, TEAL, 0x4f8fe8, 0x7d5ba6][i % 7];
        g.at(x, y, -f(p.turn).to_degrees(), 1.0, 1.0, |g| {
            // books: a cover, pages and a line on the back
            g.shape(&rrect(-bw / 2.0, -bh / 2.0, bw, bh, 9.0), c);
            g.fill(&rect(-bw / 2.0 + bw * 0.06, -bh * 0.3, bw * 0.94 - 3.0, bh * 0.6), 0xfff4dc);
            g.linea(&crate::motion::open(&[(-bw * 0.42, -bh * 0.08), (bw * 0.47, -bh * 0.08)]), INK, 3.0, 0.25);
            g.linea(&crate::motion::open(&[(-bw * 0.42, bh * 0.12), (bw * 0.47, bh * 0.12)]), INK, 3.0, 0.25);
        });
    }
    let first = run.bodies[0].at(l.now);
    let out = first.x + wide / 2.0;
    let fell = l.when(0, &[What::Topple]).is_some_and(|t| l.now > t);
    let y = top - n as f32 * 0.06 * k - 66.0;
    if !fell && out > 0.004 {
        arrow(g, (edge, y), (to(out, 0.0).0, y), CREAM, 10.0);
        let clear = out >= wide;
        tag(g, &format!("{:.2} books", out / wide), (edge + to(out, 0.0).0) / 2.0 + 20.0, y - 62.0, 52.0, if clear { YELLOW } else { CREAM });
    }
    if fell {
        answer(g, &format!("{} too far", words::brief(l.n("more"), Unit::Length)), 0.0, y - 62.0, 62.0, l.since(l.when(0, &[What::Topple]).unwrap_or(0.0)) - 0.3, YELLOW);
    }
    head(g, l, None);
}

/// Two blocks, a wall and a counter.
fn blocks(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let run = &l.run;
    wall(g, l.s, 0x2b2f55, 0x5f6fb0);
    // when the heavy one leaves, the camera moves back
    let right = f(run.bodies[1].at(l.now).x) + f(run.bodies[1].size.0) * 0.5 + 0.3;
    let k = l.tw(150.0, 215.0).min(l.tw(940.0, 1450.0) / right);
    let (x0, floor) = (l.tw(-440.0, -700.0), l.tw(-200.0, -170.0));
    g.shape(&rect(v.left - 20.0, floor, v.width() + 40.0, v.bottom - floor + 40.0), 0xc9d6e8);
    g.shape(&rect(v.left - 20.0, l.tw(-760.0, -560.0), x0 - v.left + 20.0, floor - l.tw(-760.0, -560.0)), 0xe08a5f);
    for (i, b) in run.bodies.iter().enumerate() {
        let p = b.at(l.now);
        let s = f(b.size.0) * k;
        let (x, y) = (x0 + f(p.x) * k, floor);
        g.shape(&rrect(x - s / 2.0, y - s, s, s, 10.0), SIDES[1 - i]);
        g.filla(&rrect(x - s * 0.4, y - s * 0.9, s * 0.2, s * 0.3, 6.0), 0xffffff, 0.3);
        let mass = if i == 0 { 1.0 } else { l.n("mass") };
        tag(g, &format!("{} kg", words::commas(&format!("{mass:.0}"))), x.clamp(v.left + 170.0, v.right - 170.0), y + 66.0 + 84.0 * (1 - i) as f32, 42.0, SIDES[1 - i]);
    }
    let count = run.events.iter().filter(|e| e.t <= l.now).count();
    let last = run.events.iter().rev().find(|e| e.t <= l.now).map_or(9.0, |e| l.since(e.t));
    if last < 0.2 {
        let q = (x0 + f(run.bodies[0].at(l.now).x) * k, floor - 40.0);
        g.glow(q.0, q.1, 120.0, YELLOW, 0.8 * (1.0 - last / 0.2));
    }
    let all = count == run.events.len();
    let size = l.tw(230.0, 190.0) * (1.0 + 0.06 * clamp01(1.0 - last / 0.15));
    g.outlined(&words::commas(&count.to_string()).replace(',', ""), 0.0, l.tw(-650.0, -532.0), Face::Title, size, if all { YELLOW } else { 0xffffff }, INK, 26.0);
    small(g, if count == 1 { "knock" } else { "knocks" }, 0.0, l.tw(-580.0, -482.0));
    head(g, l, None);
}

/// Balls that were dropped on top of each other.
fn tower(g: &Pen, l: &Lab) {
    let run = &l.run;
    let n = run.bodies.len();
    wall(g, l.s, 0x3f5f86, 0xa9cfe0);
    let floor = l.tw(-90.0, -90.0);
    let most = l.n("high").max(l.n("height") * 1.5) * 1.12;
    let room = l.tw(850.0, 560.0);
    let lens = Lens { near: 1.0, far: 1.0 };
    let k = room / lens.px(most);
    let y = |m: f64| floor - lens.px(m) * k;
    g.shape(&rect(l.s.v.left - 20.0, floor, l.s.v.width() + 40.0, l.s.v.bottom - floor + 40.0), 0xe9c98f);
    let mut m = step_of(most, 5.0);
    let every = m;
    let marks: Vec<f64> = if most > 8.0 { vec![1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0] } else { std::iter::from_fn(|| { let r = m; m += every; Some(r) }).take_while(|m| *m < most).collect() };
    for m in marks.into_iter().filter(|m| *m < most) {
        let x = l.tw(-540.0, -960.0);
        height(g, &words::brief(m, Unit::Length), x, y(m));
    }
    let cx = l.tw(-60.0, -120.0);
    let hit = l.since(run.moment);
    for b in &run.bodies {
        let p = b.at(l.now);
        let near = (lens.px(p.y + b.size.1 / 2.0) - lens.px((p.y - b.size.1 / 2.0).max(0.0))) * k;
        let size = near.max(38.0);
        thing(g, l, &b.what, (cx, y((p.y - b.size.1 / 2.0).max(0.0)) - size / 2.0), size, 0.0);
    }
    // the same ball without friends, at its best height
    let alone = y(l.n("alone"));
    if hit > 0.0 {
        let x = l.tw(330.0, 420.0);
        let what = &run.bodies[n - 1].what;
        let up = smooth(hit / 0.6);
        dashes(g, (x - 120.0, alone), (x + 120.0, alone), CREAM, 5.0, 0.9);
        thing(g, l, what, (x, lerp(floor - 24.0, alone - 24.0, up)), 48.0, 0.0);
        small(g, "alone", x, alone - 74.0);
        let high = l.n("high");
        if run.bodies[n - 1].at(l.now).y > high * 0.9 || hit > 1.6 {
            dashes(g, (cx - 160.0, y(high)), (cx + 160.0, y(high)), YELLOW, 6.0, 1.0);
            let words = words::show(high, Unit::Length);
            // beside the ball in wide: above it is no room
            let side = g.text_width(&words, Face::Title, 54.0) / 2.0 + 90.0;
            answer(g, &words, l.tw(cx, cx - side), y(high) - l.tw(74.0, 0.0), 54.0, hit - 0.5, YELLOW);
        }
    }
    puff(g, cx, floor, hit, 130.0, CREAM);
    head(g, l, Some(&words::brief(run.bodies[n - 1].speed(l.now), Unit::Speed)));
}

// ---- elevators and tunnels ----

fn lift(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let run = &l.run;
    let (cabin, man) = (&run.bodies[0], &run.bodies[1]);
    let up = cabin.at(l.now).y;
    let h = l.n("height");
    let lens = Lens { near: (900.0 / h).max(34.0), far: 20.0 };
    let (w, high) = (l.tw(520.0, 430.0), l.tw(660.0, 480.0));
    let (rest, eye) = (l.tw(-110.0, -90.0), l.tw(-270.0, -190.0));
    let floor = (eye + lens.px(up)).max(rest);
    let y = |m: f64| floor - lens.px(m);
    let base = y(up);
    g.vgrad(v, 0x2a2f4d, 0x4a5078);
    // the floors run past
    let every = 4.0;
    let mut drawn = f32::MAX;
    for i in 0..(h / every) as usize + 1 {
        let yy = y(i as f64 * every);
        // far away the floors lie too close to tell them apart
        if yy < v.top - 60.0 || drawn - yy < 34.0 {
            continue;
        }
        drawn = yy;
        if yy > v.bottom + 60.0 {
            continue;
        }
        for d in [-1.0, 1.0] {
            let x = if d < 0.0 { v.left } else { w / 2.0 + 60.0 };
            let long = if d < 0.0 { -w / 2.0 - 60.0 - v.left } else { v.right - x };
            g.fill(&rect(x, yy - 9.0, long, 18.0), 0x8c95b8);
        }
        if yy - y((i + 1) as f64 * every) > 62.0 && yy > l.tw(-890.0, -610.0) && yy < l.tw(100.0, 160.0) {
            small(g, &(i + 1).to_string(), w / 2.0 + l.tw(120.0, 130.0), yy - 24.0);
        }
    }
    for d in [-1.0, 1.0] {
        g.seg((d * (w / 2.0 + 44.0), v.top), (d * (w / 2.0 + 44.0), v.bottom), 0x9aa3c4, 14.0);
    }
    if floor < v.bottom {
        g.shape(&rect(v.left - 20.0, floor + 8.0, v.width() + 40.0, v.bottom - floor + 40.0), 0x6d6472);
    }
    let cut = l.when(0, &[What::Break]).unwrap_or(0.0);
    let (free, hit) = (l.since(cut), l.since(l.when(0, &[What::Hit]).unwrap_or(1e9)));
    let top = base - high;
    if free < 0.0 {
        g.seg((0.0, v.top), (0.0, top), 0xe4e8f4, 13.0);
    } else {
        let q = (l.s.t * 21.0).sin() * 20.0;
        g.line(&curve(&[(0.0, top), (10.0 + q, top - 50.0), (-8.0 - q, top - 100.0), (q, top - 140.0)], false), 0xe4e8f4, 13.0);
        g.linea(&crate::motion::open(&[(0.0, v.top), (0.0, (v.top + 260.0 - free * 500.0).max(v.top))]), 0xe4e8f4, 13.0, 1.0);
    }
    let bang = if hit > 0.0 { 1.0 - 0.16 * out_cubic(hit / 0.12) } else { 1.0 };
    let falling = free > 0.0 && hit < 0.0;
    let shiver = if falling { (l.s.t * 47.0).sin() * 3.0 } else { 0.0 };
    g.at(shiver, base, 0.0, 1.0, bang, |g| {
        g.shape(&rrect(-w / 2.0, -high, w, high, 18.0), 0xb98a5a);
        g.fill(&rrect(-w / 2.0 + 22.0, -high + 22.0, w - 44.0, high - 44.0, 10.0), 0xfff0cf);
        g.shape(&rrect(w / 2.0 - 92.0, -high * 0.62, 46.0, 130.0, 8.0), STEEL);
        for i in 0..6 {
            g.fill(&oval(w / 2.0 - 80.0 + 22.0 * (i % 2) as f32, -high * 0.62 + 26.0 + 38.0 * (i / 2) as f32, 8.0, 8.0), if i == 3 { YELLOW } else { 0x7a849c });
        }
        // the scale he stands on tells his weight
        g.shape(&rrect(-120.0, -50.0, 190.0, 26.0, 8.0), 0x5b6b8a);
        let lift = f(man.at(l.now).y - up) * high / 2.4;
        let float = if falling { 9.0 + 7.0 * (l.s.t * 4.0).sin() } else { 0.0 };
        let feet = -50.0 - lift - float;
        let scared = if free > 0.0 { 1.0 } else { 0.0 };
        if hit < 0.05 {
            person(g, -26.0, feet, high * 0.56, 0x2a9d8f, scared, if falling { 5.0 * (l.s.t * 5.0).sin() } else { 0.0 });
        } else {
            // a drawing: he is only shorter now, and sees stars
            g.at(-26.0, -50.0, 0.0, 1.25, 0.62, |g| person(g, 0.0, 0.0, high * 0.56, 0x2a9d8f, 0.1, 0.0));
            for i in 0..5 {
                let q = l.s.t * 4.0 + i as f32 * TAU / 5.0;
                g.fill(&star(-26.0 + q.cos() * 110.0, -high * 0.45 + q.sin() * 26.0, 17.0), YELLOW);
            }
        }
    });
    let weigh = if falling { 0.0 } else { l.n("weight") };
    if hit < 0.0 {
        tag(g, &format!("scale: {:.0} lb", weigh * 2.204_62), 0.0, base - high + 84.0, 50.0, if falling { YELLOW } else { 0xffffff });
    }
    puff(g, 0.0, floor, hit, 480.0, CREAM);
    let speed = if hit > 0.0 { l.n("speed") } else { cabin.speed(l.now) };
    head(g, l, Some(&words::show(speed, Unit::Speed)));
    let jump = l.n("jump");
    if hit > 0.0 && jump > 0.0 {
        answer(g, &words::sum(l.n("speed"), jump, Unit::Speed), 0.0, l.tw(-880.0, -600.0), 62.0, hit - 0.3, YELLOW);
    }
}

fn tunnel(g: &Pen, l: &Lab) {
    let v = l.s.v;
    let run = &l.run;
    g.vgrad(v, 0x0f1430, 0x2b2f5c);
    stars(g, v, l.s.t, 21);
    let on = l.arg("on", "earth");
    let to = l.arg("to", "");
    let two = on.len() > 1;
    let most = on.iter().map(|w| data::world(w).radius).fold(0.0, f64::max);
    for i in 0..if two { on.len().min(2) } else { 1 } {
        let w = l.world(i);
        let full = if two { l.tw(250.0, 250.0) } else { l.tw(420.0, 300.0) };
        let r = full * f(w.radius / most).max(0.3);
        let (cx, cy) = if !two { (0.0, l.tw(-470.0, -340.0)) } else if l.tall() { (0.0, [-640.0, -190.0][i]) } else { ([-420.0, 420.0][i], -340.0) };
        let layers: &[(f32, u32)] = if w.id == "earth" { &[(1.0, 0x5a9e4b), (0.965, 0x9a5b43), (0.86, 0xc8553d), (0.55, 0xf28c38), (0.2, 0xffe27a)] } else { &[(1.0, 0xb9b7b2), (0.95, 0x9a96a0), (0.7, 0x857f8c), (0.25, 0xd9a86a)] };
        g.glow(cx, cy, r * 1.35, if w.id == "earth" { 0x7fc6ff } else { 0xffffff }, 0.35);
        for (k, c) in layers {
            if *k == 1.0 { g.shape(&oval(cx, cy, r, r), *c) } else { g.fill(&oval(cx, cy, r * k, r * k), *c) }
        }
        // the tunnels of this world
        for (j, b) in run.bodies.iter().enumerate().filter(|(j, _)| if two { *j == i } else { true }) {
            let ends = (b.way[0], *b.way.last().unwrap_or(&b.way[0]));
            let tilt = if ends.0.y.abs() < 1e-6 { 90.0f32 } else { 0.0 };
            g.at(cx, cy, tilt - if to[0].is_empty() { 0.0 } else { 18.0 }, 1.0, 1.0, |g| {
                let q = |p: studio_sim::Pose| (f(p.x) * r, f(p.y) * -r);
                let (a, z) = (q(ends.0), q(ends.1));
                g.seg(a, z, INK, 42.0);
                g.seg(a, z, 0x232a4a, 32.0);
                let now = l.now.min(b.every * (b.way.len() - 1) as f64);
                let p = q(b.at(now));
                g.seg(a, p, SIDES[j], 10.0);
                g.shape(&rrect(p.0 - 32.0, p.1 - 21.0, 64.0, 42.0, 20.0), SIDES[j]);
                g.fill(&oval(p.0 + 10.0, p.1, 11.0, 11.0), 0xd7f2ff);
                if let Some((from, goal)) = to.get(j).and_then(|t| t.split_once('-')) {
                    small(g, &title(from), a.0, a.1 - 46.0);
                    small(g, &title(goal), z.0, z.1 - 46.0);
                }
            });
        }
        if two {
            let p = ["", "b."][i];
            let end = l.n(&format!("{p}time"));
            let hit = l.since(end);
            tag(g, &w.name.to_uppercase(), if l.tall() { -390.0 } else { cx }, if l.tall() { cy - 150.0 } else { cy - full - 60.0 }, 42.0, SIDES[i]);
            answer(g, &words::show(end, Unit::Seconds), if l.tall() { 380.0 } else { cx }, if l.tall() { cy } else { cy + full + 90.0 }, 54.0, hit, YELLOW);
        }
    }
    let speed = run.bodies.first().map_or(0.0, |b| b.speed(l.now)) * l.world(0).radius;
    head(g, l, Some(&words::show(speed, Unit::Speed)));
    let hit = l.since(l.n("time"));
    if !two && hit > 0.0 {
        answer(g, &words::show(l.n("time"), Unit::Seconds), 0.0, l.tw(20.0, 20.0), 70.0, hit, YELLOW);
    }
}

fn title(s: &str) -> String {
    s.split(' ').map(|w| w[..1].to_uppercase() + &w[1..]).collect::<Vec<_>>().join(" ")
}
