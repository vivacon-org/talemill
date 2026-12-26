//! Sets that explain physics, maths, football and music. They move by the real
//! rules (domain/physics.rs): a ball falls as fast as it does there, and a tangent
//! has the slope of its curve.
use crate::backgrounds::Set;
use crate::gfx::*;
use crate::world::{arrow, note, small, space, tag};
use std::f32::consts::{PI, TAU};
use studio_domain::physics::{HEIGHTS, WORLDS, fall_time, formation, metres, paper, ring_road, shared_birthday};

const SOFT: u32 = 0xcfd6ea;
const TEAM: u32 = 0xe5483f;
const OTHER: u32 = 0x3f7fe0;
const GREEN: u32 = 0x7be0a5;
const CORAL: u32 = 0xff7d5c;

/// "62 km/h", or in miles for people who drive in miles.
fn pace(s: &Set, kmh: f32) -> String {
    if s.has("mph") { format!("{:.0} mph", kmh * 0.621_371) } else { format!("{kmh:.0} km/h") }
}

pub fn draw(g: &Pen, name: &str, s: &Set) {
    // "from": the first picture of a video starts in the middle of the movement
    let s = &Set { t: s.t + s.f("from", 0.0), ..*s };
    match (name, s.s("show")) {
        ("fall", "sheet") => sheet(g, s),
        ("fall", "feather") => feather(g, s),
        ("fall", "lift") => lift(g, s),
        ("fall", "cat") => falling_cat(g, s),
        ("fall", _) => fall(g, s),
        ("curve", "coaster") => coaster(g, s),
        ("curve", "zoom") => zoom(g, s),
        ("curve", _) => car(g, s),
        ("kick", "angles") => angles(g, s),
        ("kick", "spin") => spin(g, s),
        ("kick", _) => bend(g, s),
        ("pitch", what) => pitch(g, s, what),
        ("wave", "string") => string(g, s),
        ("wave", what) => waves(g, s, what),
        ("wheel", "sine") => sine(g, s),
        ("wheel", _) => pi(g, s),
        ("double", "chess") => chess(g, s),
        ("double", _) => folds(g, s),
        ("chance", _) => chance(g, s),
        ("traffic", _) => traffic(g, s),
        ("birthday", _) => birthday(g, s),
        _ => swing(g, s),
    }
}

/// Left, top, width, height of the part of the stage that is free for a drawing.
fn room(s: &Set) -> (f32, f32, f32, f32) {
    if s.tall { (-480.0, -1080.0, 960.0, 1060.0) } else { (-800.0, -770.0, 1600.0, 680.0) }
}

/// A calm wall with a square grid, for graphs.
fn wall(g: &Pen, s: &Set, top: u32, bottom: u32) {
    let v = s.v;
    g.vgrad(v, top, bottom);
    let step = 80.0;
    let mut x = (v.left / step).floor() * step;
    while x < v.right {
        g.linea(&curve(&[(x, v.top), (x, v.bottom)], false), 0xffffff, 2.0, 0.07);
        x += step;
    }
    let mut y = (v.top / step).floor() * step;
    while y < v.bottom {
        g.linea(&curve(&[(v.left, y), (v.right, y)], false), 0xffffff, 2.0, 0.07);
        y += step;
    }
}

/// A line through many points; the pen's curve would round it too much.
fn trace(g: &Pen, pts: &[(f32, f32)], c: u32, w: f32) {
    if pts.len() > 1 {
        g.line(&open(pts), c, w);
    }
}

pub fn open(pts: &[(f32, f32)]) -> skia_safe::Path {
    let mut d = format!("M{:.1} {:.1}", pts[0].0, pts[0].1);
    for p in &pts[1..] {
        d += &format!("L{:.1} {:.1}", p.0, p.1);
    }
    svg(&d)
}

fn dashed(g: &Pen, a: (f32, f32), b: (f32, f32), c: u32, w: f32, alpha: f32) {
    let n = ((b.0 - a.0).hypot(b.1 - a.1) / 34.0).max(1.0) as i32;
    let at = |k: f32| (lerp(a.0, b.0, k), lerp(a.1, b.1, k));
    for i in 0..n {
        g.linea(&open(&[at(i as f32 / n as f32), at((i as f32 + 0.55) / n as f32)]), c, w, alpha);
    }
}

fn football(g: &Pen, x: f32, y: f32, r: f32, turn: f32) {
    let ball = oval(x, y, r, r);
    g.shape(&ball, 0xffffff);
    g.inside(&ball, |g| {
        for i in 0..6 {
            let (a, d) = if i == 5 { (0.0, 0.0) } else { (turn + i as f32 * TAU / 5.0, r * 0.86) };
            let c = (x + a.cos() * d, y + a.sin() * d);
            let p: Vec<_> = (0..5).map(|k| { let q = turn + PI / 5.0 * if i == 5 { 0.0 } else { 1.0 } + k as f32 * TAU / 5.0; (c.0 + q.cos() * r * 0.33, c.1 + q.sin() * r * 0.33) }).collect();
            g.fill(&poly(&p), 0x23262f);
            if i < 5 {
                g.seg((x + a.cos() * r * 0.3, y + a.sin() * r * 0.3), (x + a.cos() * r * 0.6, y + a.sin() * r * 0.6), 0x23262f, r * 0.07);
            }
        }
    });
}

fn apple(g: &Pen, x: f32, y: f32, r: f32) {
    g.shape(&svg(&format!("M{x} {} C{} {} {} {} {} {y} C{} {} {} {} {x} {} C{} {} {} {} {} {y} C{} {} {} {} {x} {} Z", y - r * 0.62, x + r * 0.5, y - r * 1.15, x + r * 1.15, y - r * 0.75, x + r, x + r * 0.95, y + r * 0.7, x + r * 0.4, y + r * 1.1, y + r * 0.86, x - r * 0.4, y + r * 1.1, x - r * 0.95, y + r * 0.7, x - r, x - r * 1.15, y - r * 0.75, x - r * 0.5, y - r * 1.15, y - r * 0.62)), 0xe5483f);
    g.filla(&oval(x - r * 0.42, y - r * 0.28, r * 0.2, r * 0.3), 0xffffff, 0.5);
    g.seg((x, y - r * 0.62), (x + r * 0.14, y - r * 1.1), 0x6b4a2f, r * 0.13);
    g.shape(&svg(&format!("M{} {} q{} {} {} {} q{} {} {} {} Z", x + r * 0.14, y - r * 0.95, r * 0.25, -r * 0.45, r * 0.7, -r * 0.35, -r * 0.2, r * 0.5, -r * 0.7, r * 0.35)), 0x6cab4f);
}

// ---- gravity ----

fn fall(g: &Pen, s: &Set) {
    let v = s.v;
    let on: Vec<_> = s.s("on").split('|').filter_map(|n| WORLDS.iter().find(|w| w.0 == n)).collect();
    let on = if on.is_empty() { vec![&WORLDS[0], &WORLDS[1]] } else { on };
    let h = s.f("h", 10.0);
    let slowest = on.iter().map(|w| fall_time(w.1, h)).fold(0.0, f32::max);
    // the fall is shown in real time, again and again
    let t = (s.t - 0.7).rem_euclid(slowest + 2.2);
    let t = if s.t < 0.7 { 0.0 } else { t };
    let (w, n) = (v.width() / on.len() as f32, on.len());
    let (top, floor) = if s.tall { (-900.0, -90.0) } else { (-640.0, -90.0) };
    for (i, p) in on.iter().enumerate() {
        let x0 = v.left + w * i as f32;
        let x = x0 + w / 2.0;
        g.fill(&rect(x0, v.top, w + 1.0, v.height()), p.2);
        if p.0 == "Moon" {
            for k in 0..26 {
                g.filla(&oval(x0 + rnd(3, k) * w, v.top + rnd(4, k) * v.height() * 0.8, 3.0, 3.0), 0xffffff, 0.8);
            }
        } else {
            for k in 0..3 {
                let y = top + 130.0 + k as f32 * 230.0;
                g.filla(&rrect(x0 + rnd(6, k + i as u32 * 7) * w * 0.5, y, w * 0.42, 34.0, 17.0), 0xffffff, 0.22);
            }
        }
        g.shape(&rect(x0 - 4.0, floor, w + 8.0, v.bottom - floor + 40.0), p.3);
        for k in 0..7 {
            g.filla(&oval(x0 + rnd(8, k + 9 * i as u32) * w, floor + 50.0 + rnd(9, k) * 420.0, 34.0, 11.0), 0x1a1420, 0.12);
        }
        let end = fall_time(p.1, h);
        let y = |t: f32| lerp(top, floor - 44.0, (t / end).min(1.0).powi(2));
        // where it was at every fifth of a second: the gaps grow
        let mut k = 0.0;
        while k < t.min(end) {
            g.filla(&oval(x, y(k), 13.0, 13.0), 0xffffff, 0.75);
            k += 0.2;
        }
        g.seg((x - 74.0, top + 52.0), (x + 74.0, top + 52.0), 0x6b4a2f, 13.0);
        apple(g, x, y(t) - if t > end { ((t - end) * 7.0).sin().abs() * 26.0 * (1.0 - (t - end)).max(0.0) } else { 0.0 }, 42.0);
        tag(g, p.0, x, top - 72.0, if n > 3 { 38.0 } else { 46.0 }, CREAM);
        let now = t.min(end);
        let done = t >= end;
        let size = if done { 54.0 + 20.0 * (1.0 - clamp01((t - end) / 0.25)) } else { 46.0 };
        tag(g, &format!("{now:.1} s"), x, floor + 66.0, size, if done { YELLOW } else { 0xffffff });
        if i > 0 {
            g.seg((x0, v.top), (x0, v.bottom), CREAM, 10.0);
        }
    }
    tag(g, &format!("{h:.0} meters, without air"), 0.0, top - if s.tall { 170.0 } else { 134.0 }, 34.0, 0xffffff);
}

