//! The head: drawn large, looking to the left, and made small. The neck joint is the origin outside.
use super::body::Who;
use super::ink::*;
use crate::gfx::{Face, Pen, clamp01, mix, out_bounce, rnd, svg, wander};
use crate::stage::State;
use skia_safe::{Canvas, Path, PathBuilder, Rect};

/// From the large drawing to the stage.
const K: f32 = 0.208;
const LIFT: f32 = -53.0;
const PI: f32 = std::f32::consts::PI;

/// What a face does; the names are those of the script.
struct Mood {
    /// 1 open, 0 closed, -1 out cold
    open: f32,
    pupil: f32,
    /// Brows: up (less than 0), and low inside = angry.
    up: f32,
    angry: f32,
    mouth: &'static str,
}
fn mood(face: &str) -> Mood {
    let m = |open, pupil, up, angry, mouth| Mood { open, pupil, up, angry, mouth };
    match face {
        "happy" => m(1.0, 1.05, -8.0, -4.0, "smile"),
        "grin" => m(0.86, 1.0, -8.0, 2.0, "laugh"),
        "smug" => m(0.55, 1.0, -4.0, 8.0, "smirk"),
        "angry" => m(0.76, 0.86, 8.0, 24.0, "teeth"),
        "yell" => m(0.98, 0.72, 6.0, 24.0, "shout"),
        "shock" => m(1.16, 0.52, -26.0, -6.0, "o"),
        "sad" => m(0.74, 1.05, -4.0, -24.0, "frown"),
        "worried" => m(1.02, 0.82, -10.0, -20.0, "wavy"),
        "sick" => m(0.50, 0.85, -2.0, -18.0, "wavy"),
        "tired" => m(0.40, 0.95, 2.0, -8.0, "flat"),
        "sus" => m(0.50, 0.95, 4.0, 10.0, "flat"),
        "dead" => m(-1.0, 0.0, -2.0, -8.0, "tongue"),
        "sleep" => m(0.0, 0.0, -2.0, -4.0, "tiny"),
        "crazy" => m(1.16, 0.42, -16.0, 16.0, "laugh"),
        "proud" => m(0.0, 0.0, -14.0, -6.0, "smile"),
        _ => m(0.98, 1.0, 0.0, 2.0, "line"),
    }
}

fn hair_tone(s: &State) -> Tone {
    let c = s.color("hair", 0x5a3a28);
    let l = crate::look::lum(c);
    // black hair shines blue
    let base = if l < 0.20 { mix(c, 0x2c2d52, 0.55) } else { c };
    Tone { base, dark: mix(times(base, 0.58), 0x2a1a52, 0.30), lit: mix(base, if l < 0.20 { 0x9fb4f0 } else { 0xfff0d8 }, 0.42), ink: mix(times(base, 0.25), 0x1c1226, 0.6) }
}

/// Where the head looks: less than 0 is to the left.
fn way(s: &State) -> f32 {
    match s.s("look", "") {
        "l" => -1.0,
        "r" => 1.0,
        "c" => 0.12,
        v => v.parse().unwrap_or(0.35),
    }
}
fn large(c: &Canvas, s: &State, f: impl FnOnce(&Canvas)) {
    let k = if way(s) < -0.15 { K } else { -K };
    at(c, 0.0, LIFT, 0.0, k, K, f);
}
/// Hats that let the hair be as it is.
fn open_hat(h: &str) -> bool {
    matches!(h, "" | "0" | "crown" | "laurel" | "halo" | "headphones" | "party" | "none")
}

struct Lock {
    line: Vec<P>,
    wide: f32,
}
impl Lock {
    /// From the root over a bend to the tip; the wind moves the tip most.
    fn new(s: &State, seed: u32, root: P, bend: P, tip: P, wide: f32, loose: f32) -> Self {
        let ph = rnd(seed, s.seed % 97) * 6.3;
        let wind = 0.22 + (s.speed.abs() / 520.0).min(1.2);
        let q = |k: f32, d: f32| (s.now * (2.2 + rnd(seed, 9) * 1.4) + ph - d).sin() * k * wind * loose;
        let drag = -(s.speed.abs() / 520.0).min(1.2) * loose;
        let mid = ((bend.0 + tip.0) * 0.5 + q(8.0, 1.0) - drag * 26.0, (bend.1 + tip.1) * 0.5 + q(6.0, 1.0) + drag * 10.0);
        Self { line: smooth(&[root, (bend.0 + q(3.0, 0.3), bend.1 + q(3.0, 0.3)), mid, (tip.0 + q(20.0, 1.9) - drag * 80.0, tip.1 + q(12.0, 1.9) + drag * 34.0)], 9), wide }
    }
    fn shape(&self) -> Path {
        ribbon(&self.line, |t| self.wide * (0.55 + 0.45 * (t * 3.0).min(1.0)) * (1.0 - t.powf(2.2)).max(0.0))
    }
    /// A lock on its own, with its outline.
    fn draw(&self, c: &Canvas, t: &Tone) {
        let s = self.shape();
        c.draw_path(&s, &line(t.ink, 1.0, 11.0));
        self.paint(c, &s, t);
    }
    fn paint(&self, c: &Canvas, s: &Path, t: &Tone) {
        c.draw_path(s, &fill(t.base, 1.0));
        inside(c, s, |c| {
            let low: Vec<P> = self.line.iter().map(|p| (p.0 + self.wide * 0.30, p.1 + self.wide * 0.08)).collect();
            c.draw_path(&ribbon(&low, |k| self.wide * 0.5 * k.powf(0.4) * (1.0 - k * 0.5)), &fill(t.dark, 1.0));
        });
    }
}
/// Several locks as one mass: all outlines lie under all colours.
fn mass(c: &Canvas, cap: Option<&Path>, locks: &[Lock], t: &Tone) {
    let shapes: Vec<Path> = locks.iter().map(Lock::shape).collect();
    if let Some(p) = cap {
        c.draw_path(p, &line(t.ink, 1.0, 14.0));
    }
    for s in &shapes {
        c.draw_path(s, &line(t.ink, 1.0, 12.0));
    }
    if let Some(p) = cap {
        c.draw_path(p, &fill(t.base, 1.0));
    }
    for (l, s) in locks.iter().zip(&shapes) {
        l.paint(c, s, t);
    }
}

