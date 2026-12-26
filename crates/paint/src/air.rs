//! What moves in front of a painted picture: rain, snow, dust, speed, and the shock of a moment.
use skia_safe::{BlendMode, Paint, PaintStyle, Path, PathBuilder, Rect};
use std::f32::consts::TAU;
use studio_art::gfx::*;
use studio_domain::script::Args;

/// Drawn effects change twelve times a second, as everything did that was drawn by hand.
fn drawn(t: f32) -> u32 {
    (t.max(0.0) * 12.0) as u32
}

fn white(a: f32) -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_color(cola(0xffffff, a.clamp(0.0, 1.0)));
    p
}

fn strokes(g: &Pen, path: &Path, color: u32, w: f32, a: f32) {
    let mut p = white(1.0);
    p.set_color(cola(color, a.clamp(0.0, 1.0)));
    p.set_style(PaintStyle::Stroke);
    p.set_stroke_width(w);
    p.set_stroke_cap(skia_safe::PaintCap::Round);
    g.c.draw_path(path, &p);
}

/// Lines from all sides that point at a face: everybody looks there.
pub fn focus(g: &Pen, (w, h): (f32, f32), (x, y): (f32, f32), seed: u32, t: f32, a: f32) {
    if a <= 0.01 {
        return;
    }
    let (n, seed) = (84, seed.wrapping_add(drawn(t) * 97));
    let mut path = PathBuilder::new();
    for i in 0..n {
        let r = |k: u32| rnd(seed, i * 5 + k);
        let ang = (i as f32 + r(0)) / n as f32 * TAU;
        let (dx, dy) = (ang.cos(), ang.sin());
        let inner = 0.62 + r(1) * 0.5;
        let half = 4.0 + r(2) * 17.0;
        let far = w.max(h) * 1.15;
        let (ix, iy) = (x + dx * w * 0.62 * inner, y + dy * h * 0.42 * inner);
        let (ox, oy) = (x + dx * far, y + dy * far);
        path.move_to((ix, iy));
        path.line_to((ox - dy * half, oy + dx * half));
        path.line_to((ox + dy * half, oy - dx * half));
        path.close();
    }
    g.c.draw_path(&path.detach(), &white(a));
}

/// Somebody runs: the air stands in long lines.
pub fn wind(g: &Pen, (w, h): (f32, f32), seed: u32, t: f32) {
    let seed = seed.wrapping_add(drawn(t) * 53);
    let mut path = PathBuilder::new();
    for i in 0..26 {
        let r = |k: u32| rnd(seed, i * 4 + k);
        // the middle stays free
        let y = if r(0) < 0.5 { r(1) * h * 0.36 } else { h * (0.68 + r(1) * 0.32) };
        let (x, long) = (r(2) * w * 1.2 - w * 0.2, w * (0.2 + r(3) * 0.6));
        path.move_to((x, y));
        path.line_to((x + long, y));
    }
    strokes(g, &path.detach(), 0xffffff, 3.0, 0.62);
}

/// One frame of light, gone after a sixth of a second.
pub fn flash(g: &Pen, (w, h): (f32, f32), age: f32) {
    let a = 0.9 * (1.0 - age / 0.17);
    if (0.0..0.17).contains(&age) {
        g.c.draw_rect(Rect::from_wh(w, h), &white(a));
    }
}

fn has(a: &Args, k: &str) -> bool {
    a.get(k).is_some_and(|v| !matches!(v.as_str(), "0" | "off"))
}