/// The same ball and feather, once in air and once without.
fn feather(g: &Pen, s: &Set) {
    let v = s.v;
    let (top, floor) = if s.tall { (-900.0, -110.0) } else { (-640.0, -110.0) };
    let h = 5.0;
    let end = fall_time(9.81, h);
    let t = if s.t < 0.8 { 0.0 } else { (s.t - 0.8) % 5.4 };
    // the feather soon stops getting faster: about 1.3 meters per second
    let soft = |t: f32| { let vt = 1.3; let k = 9.81 / vt; (vt * t - vt / k * (1.0 - (-k * t).exp())) / h };
    for (i, name) in ["WITH AIR", "NO AIR"].iter().enumerate() {
        let x0 = if i == 0 { v.left } else { 0.0 };
        let w = if i == 0 { -v.left } else { v.right };
        g.fill(&rect(x0, v.top, w, v.height()), if i == 0 { 0x9ad4ea } else { 0x232a4a });
        g.shape(&rect(x0 - 4.0, floor, w + 8.0, v.bottom - floor + 30.0), if i == 0 { 0x7db05e } else { 0x565f85 });
        let c = (if i == 0 { -1.0 } else { 1.0 }) * if s.tall { 270.0 } else { 440.0 };
        if i == 0 {
            for k in 0..16 {
                let y = floor - ((s.t * 34.0 + k as f32 * 61.0) % (floor - top + 60.0));
                let x = c - 210.0 + rnd(5, k) * 420.0;
                g.linea(&curve(&[(x, y), (x + 20.0, y - 12.0), (x + 44.0, y), (x + 66.0, y - 10.0)], false), 0xffffff, 5.0, 0.5);
            }
        }
        let at = |k: f32| lerp(top, floor - 46.0, k.min(1.0));
        let ball = (t / end).powi(2);
        let f = if i == 0 { soft(t).min(1.0) } else { ball };
        g.shape(&oval(c - 100.0, at(ball), 46.0, 46.0), 0x3b3f52);
        g.filla(&oval(c - 116.0, at(ball) - 16.0, 12.0, 12.0), 0xffffff, 0.6);
        let sway = if i == 0 && f < 1.0 { (t * 3.4).sin() } else { 0.0 };
        g.at(c + 100.0 + sway * 38.0, at(f), sway * 24.0 - 18.0, 1.0, 1.0, |g| {
            g.shape(&svg("M-70 22 C-40 -34 30 -44 78 -26 C52 6 -6 34 -70 22 Z"), 0xfdf6e6);
            g.seg((-92.0, 34.0), (58.0, -18.0), 0xb7a98f, 5.0);
        });
        tag(g, name, c, top - 74.0, 48.0, CREAM);
        if t >= end && i == 1 || f >= 1.0 {
            tag(g, if i == 1 { "together!" } else { "much later" }, c, floor - 176.0, 46.0, YELLOW);
        }
    }
    g.seg((0.0, v.top), (0.0, v.bottom), CREAM, 12.0);
}

/// Everything in the falling cabin falls with it: that is what floating is.
fn lift(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x1c2442, 0x3a4670);
    let (cx, cy, w, h) = if s.tall { (0.0, -560.0, 560.0, 760.0) } else { (0.0, -420.0, 620.0, 580.0) };
    let cut = s.f("cut_at", 2.6);
    let fall = (s.t - cut).max(0.0);
    let speed = (fall * 9.81).min(60.0);
    // the shaft runs past
    let y0 = -(fall * fall * 240.0).min(fall * 1500.0);
    for side in [-1.0, 1.0] {
        let x = cx + side * (w / 2.0 + 70.0);
        g.seg((x, v.top), (x, v.bottom), 0x8c95b8, 16.0);
        for k in 0..24 {
            let y = v.top + (y0 + k as f32 * 150.0).rem_euclid(v.height() + 150.0);
            g.fill(&rect(x - 34.0, y, 68.0, 18.0), 0x6c76a0);
        }
    }
    if fall == 0.0 { g.seg((cx, v.top), (cx, cy - h / 2.0), 0xd9deee, 12.0) } else {
        g.seg((cx, cy - h / 2.0), (cx + 16.0 * (s.t * 20.0).sin(), cy - h / 2.0 - 90.0), 0xd9deee, 12.0);
    }
    g.shape(&rrect(cx - w / 2.0, cy - h / 2.0, w, h, 22.0), 0xf3e3c0);
    g.fill(&rrect(cx - w / 2.0 + 24.0, cy - h / 2.0 + 24.0, w - 48.0, h - 48.0, 12.0), 0xfff7e2);
    let up = smooth(fall / 1.4);
    let floor = cy + h / 2.0 - 26.0;
    let drift = |k: f32| up * (1.0 + 0.12 * (s.t * 1.7 + k).sin());
    // a person, a cup, an apple and a scale
    let py = floor - 128.0 - drift(0.0) * 150.0;
    g.at(cx - 40.0, py, up * 11.0 * (s.t * 0.9).sin(), 1.0, 1.0, |g| {
        let q = up * 26.0;
        for d in [-1.0, 1.0] {
            g.limb(&curve(&[(d * 22.0, 40.0), (d * (26.0 + q), 88.0 - q * 0.6), (d * (24.0 + q * 0.5), 126.0 - q)], false), 0x3b4a7a, 30.0);
            g.limb(&curve(&[(d * 40.0, -34.0), (d * (74.0 + q), 4.0 - q * 2.2), (d * (66.0 + q * 2.0), 44.0 - q * 4.4)], false), 0x2a9d8f, 25.0);
        }
        g.shape(&rrect(-48.0, -66.0, 96.0, 118.0, 36.0), 0x2a9d8f);
        g.shape(&oval(0.0, -116.0, 56.0, 58.0), 0xf0c39c);
        g.shape(&svg("M-58 -122 C-62 -190 62 -190 58 -122 C40 -146 -30 -150 -58 -122 Z"), 0x5a3b28);
        g.fill(&oval(-20.0, -112.0, 6.0, 8.0 + up * 3.0), INK);
        g.fill(&oval(20.0, -112.0, 6.0, 8.0 + up * 3.0), INK);
        g.fill(&oval(0.0, -86.0, 9.0 + up * 5.0, 4.0 + up * 11.0), 0x8a2f2f);
    });
    apple(g, cx + 160.0 + up * 20.0, floor - 44.0 - drift(2.0) * 330.0, 38.0);
    g.at(cx + 170.0, floor - 40.0 - drift(4.0) * 120.0, up * 40.0 * (s.t * 0.7).sin(), 1.0, 1.0, |g| {
        if up < 0.05 { return }
        g.shape(&rrect(-34.0, -34.0, 68.0, 64.0, 12.0), 0xe8894a);
    });
    let words = if fall == 0.0 { "standing still".into() } else { format!("falling: {}", pace(s, speed * 3.6)) };
    tag(g, &words, cx, cy - h / 2.0 - if s.tall { 120.0 } else { 56.0 }, 48.0, if fall == 0.0 { CREAM } else { YELLOW });
}

