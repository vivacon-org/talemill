//! The animals. Each stands on the origin and looks right.
use crate::gfx::*;
use crate::person::hat;
use crate::stage::State;
use std::f32::consts::TAU;

fn gait(s: &State) -> (bool, bool) {
    let v = s.speed.abs();
    let p = s.s("pose", "");
    (p == "run" || (p.is_empty() && v > 420.0), p == "walk" || (p.is_empty() && v > 40.0))
}

/// An eye that carries the acting. open 0..1.4, lid: angle of an angry brow.
#[allow(clippy::too_many_arguments)]
fn eye(g: &Pen, s: &State, x: f32, y: f32, r: f32, iris: u32, face: &str, side: f32) {
    let (open, pupil, brow): (f32, f32, Option<f32>) = match face {
        "angry" => (0.8, 0.8, Some(24.0)),
        "smug" => (0.5, 1.0, Some(8.0)),
        "sus" => (0.42, 1.0, Some(4.0)),
        "shock" => (1.3, 0.5, Some(-14.0)),
        "tired" => (0.35, 0.9, None),
        "sad" | "worried" => (1.05, 1.0, Some(-22.0)),
        "sleep" => (0.0, 0.0, None),
        "dead" => (-1.0, 0.0, None),
        "crazy" => (1.3, 0.4, Some(14.0)),
        _ => (1.0, 1.0, None),
    };
    let blink = if (s.now + rnd(s.seed, 1) * 3.0) % 3.1 < 0.12 { 0.1 } else { 1.0 };
    if open < 0.0 {
        for q in [-1.0, 1.0] {
            g.seg((x - r * 0.7, y - r * 0.7 * q), (x + r * 0.7, y + r * 0.7 * q), INK, r * 0.32);
        }
        return;
    }
    let o = open * blink;
    if o < 0.15 {
        g.line(&curve(&[(x - r, y), (x, y + r * 0.4), (x + r, y)], false), INK, r * 0.28);
        return;
    }
    if g.look.shadow() {
        return g.fill(&oval(x, y, r * 0.42, r * 0.42), 0xffffff);
    }
    let e = oval(x, y, r, r * o.clamp(0.4, 1.25));
    g.fill(&e, if iris == 0 { 0xffffff } else { iris });
    g.inside(&e, |g| {
        let p = r * 0.52 * pupil;
        let lx = s.f("look", 0.3) * r * 0.35;
        g.fill(&oval(x + lx, y, p, p * 1.1), INK);
        g.fill(&oval(x + lx + p * 0.35, y - p * 0.4, p * 0.32, p * 0.32), 0xffffff);
    });
    g.line(&e, INK, r * 0.2);
    if o < 0.7 {
        g.seg((x - r * 1.05, y - r * o * 0.8), (x + r * 1.05, y - r * o * 0.8), INK, r * 0.3);
    }
    if let Some(a) = brow {
        g.at(x, y - r * 1.45, a * side, 1.0, 1.0, |g| g.seg((-r * 0.9, 0.0), (r * 0.9, 0.0), INK, r * 0.36));
    }
}

fn wear_hat(g: &Pen, s: &State, x: f32, y: f32, k: f32, rot: f32) {
    let h = s.s("hat", "").to_string();
    if !h.is_empty() && h != "0" {
        let (_, p) = s.step("hat", 0.35);
        g.at(x, y - (1.0 - out_bounce(p)) * 160.0, rot, k, k, |g| hat(g, &h, s.color("hatc", 0), s.now));
    }
}