/// Hair that hangs behind the neck, drawn before the body.
pub fn behind(c: &Canvas, s: &State, who: &Who) {
    let style = s.s("style", "short");
    let t = hair_tone(s);
    let t = Tone { base: t.dark, dark: times(t.dark, 0.74), ..t };
    large(c, s, |c| match style {
        "long" | "wavy" => {
            let bulge = if style == "wavy" { 34.0 } else { 0.0 };
            c.draw_path(&blob(&[(-90.0, -150.0), (40.0, -240.0), (160.0, -150.0), (206.0 + bulge, 60.0), (190.0 + bulge, 250.0), (70.0, 300.0), (-70.0, 250.0), (-120.0, 60.0)]), &line(t.ink, 1.0, 13.0));
            c.draw_path(&blob(&[(-90.0, -150.0), (40.0, -240.0), (160.0, -150.0), (206.0 + bulge, 60.0), (190.0 + bulge, 250.0), (70.0, 300.0), (-70.0, 250.0), (-120.0, 60.0)]), &fill(t.base, 1.0));
            let l = |i: u32, a: P, b: P, d: P, w: f32| Lock::new(s, i, a, (b.0 + bulge * 0.6, b.1), (d.0 + bulge * if i % 2 == 0 { 1.0 } else { -0.4 }, d.1), w, 1.0);
            let locks = [
                l(1, (-60.0, 40.0), (-118.0, 200.0), (-104.0, 420.0), 74.0),
                l(2, (-10.0, 60.0), (-60.0, 260.0), (-34.0, 500.0), 84.0),
                l(3, (60.0, 60.0), (30.0, 280.0), (56.0, 540.0), 92.0),
                l(4, (120.0, 40.0), (130.0, 260.0), (142.0, 520.0), 92.0),
                l(5, (150.0, 0.0), (206.0, 220.0), (214.0, 450.0), 80.0),
            ];
            mass(c, None, &locks, &t);
        }
        "wild" => {
            for i in 0..5 {
                let a = 0.1 + i as f32 * 0.34;
                Lock::new(s, 60 + i, (60.0, 0.0), (60.0 + a.cos() * 140.0, a.sin() * 130.0), (60.0 + a.cos() * 250.0, 10.0 + a.sin() * 230.0), 80.0, 0.6).draw(c, &t);
            }
        }
        "thin" | "bald" | "none" => {}
        _ => {
            // short hair at the neck
            let locks = [
                Lock::new(s, 70, (110.0, -60.0), (180.0, 40.0), (150.0, 170.0), 74.0, 0.3),
                Lock::new(s, 71, (90.0, -20.0), (130.0, 80.0), (112.0, 200.0), 66.0, 0.3),
            ];
            if !who.old {
                mass(c, None, &locks, &t);
            }
        }
    });
}