/// A heavy ball bends the sheet; the small one rolls around the dent.
/// A cat that falls on its back turns its two halves one after the other: the
/// half with its legs pulled in turns far, the half with its legs out only a little.
fn falling_cat(g: &Pen, s: &Set) {
    let v = s.v;
    let t = s.t % 9.0;
    g.vgrad(v, 0x8fd3f2, 0xf6e6cf);
    // the wall of a house runs up while the cat falls
    let down = 1.0 - smooth((t - 6.2) / 1.0);
    let run = t.min(6.7) * 520.0;
    let edge = v.right - v.width() * if s.tall { 0.17 } else { 0.24 };
    g.shape(&rect(edge, v.top - 20.0, v.right - edge + 40.0, v.height() + 40.0), 0xd98a63);
    for i in 0..9 {
        let y = v.bottom + 200.0 - (run + i as f32 * 330.0) % 2970.0;
        g.shape(&rrect(edge + 46.0, y, 150.0, 190.0, 10.0), 0xffe9a8);
        g.seg((edge + 121.0, y), (edge + 121.0, y + 190.0), 0xb86a49, 9.0);
    }
    for i in 0..14 {
        let y = v.bottom - (run * (1.5 + rnd(5, i)) + rnd(6, i) * 2000.0) % (v.height() + 300.0);
        g.linea(&open(&[(v.left + rnd(7, i) * (edge - v.left), y), (v.left + rnd(7, i) * (edge - v.left), y + 150.0)]), 0xffffff, 7.0, 0.55 * down);
    }
    let floor = lerp(v.bottom + 500.0, -80.0, smooth((t - 5.9) / 0.9));
    g.shape(&rect(v.left - 20.0, floor, v.width() + 40.0, 1200.0), 0x7db05e);
    let k = |a: f32, b: f32| smooth((t - a) / (b - a));
    // degrees from "legs down": the numbers of the two steps
    let front = 180.0 - 90.0 * k(1.0, 1.9) + 10.0 * k(2.2, 3.1) - 90.0 * k(3.4, 4.3) - 10.0 * k(4.6, 5.3);
    let back = 180.0 + 10.0 * k(1.0, 1.9) - 90.0 * k(2.2, 3.1) + 10.0 * k(3.4, 4.3) - 110.0 * k(4.6, 5.5);
    let first = (k(0.6, 1.0) - k(1.9, 2.2)) + (k(3.1, 3.4) - k(4.3, 4.6));
    let second = (k(1.9, 2.2) - k(3.1, 3.4)) + (k(4.3, 4.6) - k(5.5, 5.9));
    let (x, big) = if s.tall { (-90.0, 1.75) } else { (-150.0, 1.35) };
    let mid = if s.tall { -640.0 } else { -430.0 };
    let land = smooth((t - 6.4) / 0.45).powi(2);
    let squash = if t > 6.85 { 0.16 * (-(t - 6.85) * 7.0).exp() * ((t - 6.85) * 22.0).cos() } else { 0.0 };
    let y = lerp(mid + (t * 2.0).sin() * 12.0, floor.min(-80.0) - 108.0 * big, land);
    let fur = 0x7d7a8c;
    let half = |g: &Pen, roll: f32, long: f32, head: bool, turn: f32| {
        let side = if head { -1.0 } else { 1.0 };
        let r = 56.0;
        let legs = |g: &Pen, near: bool| {
            for (i, a) in [-26.0f32, 26.0].iter().enumerate() {
                let q = (roll + a).to_radians();
                if (q.sin() >= 0.0) != near {
                    continue;
                }
                let foot = side * (52.0 + 26.0 * i as f32 * long);
                let end = r + 74.0 * long;
                g.limb(&curve(&[(side * 58.0, q.cos() * r * 0.5), (side * 58.0 + (foot - side * 58.0) * 0.5 + side * 16.0 * (1.0 - long), q.cos() * (r + end) * 0.45), (foot, q.cos() * end)], false), if near { fur } else { dark(fur, 0.18) }, 27.0);
                g.fill(&oval(foot, q.cos() * end, 16.0, 13.0), CREAM);
            }
        };
        g.at(0.0, 0.0, turn, 1.0, 1.0, |g| {
            legs(g, false);
            if !head {
                g.limb(&curve(&[(104.0, 0.0), (168.0, -26.0 - 14.0 * (t * 5.0).sin()), (206.0, -90.0 + 26.0 * (t * 5.0).cos())], false), fur, 22.0);
            }
            let body = rrect(if head { -124.0 } else { -14.0 }, -r, 138.0, r * 2.0, 50.0);
            g.shape(&body, fur);
            g.inside(&body, |g| {
                let q = roll.to_radians();
                for i in 0..3 {
                    let sx = side * (28.0 + 32.0 * i as f32);
                    g.seg((sx, -q.cos() * r * 1.05), (sx, -q.cos() * r * 0.45), dark(fur, 0.35), 11.0);
                }
                // the belly, where it can be seen
                if q.sin() > -0.95 {
                    g.fill(&oval(side * 55.0, q.cos() * r, 66.0, (18.0 + 26.0 * q.sin().max(0.0)).max(6.0)), CREAM);
                }
            });
            legs(g, true);
            if head {
                g.at(-150.0, -14.0 * roll.to_radians().cos(), -roll, 1.0, 1.0, |g| {
                    for m in [-1.0f32, 1.0] {
                        g.shape(&poly(&[(m * 58.0, -18.0), (m * 60.0, -88.0), (m * 12.0, -52.0)]), fur);
                        g.fill(&poly(&[(m * 48.0, -34.0), (m * 50.0, -70.0), (m * 26.0, -50.0)]), 0xe9a9ae);
                    }
                    g.shape(&oval(0.0, 0.0, 70.0, 58.0), fur);
                    g.fill(&oval(0.0, 26.0, 32.0, 22.0), CREAM);
                    for m in [-1.0f32, 1.0] {
                        g.shape(&oval(m * 28.0, -8.0, 19.0, 21.0), 0xffffff);
                        let wide = if t < 5.6 { 11.0 } else { 7.0 };
                        g.fill(&oval(m * 26.0, -6.0, wide, wide + 2.0), 0x1f1c2b);
                        for w in [-1.0f32, 1.0] {
                            g.seg((m * 34.0, 22.0 + w * 4.0), (m * 82.0, 18.0 + w * 12.0), INK, 3.0);
                        }
                    }
                    g.fill(&poly(&[(-8.0, 14.0), (8.0, 14.0), (0.0, 24.0)]), 0xe07a86);
                });
            }
        });
    };
    let bent = 17.0 * (first + second).min(1.0);
    let (lf, lb) = (1.0 - 0.72 * first, 1.0 - 0.72 * second);
    g.at(x, y, 0.0, big * (1.0 + squash), big * (1.0 - squash), |g| {
        half(g, back, lb, false, bent);
        half(g, front, lf, true, -bent);
    });
    let step = |g: &Pen, on: f32, a: &str, b: &str| {
        if on > 0.3 {
            let at = if s.tall { mid + 310.0 } else { mid + 250.0 };
            let size = if s.tall { 42.0 } else { 36.0 };
            let (dx, up) = if s.tall { (205.0, 0.0) } else { (260.0, 0.0) };
            tag(g, a, x - dx, at, size, YELLOW);
            tag(g, b, x + dx, at + up, size, CREAM);
        }
    };
    step(g, first, "front: 90\u{b0}", "back: 10\u{b0}");
    step(g, second, "front: 10\u{b0}", "back: 90\u{b0}");
    if t > 6.9 {
        tag(g, "feet first!", x, y - 260.0 * big * 0.8, 50.0, YELLOW);
    }
    small(g, "slow motion", x, note(s));
}

fn sheet(g: &Pen, s: &Set) {
    space(g, s);
    let (cy, w, tilt) = if s.tall { (-560.0, 1500.0, 0.58) } else { (-420.0, 1900.0, 0.42) };
    let sink = smooth((s.t - 0.8) / 1.6) * s.f("mass", 1.0);
    let depth = |x: f32, y: f32| 330.0 * sink / (1.0 + (x * x + y * y) / 26000.0).sqrt();
    let at = |x: f32, y: f32| { let k = 1.0 / (1.0 - y * 0.00022); (x * k, cy + y * tilt * k + depth(x, y)) };
    let n = 20;
    for i in 0..=n {
        let a = (i as f32 / n as f32 - 0.5) * w;
        for flip in [false, true] {
            let pts: Vec<_> = (0..=60).map(|j| { let b = (j as f32 / 60.0 - 0.5) * w; if flip { at(a, b) } else { at(b, a) } }).collect();
            g.linea(&open(&pts), 0x7cc3ff, 3.6, 0.62);
        }
    }
    let r = 92.0;
    let (bx, by) = at(0.0, 0.0);
    let q = s.t * 1.5;
    // an ellipse that slowly turns
    let d = 330.0 / (1.0 + 0.24 * (q * 0.93).cos());
    let (mx, my) = (q.cos() * d, q.sin() * d);
    let ball = |g: &Pen| {
        let (x, y) = at(mx, my);
        g.shape(&oval(x, y - 20.0, 25.0, 25.0), 0xd9d6cf);
        g.filla(&oval(x - 8.0, y - 28.0, 8.0, 8.0), 0xffffff, 0.8);
    };
    for k in 1..26 {
        let q = q - k as f32 * 0.055;
        let d = 330.0 / (1.0 + 0.24 * (q * 0.93).cos());
        let (x, y) = at(q.cos() * d, q.sin() * d);
        g.filla(&oval(x, y - 16.0, 8.0, 8.0), YELLOW, 0.65 * (1.0 - k as f32 / 26.0));
    }
    if my < 0.0 {
        ball(g);
    }
    let top = by - r * 0.62 - (1.0 - smooth(s.t / 0.8)) * 700.0;
    g.glow(bx, top, r * 2.0, 0xffc93c, 0.6);
    g.shape(&oval(bx, top, r, r), YELLOW);
    g.filla(&oval(bx - r * 0.3, top - r * 0.32, r * 0.3, r * 0.26), 0xffffff, 0.45);
    if my >= 0.0 {
        ball(g);
    }
    small(g, "a picture to think with: real space bends in 3 directions", 0.0, note(s));
}

// ---- slopes ----

/// One drive through a town: speed in km/h at every moment, worked out so that
/// the distance is exactly the area under it.
fn speed(t: f32) -> f32 {
    let ramp = |a: f32, b: f32| smooth((t - a) / (b - a));
    62.0 * ramp(0.3, 3.0) - 62.0 * ramp(4.2, 5.8) + 104.0 * ramp(7.0, 9.6)
}

fn car(g: &Pen, s: &Set) {
    wall(g, s, 0x24305a, 0x3d4d86);
    let (l, top, w, _) = room(s);
    let span = 11.0;
    let t = (s.t * s.f("rate", 1.0)).min(span + 1.0).min(span);
    let steps = 220;
    let way: Vec<f32> = (0..=steps).scan(0.0, |d, i| { let x = *d; *d += speed((i as f32 + 0.5) / steps as f32 * span) * span / steps as f32; Some(x) }).collect();
    let far = way[steps];
    // the graph
    let (gx, gy, gw, gh) = if s.tall { (l + 70.0, top + 60.0, w - 100.0, 520.0) } else { (l + 60.0, top + 30.0, w * 0.56, 560.0) };
    let at = |t: f32, d: f32| (gx + gw * t / span, gy + gh - gh * 0.96 * d / far);
    arrow(g, (gx, gy + gh), (gx, gy - 20.0), SOFT, 7.0);
    arrow(g, (gx, gy + gh), (gx + gw + 20.0, gy + gh), SOFT, 7.0);
    g.text("distance", gx + 22.0, gy + 14.0, Face::Modern, 32.0, SOFT, Align::Left);
    g.text("time", gx + gw, gy + gh + 44.0, Face::Modern, 32.0, SOFT, Align::Right);
    let i = (t / span * steps as f32) as usize;
    let pts: Vec<_> = (0..=i).map(|k| at(k as f32 * span / steps as f32, way[k])).collect();
    trace(g, &pts, 0x7cc3ff, 11.0);
    let v = speed(t);
    let (px, py) = at(t, way[i.min(steps)]);
    // the tangent: it has the slope of the curve in this one point
    let slope = (v / far) * 0.96 * gh / (gw / span);
    let a = (-slope).atan();
    let long = if s.tall { 210.0 } else { 230.0 };
    let hue = if v < 3.0 { 0xffffff } else { YELLOW };
    g.inside(&rect(gx, gy - 60.0, gw + 60.0, gh + 90.0), |g| g.seg((px - a.cos() * long, py - a.sin() * long), (px + a.cos() * long, py + a.sin() * long), hue, 9.0));
    g.shape(&oval(px, py, 17.0, 17.0), hue);
    // the speedometer
    let (cx, cy, r) = if s.tall { (l + 200.0, top + 830.0, 178.0) } else { (l + w - 270.0, top + 210.0, 205.0) };
    g.shape(&oval(cx, cy, r, r), 0x141a33);
    for k in 0..=12 {
        let q = PI * 0.8 + k as f32 / 12.0 * PI * 1.4;
        let len = if k % 2 == 0 { 0.8 } else { 0.87 };
        g.seg((cx + q.cos() * r * len, cy + q.sin() * r * len), (cx + q.cos() * r * 0.94, cy + q.sin() * r * 0.94), 0xffffff, if k % 2 == 0 { 7.0 } else { 4.0 });
    }
    let q = PI * 0.8 + v / 120.0 * PI * 1.4;
    g.seg((cx, cy), (cx + q.cos() * r * 0.74, cy + q.sin() * r * 0.74), CORAL, 11.0);
    g.shape(&oval(cx, cy, 20.0, 20.0), CORAL);
    let shown = pace(s, v);
    let (number, unit) = shown.split_once(' ').unwrap_or((&shown, ""));
    g.text(number, cx, cy + r * 0.62, Face::Title, r * 0.42, 0xffffff, Align::Center);
    g.text(unit, cx, cy + r * 0.84, Face::Modern, r * 0.15, SOFT, Align::Center);
    let (tx, ty) = if s.tall { (l + 670.0, top + 720.0) } else { (cx, cy + r + 66.0) };
    tag(g, &format!("slope = {shown}"), tx, ty, 48.0, hue);
    // and the car itself
    let (rx, ry, rw) = if s.tall { (l + 420.0, top + 960.0, w - 400.0) } else { (gx + gw + 90.0, top + 640.0, 520.0) };
    g.fill(&rrect(rx, ry, rw, 34.0, 10.0), 0x141a33);
    g.inside(&rect(rx, ry, rw, 34.0), |g| {
        let shift = way[i.min(steps)] * 7.0 % 90.0;
        for k in 0..12 {
            g.fill(&rect(rx + k as f32 * 90.0 - shift, ry + 13.0, 46.0, 8.0), 0xffffff);
        }
    });
    auto(g, rx + rw * 0.46, ry + 4.0, way[i.min(steps)] * 0.24, v / 104.0);
}