pub fn emu(g: &Pen, s: &State) {
    let (run, walk) = gait(s);
    let face = s.s("face", "neutral").to_string();
    let pose = s.s("pose", "").to_string();
    let f = if run { 2.6 } else { 1.3 };
    let a = s.t * f * TAU + (s.seed % 11) as f32;
    let body = s.color("top", 0x7a5c47);
    let moving = run || walk;
    let bob = if moving { a.cos().abs() * if run { 20.0 } else { 9.0 } } else { (s.t * 2.4).sin() * 3.0 };
    // legs
    for (i, m) in [-1.0f32, 1.0].iter().enumerate() {
        let st = if run { 88.0 } else { 44.0 };
        let (fx, fy) = if moving { (a.sin() * st * m, -((a.cos() * m).max(0.0)) * if run { 64.0 } else { 26.0 }) } else { (m * 26.0, 0.0) };
        let hip = (m * 16.0 - 4.0, -172.0 - bob);
        let knee = (hip.0 + (fx - hip.0) * 0.45 - 22.0, (hip.1 + fy) / 2.0 - 8.0);
        g.limb(&curve(&[hip, knee, (fx - 4.0, fy - 10.0)], false), if i == 0 { 0x8a8272 } else { 0x9c937f }, 14.0);
        for t in [-1.0, 0.0, 1.0] {
            g.limb(&poly(&[(fx - 4.0, fy - 8.0), (fx + 24.0, fy - 2.0 + t * 7.0)]), 0x8a8272, 7.0);
        }
    }
    let lean = if run { 10.0 } else { 0.0 };
    g.at(0.0, -bob, lean, 1.0, 1.0, |g| {
        // shaggy body
        let mut pts = vec![];
        let n = 26;
        for i in 0..n {
            let an = i as f32 / n as f32 * TAU;
            let tuft = if i % 2 == 0 { 1.0 } else { 0.90 };
            let droop = if an.sin() > 0.0 { 1.18 } else { 1.0 };
            pts.push((an.cos() * 122.0 * tuft - 10.0, -226.0 + an.sin() * 76.0 * tuft * droop));
        }
        let b = curve(&pts, true);
        g.shaded(&b, body, &oval(-10.0, -160.0, 150.0, 42.0));
        g.inside(&b, |g| {
            for i in 0..16 {
                let x = -110.0 + rnd(5, i) * 200.0;
                let y = -280.0 + rnd(6, i) * 110.0;
                g.line(&curve(&[(x, y), (x - 10.0, y + 14.0), (x - 14.0, y + 30.0)], false), dark(body, 0.35), 4.5);
            }
        });
        // tail
        g.shape(&curve(&[(-104.0, -250.0), (-160.0, -214.0), (-150.0, -196.0), (-164.0, -170.0), (-112.0, -186.0)], true), dark(body, 0.15));
        // neck and head
        let peck = pose == "peck";
        let k = if peck { (s.t * 1.6 * TAU).sin() * 0.5 + 0.5 } else { 0.0 };
        let sway = (s.t * 1.1 * TAU / 2.0).sin() * 5.0 + if moving { a.sin() * 12.0 } else { 0.0 };
        let stretch = s.glide("neck", 1.0, 0.3);
        let hx = lerp(108.0 + sway + if run { 46.0 } else { 0.0 }, 176.0, k);
        let hy = lerp(-226.0 - 232.0 * stretch + if run { 60.0 } else { 0.0 }, -70.0 + bob, k);
        let neck = curve(&[(62.0, -240.0), (104.0, -286.0), (hx - 22.0, (hy - 270.0) / 2.0 + 10.0), (hx - 8.0, hy + 14.0)], false);
        g.limb(&neck, dark(body, 0.12), 36.0);
        g.linea(&neck, 0x9fc0cf, 14.0, 0.85);
        g.at(hx, hy, if peck { 40.0 * k } else { 0.0 } + s.f("tilt", 0.0), 1.0, 1.0, |g| {
            // crest
            for i in 0..5 {
                let q = -30.0 + i as f32 * 12.0;
                g.line(&curve(&[(q, -26.0), (q - 10.0, -52.0), (q - 22.0 + (s.now * 4.0 + i as f32).sin() * 3.0, -64.0)], false), INK, 7.0);
            }
            let open = if matches!(face.as_str(), "yell" | "shock" | "angry") || s.has("talk") { 7.0 + 6.0 * (s.now * 14.0).sin().abs() } else { 0.0 };
            g.shape(&curve(&[(26.0, 0.0), (92.0, 12.0 + open), (84.0, 20.0 + open), (28.0, 20.0)], true), 0x4b3d38);
            g.shape(&curve(&[(22.0, -20.0), (62.0, -14.0), (102.0, 8.0 - open * 0.4), (60.0, 10.0), (24.0, 12.0)], true), 0x5e4d46);
            let h = curve(&[(-42.0, 4.0), (-30.0, -34.0), (12.0, -42.0), (40.0, -16.0), (34.0, 16.0), (-8.0, 28.0)], true);
            g.shape(&h, dark(body, 0.28));
            let f = if face == "yell" { "angry" } else { face.as_str() };
            eye(g, s, 6.0, -12.0, 21.0, 0xf59f2c, f, 1.0);
            wear_hat(g, s, -4.0, -30.0, 0.46, -8.0);
            if s.has("shades") {
                g.shape(&svg("M-18 -28 L44 -24 L40 2 C24 10 14 4 10 -8 C4 6 -14 4 -18 -28 Z"), INK);
            }
        });
        if s.has("medal") {
            g.shape(&poly(&[(78.0, -250.0), (104.0, -250.0), (98.0, -206.0), (84.0, -206.0)]), RED);
            g.shape(&oval(91.0, -192.0, 19.0, 19.0), 0xf0bd42);
        }
    });
}

