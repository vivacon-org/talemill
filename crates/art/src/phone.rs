//! A phone with a chat on it. The messages are what is said in the scene.
use crate::gfx::*;
use crate::look::lum;
use skia_safe::Path;
use studio_domain::storyboard::{Said, Scene};

/// How long somebody types before a message comes.
const TYPES: f32 = 0.75;

/// A shape in one plain colour, so that words on it can be read in every style.
fn flat(g: &Pen, p: &Path, c: u32) {
    g.c.draw_path(p, &g.paint(c));
}

struct Bubble<'a> {
    said: &'a Said,
    lines: Vec<String>,
    w: f32,
    h: f32,
    /// Seconds since it was sent; below 0 it is still being typed.
    age: f32,
    first: bool,
}

/// "face" draws the head of a character into a circle.
pub fn draw(g: &Pen, sc: &Scene, now: f32, tall: bool, face: &dyn Fn(&Pen, &str, f32, f32, f32)) {
    let arg = |k: &str| sc.args.get(k).map(String::as_str).unwrap_or("");
    let me = arg("me");
    let (x0, y0, w, h) = if tall { (-450.0, -1130.0, 900.0, 1210.0) } else { (-330.0, -850.0, 660.0, 990.0) };
    let u = if tall { 1.0 } else { 0.76 }; // everything is a little smaller in wide video
    let font = if g.look.drawn() { Face::Hand } else { Face::Body };
    let size = if tall { 60.0 } else { 42.0 };

    // ---- the phone ----
    g.shape(&rrect(x0, y0, w, h, 76.0 * u), 0x26262e);
    let (sx, sy, sw, sh) = (x0 + 20.0 * u, y0 + 20.0 * u, w - 40.0 * u, h - 40.0 * u);
    let screen = rrect(sx, sy, sw, sh, 58.0 * u);
    flat(g, &screen, 0xefe9df);
    let top = 146.0 * u;
    let low = 104.0 * u;
    let other = sc.actors.iter().find(|a| a.id != me && sc.said.iter().any(|s| s.who == a.id)).map(|a| a.id.as_str());
    let typing = sc.said.iter().any(|s| s.who != me && !s.who.is_empty() && now >= s.start - TYPES && now < s.start);

    // ---- messages, the newest at the bottom ----
    let most = sw * 0.70;
    let mut list: Vec<Bubble> = vec![];
    let mut last = "";
    for s in &sc.said {
        let wait = if s.who == me || s.who.is_empty() { 0.0 } else { TYPES };
        if now < s.start - wait {
            continue;
        }
        let max = if s.who.is_empty() { sw * 0.8 } else { most };
        let k = if s.who.is_empty() { 0.8 } else { 1.0 };
        let lines = g.wrap(s.text.trim_matches('"'), font, size * k, max);
        let wide = lines.iter().map(|l| g.text_width(l, font, size * k)).fold(0.0, f32::max);
        list.push(Bubble { w: wide + 56.0 * u, h: lines.len() as f32 * size * k * 1.16 + 34.0 * u, lines, age: now - s.start, first: s.who != last, said: s });
        last = &s.who;
    }
    let gap = |b: &Bubble| if b.first { 26.0 * u } else { 10.0 * u };
    let dots_h = size * 1.16 + 34.0 * u;
    // a bubble grows to its size, so the ones above glide up
    let height = |b: &Bubble| {
        let (from, k) = if b.age < 0.0 { (0.0, out_cubic((b.age + TYPES) / 0.2)) } else if b.said.who == me || b.said.who.is_empty() { (0.0, out_cubic(b.age / 0.2)) } else { (dots_h, out_cubic(b.age / 0.16)) };
        lerp(from, if b.age < 0.0 { dots_h } else { b.h }, k) + gap(b)
    };
    let room = sh - top - low - 26.0 * u;
    let total: f32 = list.iter().map(&height).sum();
    let mut y = sy + top + 10.0 * u - (total - room).max(0.0);
    g.inside(&rect(sx, sy + top, sw, sh - top - low), |g| {
        for b in &list {
            let full = height(b);
            let (by, bh) = (y + gap(b), full - gap(b));
            y += full;
            if y < sy || bh < 6.0 {
                continue;
            }
            if b.said.who.is_empty() {
                // the storyteller: a small line in the middle
                for (i, l) in b.lines.iter().enumerate() {
                    g.with_alpha(clamp01(b.age / 0.2), |g| g.text(l, sx + sw / 2.0, by + size * 0.86 + i as f32 * size * 0.93, font, size * 0.8, 0x8a8178, Align::Center));
                }
                continue;
            }
            let mine = b.said.who == me;
            let c = if mine { 0x2a9d8f } else { 0xffffff };
            let bw = if b.age < 0.0 { 150.0 * u } else { lerp(150.0 * u, b.w, out_cubic(b.age / 0.16)) };
            let bx = if mine { sx + sw - bw - 26.0 * u } else { sx + 26.0 * u };
            let r = (34.0 * u).min(bh / 2.0);
            let body = rrect(bx, by, bw, bh, r);
            if b.first {
                let (tx, d) = if mine { (bx + bw - 20.0 * u, 1.0) } else { (bx + 20.0 * u, -1.0) };
                flat(g, &poly(&[(tx - 18.0 * u * d, by), (tx + 34.0 * u * d, by - 4.0 * u), (tx, by + 34.0 * u)]), c);
            }
            flat(g, &body, c);
            if g.look.s.outline > 0.0 && (g.look.drawn() || g.look.s.outline > 0.5) {
                g.outline(&body, c);
            }
            if b.age < 0.0 {
                for i in 0..3 {
                    let q = (now * 7.0 - i as f32 * 0.9).sin().max(0.0);
                    flat(g, &oval(bx + bw / 2.0 + (i as f32 - 1.0) * 32.0 * u, by + bh / 2.0 - q * 12.0 * u, 9.5 * u, 9.5 * u), 0x9a938c);
                }
                continue;
            }
            // the words need a colour that can be read on the bubble as it was painted
            let ink = if lum(g.look.fill(c)) > 0.52 { dark_ink(g) } else { light_ink(g) };
            for (i, l) in b.lines.iter().enumerate() {
                g.words(l, bx + 28.0 * u + g.text_width(l, font, size) / 2.0, by + 17.0 * u + size * 0.86 + i as f32 * size * 1.16, g.font(font, size), ink, ink, 0.0);
            }
            if mine {
                // read
                let (cx, cy) = (bx - 34.0 * u, by + bh - 16.0 * u);
                let c = if b.age > 0.55 { 0x3d9be0 } else { 0xb5ada5 };
                for d in [0.0, 13.0 * u] {
                    g.line(&poly_open(&[(cx - 13.0 * u + d, cy - 2.0), (cx - 5.0 * u + d, cy + 7.0 * u), (cx + 9.0 * u + d, cy - 11.0 * u)]), c, 4.5 * u);
                }
            }
        }
    });

    // ---- who it is ----
    let head = rect(sx, sy, sw, top);
    g.inside(&screen, |g| {
        flat(g, &head, 0xfffdf8);
        g.seg((sx, sy + top), (sx + sw, sy + top), 0xd6cec2, 3.0);
        flat(g, &rect(sx, sy + sh - low, sw, low), 0xfffdf8);
    });
    let (ax, ay, ar) = (sx + 118.0 * u, sy + top / 2.0 + 4.0 * u, 52.0 * u);
    g.line(&poly_open(&[(sx + 48.0 * u, ay - 18.0 * u), (sx + 30.0 * u, ay), (sx + 48.0 * u, ay + 18.0 * u)]), 0x2a9d8f, 7.0 * u);
    flat(g, &oval(ax, ay, ar, ar), 0xf6c667);
    if let Some(id) = other {
        face(g, id, ax, ay, ar);
    }
    g.outline(&oval(ax, ay, ar, ar), 0xf6c667);
    let name: String = arg("title").chars().take(18).collect();
    g.text(&name, ax + ar + 26.0 * u, ay - 4.0 * u, Face::Title, 50.0 * u, INK, Align::Left);
    g.text(if typing { "typing..." } else { "online" }, ax + ar + 26.0 * u, ay + 40.0 * u, font, 34.0 * u, if typing { 0x2a9d8f } else { 0x9a938c }, Align::Left);

    // ---- where the next message is written ----
    let bar = rrect(sx + 24.0 * u, sy + sh - low + 14.0 * u, sw - 150.0 * u, low - 34.0 * u, 34.0 * u);
    flat(g, &bar, 0xefe9df);
    let next = sc.said.iter().find(|s| s.who == me && now < s.start && now > s.start - 0.7);
    let (tx, ty) = (sx + 58.0 * u, sy + sh - low / 2.0 + 12.0 * u);
    match next {
        Some(s) => {
            let k = clamp01((now - (s.start - 0.7)) / 0.6);
            let n = (s.text.chars().count() as f32 * k) as usize;
            let mut t: String = s.text.chars().take(n).collect();
            while g.text_width(&t, font, 40.0 * u) > sw - 230.0 * u {
                t.remove(0);
            }
            g.text(&t, tx, ty, font, 40.0 * u, INK, Align::Left);
        }
        None => g.text("Message", tx, ty, font, 40.0 * u, 0xb5ada5, Align::Left),
    }
    let (bx, by) = (sx + sw - 66.0 * u, sy + sh - low / 2.0 - 3.0 * u);
    flat(g, &oval(bx, by, 36.0 * u, 36.0 * u), 0x2a9d8f);
    flat(g, &poly(&[(bx - 14.0 * u, by - 17.0 * u), (bx + 20.0 * u, by), (bx - 14.0 * u, by + 17.0 * u), (bx - 6.0 * u, by)]), 0xffffff);
}

fn dark_ink(g: &Pen) -> u32 {
    if lum(g.look.ink) < 0.5 { g.look.ink } else { 0x1d1a22 }
}
fn light_ink(g: &Pen) -> u32 {
    if lum(g.look.ink) > 0.5 { g.look.ink } else { 0xffffff }
}
fn poly_open(p: &[(f32, f32)]) -> Path {
    let mut b = skia_safe::PathBuilder::new();
    for (i, q) in p.iter().enumerate() {
        if i == 0 {
            b.move_to(*q);
        } else {
            b.line_to(*q);
        }
    }
    b.detach()
}