fn auto(g: &Pen, x: f32, y: f32, turn: f32, rush: f32) {
    let y = y + (turn * 3.0).sin() * 1.6 * rush.min(1.0);
    g.shape(&svg(&format!("M{} {} q-6 -46 40 -52 l34 -40 q8 -10 22 -10 h76 q14 0 24 12 l32 38 q44 4 44 34 v18 Z", x - 132.0, y - 18.0)), CORAL);
    g.shape(&svg(&format!("M{} {} l26 -30 h36 v30 Z M{} {} v-30 h30 l24 30 Z", x - 48.0, y - 74.0, x + 24.0, y - 74.0)), 0xbfe6f5);
    for d in [-76.0, 82.0] {
        g.shape(&oval(x + d, y - 18.0, 30.0, 30.0), 0x20242f);
        g.fill(&oval(x + d, y - 18.0, 13.0, 13.0), SOFT);
        g.seg((x + d, y - 18.0), (x + d + turn.cos() * 22.0, y - 18.0 + turn.sin() * 22.0), SOFT, 5.0);
    }
    for k in 0..3 {
        let l = 50.0 * rush;
        if l > 14.0 {
            g.linea(&open(&[(x - 156.0 - k as f32 * 9.0, y - 28.0 - k as f32 * 22.0), (x - 156.0 - l - k as f32 * 9.0, y - 28.0 - k as f32 * 22.0)]), 0xffffff, 6.0, 0.7);
        }
    }
}

/// Height of the track, and how steep it is, for x from 0 to 1.
fn track(x: f32) -> (f32, f32) {
    let f = |x: f32| 0.5 + 0.46 * (-(x - 0.2) * (x - 0.2) / 0.012).exp() - 0.32 * (-(x - 0.42) * (x - 0.42) / 0.008).exp() + 0.3 * (-(x - 0.62) * (x - 0.62) / 0.007).exp() - 0.36 * (-(x - 0.84) * (x - 0.84) / 0.012).exp();
    (f(x), (f(x + 0.002) - f(x - 0.002)) / 0.004)
}

fn coaster(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x7fc8ea, 0xf3f3dc);
    let (l, top, w, _) = room(s);
    let (l, w) = if s.tall { (v.left.max(-560.0), (v.right.min(560.0) - v.left.max(-560.0))) } else { (l - 60.0, w + 120.0) };
    let (hill, base) = if s.tall { (470.0, top + 640.0) } else { (330.0, top + 400.0) };
    let at = |x: f32| (l + x * w, base - track(x).0 * hill);
    // it climbs with a chain and then rolls by itself: the lower, the faster
    let mut x = 0.05f32;
    let mut t = 0.0;
    let goal = (s.t * s.f("rate", 1.0)) % 13.0;
    while t < goal && x < 1.0 {
        let (y, d) = track(x);
        let v = if x < 0.2 { 0.055 } else { (0.012 + (0.97 - y).max(0.0) * 0.075).sqrt() / (1.0 + (d * hill / w).powi(2)).sqrt() * 0.62 };
        x += v * 0.02;
        t += 0.02;
    }
    let x = x.min(1.0);
    let line: Vec<_> = (0..=160).map(|i| at(i as f32 / 160.0)).collect();
    for i in 0..27 {
        let p = at((i as f32 + 0.5) / 27.0);
        g.linea(&open(&[(p.0, p.1 + 10.0), (p.0, base + 40.0)]), 0xb06a4a, 8.0, 0.8);
    }
    g.line(&open(&line), 0x7c3b2a, 24.0);
    g.line(&open(&line), CORAL, 13.0);
    let (d, (cx, cy)) = (track(x).1, at(x));
    let slope = d * hill / w;
    let q = (-slope).atan();
    let up = slope > 0.08;
    let flat = slope.abs() <= 0.08;
    let c = if flat { YELLOW } else if up { 0x35b06f } else { 0xe5483f };
    g.at(cx, cy, q.to_degrees(), 1.0, 1.0, |g| {
        // the tangent
        g.seg((-230.0, 0.0), (230.0, 0.0), c, 10.0);
        g.shape(&rrect(-56.0, -72.0, 112.0, 52.0, 16.0), OTHER);
        for k in [-26.0, 26.0] {
            g.shape(&oval(k, -94.0, 22.0, 24.0), 0xf0c39c);
            g.limb(&curve(&[(k - 12.0, -72.0), (k - 24.0, -104.0), (k - 14.0, -134.0)], false), CORAL, 11.0);
        }
        g.shape(&oval(-32.0, -16.0, 15.0, 15.0), INK);
        g.shape(&oval(32.0, -16.0, 15.0, 15.0), INK);
    });
    let word = if flat { "slope 0: flat".to_string() } else { format!("slope {}{:.1}", if up { "+" } else { "-" }, slope.abs()) };
    tag(g, &word, if s.tall { 0.0 } else { (cx).clamp(l + 200.0, l + w - 200.0) }, top + if s.tall { 20.0 } else { -14.0 }, 56.0, if flat { YELLOW } else if up { GREEN } else { 0xff9a86 });
    // the slope as a curve of its own: that is the derivative
    let (gy, gh) = if s.tall { (top + 880.0, 130.0) } else { (top + 575.0, 92.0) };
    g.shape(&rrect(l + 30.0, gy - gh - 26.0, w - 60.0, gh * 2.0 + 52.0, 24.0), 0x24305a);
    g.inside(&rrect(l + 30.0, gy - gh - 26.0, w - 60.0, gh * 2.0 + 52.0, 24.0), |g| {
        dashed(g, (l + 40.0, gy), (l + w - 40.0, gy), 0xffffff, 4.0, 0.5);
        let most = 7.6;
        let p = |x: f32| (l + x * w, gy - (track(x).1 / most).clamp(-1.0, 1.0) * gh);
        let n = (x * 200.0) as usize;
        let pts: Vec<_> = (0..=n).map(|i| p(i as f32 / 200.0)).collect();
        trace(g, &pts, YELLOW, 9.0);
        let e = p(x);
        g.shape(&oval(e.0, e.1, 14.0, 14.0), c);
    });
    dashed(g, (cx, cy + 20.0), (cx, gy - gh - 20.0), 0x24305a, 5.0, 0.55);
    g.text("the slope, drawn as a line", l + 54.0, gy - gh + 12.0, Face::Modern, 30.0, 0xffffff, Align::Left);
}

/// Look closely enough, and every smooth curve is a straight line.
fn zoom(g: &Pen, s: &Set) {
    wall(g, s, 0x24305a, 0x3d4d86);
    let (cx, cy, r) = if s.tall { (0.0, -590.0, 450.0) } else { (0.0, -430.0, 335.0) };
    let k = (smooth((s.t - 1.0) / s.f("over", 6.0)) * 60f32.ln()).exp();
    let f = |x: f32| 0.55 * (x * 2.3).sin() + 0.2 * (x * 5.1 + 1.0).sin();
    let x0 = 0.42;
    let d = (f(x0 + 0.001) - f(x0 - 0.001)) / 0.002;
    let lens = oval(cx, cy, r, r);
    g.shape(&oval(cx, cy, r + 20.0, r + 20.0), 0xe8b04a);
    g.shape(&lens, 0x141a33);
    g.inside(&lens, |g| {
        let step = r * 0.36;
        for i in -3..=3 {
            let o = i as f32 * step;
            g.linea(&open(&[(cx + o, cy - r), (cx + o, cy + r)]), 0xffffff, 2.5, 0.14);
            g.linea(&open(&[(cx - r, cy + o), (cx + r, cy + o)]), 0xffffff, 2.5, 0.14);
        }
        let a = (-d).atan();
        g.linea(&open(&[(cx - a.cos() * r * 1.1, cy - a.sin() * r * 1.1), (cx + a.cos() * r * 1.1, cy + a.sin() * r * 1.1)]), YELLOW, 7.0, 0.9);
        let pts: Vec<_> = (0..=200).map(|i| { let u = (i as f32 / 100.0 - 1.0) * 1.05; (cx + u * r, cy - (f(x0 + u * 1.6 / k) - f(x0)) * k / 1.6 * r) }).filter(|p| (p.1 - cy).abs() < r * 1.6).collect();
        trace(g, &pts, 0x7cc3ff, 13.0);
        g.shape(&oval(cx, cy, 16.0, 16.0), YELLOW);
    });
    g.at(cx + r * 0.76, cy + r * 0.76, 45.0, 1.0, 1.0, |g| g.shape(&rrect(14.0, -28.0, if s.tall { 150.0 } else { 170.0 }, 56.0, 26.0), 0x8a5a2f));
    tag(g, &format!("zoom x {}", if k < 9.5 { format!("{k:.1}") } else { format!("{k:.0}") }), cx, cy - r - if s.tall { 78.0 } else { 0.0 }, 52.0, CREAM);
}

// ---- football ----

fn grass(g: &Pen, s: &Set) {
    let v = s.v;
    g.fill(&rect(v.left, v.top, v.width(), v.height()), 0x4ea35a);
    let step = 150.0;
    let mut y = (v.top / step).floor() * step;
    let mut i = (v.top / step).floor() as i32;
    while y < v.bottom {
        if i % 2 == 0 {
            g.filla(&rect(v.left, y, v.width(), step), 0x2f7f43, 0.4);
        }
        y += step;
        i += 1;
    }
}