/// "side" 1: the outer corner is on the right.
#[allow(clippy::too_many_arguments)]
fn eye(c: &Canvas, m: &Mood, who: &Who, open: f32, look: f32, iris: [u32; 4], at: P, (w, h): P, side: f32, lash_ink: u32) {
    let o = open.clamp(0.03, 1.2);
    let x = |k: f32| at.0 + k * w * side;
    let y = |k: f32| at.1 + k * h;
    let up = |k: f32| y(0.30 - (k + 0.30) * o);
    let mut b = PathBuilder::new();
    b.move_to((x(-0.5), y(0.16)));
    b.cubic_to((x(-0.42), up(0.44)), (x(0.20), up(0.72)), (x(0.52), y(0.30 - 0.32 * o)));
    b.cubic_to((x(0.46), y(0.40)), (x(-0.18), y(0.62)), (x(-0.5), y(0.16)));
    b.close();
    let white = b.detach();
    c.draw_path(&white, &fill(0xf6f4fb, 1.0));
    inside(c, &white, |c| {
        let (ix, iy) = (at.0 + look * w * 0.16 - side * w * 0.02, y(-0.02));
        let (rx, ry) = (w * 0.315 * m.pupil.max(0.6), h.min(w * 1.15) * 0.50 * m.pupil.max(0.6));
        let oval = |x: f32, y: f32, rx: f32, ry: f32| Rect::from_ltrb(x - rx, y - ry, x + rx, y + ry);
        c.draw_oval(oval(ix, iy, rx, ry), &fill(iris[0], 1.0));
        c.draw_oval(oval(ix, iy + ry * 0.02, rx * 0.88, ry * 0.91), &down(iy - ry, iy + ry, &[(0.0, iris[0], 1.0), (0.42, iris[1], 1.0), (0.72, iris[2], 1.0), (1.0, iris[3], 1.0)]));
        let q = if m.pupil < 0.7 { 0.26 } else { 0.40 };
        c.draw_oval(oval(ix, iy - ry * 0.02, rx * q, ry * (q + 0.02)), &fill(0x0b1228, 1.0));
        c.draw_oval(oval(ix, iy + ry * 0.62, rx * 0.52, ry * 0.20), &glow(iris[3], 0.6, 4.0));
        // shade of the lid
        let mut lid = PathBuilder::new();
        lid.move_to((x(-0.7), y(-1.2)));
        lid.line_to((x(-0.7), y(0.10)));
        lid.cubic_to((x(-0.42), up(0.24)), (x(0.20), up(0.48)), (x(0.7), y(0.36 - 0.24 * o)));
        lid.line_to((x(0.7), y(-1.2)));
        lid.close();
        c.draw_path(&lid.detach(), &fill(0x3a2f6a, 0.40));
        c.draw_oval(oval(ix - rx * 0.36, iy - ry * 0.40, rx * 0.36, ry * 0.27), &fill(0xffffff, 1.0));
        c.draw_oval(oval(ix + rx * 0.42, iy + ry * 0.36, rx * 0.17, ry * 0.14), &fill(0xffffff, 0.95));
    });
    // upper lashes: a thick stroke that swells to the outside
    let edge = |k: f32| smooth(&[(x(-0.52), y(0.18) - k), (x(-0.30), up(0.37) - k), (x(0.02), up(0.58) - k), (x(0.32), up(0.44) - k), (x(0.56), y(0.32 - 0.36 * o) - k)], 8);
    let mut lash = edge(-1.0);
    let mut top = edge(0.0);
    let (n, bold) = (top.len(), if who.woman { 0.15 } else { 0.11 });
    for (i, p) in top.iter_mut().enumerate() {
        let t = i as f32 / n as f32;
        p.1 -= w * (0.05 + bold * t.powf(0.8)) * (1.0 - (t - 0.93).max(0.0) * 9.0).max(0.1);
    }
    lash.push((x(if who.woman { 0.70 } else { 0.62 }), y(0.16 - 0.34 * o)));
    top.reverse();
    lash.extend(top);
    c.draw_path(&poly(&lash), &fill(lash_ink, 1.0));
    if who.woman {
        for (a, l) in [(0.40f32, 0.20f32), (0.50, 0.16)] {
            let (px, py) = (x(a), crate::gfx::lerp(up(0.40), y(0.3 - 0.36 * o), (a - 0.3) * 3.0));
            c.draw_path(&poly(&[(px - 5.0 * side, py), (px + 6.0 * side, py + 2.0), (px + l * w * side, py - l * h * 0.8)]), &fill(lash_ink, 1.0));
        }
    }
    ink_as(c, &[(x(0.50), y(0.12)), (x(0.34), y(0.40)), (x(0.08), y(0.47))], |t| 7.0 * (1.0 - t), lash_ink, 0.9);
    ink(c, &[(x(-0.34), up(0.62) - w * 0.10), (x(0.02), up(0.80) - w * 0.10), (x(0.40), up(0.62) - w * 0.08)], 4.4, who.skin.dark);
}

/// The iris from dark to light. Dark skin has dark eyes; others differ from person to person.
fn iris(s: &State) -> [u32; 4] {
    let brown = [0x2a1420, 0x6a3a28, 0xb06a3c, 0xf0c890];
    let skin = s.s("skin", "");
    if matches!(skin, "3" | "4") {
        return brown;
    }
    match (rnd(s.seed, 77) * 6.0) as u32 {
        0 => [0x14213f, 0x24608c, 0x3fb0b8, 0xb8f4e4],
        1 => [0x16264e, 0x2f58a8, 0x5a9ae8, 0xc8ecff],
        2 => [0x12302c, 0x2a6a4a, 0x62a860, 0xd8f0a8],
        3 => [0x2a1c18, 0x7a4a1c, 0xd08a30, 0xffe0a0],
        _ => brown,
    }
}