pub fn rat(g: &Pen, s: &State) {
    let (run, walk) = gait(s);
    let face = s.s("face", "neutral").to_string();
    let c = s.color("top", 0x8b8691);
    let a = s.t * if run { 4.0 } else { 2.2 } * TAU + (s.seed % 9) as f32;
    let up = s.s("pose", "") == "up";
    let bob = if run || walk { a.sin().abs() * 8.0 } else { (s.t * 3.0).sin() * 2.0 };
    let tail = |g: &Pen, x: f32, y: f32| {
        if s.has("notail") {
            g.shape(&oval(x, y, 10.0, 9.0), 0xe59aa0);
            // a little bandage
            g.fill(&rrect(x - 13.0, y - 7.0, 18.0, 13.0, 4.0), CREAM);
        } else {
            let w = (s.t * 3.0).sin() * 14.0;
            g.limb(&curve(&[(x, y), (x - 54.0, y + 12.0), (x - 96.0, y - 22.0 + w), (x - 138.0, y - 6.0 - w)], false), 0xe59aa0, 9.0);
        }
    };
    let head = |g: &Pen| {
        g.shape(&oval(-24.0, -44.0, 25.0, 27.0), dark(c, 0.12));
        g.fill(&oval(-24.0, -42.0, 14.0, 16.0), 0xe9a9ae);
        let h = curve(&[(-52.0, 0.0), (-34.0, -44.0), (18.0, -40.0), (72.0, 4.0), (60.0, 20.0), (0.0, 32.0), (-42.0, 24.0)], true);
        g.shape(&h, c);
        g.shape(&oval(14.0, -50.0, 23.0, 25.0), c);
        g.fill(&oval(15.0, -48.0, 13.0, 15.0), 0xe9a9ae);
        g.shape(&oval(73.0, 6.0, 9.0, 8.0), 0xe07a86);
        for q in [-1.0, 0.0, 1.0] {
            g.seg((52.0, 12.0), (90.0, 14.0 + q * 11.0 + (s.t * 12.0).sin()), INK, 2.5);
        }
        g.shape(&rect(44.0, 21.0, 9.0, 13.0), 0xffffff);
        eye(g, s, 20.0, -10.0, 13.0, 0, &face, 1.0);
        wear_hat(g, s, -6.0, -56.0, 0.42, -6.0);
    };
    if up {
        tail(g, -34.0, -24.0);
        for m in [-1.0, 1.0] {
            g.shape(&oval(m * 26.0 + 8.0, -8.0, 24.0, 10.0), 0xe59aa0);
        }
        let b = curve(&[(0.0, -150.0), (46.0, -96.0), (50.0, -34.0), (0.0, -8.0), (-50.0, -34.0), (-44.0, -96.0)], true);
        g.shape(&b, c);
        g.fill(&oval(8.0, -62.0, 26.0, 38.0), light(c, 0.45));
        let w = (s.t * 2.0 * TAU).sin() * 6.0;
        g.limb(&curve(&[(28.0, -112.0), (58.0, -98.0 + w), (66.0, -118.0 + w)], false), c, 13.0);
        if s.has("hold") {
            let h = s.s("hold", "").to_string();
            let k = s.f("holds", 0.4);
            g.at(70.0, -120.0 + w, 0.0, k, k, |g| g.pack.held(g, &h, s));
        }
        g.at(-2.0, -160.0 + bob, 0.0, 1.0, 1.0, head);
    } else {
        tail(g, -84.0, -40.0);
        for (i, x) in [-52.0, -24.0, 30.0, 52.0].iter().enumerate() {
            let o = if run || walk { (a + i as f32 * 1.9).sin() * 20.0 } else { 0.0 };
            g.limb(&poly(&[(*x, -22.0), (x + o, -4.0)]), 0xe59aa0, 10.0);
        }
        let b = curve(&[(-96.0, -36.0), (-60.0, -88.0 - bob), (10.0, -80.0 - bob), (62.0, -48.0), (54.0, -16.0), (-60.0, -10.0)], true);
        g.shaded(&b, c, &oval(-20.0, -8.0, 100.0, 24.0));
        g.at(72.0, -56.0 - bob * 0.6, 4.0, 0.92, 0.92, head);
    }
}