/// A player from above: shoulders and head.
fn man(g: &Pen, x: f32, y: f32, k: f32, look: f32, c: u32) {
    g.at(x, y, look, k, k, |g| {
        g.filla(&oval(5.0, 8.0, 42.0, 26.0), 0x0b2412, 0.3);
        g.shape(&rrect(-42.0, -18.0, 84.0, 36.0, 18.0), c);
        g.shape(&oval(0.0, -2.0, 19.0, 21.0), 0x6b4a2f);
    });
}

/// The free kick that goes around the wall.
fn bend(g: &Pen, s: &Set) {
    grass(g, s);
    let (top, bottom, sx) = if s.tall { (-930.0, -60.0, 1.0) } else { (-700.0, -90.0, 1.25) };
    let cycle = 4.2;
    let t = ((s.t - 0.6) % cycle).max(0.0);
    let k = clamp01(t / 1.5);
    let h = bottom - top;
    let line = |p: &skia_safe::Path| g.linea(p, 0xffffff, 8.0, 0.92);
    let gw = 190.0 * sx;
    line(&open(&[(s.v.left, top), (s.v.right, top)]));
    line(&open(&[(-420.0 * sx, top), (-420.0 * sx, top + h * 0.4), (420.0 * sx, top + h * 0.4), (420.0 * sx, top)]));
    line(&open(&[(-250.0 * sx, top), (-250.0 * sx, top + h * 0.15), (250.0 * sx, top + h * 0.15), (250.0 * sx, top)]));
    // the net
    g.filla(&rect(-gw, top - 74.0, gw * 2.0, 74.0), 0xffffff, 0.22);
    for i in 0..=12 {
        let x = -gw + i as f32 * gw / 6.0;
        g.linea(&open(&[(x, top), (x, top - 74.0)]), 0xffffff, 2.5, 0.7);
    }
    g.line(&open(&[(-gw, top), (-gw, top - 74.0), (gw, top - 74.0), (gw, top)]), 0xffffff, 10.0);
    let from = (110.0 * sx, bottom - 40.0);
    // straight on, it would miss; the spin pulls it back, most of all when the ball gets slow
    let miss = 330.0 * sx;
    let goal = 120.0 * sx;
    let straight = |k: f32| (lerp(from.0, miss, k), lerp(from.1, top - 30.0, k));
    let bent = |k: f32| { let p = straight(k); (p.0 + 78.0 * sx * (k * PI).sin() * (1.0 - k) - (miss - goal + 34.0 * sx) * ((3.0 * k).exp() - 1.0) / (3f32.exp() - 1.0), p.1) };
    dashed(g, straight(0.0), straight(1.0), 0xffffff, 6.0, 0.75);
    tag(g, "no spin", straight(1.0).0 + 40.0 * sx, straight(1.0).1 - 66.0, 36.0, 0xffffff);
    // the wall
    for i in 0..4 {
        let jump = ((t * 4.0 - 0.6).max(0.0) * PI * 0.4).sin().max(0.0) * if t < 1.6 { 1.0 } else { 0.0 };
        man(g, (-34.0 + i as f32 * 78.0) * sx, lerp(bottom, top, 0.4) - jump * 8.0, 0.92 + jump * 0.12, 180.0, OTHER);
    }
    man(g, lerp(-20.0, goal * 0.62, smooth((t - 0.9) / 0.7)) * sx.min(1.1), top + 34.0, 0.98, 180.0, 0xf2c230);
    man(g, from.0 + 30.0, from.1 + 66.0 - 30.0 * smooth(t / 0.2), 1.05, -8.0, TEAM);
    let pts: Vec<_> = (0..=(60.0 * k) as usize).map(|i| bent(i as f32 / 60.0)).collect();
    trace(g, &pts, YELLOW, 11.0);
    let b = bent(k);
    football(g, b.0, b.1, 23.0, t * 16.0);
    if t > 1.5 {
        let q = out_back((t - 1.5) / 0.3);
        g.at(0.0, lerp(top, bottom, 0.62), -4.0, q, q, |g| tag(g, "with spin: goal", 0.0, 0.0, 62.0, YELLOW));
    }
}

/// Why it bends: the turning ball throws the air to one side.
fn spin(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x2b5f8f, 0x78b7d6);
    let (cx, cy, r) = if s.tall { (0.0, -560.0, 190.0) } else { (0.0, -420.0, 165.0) };
    // air comes from above, the ball flies up
    for i in 0..15 {
        let x0 = (i as f32 - 7.0) * r * 0.36;
        let mut pts = vec![];
        for j in 0..=60 {
            let y = v.top + (cy + r * 3.4 - v.top) * j as f32 / 60.0;
            let dy = (y - cy) / r;
            // around the ball, and then pushed to the left
            let push = (-(dy * dy) * 0.7).exp();
            let side = if x0 >= 0.0 { 1.0 } else { -1.0 };
            let around = ((r * 1.12).powi(2) + x0 * x0).sqrt() - x0.abs();
            let after = smooth((dy + 0.2) / 2.6) * -r * 1.05 * (-(x0 / r / 1.8).powi(2)).exp();
            pts.push((cx + x0 + side * around * push * (-(x0 / r).abs() * 0.7).exp() * 1.05 + after, y));
        }
        let path = open(&pts);
        g.linea(&path, 0xffffff, 4.0, 0.42);
        for d in 0..3 {
            let q = ((s.t * 0.42 + d as f32 / 3.0 + rnd(5, i as u32)) % 1.0) * 59.0;
            let p = pts[q as usize];
            g.filla(&oval(p.0, p.1, 7.0, 7.0), 0xffffff, 0.95);
        }
    }
    football(g, cx, cy, r, -s.t * 3.4);
    for q in [0.0, PI] {
        let a = -s.t * 1.2 + q;
        let arc: Vec<_> = (0..=14).map(|i| { let b = a - i as f32 * 0.07; (cx + b.cos() * r * 1.22, cy + b.sin() * r * 1.22) }).collect();
        trace(g, &arc[..13], YELLOW, 11.0);
        arrow(g, arc[12], arc[14], YELLOW, 11.0);
    }
    let q = smooth((s.t - 1.6) / 0.6);
    if q > 0.0 {
        arrow(g, (cx + r * 1.0, cy), (cx + r * (1.0 + 1.35 * q), cy), CORAL, 24.0);
        tag(g, "ball goes right", cx + if s.tall { 250.0 } else { 520.0 }, cy - 74.0 - if s.tall { 80.0 } else { 0.0 }, 44.0, CORAL);
        tag(g, "air goes left", cx - if s.tall { 280.0 } else { 520.0 }, cy + r * 1.75, 44.0, 0xffffff);
    }
}

/// The same kick at different angles, without air.
fn angles(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x86c8e8, 0xe9f4ee);
    let (l, _, w, _) = room(s);
    let ground = if s.tall { -190.0 } else { -130.0 };
    g.shape(&rect(v.left - 10.0, ground, v.width() + 20.0, v.bottom - ground + 20.0), 0x5fae62);
    let speed = 25.0f32;
    let k = w * 0.92 / (speed * speed / 9.81);
    let x0 = l + 30.0;
    for (i, (deg, c)) in [(20.0f32, CORAL), (70.0, 0xd59bff), (45.0, YELLOW)].into_iter().enumerate() {
        let a = deg.to_radians();
        let end = 2.0 * speed * a.sin() / 9.81;
        let t = (s.t - 0.4 - i as f32 * 2.3).max(0.0) * 1.7;
        if t <= 0.0 {
            continue;
        }
        let at = |t: f32| (x0 + speed * a.cos() * t * k, ground - 20.0 - (speed * a.sin() * t - 4.905 * t * t) * k);
        let u = t.min(end);
        trace(g, &(0..=40).map(|j| at(u * j as f32 / 40.0)).collect::<Vec<_>>(), c, 9.0);
        let p = at(u);
        football(g, p.0, p.1, 24.0, t * 5.0);
        if t > end {
            let top = at(end / 2.0);
            tag(g, &format!("{deg:.0}\u{b0}"), top.0, top.1 - 44.0, 42.0, c);
            tag(g, &format!("{:.0} m", speed * speed * (2.0 * a).sin() / 9.81), p.0.min(l + w - 40.0), ground + 60.0 + if deg == 70.0 { 74.0 } else { 0.0 }, 42.0, c);
        }
    }
    small(g, "90 km/h, without air", 0.0, note(s));
}