pub fn draw(g: &Pen, s: &State, who: &Who) {
    let c = g.c;
    let face = s.s("face", "neutral").to_string();
    let m = mood(&face);
    let t = hair_tone(s);
    let sk = who.skin;
    let hat = s.s("hat", "").to_string();
    let style = s.s("style", "short").to_string();
    let blink = {
        let q = (s.now + rnd(s.seed, 1) * 3.0) % 3.4;
        if q < 0.13 { 0.08 } else { 1.0 }
    };
    let (_, fk) = s.step("face", 0.16);
    let pop = if fk < 1.0 { 1.0 + 0.10 * (fk * PI).sin() } else { 1.0 };
    let gaze = -(way(s).abs() - 0.35).max(0.0) * 0.8 + wander(s.seed + 3, s.t * 0.7) * 0.25;
    let look_y = s.f("looky", 0.0) * 10.0;
    large(c, s, |c| {
        // ---- ear, face ----
        let shape = if who.woman {
            "M-136 -120 C-146 -60 -142 -20 -138 18 C-138 62 -130 104 -106 138 C-84 168 -58 194 -34 206 C-22 211 -8 211 6 204 C46 186 96 146 122 92 C138 58 150 10 152 -40 L150 -170 L-100 -190 Z"
        } else {
            "M-136 -120 C-146 -60 -142 -20 -140 20 C-140 72 -134 122 -108 158 C-88 184 -62 208 -40 216 C-24 221 -4 221 12 214 C56 194 104 160 126 104 C140 64 150 10 152 -40 L150 -170 L-100 -190 Z"
        };
        let ear = svg("M132 24 C150 -18 186 -14 180 30 C176 66 150 92 126 88 Z");
        c.draw_path(&ear, &line(sk.ink, 1.0, 11.0));
        c.draw_path(&ear, &fill(sk.dark, 1.0));
        ink(c, &[(148.0, 14.0), (166.0, 20.0), (150.0, 56.0)], 4.0, sk.ink);
        let skull = svg(shape);
        c.draw_path(&skull, &line(sk.ink, 1.0, 12.0));
        c.draw_path(&skull, &fill(sk.base, 1.0));
        let bald = matches!(style.as_str(), "thin" | "bald" | "none") && open_hat(&hat);
        inside(c, &skull, |c| {
            if !bald {
                // the shade of the hair on the forehead and at the side
                c.draw_path(&svg("M-160 -200 L170 -200 L170 120 C140 140 118 120 116 60 C112 20 108 -10 84 -40 C60 -14 40 -44 26 -64 C8 -30 -20 -46 -34 -66 C-52 -36 -84 -44 -96 -60 C-110 -26 -126 -10 -150 0 Z"), &fill(sk.dark, 1.0));
            }
            c.draw_path(&svg("M160 40 C120 96 70 150 4 180 C-20 190 -40 196 -60 184 L-20 240 L180 220 Z"), &fill(sk.dark, 1.0));
            let red = matches!(face.as_str(), "happy" | "grin" | "proud" | "smug" | "yell") || s.has("blush");
            if red || who.woman {
                let a = if red { 0.46 } else { 0.24 };
                for (x, w) in [(-100.0f32, 34.0f32), (72.0, 46.0)] {
                    c.draw_oval(Rect::from_ltrb(x - w, 84.0, x + w, 118.0), &soft(0xf2677c, a, 11.0));
                    if red {
                        for i in 0..3 {
                            let q = x - 14.0 + i as f32 * 13.0;
                            c.draw_line((q + 5.0, 92.0), (q - 4.0, 108.0), &line(0xd9566e, 0.75, 4.0));
                        }
                    }
                }
            }
            if s.s("beard", "") == "stubble" {
                c.draw_path(&svg("M-140 90 C-110 120 -70 104 -30 112 C20 104 70 110 140 40 L140 240 L-140 240 Z"), &fill(t.base, 0.26));
            }
            // a cold shade falls over a face that sees something terrible
            if matches!(face.as_str(), "shock" | "sick") {
                c.draw_rect(Rect::from_ltrb(-200.0, -200.0, 200.0, 30.0), &down(-160.0, 30.0, &[(0.0, 0x4a5aa8, 0.62), (1.0, 0x4a5aa8, 0.0)]));
                for i in 0..9 {
                    let x = 24.0 + i as f32 * 13.0;
                    c.draw_line((x, -120.0), (x, -50.0 + (i % 3) as f32 * 16.0), &line(0x3a4690, 0.55, 3.0));
                }
            }
            if who.old {
                for (a, b, d) in [((-122.0, 74.0), (-108.0, 84.0), (-92.0, 86.0)), ((34.0, 92.0), (58.0, 98.0), (88.0, 88.0)), ((-88.0, 108.0), (-98.0, 128.0), (-88.0, 150.0)), ((26.0, 104.0), (42.0, 126.0), (34.0, 154.0)), ((-80.0, -98.0), (-20.0, -106.0), (50.0, -98.0))] {
                    ink(c, &[a, b, d], 4.4, sk.dark);
                }
            }
        });
        // ---- eyes ----
        let size = |k: f32| if who.woman { (74.0 + 24.0 * k, 92.0 + 6.0 * k) } else { (70.0 + 20.0 * k, 66.0 + 6.0 * k) };
        let lash = mix(t.ink, 0x22162a, 0.7);
        for (k, x, side) in [(0.0f32, -92.0f32, -1.0f32), (1.0, 58.0, 1.0)] {
            let (w, h) = size(k);
            let open = m.open * blink * pop;
            let y = 34.0 + look_y;
            if m.open < 0.0 {
                // > <
                for q in [-1.0f32, 1.0] {
                    ink(c, &[(x + side * w * 0.42, y + q * h * 0.30), (x, y + q * 4.0), (x - side * w * 0.34, y)], 11.0, lash);
                }
            } else if open < 0.18 {
                let d = if matches!(face.as_str(), "proud") { -1.0 } else { 1.0 };
                ink(c, &[(x - w * 0.46, y + 8.0 - d * 6.0), (x, y + 8.0 + d * 14.0), (x + w * 0.46, y + 8.0 - d * 6.0)], 12.0, lash);
            } else {
                eye(c, &m, who, open, gaze, iris(s), (x, y), (w, h), side, lash);
                if face == "sad" {
                    c.draw_oval(Rect::from_ltrb(x - w * 0.30, y + h * 0.26, x + w * 0.30, y + h * 0.48), &fill(0xd8f0ff, 0.9));
                }
            }
        }
        // ---- brows ----
        let bold = if who.woman { 11.0 } else { 19.0 };
        let (u, a) = (m.up * 1.3 - (pop - 1.0) * 60.0 + if who.woman { 0.0 } else { 10.0 } + look_y, m.angry);
        let brow = mix(t.dark, t.ink, 0.4);
        ink_as(c, &[(-56.0, -42.0 + u + a * 0.9), (-90.0, -60.0 + u + a * 0.1), (-132.0, -46.0 + u - a * 0.7)], |k| bold * (1.0 - k * 0.8), brow, 1.0);
        ink_as(c, &[(4.0, -42.0 + u + a * 0.9), (54.0, -64.0 + u + a * 0.1), (116.0, -44.0 + u - a * 0.7)], |k| bold * 1.1 * (1.0 - k * 0.8), brow, 1.0);
        // ---- nose ----
        let nose = if who.woman { "M-40 78 C-52 92 -50 102 -36 104 C-30 100 -30 92 -40 78 Z" } else { "M-36 52 C-50 82 -62 96 -56 106 C-48 114 -30 112 -20 104 C-28 92 -34 74 -36 52 Z" };
        c.draw_path(&svg(nose), &fill(sk.dark, 1.0));
        if who.woman { ink(c, &[(-42.0, 82.0), (-49.0, 97.0), (-38.0, 104.0)], 5.0, sk.ink) } else { ink(c, &[(-40.0, 58.0), (-60.0, 98.0), (-38.0, 109.0)], 6.0, sk.ink) }
        beard(c, s, &t, false);
        mouth(c, s, &m, lash, &sk);
        beard(c, s, &t, true);
        // ---- on the face ----
        if s.has("glasses") {
            for (x, r) in [(-92.0f32, 54.0f32), (58.0, 64.0)] {
                let lens = Rect::from_ltrb(x - r, 34.0 - r * 0.92, x + r, 34.0 + r * 0.92);
                c.draw_oval(lens, &fill(0xdff2ff, 0.16));
                c.draw_line((x - r * 0.3, 34.0 - r * 0.7), (x - r * 0.66, 34.0 - r * 0.1), &line(0xffffff, 0.8, 7.0));
                c.draw_oval(lens, &line(0x2a2030, 1.0, 8.0));
            }
            c.draw_line((-38.0, 26.0), (-6.0, 26.0), &line(0x2a2030, 1.0, 8.0));
            c.draw_line((122.0, 24.0), (150.0, 16.0), &line(0x2a2030, 1.0, 8.0));
        }
        if s.has("patch") {
            c.draw_line((-130.0, -60.0), (160.0, 10.0), &line(0x1c1620, 1.0, 11.0));
            c.draw_path(&svg("M8 -18 C40 -40 90 -36 112 -8 C112 50 90 84 58 88 C24 80 6 40 8 -18 Z"), &fill(0x241c28, 1.0));
        }
        if s.has("mask") {
            cel(c, &svg("M-140 74 C-100 60 -60 62 -40 70 C20 60 90 56 134 40 C132 120 90 190 10 214 C-40 222 -100 180 -128 130 Z"), &Tone::of(0xe6f2f4), 10.0, 16.0);
            for y in [110.0f32, 142.0] {
                ink(c, &[(-120.0, y), (-30.0, y + 8.0), (90.0, y - 16.0)], 4.0, 0x9ab8c4);
            }
        }
        // ---- hair ----
        c.save();
        if !open_hat(&hat) {
            c.clip_rect(Rect::from_ltrb(-500.0, -150.0, 500.0, 600.0), None, None);
        }
        front(c, s, &style, &t, who);
        c.restore();
        // ---- signs of an anime ----
        if matches!(face.as_str(), "worried" | "shock" | "sick") || s.has("sweat") {
            let k = (s.now * 0.7 + rnd(s.seed, 5)) % 1.0;
            at(c, 128.0, -70.0 + k * 90.0, 0.0, 1.0, 1.0, |c| {
                let d = svg("M0 -44 C24 -4 26 30 0 32 C-26 30 -24 -4 0 -44 Z");
                c.draw_path(&d, &line(0x3a6a9a, clamp01((1.0 - k) * 3.0), 8.0));
                c.draw_path(&d, &fill(0xbfe6ff, clamp01((1.0 - k) * 3.0)));
                c.draw_oval(Rect::from_ltrb(-12.0, 2.0, -2.0, 18.0), &fill(0xffffff, clamp01((1.0 - k) * 3.0)));
            });
        }
        if matches!(face.as_str(), "angry" | "yell") {
            let k = 1.0 + (s.now * 9.0).sin() * 0.08;
            at(c, 96.0, -170.0, 12.0, k, k, |c| {
                for i in 0..4 {
                    c.save();
                    c.rotate(i as f32 * 90.0, None);
                    c.draw_path(&svg("M10 34 C12 16 16 12 34 10"), &line(0xffffff, 1.0, 20.0));
                    c.draw_path(&svg("M10 34 C12 16 16 12 34 10"), &line(0xe0364a, 1.0, 11.0));
                    c.restore();
                }
            });
        }
    });
    if !hat.is_empty() && hat != "0" && hat != "none" {
        let (_, k) = s.step("hat", 0.35);
        let d = if way(s) < -0.15 { -1.0 } else { 1.0 };
        let drop = (1.0 - out_bounce(k)) * -110.0;
        g.at(-1.5 * d, LIFT - 100.0 * K + drop, -3.0 * d, 0.49 * d, 0.49, |g| crate::person::hat(g, &hat, s.color("hatc", 0), s.now));
    }
    if face == "sleep" {
        for i in 0..3 {
            let k = (s.now * 0.45 + i as f32 / 3.0) % 1.0;
            g.with_alpha((1.0 - k) * (k * 6.0).min(1.0), |g| g.outlined("Z", 46.0 + k * 40.0, -90.0 - k * 80.0, Face::Title, 22.0 + k * 22.0, 0xffffff, 0x3a4690, 6.0));
        }
    }
}