pub fn cat(g: &Pen, s: &State) {
    let (run, walk) = gait(s);
    let face = s.s("face", "neutral").to_string();
    let c = s.color("top", 0x6f6a78);
    let belly = s.color("trim", 0xe9e3dc);
    let sit = !(run || walk) && s.s("pose", "sit") != "stand";
    let wag = (s.t * 1.8).sin();
    let head = |g: &Pen| {
        for m in [-1.0f32, 1.0] {
            g.shape(&poly(&[(m * 66.0, -20.0), (m * 62.0, -92.0), (m * 14.0, -56.0)]), c);
            g.fill(&poly(&[(m * 55.0, -36.0), (m * 54.0, -74.0), (m * 28.0, -54.0)]), 0xe9a9ae);
        }
        let h = curve(&[(0.0, -62.0), (62.0, -44.0), (78.0, 8.0), (46.0, 48.0), (0.0, 54.0), (-46.0, 48.0), (-78.0, 8.0), (-62.0, -44.0)], true);
        g.shape(&h, c);
        g.inside(&h, |g| {
            g.fill(&oval(4.0, 38.0, 34.0, 24.0), belly);
            for i in -1..=1 {
                g.seg((i as f32 * 17.0, -66.0), (i as f32 * 14.0, -40.0), dark(c, 0.35), 8.0);
            }
        });
        let f = if face == "neutral" { "smug" } else { face.as_str() };
        eye(g, s, -30.0, -2.0, 19.0, 0xd8d957, f, -1.0);
        eye(g, s, 32.0, -2.0, 19.0, 0xd8d957, f, 1.0);
        g.shape(&poly(&[(-6.0, 18.0), (10.0, 18.0), (2.0, 27.0)]), 0xe07a86);
        if s.has("talk") || face == "shock" {
            g.shape(&oval(2.0, 38.0, 9.0, 9.0), 0x7c2d35);
        } else {
            g.line(&svg("M-14 34 C-8 42 0 40 2 30 C4 40 12 42 18 34"), INK, 4.0);
        }
        for m in [-1.0f32, 1.0] {
            for q in [-1.0, 1.0] {
                g.seg((m * 40.0, 24.0 + q * 5.0), (m * 88.0, 20.0 + q * 13.0), INK, 2.5);
            }
        }
        if s.has("antenna") {
            g.line(&curve(&[(44.0, -58.0), (60.0, -110.0), (54.0, -150.0)], false), INK, 5.0);
            g.shape(&oval(54.0, -152.0, 9.0, 9.0), RED);
            for i in 0..3 {
                let k = (s.now * 0.9 + i as f32 / 3.0) % 1.0;
                g.linea(&svg_arc(54.0, -152.0, 18.0 + k * 62.0), RED, 5.0, 1.0 - k);
            }
        }
        wear_hat(g, s, 0.0, -46.0, 0.72, 0.0);
    };
    if sit {
        g.limb(&curve(&[(-52.0, -22.0), (-112.0, -26.0), (-128.0, -80.0 + wag * 12.0), (-100.0 + wag * 14.0, -120.0)], false), c, 21.0);
        let b = curve(&[(0.0, -190.0), (46.0, -150.0), (72.0, -60.0), (62.0, -6.0), (-62.0, -6.0), (-74.0, -60.0), (-46.0, -150.0)], true);
        g.shaded(&b, c, &oval(60.0, -80.0, 40.0, 120.0));
        g.inside(&b, |g| g.fill(&oval(4.0, -100.0, 32.0, 72.0), belly));
        g.shape(&oval(-24.0, -8.0, 26.0, 14.0), belly);
        g.shape(&oval(28.0, -8.0, 26.0, 14.0), belly);
        if s.has("wires") {
            g.shape(&rrect(-30.0, -150.0, 60.0, 40.0, 6.0), 0x46525c);
            g.fill(&oval(-14.0, -130.0, 6.0, 6.0), if (s.now * 3.0) as i32 % 2 == 0 { RED } else { 0x7a2a2a });
            g.line(&curve(&[(20.0, -150.0), (48.0, -180.0), (44.0, -230.0)], false), RED, 5.0);
        }
        g.at(0.0, -214.0 + (s.t * 1.6).sin() * 3.0, s.f("tilt", 0.0) + wag * 2.0, 1.0, 1.0, head);
    } else {
        let a = s.t * if run { 3.2 } else { 1.5 } * TAU;
        g.limb(&curve(&[(-104.0, -104.0), (-150.0, -130.0), (-160.0, -186.0 + wag * 14.0)], false), c, 20.0);
        for (i, x) in [-76.0, -46.0, 46.0, 74.0].iter().enumerate() {
            let o = (a + [0.0, 3.1, 3.4, 0.3][i]).sin() * if run { 44.0 } else { 20.0 };
            g.limb(&curve(&[(*x, -66.0), (x + o * 0.3, -34.0), (x + o, -8.0)], false), if i % 2 == 0 { dark(c, 0.15) } else { c }, 22.0);
        }
        let b = curve(&[(-112.0, -100.0), (-60.0, -138.0), (40.0, -134.0), (96.0, -110.0), (92.0, -60.0), (0.0, -50.0), (-96.0, -58.0)], true);
        g.shape(&b, c);
        g.at(112.0, -152.0 - a.sin().abs() * 6.0, 0.0, 0.82, 0.82, head);
    }
}