fn pitch(g: &Pen, s: &Set, what: &str) {
    grass(g, s);
    // the whole pitch in a tall picture, one half lying down in a wide one
    let (w, top, bottom) = if s.tall { (470.0, -1070.0, 10.0) } else { (760.0, -745.0, -95.0) };
    let h = bottom - top;
    let mid = (top + bottom) / 2.0;
    let line = |p: &skia_safe::Path| g.linea(p, 0xffffff, 6.0, 0.9);
    // (x across, y from the own goal at the bottom), both -1..1 and 0..1
    let at = |x: f32, y: f32| if s.tall { (x * w, bottom - y * h) } else { (-w + y * 2.0 * w, mid + x * h / 2.0) };
    let frame = |x: f32, y0: f32, y1: f32| { let (a, b, c, d) = (at(-x, y0), at(-x, y1), at(x, y1), at(x, y0)); open(&[a, b, c, d, a]) };
    line(&frame(1.0, 0.0, 1.0));
    for (a, b) in [(0.0, 0.16), (1.0, 0.84)] {
        line(&frame(0.58, a, b));
        line(&frame(0.26, a, a + (b - a) * 0.36));
    }
    line(&open(&[at(-1.0, 0.5), at(1.0, 0.5)]));
    let c = at(0.0, 0.5);
    line(&oval(c.0, c.1, 92.0, 92.0));
    let k = if s.tall { 1.12 } else { 0.92 };
    let turn = |up: f32| if s.tall { if up > 0.0 { 0.0 } else { 180.0 } } else if up > 0.0 { 90.0 } else { -90.0 };
    let idle = |i: usize| ((s.t * 1.3 + i as f32 * 1.7).sin() * 0.012, (s.t * 1.1 + i as f32 * 2.3).cos() * 0.008);
    if what == "offside" {
        // twice: first in time, then too early
        let cycle = 6.4;
        let n = (s.t / cycle) as i32;
        let late = n % 2 == 1;
        let t = s.t % cycle;
        let kick = 2.0;
        // the picture stands still at the moment of the pass
        let run = if t < kick { t } else if t < kick + 2.2 { kick } else { t - 2.2 };
        let last = 0.735;
        let forward = |t: f32| if late { 0.60 + 0.105 * t } else { 0.50 + 0.108 * t };
        let me = (0.44, forward(run).min(0.93));
        for (i, p) in [(-0.62, 0.70), (-0.2, last), (0.22, last - 0.012), (0.66, 0.70)].iter().enumerate() {
            let d = idle(i);
            let p = at(p.0 + d.0, p.1);
            man(g, p.0, p.1, k, turn(-1.0), OTHER);
        }
        let p = at(0.0, 0.965);
        man(g, p.0, p.1, k, turn(-1.0), 0xf2c230);
        let passer = at(-0.3, 0.42);
        man(g, passer.0, passer.1, k, turn(1.0), TEAM);
        let m = at(me.0, me.1);
        let y = at(-1.0, last + 0.012);
        let z = at(1.0, last + 0.012);
        let frozen = (kick..kick + 2.2).contains(&t);
        if frozen {
            dashed(g, y, z, YELLOW, 12.0, 1.0);
        } else {
            dashed(g, y, z, 0xffffff, 6.0, 0.6);
        }
        man(g, m.0, m.1, k * 1.08, turn(1.0), TEAM);
        let to = at(me.0 + 0.02, (forward(kick) + 0.2).min(0.93));
        let q = clamp01((run - kick) / 1.3);
        football(g, lerp(passer.0 + 26.0, to.0, q), lerp(passer.1 - 30.0, to.1, q), 17.0, run * 9.0);
        if frozen {
            let q = out_back((t - kick) / 0.25);
            let p = at(0.0, 0.31);
            g.at(p.0, p.1, 0.0, q, q, |g| tag(g, if late { "OFFSIDE" } else { "OK: not past the last defender" }, 0.0, 0.0, if late { 74.0 } else { 46.0 }, if late { 0xff8a78 } else { GREEN }));
            g.linea(&oval(m.0, m.1, 62.0, 62.0), if late { 0xff3b2e } else { GREEN }, 9.0, 1.0);
        }
        return;
    }
    let f = if s.has("f") { s.s("f") } else { "4-3-3" };
    let own = formation(f);
    let other = formation(if s.has("g") { s.s("g") } else { "4-4-2" });
    let spot = |i: usize| { let (p, d) = (own[i], idle(i)); at(p.0 + d.0, p.1 * 0.62 + 0.02 + d.1) };
    for (i, p) in other.iter().enumerate() {
        let d = idle(i + 20);
        let q = at(-p.0 + d.0, 0.98 - p.1 * 0.46 + d.1);
        g.with_alpha(0.8, |g| man(g, q.0, q.1, k * 0.94, turn(-1.0), OTHER));
    }
    // the pass goes to somebody near, forward more often than back
    let step = 0.85;
    let n = (s.t / step) as usize;
    let next = |i: usize, n: usize, seen: &[usize]| (0..own.len()).filter(|j| *j != i && !seen.contains(j)).min_by(|a, b| {
        let cost = |j: usize| { let (p, q) = (own[i], own[j]); (p.0 - q.0).hypot((p.1 - q.1) * 1.4 + if n / 7 % 2 == 0 { 0.3 } else { -0.3 }) + rnd(17, (n * 13 + j) as u32) * 0.6 };
        cost(*a).total_cmp(&cost(*b))
    }).unwrap_or(0);
    let mut chain = vec![own.len().min(3) - 1];
    for i in 0..=n {
        let c = chain[i];
        chain.push(next(c, i, &chain[(i + 1).saturating_sub(5)..]));
    }
    if what == "pass" {
        for i in n.saturating_sub(5)..n {
            let (a, b) = (spot(chain[i]), spot(chain[i + 1]));
            g.linea(&open(&[a, b]), YELLOW, 8.0, 0.2 + 0.12 * (i + 5 - n.min(i + 5)) as f32 + 0.3 * (i as f32 / n.max(1) as f32));
        }
    }
    let mut rows: Vec<Vec<(f32, f32)>> = vec![];
    let mut first = 1;
    for n in f.split('-').filter_map(|x| x.parse::<usize>().ok()) {
        rows.push((first..(first + n).min(own.len())).map(spot).collect());
        first += n;
    }
    for (i, r) in rows.iter().enumerate().filter(|_| what != "pass") {
        let q = smooth((s.t - 0.5 - i as f32 * 0.7) / 0.6);
        if q > 0.0 && r.len() > 1 {
            g.linea(&open(r), YELLOW, 9.0, 0.85 * q);
        }
    }
    for i in 0..own.len() {
        let p = spot(i);
        let on = i > 0 && what != "pass" && s.t > 0.5;
        man(g, p.0, p.1, k * if on { 1.06 } else { 1.0 }, turn(1.0), if i == 0 { 0xf2c230 } else { TEAM });
    }
    let q = smooth((s.t % step) / 0.5);
    let (a, b) = (spot(chain[n]), spot(chain[n + 1]));
    football(g, lerp(a.0, b.0, q) + 20.0, lerp(a.1, b.1, q) - 22.0, 16.0, s.t * 9.0);
    if what != "pass" {
        let p = if s.tall { (0.0, top + 40.0) } else { (0.0, top - 6.0) };
        tag(g, f, p.0, p.1, 62.0, YELLOW);
    }
}

// ---- music ----

fn string(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x2a1f3d, 0x5b3560);
    let (l, _, w, _) = room(s);
    let cy = if s.tall { -600.0 } else { -430.0 };
    let each = s.f("each", 3.0);
    let n = 1 + (s.t / each) as i32 % 4;
    let t = s.t % each;
    let (a, b) = (l + 60.0, l + w - 60.0);
    // the wood of a guitar
    g.shape(&rrect(a - 70.0, cy - 250.0, b - a + 140.0, 500.0, 60.0), 0xb87842);
    g.fill(&rrect(a - 46.0, cy - 226.0, b - a + 92.0, 452.0, 46.0), 0xc98a50);
    g.shape(&oval((a + b) / 2.0, cy, 150.0, 150.0), 0x3a2418);
    let size = 120.0 / (n as f32).sqrt() * (0.35 + 0.65 * (-t * 0.5).exp());
    let y = |x: f32, p: f32| cy + ((x - a) / (b - a) * PI * n as f32).sin() * size * p;
    let wave = |p: f32| open(&(0..=90).map(|i| { let x = a + (b - a) * i as f32 / 90.0; (x, y(x, p)) }).collect::<Vec<_>>());
    for k in 0..7 {
        g.linea(&wave((k as f32 / 6.0 * PI).cos()), 0xfff1c9, 4.0, 0.3);
    }
    g.line(&wave((s.t * 7.0 * n as f32).cos()), 0xffffff, 9.0);
    for k in 1..n {
        let x = a + (b - a) * k as f32 / n as f32;
        g.shape(&oval(x, cy, 15.0, 15.0), YELLOW);
    }
    for x in [a, b] {
        g.shape(&rrect(x - 15.0, cy - 130.0, 30.0, 260.0, 12.0), 0xfdf6e6);
    }
    tag(g, &format!("{} times a second", 110 * n), 0.0, cy - 330.0, 60.0, YELLOW);
    small(g, "shown in slow motion", 0.0, cy + 320.0);
}

/// Sound as lines: one above the other, and what the ear gets.
fn waves(g: &Pen, s: &Set, what: &str) {
    let v = s.v;
    g.vgrad(v, 0x1d1733, 0x47295c);
    let (l, top, w, h) = room(s);
    // the ratio to the first note
    let rows: Vec<(&str, f32, u32)> = match what {
        "octave" => vec![("A  220", 1.0, CORAL), ("A  440", 2.0, YELLOW), ("A  880", 4.0, GREEN)],
        "clash" => vec![("C", 1.0, CORAL), ("C sharp", 1.0595, YELLOW)],
        _ => vec![("C", 1.0, CORAL), ("E", 1.25, YELLOW), ("G", 1.5, GREEN)],
    };
    let sum = what != "octave";
    let n = rows.len() as f32 + if sum { 1.35 } else { 0.0 };
    let row = h * if s.tall { 0.82 } else { 0.94 } / n;
    let amp = row * 0.27;
    let base = TAU * match what { "octave" => 2.0, "clash" => 17.0, _ => 4.0 };
    let phase = s.t * 1.6;
    let line = |f: &dyn Fn(f32) -> f32, y: f32, k: f32| open(&(0..=240).map(|i| { let u = i as f32 / 240.0; (l + w * u, y - f(u) * k) }).collect::<Vec<_>>());
    if what == "chord" {
        // after every 4 waves of the first note, the picture repeats
        for i in 0..=1 {
            let x = l + w * i as f32 - (phase / base * w) % w;
            for x in [x, x + w] {
                if x > l && x < l + w {
                    dashed(g, (x, top + 30.0), (x, top + row * n - 20.0), 0xffffff, 5.0, 0.5);
                }
            }
        }
    }
    for (i, (name, f, c)) in rows.iter().enumerate() {
        let q = smooth((s.t - i as f32 * 0.8) / 0.5);
        if q <= 0.0 {
            continue;
        }
        let y = top + row * (i as f32 + 0.62);
        g.linea(&line(&|u| ((u * base + phase) * f).sin(), y, amp * q), *c, 10.0, 1.0);
        tag(g, name, l + 80.0 + g.text_width(name, Face::Title, 42.0) / 2.0 - 40.0, y - row * 0.42, 42.0, *c);
    }
    if sum {
        let q = smooth((s.t - rows.len() as f32 * 0.8) / 0.6);
        let y = top + row * (n - 0.62);
        g.shape(&rrect(l - 20.0, y - row * 0.6, w + 40.0, row * 1.2, 28.0), 0x141026);
        g.line(&line(&|u| rows.iter().map(|r| ((u * base + phase) * r.1).sin()).sum::<f32>() / rows.len() as f32 * 1.5, y, amp * q), 0xffffff, 11.0);
        tag(g, if what == "clash" { "together: it beats" } else { "together: a pattern" }, 0.0, y - row * 0.62, 44.0, CREAM);
    }
}

// ---- circles, doubling, chance ----