fn mouth(c: &Canvas, s: &State, m: &Mood, ink_: u32, sk: &Tone) {
    let talk = s.has("talk");
    let kind = if talk {
        // the shapes of a mouth that speaks, eight a second
        ["open", "line", "wide", "small", "open", "small", "wide"][((s.now * 8.0) as u32 as f32 * 1.7 + rnd((s.now * 8.0) as u32, 3) * 3.0) as usize % 7]
    } else {
        m.mouth
    };
    let hole = |c: &Canvas, wide: f32, high: f32, teeth: bool| {
        let lip = svg(&format!("M{0} 136 C{1} 132 {2} 132 {3} 133 C{4} {5} {6} {5} {0} 136 Z", -29.0 - wide, -29.0 - wide * 0.4, -29.0 + wide * 0.5, -29.0 + wide * 1.05, -29.0 + wide * 0.9, 140.0 + high * 1.3, -29.0 - wide * 0.8));
        c.draw_path(&lip, &fill(0x6b1f33, 1.0));
        inside(c, &lip, |c| {
            c.draw_oval(Rect::from_ltrb(-29.0 - wide * 0.7, 130.0 + high * 0.66, -29.0 + wide * 0.8, 160.0 + high), &fill(0xe0707c, 1.0));
            if teeth {
                c.draw_rect(Rect::from_ltrb(-29.0 - wide * 1.2, 120.0, -29.0 + wide * 1.2, 136.0 + high * 0.24), &fill(0xffffff, 1.0));
            }
        });
        c.draw_path(&lip, &line(ink_, 1.0, 6.0));
    };
    match kind {
        "open" => hole(c, 30.0, 26.0, true),
        "wide" => hole(c, 38.0, 18.0, true),
        "small" => hole(c, 17.0, 14.0, false),
        "laugh" => hole(c, 52.0, 44.0, true),
        "shout" => hole(c, 44.0, 58.0 + (s.now * 22.0).sin() * 4.0, true),
        "o" => hole(c, 17.0, 36.0, false),
        "tiny" => hole(c, 9.0, 9.0 + (s.now * 2.4).sin() * 3.0, false),
        "teeth" => {
            let lip = svg("M-68 142 C-40 130 -10 130 16 138 C14 160 -58 166 -68 142 Z");
            c.draw_path(&lip, &fill(0xffffff, 1.0));
            c.draw_line((-64.0, 148.0), (12.0, 146.0), &line(ink_, 0.8, 4.0));
            c.draw_path(&lip, &line(ink_, 1.0, 6.0));
        }
        "smile" => ink(c, &[(-72.0, 132.0), (-30.0, 156.0), (14.0, 130.0)], 7.6, ink_),
        "smirk" => ink(c, &[(-58.0, 146.0), (-26.0, 150.0), (18.0, 126.0)], 7.6, ink_),
        "frown" => ink(c, &[(-60.0, 156.0), (-30.0, 140.0), (4.0, 154.0)], 7.6, ink_),
        "flat" => ink(c, &[(-58.0, 145.0), (-28.0, 144.0), (2.0, 146.0)], 7.0, ink_),
        "wavy" => ink(c, &[(-66.0, 148.0), (-50.0, 138.0), (-34.0, 150.0), (-18.0, 138.0), (0.0, 150.0), (12.0, 142.0)], 7.4, ink_),
        "tongue" => {
            c.draw_path(&svg("M-24 144 C-26 176 4 178 6 143 Z"), &fill(0xe0707c, 1.0));
            c.draw_path(&svg("M-24 144 C-26 176 4 178 6 143 Z"), &line(ink_, 1.0, 5.0));
            ink(c, &[(-62.0, 146.0), (-28.0, 146.0), (12.0, 142.0)], 7.4, ink_);
        }
        _ => {
            ink(c, &[(-58.0, 143.0), (-29.0, 148.0), (0.0, 141.0)], 7.0, ink_);
            ink(c, &[(-40.0, 163.0), (-28.0, 166.0), (-14.0, 163.0)], 4.0, sk.dark);
        }
    }
}