fn svg_arc(x: f32, y: f32, r: f32) -> skia_safe::Path {
    let pts: Vec<_> = (0..=8).map(|i| -1.1 + i as f32 * 0.275).map(|a: f32| (x + a.cos() * r, y + a.sin() * r)).collect();
    curve(&pts, false)
}

pub fn bat(g: &Pen, s: &State) {
    let c = s.color("top", 0x6a4c5e);
    let face = s.s("face", "neutral").to_string();
    let hang = s.s("pose", "") == "hang";
    let fl = (s.t * 3.4 * TAU + s.seed as f32).sin();
    g.at(0.0, if hang { 0.0 } else { fl * -10.0 }, if hang { 180.0 } else { 0.0 }, 1.0, 1.0, |g| {
        for m in [-1.0f32, 1.0] {
            if hang {
                g.shape(&curve(&[(m * 12.0, -40.0), (m * 58.0, -30.0), (m * 48.0, 40.0), (m * 8.0, 58.0)], true), dark(c, 0.2));
                continue;
            }
            let u = fl * 44.0;
            let w = curve(&[(m * 20.0, -20.0), (m * 74.0, -64.0 - u), (m * 168.0, -34.0 - u * 1.5), (m * 140.0, 0.0 - u), (m * 118.0, 22.0 - u * 0.8), (m * 92.0, 4.0 - u * 0.5), (m * 66.0, 34.0 - u * 0.3), (m * 44.0, 12.0), (m * 18.0, 28.0)], true);
            g.shape(&w, dark(c, 0.2));
            g.seg((m * 74.0, -64.0 - u), (m * 92.0, 4.0 - u * 0.5), INK, 3.5);
            g.seg((m * 74.0, -64.0 - u), (m * 134.0, 4.0 - u), INK, 3.5);
        }
        for m in [-1.0f32, 1.0] {
            g.shape(&poly(&[(m * 40.0, -40.0), (m * 46.0, -96.0), (m * 8.0, -58.0)]), c);
            g.fill(&poly(&[(m * 34.0, -50.0), (m * 38.0, -80.0), (m * 18.0, -58.0)]), 0xe9a9ae);
        }
        g.shape(&curve(&[(0.0, -62.0), (46.0, -36.0), (40.0, 26.0), (0.0, 48.0), (-40.0, 26.0), (-46.0, -36.0)], true), c);
        eye(g, s, -17.0, -20.0, 14.0, 0, &face, -1.0);
        eye(g, s, 19.0, -20.0, 14.0, 0, &face, 1.0);
        g.line(&svg("M-14 6 C-6 14 6 14 14 6"), INK, 4.0);
        g.fill(&poly(&[(-9.0, 9.0), (-3.0, 11.0), (-7.0, 20.0)]), 0xffffff);
        g.fill(&poly(&[(9.0, 9.0), (3.0, 11.0), (7.0, 20.0)]), 0xffffff);
        if s.has("bomb") {
            g.shape(&rrect(-24.0, 40.0, 48.0, 28.0, 10.0), 0xc4553d);
            g.fill(&rect(-5.0, 40.0, 10.0, 28.0), YELLOW);
            let k = (s.now * 8.0).sin() * 5.0;
            g.line(&curve(&[(24.0, 54.0), (38.0, 46.0), (44.0, 34.0)], false), INK, 4.0);
            g.fill(&oval(45.0, 32.0, 8.0 + k.abs(), 8.0 + k.abs()), 0xffa62b);
        }
        wear_hat(g, s, 0.0, -52.0, 0.42, 0.0);
    });
}