fn pi(g: &Pen, s: &Set) {
    wall(g, s, 0x24305a, 0x3d4d86);
    let (l, _, w, _) = room(s);
    let r = (w - 40.0) / (TAU + 2.0) * if s.tall { 1.03 } else { 0.98 };
    let ground = if s.tall { -430.0 } else { -300.0 };
    let k = smooth(((s.t - 0.8) % 8.0) / 5.0).max(0.0);
    let k = if s.t < 0.8 { 0.0 } else { k };
    let x0 = -PI * r;
    let x = x0 + TAU * r * k;
    g.seg((l - 60.0, ground + 8.0), (l + w + 60.0, ground + 8.0), SOFT, 7.0);
    // the paint of the rim stays on the ground
    if k > 0.0 {
        g.seg((x0, ground + 8.0), (x, ground + 8.0), YELLOW, 20.0);
    }
    g.shape(&oval(x, ground - r, r, r), 0x7cc3ff);
    g.fill(&oval(x, ground - r, r * 0.84, r * 0.84), 0x2f4a86);
    let a = PI / 2.0 + TAU * k;
    let rest: Vec<_> = (0..=60).map(|i| { let q = a + (1.0 - k) * TAU * i as f32 / 60.0; (x + q.cos() * r, ground - r + q.sin() * r) }).collect();
    if k < 0.995 {
        trace(g, &rest, YELLOW, 18.0);
    }
    g.seg((x - a.cos() * r, ground - r - a.sin() * r), (x + a.cos() * r, ground - r + a.sin() * r), CORAL, 9.0);
    g.shape(&oval(x, ground - r, 14.0, 14.0), CORAL);
    // how often does the wheel fit next to itself?
    for i in 0..4 {
        let from = x0 + i as f32 * 2.0 * r;
        let to = (from + 2.0 * r).min(x0 + TAU * r);
        if x < to - 4.0 {
            break;
        }
        let y = ground + 74.0;
        let c = [CORAL, GREEN, 0xd59bff, 0xffffff][i];
        g.seg((from + 6.0, y), (to - 6.0, y), c, 14.0);
        g.text(["1", "2", "3", ".14"][i], (from + to) / 2.0, y + 72.0, Face::Title, if i == 3 { 46.0 } else { 62.0 }, c, Align::Center);
    }
    if k > 0.99 {
        tag(g, "pi = 3.14 wheels", 0.0, ground - r * 2.0 - 90.0, 64.0, YELLOW);
    } else {
        tag(g, "one turn", 0.0, ground - r * 2.0 - 90.0, 54.0, CREAM);
    }
}

fn sine(g: &Pen, s: &Set) {
    wall(g, s, 0x24305a, 0x3d4d86);
    let (l, _, w, _) = room(s);
    let (r, cy) = if s.tall { (170.0, -560.0) } else { (210.0, -430.0) };
    let cx = l + r + 10.0;
    let q = s.t * 1.7;
    let (px, py) = (cx + q.cos() * r, cy - q.sin() * r);
    g.linea(&oval(cx, cy, r, r), 0x7cc3ff, 9.0, 1.0);
    g.seg((cx, cy), (px, py), CORAL, 9.0);
    let x0 = cx + r + 70.0;
    let long = l + w - x0 + 40.0;
    dashed(g, (cx - r, cy), (l + w + 30.0, cy), 0xffffff, 4.0, 0.4);
    let n = ((q / 0.04) as usize).min(260);
    let pts: Vec<_> = (0..=n).map(|i| { let d = i as f32 * 0.04; (x0 + d * 62.0, cy - (q - d).sin() * r) }).filter(|p| p.0 < x0 + long).collect();
    trace(g, &pts, YELLOW, 11.0);
    dashed(g, (px, py), (x0, py), 0xffffff, 5.0, 0.7);
    g.shape(&oval(px, py, 21.0, 21.0), YELLOW);
    g.shape(&oval(x0, py, 15.0, 15.0), YELLOW);
    tag(g, "round and round", cx + 60.0, cy - r - 90.0, 44.0, CREAM);
    tag(g, "up and down", x0 + long * 0.55, cy + r + 90.0, 44.0, CREAM);
}

fn folds(g: &Pen, s: &Set) {
    let v = s.v;
    let n = (((s.t - 0.6).max(0.0) / s.f("each", 0.24)) as u32).min(s.f("to", 42.0) as u32);
    let part = ((s.t - 0.6).max(0.0) / s.f("each", 0.24)).min(s.f("to", 42.0));
    let up = clamp01((part - 20.0) / 14.0);
    g.vgrad(v, mix(0x86c8e8, 0x0b1230, up), mix(0xe9f4ee, 0x26305c, up));
    for i in 0..70 {
        g.filla(&oval(v.left + rnd(31, i) * v.width(), v.top + rnd(32, i) * v.height(), 3.0, 3.0), 0xffffff, 0.8 * up);
    }
    let (top, base) = if s.tall { (-930.0, -120.0) } else { (-690.0, -130.0) };
    // every step up is ten times as high
    let lg = |m: f64| (m / 0.0001).log10() as f32 / (HEIGHTS[6].1 / 0.0001).log10() as f32;
    let y = |m: f64| lerp(base, top + 60.0, lg(m));
    let x = if s.tall { -210.0 } else { -420.0 };
    g.shape(&rect(v.left - 10.0, base, v.width() + 20.0, v.bottom - base + 20.0), 0x7db05e);
    let tall = 0.0001 * 2f64.powf(part as f64);
    let yy = y(tall);
    g.shape(&rect(x - 120.0, yy, 240.0, base - yy + 4.0), 0xfdf6e6);
    g.inside(&rect(x - 120.0, yy, 240.0, base - yy + 4.0), |g| {
        let mut k = base - 14.0;
        while k > yy {
            g.linea(&open(&[(x - 120.0, k), (x + 120.0, k)]), 0xa9a08e, 2.5, 0.7);
            k -= 14.0;
        }
    });
    for (name, m) in HEIGHTS {
        let (yh, on) = (y(m), tall >= m);
        dashed(g, (x + 120.0, yh), (x + 200.0, yh), if on { YELLOW } else { 0xffffff }, 6.0, 0.8);
        let size = if s.tall { 40.0 } else { 27.0 };
        let wide = g.text_width(name, Face::Title, size) + size * 0.8;
        tag(g, name, x + 212.0 + wide / 2.0, yh, size, if on { YELLOW } else { SOFT });
    }
    let (nx, ny) = if s.tall { (x, top - 10.0) } else { (540.0, -470.0) };
    tag(g, &format!("{n} folds"), nx, ny - if s.tall { 110.0 } else { 40.0 }, 60.0, CREAM);
    tag(g, &metres(paper(n)), if s.tall { nx + 420.0 } else { nx }, if s.tall { ny - 110.0 } else { ny + 70.0 }, 56.0, YELLOW);
    small(g, "every line on the scale is many times higher than the last", 0.0, if s.tall { base + 74.0 } else { note(s) });
}

fn chess(g: &Pen, s: &Set) {
    wall(g, s, 0x3a2418, 0x6b4a2f);
    let (cy, size) = if s.tall { (-530.0, 860.0) } else { (-420.0, 600.0) };
    let q = size / 8.0;
    let (x0, y0) = (if s.tall { -size / 2.0 } else { -size / 2.0 - 330.0 }, cy - size / 2.0);
    let n = (((s.t - 0.5).max(0.0) / s.f("each", 0.16)) as usize).min(64);
    g.shape(&rrect(x0 - 24.0, y0 - 24.0, size + 48.0, size + 48.0, 18.0), 0x7a4a2b);
    for i in 0..64usize {
        let (r, c) = (i / 8, i % 8);
        let (x, y) = (x0 + c as f32 * q, y0 + r as f32 * q);
        let on = i < n;
        let light = (r + c) % 2 == 0;
        g.fill(&rect(x, y, q, q), if light { 0xf3e3c0 } else { 0xb98a5a });
        if on {
            let k = clamp01((s.t - 0.5) / s.f("each", 0.16) - i as f32);
            // the grains soon fill the square and grow into a hill
            let m = (1usize << i.min(5)).min(26);
            for j in 0..m {
                g.fill(&oval(x + q * (0.18 + 0.64 * rnd(41, (i * 31 + j) as u32)), y + q * (0.2 + 0.62 * rnd(42, (i * 17 + j) as u32)), q * 0.055, q * 0.035), 0xfffbe8);
            }
            if i > 5 {
                let hill = q * (0.26 + 0.24 * (i as f32 / 63.0)) * k;
                g.shape(&poly(&[(x + q / 2.0 - hill, y + q * 0.86), (x + q / 2.0, y + q * 0.86 - hill * 1.5), (x + q / 2.0 + hill, y + q * 0.86)]), mix(0xfffbe8, 0xffc93c, i as f32 / 63.0));
            }
        }
    }
    let grains = if n == 0 { 0.0 } else { 2f64.powi(n as i32 - 1) };
    let words = if grains < 1e6 { let mut t = format!("{grains:.0}"); let mut i = t.len(); while i > 3 { i -= 3; t.insert(i, ','); } t } else { let (d, w) = if grains < 1e9 { (1e6, "million") } else if grains < 1e12 { (1e9, "billion") } else if grains < 1e15 { (1e12, "trillion") } else if grains < 1e18 { (1e15, "quadrillion") } else { (1e18, "quintillion") }; format!("{:.1} {w}", grains / d) };
    let (tx, ty) = if s.tall { (0.0, y0 - 100.0) } else { (420.0, cy - 40.0) };
    tag(g, &format!("square {n}: {words}"), tx, ty, 50.0, YELLOW);
}