fn beard(c: &Canvas, s: &State, t: &Tone, over: bool) {
    match (s.s("beard", ""), over) {
        ("full", false) => {
            let b = svg("M-134 78 C-112 118 -88 112 -66 112 C-44 104 -10 104 12 112 C44 120 84 100 118 40 L148 20 C146 130 104 214 40 262 C6 288 -40 284 -66 258 C-108 216 -134 150 -134 78 Z");
            c.draw_path(&b, &line(t.ink, 1.0, 11.0));
            c.draw_path(&b, &fill(t.base, 1.0));
            inside(c, &b, |c| {
                c.draw_path(&svg("M160 40 C120 130 60 200 -20 230 L0 320 L200 260 Z"), &fill(t.dark, 1.0));
                for i in 0..5 {
                    let x = -80.0 + i as f32 * 32.0;
                    ink(c, &[(x, 180.0), (x + 6.0, 214.0), (x + 18.0, 246.0)], 5.0, t.dark);
                }
            });
        }
        ("goatee", false) => cel(c, &svg("M-56 172 C-40 166 -14 166 4 172 C4 214 -14 250 -30 262 C-46 246 -56 212 -56 172 Z"), t, 10.0, 12.0),
        ("mustache", true) | ("full", true) => cel(c, &svg("M-36 116 C-54 104 -92 112 -108 140 C-84 134 -58 138 -36 128 C-10 138 24 134 50 134 C36 108 -10 102 -36 116 Z"), t, 9.0, 8.0),
        ("handlebar", true) => cel(c, &svg("M-36 116 C-56 102 -90 122 -122 100 C-124 134 -74 144 -36 128 C0 144 50 134 66 94 C36 116 -8 102 -36 116 Z"), t, 9.0, 8.0),
        _ => {}
    }
}