/// The confused pigeon of every episode.
pub fn pigeon(g: &Pen, s: &State) {
    let (run, walk) = gait(s);
    let c = s.color("top", 0x8fa0b3);
    let a = s.t * 2.6 * TAU;
    let go = run || walk;
    // pigeons move the head in jerks
    let jerk = if go { ((a / TAU).fract() * 1.6).min(1.0) * 16.0 - 8.0 } else { (wander(s.seed, s.t * 0.9) * 2.0).round() * 4.0 };
    let tilt = if go { 0.0 } else { (wander(s.seed + 9, s.t * 0.6) * 2.2).round() * 9.0 };
    for m in [-1.0f32, 1.0] {
        let o = if go { a.sin() * 18.0 * m } else { 0.0 };
        g.limb(&poly(&[(m * 11.0, -34.0), (m * 11.0 + o, -4.0)]), 0xe07a5f, 6.0);
        g.limb(&poly(&[(m * 11.0 + o - 7.0, -3.0), (m * 11.0 + o + 15.0, -3.0)]), 0xe07a5f, 6.0);
    }
    g.shape(&poly(&[(-54.0, -66.0), (-104.0, -54.0), (-98.0, -36.0), (-44.0, -40.0)]), dark(c, 0.25));
    let b = curve(&[(-62.0, -60.0), (-20.0, -94.0), (36.0, -96.0), (54.0, -62.0), (28.0, -30.0), (-34.0, -30.0)], true);
    g.shape(&b, c);
    g.shape(&curve(&[(-66.0, -62.0), (-24.0, -84.0), (16.0, -68.0), (-8.0, -44.0), (-50.0, -44.0)], true), dark(c, 0.12));
    g.at(40.0 + jerk, -92.0, 0.0, 1.0, 1.0, |g| {
        g.fill(&curve(&[(-26.0, 20.0), (-20.0, -24.0), (18.0, -24.0), (16.0, 22.0)], true), 0x4d9a86);
        g.line(&curve(&[(-26.0, 20.0), (-22.0, -10.0)], false), INK, g.w);
        g.line(&curve(&[(18.0, 20.0), (18.0, -10.0)], false), INK, g.w);
        g.at(0.0, -30.0, tilt, 1.0, 1.0, |g| {
            g.shape(&poly(&[(22.0, -8.0), (52.0, 2.0), (22.0, 10.0)]), 0xe9b44c);
            g.shape(&oval(0.0, 0.0, 30.0, 28.0), c);
            let f = s.s("face", "shock").to_string();
            eye(g, s, 5.0, -5.0, 13.0, 0xf59f2c, &f, 1.0);
            wear_hat(g, s, -3.0, -18.0, 0.32, -5.0);
        });
    });
    if s.has("sign") {
        let t = s.s("sign", "?").to_string();
        let w = g.text_width(&t, Face::Hand, 34.0) + 34.0;
        g.seg((-20.0, -40.0), (-20.0, -180.0), 0x8a5a3b, 9.0);
        g.shape(&cut_rect(-20.0 - w / 2.0, -232.0, w, 62.0, 4, 4.0), CREAM);
        g.text(&t, -20.0, -190.0, Face::Hand, 34.0, INK, Align::Center);
    }
}