/// Every ball turns left or right by chance; together they draw the same hill.
fn chance(g: &Pen, s: &Set) {
    wall(g, s, 0x1f3b4d, 0x39677a);
    let (top, base, dx) = if s.tall { (-1000.0, -70.0, 86.0) } else { (-740.0, -120.0, 92.0) };
    let rows = 10usize;
    let peg = if s.tall { 47.0 } else { 33.0 };
    let bins = top + 60.0 + rows as f32 * peg;
    for r in 0..rows {
        for i in 0..=r {
            g.shape(&oval((i as f32 - r as f32 / 2.0) * dx, top + 60.0 + r as f32 * peg, 9.0, 9.0), SOFT);
        }
    }
    let half = (rows as f32 + 1.0) * dx / 2.0;
    for i in 0..=rows + 1 {
        let x = -half + i as f32 * dx;
        g.seg((x, bins + 30.0), (x, base), SOFT, 7.0);
    }
    g.seg((-half, base), (half, base), SOFT, 10.0);
    let r = if s.tall { 12.5 } else { 11.5 };
    let (every, step) = (s.f("every", 0.05), 0.15);
    let fit = ((dx - 12.0) / (r * 2.0)) as usize;
    let most = 260;
    let mut full = vec![0usize; rows + 1];
    let hue = [CORAL, YELLOW, GREEN, 0x7cc3ff, 0xd59bff];
    for b in 0..most {
        let t = s.t - 0.3 - b as f32 * every;
        if t < 0.0 {
            break;
        }
        let right = |k: usize| usize::from(rnd(91 + b as u32, k as u32 * 7 + 3) > 0.5);
        let k = ((t / step) as usize).min(rows);
        let so = (0..k).map(right).sum::<usize>();
        let x_at = |n: usize, row: usize| (n as f32 - row as f32 / 2.0) * dx;
        let bin = (0..rows).map(right).sum::<usize>();
        let place = full[bin];
        full[bin] += 1;
        let rest = (x_at(bin, rows) + ((place % fit) as f32 - (fit as f32 - 1.0) / 2.0) * r * 2.0, base - r - 5.0 - (place / fit) as f32 * r * 1.86);
        let (x, y) = if k < rows {
            let q = t / step - k as f32;
            let (a, b) = (x_at(so, k), x_at(so + right(k), k + 1));
            (lerp(a, b, q), top + 42.0 + (k as f32 + q * q) * peg - (q * PI).sin() * 9.0)
        } else {
            let q = clamp01((t - rows as f32 * step) / 0.4);
            (lerp(x_at(bin, rows), rest.0, q), lerp(top + 42.0 + rows as f32 * peg, rest.1, q * q))
        };
        g.shape(&oval(x, y, r, r), hue[b % 5]);
    }
    // the curve that mathematics expects
    let q = smooth((s.t - 0.3 - most as f32 * every * 0.55) / 2.0);
    if q > 0.0 {
        let sd = (rows as f32).sqrt() / 2.0 * dx;
        let hi = most as f32 * 0.252 / fit as f32 * r * 1.86;
        let n = (80.0 * q) as usize;
        let pts: Vec<_> = (0..=n).map(|i| { let x = -half + 2.0 * half * i as f32 / 80.0; (x, base - 6.0 - hi * (-(x / sd).powi(2) / 2.0).exp()) }).collect();
        trace(g, &pts, 0xffffff, 9.0);
    }
}

/// Fifteen pendulums, each a little shorter than the one before.
fn swing(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x101226, 0x3a2a5c);
    let (l, _, w, _) = room(s);
    let (top, long, side) = if s.tall { (-1010.0, 640.0, 0.32) } else { (-740.0, 420.0, 0.2) };
    let n = 15;
    g.shape(&rrect(l - 10.0, top - 24.0, w + 20.0, 34.0, 12.0), 0xb87842);
    for i in 0..n {
        let u = i as f32 / (n - 1) as f32;
        let x = l + 40.0 + (w - 80.0) * u;
        let len = long * (1.0 - 0.36 * u);
        // after 30 seconds they all meet again: 20, 21, 22 ... swings
        let a = (TAU * (20.0 + i as f32) / 30.0 * s.t).cos();
        // they swing towards us and away
        let (bx, by) = (x + a * 150.0 * side, top + len + a * 118.0);
        let k = 1.0 + a * 0.2;
        g.linea(&open(&[(x, top), (bx, by)]), SOFT, 3.5, 0.8);
        let c = [CORAL, 0xffa24d, YELLOW, GREEN, 0x7cc3ff, 0xd59bff][i * 6 / n];
        g.glow(bx, by, 62.0 * k, c, 0.35);
        g.shape(&oval(bx, by, 30.0 * k, 30.0 * k), c);
    }
}

/// A jam out of nothing: the cars drive forward, the jam goes backwards.
fn traffic(g: &Pen, s: &Set) {
    let v = s.v;
    g.fill(&rect(v.left, v.top, v.width(), v.height()), 0x86b866);
    for i in 0..40 {
        g.filla(&oval(v.left + rnd(301, i) * v.width(), v.top + rnd(302, i) * v.height(), 16.0 + rnd(303, i) * 40.0, 7.0), 0x6fa352, 0.7);
    }
    let (cy, r) = if s.tall { (-540.0, 380.0) } else { (-405.0, 285.0) };
    g.line(&oval(0.0, cy, r, r), INK, 122.0);
    g.line(&oval(0.0, cy, r, r), 0x565c6e, 108.0);
    for m in [-1.0f32, 1.0] {
        g.linea(&oval(0.0, cy, r + m * 47.0, r + m * 47.0), 0xffffff, 4.0, 0.7);
    }
    let cars = ring_road((s.t - 0.8).max(0.0) * 7.0);
    let size = r / 380.0;
    let (mut jx, mut jy, mut jam) = (0.0f32, 0.0f32, 0.0f32);
    for (i, (at, speed)) in cars.iter().enumerate() {
        let q = at * TAU;
        let slow = (0.85 - speed).max(0.0);
        jam += slow;
        jx += slow * q.cos();
        jy += slow * q.sin();
        let c = mix(0xe5483f, 0x5cc46c, smooth(*speed));
        g.at(q.cos() * r, cy + q.sin() * r, q.to_degrees() + 180.0, size * 0.74, size * 0.74, |g| {
            g.shape(&rrect(-19.0, -36.0, 38.0, 72.0, 13.0), c);
            g.fill(&rrect(-13.0, -20.0, 26.0, 15.0, 5.0), 0x2b3246);
            g.fill(&rrect(-12.0, 14.0, 24.0, 10.0, 4.0), 0x2b3246);
            if *speed < 0.7 {
                g.fill(&rect(-15.0, 31.0, 9.0, 5.0), 0xffd23f);
                g.fill(&rect(6.0, 31.0, 9.0, 5.0), 0xffd23f);
            }
            if i == 0 {
                g.fill(&oval(0.0, 4.0, 7.0, 7.0), 0xffffff);
            }
        });
    }
    // an arrow inside the ring that goes with the jam, against the cars
    let k = clamp01((jam - 0.9) / 1.2);
    if k > 0.0 {
        let (q, ri) = (jy.atan2(jx), r - 98.0 * size.max(0.86));
        let at = |d: f32| (((q + d).cos()) * ri, cy + (q + d).sin() * ri);
        let arc: Vec<_> = (0..=14).map(|i| at(0.42 - 0.72 * i as f32 / 14.0)).collect();
        g.linea(&open(&arc), INK, 24.0, k);
        g.linea(&open(&arc), 0xff7d5c, 15.0, k);
        arrow(g, at(-0.28), at(-0.46), 0xff7d5c, 15.0);
        tag(g, "the jam goes back", 0.0, cy + 78.0 * size, 44.0 * size.max(0.9), 0xff7d5c);
    }
    tag(g, "22 cars, no accident", 0.0, cy - 78.0 * size, 44.0 * size.max(0.9), CREAM);
    let slowest = cars.iter().map(|c| c.1).fold(9.0, f32::min);
    tag(g, &format!("slowest: {}", pace(s, slowest / 0.964 * 30.0)), 0.0, cy, 50.0 * size.max(0.9), YELLOW);
    small(g, "A computer model of a real experiment", 0.0, note(s));
}

/// 23 people are enough, because it is about pairs.
fn birthday(g: &Pen, s: &Set) {
    wall(g, s, 0x3b2a5e, 0x6a4a86);
    let most = s.f("people", 23.0);
    let start = s.f("start", 2.0);
    let n = (start + (most - start) * clamp01((s.t - 0.5) / s.f("over", 5.5))).floor() as usize;
    let (cx, cy, r) = if s.tall { (0.0, -620.0, 372.0) } else { (-330.0, -400.0, 300.0) };
    let at = |i: usize| { let q = i as f32 / n as f32 * TAU - PI / 2.0; (cx + q.cos() * r, cy + q.sin() * r) };
    let thin = (60.0 / n as f32).clamp(1.2, 5.0);
    for a in 0..n {
        for b in 0..a {
            g.linea(&open(&[at(a), at(b)]), if a + 1 == n { YELLOW } else { 0xffffff }, thin, if a + 1 == n { 0.9 } else { 0.28 });
        }
    }
    let size = (9.0 / n as f32).clamp(0.3, 1.0).max(if n < 30 { 0.62 } else { 0.0 });
    for i in 0..n {
        let (x, y) = at(i);
        let skin = [0xffd9b8, 0xe8b088, 0xc98a5e, 0x8d5a3a][(rnd(311, i as u32) * 4.0) as usize % 4];
        let shirt = [TEAM, OTHER, 0xf2b63d, 0x3fa58a, 0xe37fa8][(rnd(312, i as u32) * 5.0) as usize % 5];
        let hair = [0x3b2a22, 0x7a4a2b, 0xd9a441, 0x23202a][(rnd(313, i as u32) * 4.0) as usize % 4];
        g.at(x, y, 0.0, size, size, |g| {
            g.shape(&rrect(-34.0, 22.0, 68.0, 50.0, 22.0), shirt);
            g.shape(&oval(0.0, -6.0, 38.0, 40.0), skin);
            g.shape(&curve(&[(-40.0, -10.0), (-30.0, -46.0), (10.0, -54.0), (40.0, -14.0), (12.0, -28.0), (-18.0, -26.0)], true), hair);
            for m in [-1.0, 1.0] {
                g.fill(&oval(m * 13.0, -2.0, 5.0, 6.0), INK);
            }
            g.line(&curve(&[(-11.0, 14.0), (0.0, 20.0), (11.0, 14.0)], false), INK, 4.0);
        });
    }
    let chance = shared_birthday(n) * 100.0;
    let (tx, ty) = if s.tall { (0.0, cy - 40.0) } else { (470.0, cy - 60.0) };
    tag(g, &format!("{n} people"), tx, ty - 74.0, 52.0, CREAM);
    tag(g, &format!("{} pair{}", n * (n - 1) / 2, if n == 2 { "" } else { "s" }), tx, ty + 8.0, 52.0, CREAM);
    tag(g, &if chance > 99.9 { "99.9% same birthday".into() } else { format!("{chance:.0}% same birthday") }, tx, ty + 98.0, 58.0, YELLOW);
}