/// The hair around and over the face.
fn front(c: &Canvas, s: &State, style: &str, t: &Tone, who: &Who) {
    let l = |i: u32, a: P, b: P, d: P, w: f32, k: f32| Lock::new(s, i, a, b, d, w, k);
    let cap = svg("M-140 -20 C-184 -110 -168 -214 -82 -262 C-10 -300 102 -290 158 -222 C206 -164 206 -70 176 20 C166 -20 150 -60 128 -86 C80 -110 -60 -116 -110 -92 C-128 -70 -138 -46 -140 -20 Z");
    let gloss = |c: &Canvas, cap: &Path| {
        inside(c, cap, |c| {
            c.draw_path(&svg("M210 -260 C150 -240 150 -120 178 40 L240 40 L240 -260 Z"), &fill(t.dark, 1.0));
            for (a, b, d) in [((-20.0, -288.0), (-90.0, -230.0), (-134.0, -120.0)), ((0.0, -288.0), (-40.0, -240.0), (-66.0, -140.0)), ((14.0, -290.0), (30.0, -230.0), (36.0, -150.0)), ((30.0, -288.0), (92.0, -240.0), (118.0, -140.0))] {
                ink(c, &[a, b, d], 5.4, t.dark);
            }
            // the ring of light, broken into teeth
            let row = |up: bool| (0..=18).map(move |i| {
                let k = i as f32 / 18.0;
                let tooth = if i % 2 == 0 { 1.0 } else { 0.0 };
                (-138.0 + k * 268.0, if up { -178.0 - tooth * 13.0 } else { -156.0 + tooth * 20.0 } - (k * PI).sin() * 42.0)
            });
            let ring: Vec<P> = row(true).chain(row(false).collect::<Vec<_>>().into_iter().rev()).collect();
            c.draw_path(&poly(&ring), &fill(t.lit, 0.95));
        });
    };
    match style {
        "side" | "slick" => {
            let cap = svg("M-126 -88 C-176 -170 -150 -262 -56 -290 C40 -314 136 -286 170 -216 C200 -150 196 -50 170 40 C160 10 150 -20 140 -48 C126 -100 40 -146 -36 -142 C-86 -138 -110 -116 -126 -88 Z");
            mass(c, Some(&cap), &[l(30, (124.0, -120.0), (162.0, -40.0), (160.0, 50.0), 44.0, 0.2)], t);
            inside(c, &cap, |c| {
                for i in 0..6 {
                    let k = i as f32;
                    ink(c, &[(-116.0 + k * 26.0, -108.0 - k * 6.0), (-80.0 + k * 34.0, -190.0 - k * 5.0), (60.0 + k * 22.0, -236.0 + k * 22.0), (170.0, -150.0 + k * 26.0)], 7.0, t.dark);
                }
                c.draw_path(&ribbon(&smooth(&[(-110.0, -190.0), (-20.0, -246.0), (90.0, -230.0)], 10), |k| 22.0 * (k * PI).sin()), &fill(t.lit, 0.95));
                c.draw_path(&svg("M210 -260 C150 -240 150 -120 178 60 L240 40 L240 -260 Z"), &fill(t.dark, 1.0));
            });
        }
        "bowl" => {
            let cap = svg("M-154 -30 C-194 -130 -168 -230 -82 -276 C-6 -312 108 -300 166 -230 C216 -160 210 -40 186 76 C160 84 140 70 130 40 C128 0 124 -30 118 -48 C40 -30 -80 -28 -154 -30 Z");
            mass(c, Some(&cap), &[], t);
            gloss(c, &cap);
            for i in 0..7 {
                let x = -130.0 + i as f32 * 38.0;
                ink(c, &[(x * 0.8, -120.0), (x * 0.95, -80.0), (x, -40.0)], 5.0, t.dark);
            }
        }
        "bun" => {
            cel(c, &blob(&[(96.0, -300.0), (150.0, -366.0), (222.0, -340.0), (236.0, -268.0), (190.0, -214.0), (124.0, -230.0)]), t, 13.0, 24.0);
            ink(c, &[(128.0, -300.0), (176.0, -330.0), (214.0, -290.0)], 7.0, t.dark);
            let locks = [
                l(32, (20.0, -226.0), (-90.0, -170.0), (-150.0, 6.0), 84.0, 0.2),
                l(33, (30.0, -226.0), (110.0, -170.0), (162.0, 40.0), 84.0, 0.2),
                l(34, (140.0, -40.0), (166.0, 60.0), (150.0, 170.0), 20.0, 1.0),
            ];
            mass(c, Some(&cap), &locks, t);
            gloss(c, &cap);
        }
        "curly" => {
            let mut balls = vec![];
            for i in 0..13 {
                let a = PI * (0.93 + 1.10 * i as f32 / 12.0);
                balls.push((14.0 + a.cos() * 160.0, -120.0 + a.sin() * 150.0, 50.0 + rnd(s.seed, i) * 14.0));
            }
            for i in 0..6 {
                balls.push((-112.0 + i as f32 * 46.0, -126.0 - (i as f32 * 1.3).sin().abs() * 16.0, 36.0));
            }
            balls.push((20.0, -190.0, 110.0));
            for b in &balls {
                c.draw_circle((b.0, b.1), b.2, &line(t.ink, 1.0, 13.0));
            }
            for b in &balls {
                c.draw_circle((b.0, b.1), b.2, &fill(t.base, 1.0));
            }
            for (i, b) in balls.iter().enumerate() {
                let (x, y, r) = *b;
                ink(c, &[(x + r * 0.7, y - r * 0.2), (x + r * 0.5, y + r * 0.6), (x - r * 0.3, y + r * 0.7)], r * 0.22, t.dark);
                if i % 2 == 0 {
                    ink(c, &[(x - r * 0.6, y + r * 0.1), (x - r * 0.4, y - r * 0.5), (x + r * 0.2, y - r * 0.6)], r * 0.18, t.lit);
                }
            }
        }
        "wild" => {
            let mut locks = vec![];
            for i in 0..11 {
                let a = PI * (0.98 + 1.06 * i as f32 / 10.0);
                let far = 262.0 + rnd(s.seed, i + 9) * 60.0;
                locks.push(l(40 + i, (14.0 + a.cos() * 60.0, -130.0 + a.sin() * 40.0), (14.0 + a.cos() * 170.0, -120.0 + a.sin() * 170.0), (14.0 + (a + 0.12).cos() * far, -110.0 + (a + 0.12).sin() * far * 0.92), 96.0, 0.4));
            }
            locks.extend([l(52, (-40.0, -200.0), (-90.0, -130.0), (-130.0, -10.0), 64.0, 0.4), l(53, (0.0, -200.0), (-20.0, -120.0), (-30.0, 6.0), 66.0, 0.4), l(54, (50.0, -200.0), (60.0, -120.0), (90.0, -6.0), 66.0, 0.4)]);
            mass(c, Some(&cap), &locks, t);
        }
        "thin" => {
            cel(c, &svg("M112 -70 C150 -110 200 -80 190 0 C184 50 160 80 140 60 C140 20 128 -30 112 -70 Z"), t, 11.0, 18.0);
            for i in 0..3 {
                ink(c, &[(60.0 - i as f32 * 40.0, -186.0), (100.0 - i as f32 * 36.0, -212.0), (150.0 - i as f32 * 20.0, -180.0)], 6.0, t.base);
            }
            c.draw_oval(Rect::from_ltrb(-90.0, -176.0, -20.0, -140.0), &fill(who.skin.lit, 0.9));
        }
        "bald" | "none" => {
            c.draw_oval(Rect::from_ltrb(-90.0, -176.0, -20.0, -140.0), &fill(who.skin.lit, 0.9));
        }
        _ if who.woman => {
            let wave = if style == "wavy" { 1.0 } else { 0.5 };
            let locks = [
                l(20, (-60.0, -190.0), (-118.0, -120.0), (-168.0, 60.0), 62.0, wave),
                l(21, (-40.0, -200.0), (-84.0, -110.0), (-104.0, 8.0), 64.0, 0.45),
                l(22, (-10.0, -200.0), (-36.0, -110.0), (-20.0, 26.0), 66.0, 0.5),
                l(23, (20.0, -200.0), (34.0, -110.0), (62.0, 2.0), 66.0, 0.5),
                l(24, (60.0, -200.0), (96.0, -110.0), (128.0, 12.0), 64.0, 0.5),
                l(25, (110.0, -170.0), (156.0, -60.0), (176.0, 190.0), 60.0, 0.8),
            ];
            mass(c, Some(&cap), &locks, t);
            gloss(c, &cap);
        }
        _ => {
            let locks = [
                l(80, (-60.0, -200.0), (-130.0, -160.0), (-160.0, -36.0), 58.0, 0.3),
                l(81, (-40.0, -206.0), (-84.0, -140.0), (-96.0, -24.0), 62.0, 0.3),
                l(82, (0.0, -206.0), (-26.0, -140.0), (-14.0, -8.0), 66.0, 0.3),
                l(83, (40.0, -206.0), (44.0, -140.0), (70.0, -20.0), 62.0, 0.3),
                l(84, (80.0, -200.0), (108.0, -140.0), (132.0, -8.0), 58.0, 0.3),
                l(85, (120.0, -160.0), (156.0, -80.0), (160.0, 64.0), 46.0, 0.3),
                // the crown of the head is never quite flat
                l(86, (40.0, -240.0), (90.0, -300.0), (170.0, -312.0), 44.0, 0.4),
                l(87, (110.0, -210.0), (180.0, -220.0), (230.0, -160.0), 46.0, 0.4),
            ];
            mass(c, Some(&cap), &locks, t);
            gloss(c, &cap);
        }
    }
}