pub fn dog(g: &Pen, s: &State) {
    let (run, walk) = gait(s);
    let face = s.s("face", "angry").to_string();
    let c = s.color("top", 0xb57b45);
    let a = s.t * if run { 3.4 } else { 1.8 } * TAU;
    let go = run || walk;
    let b = if go { a.sin().abs() * 14.0 } else { 0.0 };
    g.at(0.0, -b, if run { a.sin() * 5.0 } else { 0.0 }, 1.0, 1.0, |g| {
        g.limb(&curve(&[(-98.0, -118.0), (-130.0, -150.0), (-138.0, -186.0 + (s.t * 14.0).sin() * 12.0)], false), c, 17.0);
        for (i, x) in [-74.0, -44.0, 48.0, 76.0].iter().enumerate() {
            let o = if go { (a + [0.0, 0.5, 3.1, 3.6][i]).sin() * 48.0 } else { 0.0 };
            g.limb(&curve(&[(*x, -72.0), (x + o * 0.4, -36.0), (x + o, -8.0 + b * 0.6)], false), if i % 2 == 0 { dark(c, 0.15) } else { c }, 23.0);
        }
        g.shape(&curve(&[(-106.0, -104.0), (-60.0, -136.0), (50.0, -140.0), (96.0, -118.0), (88.0, -62.0), (0.0, -56.0), (-92.0, -60.0)], true), c);
        g.at(116.0, -166.0, -4.0, 1.0, 1.0, |g| {
            let jaw = (s.t * 16.0).sin().max(0.0) * 14.0;
            g.shape(&curve(&[(20.0, 16.0), (82.0, 18.0 + jaw), (74.0, 34.0 + jaw), (16.0, 36.0)], true), dark(c, 0.1));
            g.shape(&curve(&[(-52.0, 0.0), (-36.0, -50.0), (22.0, -50.0), (44.0, -14.0), (96.0, -6.0), (94.0, 16.0), (30.0, 26.0), (-30.0, 34.0)], true), c);
            g.shape(&oval(94.0, -4.0, 13.0, 10.0), INK);
            for x in [48.0, 64.0, 80.0] {
                g.shape(&poly(&[(x - 6.0, 14.0), (x + 6.0, 14.0), (x, 27.0)]), 0xffffff);
            }
            g.shape(&curve(&[(-40.0, -44.0), (-70.0, -28.0), (-64.0, 26.0), (-36.0, 12.0)], true), dark(c, 0.35));
            eye(g, s, 20.0, -22.0, 15.0, 0, &face, 1.0);
            wear_hat(g, s, -8.0, -44.0, 0.5, -4.0);
        });
    });
}