/// The weather of a scene, over its picture.
pub fn weather(g: &Pen, (w, h): (f32, f32), bg: &str, a: &Args, t: f32) {
    let (snow, storm) = (has(a, "snow"), has(a, "storm"));
    if has(a, "rain") || storm && !snow {
        let lean = if storm { 0.34 } else { 0.16 };
        for (n, long, thick, alpha, speed) in [(70, 70.0, 2.0, 0.28, 1900.0), (34, 150.0, 3.6, 0.36, 2900.0)] {
            let mut path = PathBuilder::new();
            for i in 0..n {
                let (rx, ry) = (rnd(n, i * 2), rnd(n, i * 2 + 1));
                let y = (ry * (h + 300.0) + t * speed * (0.85 + rx * 0.3)) % (h + 300.0) - 150.0;
                let x = (rx * 1.6 - 0.1) * w - y * lean;
                path.move_to((x, y));
                path.line_to((x - long * lean, y + long));
            }
            strokes(g, &path.detach(), 0xe8f2ff, thick, alpha);
        }
    }
    if snow {
        let push = if storm { 620.0 } else { 40.0 };
        for (n, r, alpha, speed) in [(70u32, 3.2, 0.75, 170.0), (34, 6.5, 0.8, 290.0), (9, 14.0, 0.35, 470.0)] {
            let speed = if storm { speed * 2.2 } else { speed };
            for i in 0..n {
                let (rx, ry) = (rnd(n + 7, i * 2), rnd(n + 7, i * 2 + 1));
                let y = (ry * (h + 80.0) + t * speed * (0.8 + rx * 0.4)) % (h + 80.0) - 40.0;
                let x = (rx * w + wander(i + n, t * 0.6) * 40.0 - t * push * (0.8 + ry * 0.4)).rem_euclid(w + 60.0) - 30.0;
                g.c.draw_circle((x, y), r * (0.7 + ry * 0.6), &white(alpha));
            }
        }
    }
    if storm {
        // far lightning, every few seconds, twice
        let (turn, age) = ((t / 3.7) as u32, t % 3.7);
        let at = 0.6 + rnd(31, turn) * 2.4;
        let a = if (at..at + 0.07).contains(&age) { 0.42 } else if (at + 0.13..at + 0.3).contains(&age) { 0.3 * (1.0 - (age - at - 0.13) / 0.17) } else { 0.0 };
        if a > 0.0 {
            let mut p = white(a);
            p.set_blend_mode(BlendMode::SoftLight);
            g.c.draw_rect(Rect::from_wh(w, h), &p);
            g.c.draw_rect(Rect::from_wh(w, h), &white(a * 0.35));
        }
    }
    let inside = matches!(bg, "room" | "cellar" | "cave" | "desk" | "sewer" | "tech");
    if has(a, "dust") || inside {
        // light finds the dust in every old room
        for i in 0..26u32 {
            let (rx, ry) = (rnd(77, i * 2), rnd(77, i * 2 + 1));
            let x = (rx * w + wander(i, t * 0.13) * 120.0 + t * 9.0).rem_euclid(w);
            let y = (ry * h + wander(i + 50, t * 0.1) * 120.0 - t * 7.0).rem_euclid(h);
            let glow = 0.25 + 0.25 * (t * (0.5 + rx) + ry * 9.0).sin();
            let mut p = white(glow);
            p.set_color(cola(0xfff1cf, glow));
            g.c.draw_circle((x, y), 2.0 + rx * 3.4, &p);
        }
    }
}

/// What a sound looks like in a comic, and how much room it takes.
pub fn sound(name: &str) -> Option<(&'static str, f32)> {
    Some(match name {
        "boom" => ("BOOM!", 1.25),
        "crash" => ("CRASH!", 1.2),
        "gun" => ("BANG!", 1.15),
        "splash" => ("SPLASH!", 1.1),
        "thud" => ("THUD!", 1.0),
        "zap" => ("ZAP!", 1.0),
        "fire" => ("FWOOSH!", 1.05),
        "horn" => ("HOOONK!", 1.05),
        "bell" => ("DONG!", 1.0),
        "ding" => ("DING!", 0.85),
        "tap" => ("KNOCK KNOCK", 0.85),
        "squeak" => ("SQUEAK!", 0.85),
        "snore" => ("ZZZZZ...", 0.9),
        "crowd" => ("HURRAY!", 1.0),
        "slurp" => ("SLUUURP!", 0.9),
        "boing" => ("BOING!", 0.95),
        _ => return None,
    })
}

/// The star behind a loud word.
fn star(w: f32, h: f32, seed: u32) -> Path {
    let n = 18;
    let pts: Vec<(f32, f32)> = (0..n * 2)
        .map(|i| {
            let a = i as f32 / (n * 2) as f32 * TAU;
            let k = if i % 2 == 0 { 1.12 + rnd(seed, i) * 0.34 } else { 0.86 };
            (a.cos() * w * 0.66 * k, a.sin() * h * 1.12 * k)
        })
        .collect();
    poly(&pts)
}

/// A sound as big letters; "age" is how long ago it was.
#[allow(clippy::too_many_arguments)]
pub fn bang(g: &Pen, text: &str, (x, y): (f32, f32), size: f32, age: f32, seed: u32, colours: (u32, u32, u32)) {
    let (fill, burst, ink) = colours;
    let k = out_back(age / 0.16) * if age > 0.85 { (1.0 - (age - 0.85) / 0.15).max(0.0) } else { 1.0 };
    if k <= 0.01 {
        return;
    }
    let turn = -9.0 + rnd(seed, 3) * 5.0 + (rnd(seed, drawn(age)) - 0.5) * 2.4;
    let w = g.text_width(text, Face::Title, size);
    g.at(x, y, turn, k, k, |g| {
        let s = star(w, size * 0.62, seed);
        g.fill(&s, burst);
        g.line(&s, ink, size * 0.05);
        g.words(text, size * 0.05, size * 0.40, g.font(Face::Title, size), ink, ink, size * 0.16);
        g.words(text, 0.0, size * 0.34, g.font(Face::Title, size), fill, ink, size * 0.13);
    });
}
