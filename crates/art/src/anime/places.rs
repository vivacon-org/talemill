//! Painted places. The horizon lies behind the hips of the people, not under their feet, so the
//! ground has a depth. Places that are not here are those of the paper theatre in anime light.
use super::air::{self, Air, vn};
use super::ink::*;
use crate::backgrounds::Set;
use crate::gfx::{Pen, lerp, mix, rnd, svg};
use skia_safe::{BlendMode, Canvas, Path, PathBuilder, Rect};

const PI: f32 = std::f32::consts::PI;

/// Paints the place; false when there is no painted version of it.
pub fn draw(g: &Pen, name: &str, s: &Set) -> bool {
    let a = air::of(s);
    let c = g.c;
    match name {
        "sky" => air::sky(c, s, &a, s.v.bottom.max(200.0)),
        "farm" => farm(c, s, &a),
        "outback" => outback(c, s, &a),
        "park" => park(c, s, &a),
        "road" => road(c, s, &a),
        "sea" => sea(c, s, &a, -150.0),
        "shore" => shore(c, s, &a),
        "city" => super::town::draw(c, s, &a),
        "room" if s.s("style") != "thermae" => {
            super::hall::draw(c, s, &a);
            return true;
        }
        _ => return false,
    }
    air::weather(c, s, &a);
    ground_shade(c, s);
    true
}

/// A colour of the ground or of what stands on it, in the light of the hour.
fn on(a: &Air, c: u32) -> u32 {
    under(c, a.light)
}
fn tones(a: &Air, dark: u32, mid: u32, lit: u32) -> [u32; 3] {
    if a.snow { [on(a, mix(dark, 0x8ea2c4, 0.55)), on(a, mix(mid, 0xd8e4f4, 0.72)), on(a, 0xffffff)] } else { [on(a, dark), on(a, mid), on(a, lit)] }
}
/// The front of the ground is darker: the eye stays with the people.
fn ground_shade(c: &Canvas, s: &Set) {
    let v = s.v;
    c.draw_rect(Rect::from_ltrb(v.left, 40.0, v.right, v.bottom.max(41.0)), &down(40.0, v.bottom.max(60.0), &[(0.0, 0x1a1a44, 0.0), (1.0, 0x1a1a44, 0.42)]));
}

fn ridge(v: &Rect, y: f32, amp: f32, seed: f32, shift: f32, rough: usize, scale: f32) -> Vec<P> {
    let mut pts = vec![];
    let mut x = v.left - 20.0;
    while x < v.right + 28.0 {
        pts.push((x, y - amp * air::fbm((x - shift) * scale + seed, seed * 3.1, rough)));
        x += 8.0;
    }
    pts
}
fn under_line(v: &Rect, mut pts: Vec<P>, low: f32) -> Path {
    pts.push((v.right + 28.0, low));
    pts.push((v.left - 20.0, low));
    poly(&pts)
}
/// Mountains far away: blue, with sides in the light, and lost in the haze below.
fn mountains(c: &Canvas, s: &Set, a: &Air, y: f32, amp: f32, seed: f32, depth: f32, tone: u32) {
    let v = &s.v;
    let top = ridge(v, y, amp, seed, s.cam * depth, 5, 0.0030);
    let base = mix(on(a, tone), a.low, 0.35);
    let p = under_line(v, top.clone(), y + 30.0);
    c.draw_path(&p, &fill(base, 1.0));
    inside(c, &p, |c| {
        // the sides that look to the right are lit
        let mut b = PathBuilder::new();
        for w in top.windows(5).step_by(4) {
            if w[4].1 > w[0].1 {
                b.move_to(w[0]);
                b.line_to(w[4]);
                b.line_to((w[4].0 - 26.0, w[4].1 + amp * 0.42));
                b.line_to((w[0].0 - 10.0, w[0].1 + amp * 0.24));
                b.close();
            }
        }
        c.draw_path(&b.detach(), &fill(mix(base, if a.snow { 0xffffff } else { a.low }, 0.42), 1.0));
        c.draw_rect(Rect::from_ltrb(v.left - 20.0, y - amp * 0.55, v.right + 28.0, y + 40.0), &down(y - amp * 0.55, y, &[(0.0, a.low, 0.0), (1.0, a.low, 0.85)]));
    });
}
/// Heaps of leaves: a dark mass, a lit part, and single leaves in full light.
fn leaves(c: &Canvas, x: f32, y: f32, rx: f32, ry: f32, seed: u32, t: &[u32; 3], sway: f32) {
    let heap = |n: u32, dx: f32, dy: f32, spread: f32, r: f32, from: u32| {
        let mut b = PathBuilder::new();
        for i in 0..n {
            let q = (i as f32 + 0.5) / n as f32;
            let (an, d) = (i as f32 * 2.399 + seed as f32, q.sqrt() * spread);
            let k = r * (0.72 + 0.5 * rnd(seed + from, i));
            let (px, py) = (x + dx * rx + an.cos() * d * rx + sway * (0.4 + q), y + dy * ry + an.sin() * d * ry);
            b.add_oval(Rect::from_ltrb(px - k * rx, py - k * ry * 0.92, px + k * rx, py + k * ry * 0.92), None, None);
        }
        b.detach()
    };
    c.draw_path(&heap(22, 0.0, 0.0, 0.80, 0.30, 1), &fill(t[0], 1.0));
    // small leaves at the edge: a tree is not a cloud
    let mut b = PathBuilder::new();
    for i in 0..70 {
        let an = i as f32 / 70.0 * PI * 2.0;
        let k = 1.02 + 0.13 * rnd(seed + 5, i);
        let r = 0.028 * (rx + ry) * (0.7 + 0.8 * rnd(seed + 6, i));
        let (px, py) = (x + an.cos() * rx * k + sway * 1.3, y + an.sin() * ry * k);
        b.add_oval(Rect::from_ltrb(px - r * 1.5, py - r * 0.8, px + r * 1.5, py + r * 0.8), None, None);
    }
    c.draw_path(&b.detach(), &fill(t[0], 1.0));
    c.draw_path(&heap(15, 0.14, -0.20, 0.66, 0.23, 2), &fill(t[1], 1.0));
    c.draw_path(&heap(10, 0.28, -0.40, 0.44, 0.15, 3), &fill(t[2], 1.0));
    let mut b = PathBuilder::new();
    for i in 0..46 {
        let (u, w) = (rnd(seed + 7, i) * 2.0 - 1.0, rnd(seed + 8, i) * 2.0 - 1.0);
        if u * u + w * w > 0.86 {
            continue;
        }
        let r = 0.022 * (rx + ry) * (0.6 + 0.9 * rnd(seed + 9, i));
        let (px, py) = (x + (u * 0.8 + 0.16) * rx + sway, y + (w * 0.7 - 0.22) * ry);
        b.add_oval(Rect::from_ltrb(px - r * 1.5, py - r * 0.75, px + r * 1.5, py + r * 0.75), None, None);
    }
    c.draw_path(&b.detach(), &fill(t[2], 0.85));
}
fn tree(c: &Canvas, a: &Air, x: f32, y: f32, k: f32, seed: u32, t: f32, green: &[u32; 3]) {
    let bark = Tone::of(on(a, 0x6e5146));
    let sway = (t * 1.1 + seed as f32).sin() * 5.0 * k;
    // the shadow on the grass lies to the left
    c.draw_oval(Rect::from_ltrb(x - 200.0 * k, y - 14.0 * k, x + 90.0 * k, y + 18.0 * k), &fill(0x1c2a50, 0.30));
    let trunk = ribbon(&smooth(&[(x, y + 4.0), (x + 6.0 * k, y - 110.0 * k), (x - 4.0 * k, y - 230.0 * k), (x + 4.0 * k, y - 330.0 * k)], 8), |q| (44.0 * (1.0 - q * 0.62) + 26.0 * (1.0 - q).powi(8)) * k);
    cel(c, &trunk, &bark, 2.4 * k, 13.0 * k);
    for (dx, dy, w) in [(-86.0f32, -330.0f32, 15.0f32), (92.0, -350.0, 14.0)] {
        c.draw_path(&ribbon(&smooth(&[(x, y - 200.0 * k), (x + dx * 0.4 * k, y - 270.0 * k), (x + dx * k, y + dy * k)], 8), |q| w * k * (1.0 - q * 0.6)), &fill(bark.dark, 1.0));
    }
    for (i, (dx, dy, rx, ry)) in [(0.0f32, -470.0f32, 150.0f32, 120.0f32), (-104.0, -372.0, 124.0, 92.0), (110.0, -386.0, 126.0, 96.0), (10.0, -350.0, 120.0, 78.0)].into_iter().enumerate() {
        leaves(c, x + dx * k, y + dy * k, rx * k, ry * k, seed + i as u32 * 13, green, sway);
    }
}
/// A row of trees far away.
fn wood(c: &Canvas, s: &Set, a: &Air, y: f32, size: f32, seed: u32, depth: f32, t: &[u32; 3], haze: f32) {
    let v = &s.v;
    let mut x = v.left - size;
    let mut i = 0;
    let t = t.map(|k| mix(k, a.low, haze));
    let mut heaps: [PathBuilder; 3] = [PathBuilder::new(), PathBuilder::new(), PathBuilder::new()];
    while x < v.right + size {
        let h = size * (0.6 + 0.8 * rnd(seed, i));
        for (k, b) in heaps.iter_mut().enumerate() {
            let kf = k as f32;
            let (px, py, r) = (x + s.cam * depth + kf * h * 0.16, y - h * (0.42 + 0.26 * kf), h * (0.62 - 0.17 * kf));
            for q in 0..4 {
                let (dx, dy) = ((rnd(seed + 1, i * 4 + q) - 0.5) * r * 1.3, (rnd(seed + 2, i * 4 + q) - 0.5) * r * 0.8);
                let r = r * (0.5 + 0.3 * rnd(seed + 3, i * 4 + q));
                b.add_oval(Rect::from_ltrb(px + dx - r, py + dy - r * 0.86, px + dx + r, py + dy + r * 0.86), None, None);
            }
        }
        x += h * 0.62;
        i += 1;
    }
    c.draw_rect(Rect::from_ltrb(v.left - 10.0, y - size * 0.4, v.right + 10.0, y + 6.0), &fill(t[0], 1.0));
    for (b, k) in heaps.into_iter().zip(t) {
        let mut b = b;
        c.draw_path(&b.detach(), &fill(k, 1.0));
    }
}
/// Blades of grass or corn in rows: small and close far away, large in front.
#[allow(clippy::too_many_arguments)]
fn blades(c: &Canvas, s: &Set, from: f32, to: f32, rows: u32, size: (f32, f32), seed: u32, colors: &[u32; 3], ears: Option<u32>) {
    let v = &s.v;
    for r in 0..rows {
        let k = r as f32 / rows.max(2) as f32;
        let y = lerp(from, to, k.powf(1.5));
        let h = lerp(size.0, size.1, k);
        let mut b = PathBuilder::new();
        let mut e = PathBuilder::new();
        let gap = h * 0.34;
        let mut x = v.left - 20.0 + rnd(seed, r) * gap;
        let mut i = 0u32;
        while x < v.right + 20.0 {
            let id = r * 911 + i;
            let high = h * (0.6 + 0.7 * rnd(seed + 1, id));
            let wind = ((s.t * 1.5 + x * 0.006 + r as f32 * 0.5).sin() * 0.16 + 0.14 + (rnd(seed + 2, id) - 0.5) * 0.45) * high;
            let w = h * 0.045 + 0.7;
            b.move_to((x - w, y));
            b.quad_to((x + wind * 0.2, y - high * 0.6), (x + wind, y - high));
            b.quad_to((x + wind * 0.2 + w, y - high * 0.5), (x + w, y));
            b.close();
            if ears.is_some() {
                let (ex, ey, er) = (x + wind, y - high, h * 0.055 + 0.8);
                e.add_oval(Rect::from_ltrb(ex - er, ey - er * 2.6, ex + er, ey + er * 2.0), None, None);
            }
            x += gap * (0.5 + rnd(seed + 3, id));
            i += 1;
        }
        let col = mix(colors[(r % 2) as usize], colors[2], 0.25 + 0.35 * (r % 3) as f32 / 2.0);
        c.draw_path(&b.detach(), &fill(col, 1.0));
        if let Some(q) = ears {
            c.draw_path(&e.detach(), &fill(mix(q, colors[0], 0.12 * (r % 3) as f32), 1.0));
        }
    }
}
fn plain(c: &Canvas, s: &Set, hz: f32, far: u32, near: u32) {
    let v = s.v;
    c.draw_rect(Rect::from_ltrb(v.left - 10.0, hz, v.right + 10.0, v.bottom + 10.0), &down(hz, v.bottom.max(200.0), &[(0.0, far, 1.0), (1.0, near, 1.0)]));
}
/// The way on which the people stand.
fn way(c: &Canvas, s: &Set, a: &Air, y0: f32, y1: f32, color: u32) {
    let v = &s.v;
    let t = tones(a, times(color, 0.72), color, mix(color, 0xfff4d8, 0.45));
    let mut p = ridge(v, y0 + 8.0, 16.0, 5.0, 0.0, 4, 0.02);
    let mut low = ridge(v, y1 + 10.0, 22.0, 9.0, 0.0, 4, 0.016);
    low.reverse();
    p.extend(low);
    let p = poly(&p);
    c.draw_path(&p, &fill(t[1], 1.0));
    inside(c, &p, |c| {
        for i in 0..26 {
            let (x, k) = (v.left + rnd(301, i) * v.width(), rnd(302, i));
            let y = lerp(y0, y1, k);
            let w = (20.0 + 70.0 * rnd(303, i)) * (0.5 + k);
            c.draw_oval(Rect::from_ltrb(x - w, y - 2.5 - 3.0 * k, x + w, y + 2.5 + 3.0 * k), &fill(if i % 3 == 0 { t[2] } else { t[0] }, 0.55));
        }
        c.draw_rect(Rect::from_ltrb(v.left - 20.0, y0 - 20.0, v.right + 28.0, y0 + 16.0), &down(y0 - 4.0, y0 + 16.0, &[(0.0, 0x1c2a50, 0.32), (1.0, 0x1c2a50, 0.0)]));
    });
}

const GREEN: [u32; 3] = [0x2c6a56, 0x4e9a4c, 0xa8d45a];

/// Grass right in front of us. A tall picture shows much more of it than a wide one.
fn meadow(c: &Canvas, s: &Set, from: f32, size: (f32, f32), seed: u32, colors: &[u32; 3]) {
    plain(c, s, from + 6.0, mix(colors[1], colors[0], 0.35), colors[0]);
    blades(c, s, from, s.v.bottom + 60.0, if s.tall { 15 } else { 7 }, size, seed, colors, None);
}

fn farm(c: &Canvas, s: &Set, a: &Air) {
    let hz = -230.0;
    air::sky(c, s, a, hz);
    mountains(c, s, a, hz + 6.0, 330.0, 3.0, 0.8, 0x5d84b8);
    let green = tones(a, GREEN[0], GREEN[1], GREEN[2]);
    wood(c, s, a, hz + 10.0, 52.0, 311, 0.6, &green, 0.34);
    let corn = tones(a, 0xb87a2c, 0xe0a840, 0xffe08a);
    plain(c, s, hz + 4.0, mix(corn[2], a.low, 0.25), corn[1]);
    // a house at the edge of the field
    let x = if s.tall { -330.0 } else { -640.0 } + s.cam * 0.55;
    house(c, a, x, hz + 26.0, 0.62);
    wood(c, s, a, hz + 26.0, 26.0, 317, 0.5, &green, 0.10);
    blades(c, s, hz + 40.0, -34.0, 15, (13.0, 92.0), 320, &corn, Some(corn[2]));
    way(c, s, a, -34.0, 120.0, 0xc49a66);
    if !s.has("nofence") {
        fence(c, s, a, -30.0);
    }
    meadow(c, s, 150.0, (70.0, 150.0), 340, &green);
}
fn house(c: &Canvas, a: &Air, x: f32, y: f32, k: f32) {
    at(c, x, y, 0.0, k, k, |c| {
        let (wall, roof) = (Tone::of(on(a, 0xf0e2c8)), Tone::of(on(a, if a.snow { 0xf4f8ff } else { 0xb0523e })));
        c.draw_path(&svg("M-110 0 V-120 H40 V0 Z"), &fill(wall.base, 1.0));
        c.draw_path(&svg("M40 0 V-120 L86 -186 L132 -120 V0 Z"), &fill(wall.dark, 1.0));
        c.draw_path(&svg("M-126 -114 L-84 -192 H90 L40 -114 Z"), &fill(roof.base, 1.0));
        c.draw_path(&svg("M90 -196 L34 -112 L44 -108 L88 -178 L134 -108 L144 -114 Z"), &fill(roof.dark, 1.0));
        let win = if a.night || a.storm { 0xffd884 } else { on(a, 0x7fa8c8) };
        for (px, py) in [(-86.0, -84.0), (-26.0, -84.0), (74.0, -96.0)] {
            c.draw_rect(Rect::from_xywh(px, py, 30.0, 36.0), &fill(win, 1.0));
            c.draw_line((px + 15.0, py), (px + 15.0, py + 36.0), &line(wall.ink, 0.8, 3.0));
            c.draw_line((px, py + 18.0), (px + 30.0, py + 18.0), &line(wall.ink, 0.8, 3.0));
        }
        c.draw_rect(Rect::from_ltrb(-60.0, -232.0, -34.0, -178.0), &fill(roof.dark, 1.0));
    });
}
fn fence(c: &Canvas, s: &Set, a: &Air, y: f32) {
    let v = &s.v;
    let wood = Tone::of(on(a, 0x9a7450));
    for dy in [-62.0f32, -34.0] {
        cel(c, &crate::gfx::cut_rect(v.left - 20.0, y + dy, v.width() + 40.0, 9.0, 8, 3.0), &wood, 2.2, 3.0);
    }
    let mut x = (v.left / 190.0).floor() * 190.0 + s.cam * 0.2;
    while x < v.right + 190.0 {
        cel(c, &crate::gfx::cut_rect(x - 8.0, y - 84.0, 16.0, 92.0, (x.abs() as u32) % 97, 4.0), &wood, 2.4, 6.0);
        x += 190.0;
    }
}

fn park(c: &Canvas, s: &Set, a: &Air) {
    let hz = -220.0;
    air::sky(c, s, a, hz);
    let green = tones(a, GREEN[0], GREEN[1], GREEN[2]);
    wood(c, s, a, hz - 20.0, 120.0, 351, 0.75, &green, 0.52);
    wood(c, s, a, hz + 10.0, 84.0, 353, 0.6, &green, 0.24);
    let grass = tones(a, 0x3f8a48, 0x74b84a, 0xc8e468);
    plain(c, s, hz + 4.0, grass[2], grass[1]);
    blades(c, s, hz + 24.0, -30.0, 9, (5.0, 26.0), 356, &grass, None);
    let xs: &[(f32, f32, f32)] = if s.tall { &[(-430.0, -96.0, 1.05), (455.0, -70.0, 1.2)] } else { &[(-860.0, -70.0, 1.25), (-470.0, -120.0, 0.86), (540.0, -124.0, 0.84), (880.0, -60.0, 1.3)] };
    for (i, (x, y, k)) in xs.iter().enumerate() {
        tree(c, a, x + s.cam * 0.25, *y, *k, 360 + i as u32 * 31, s.t, &green);
    }
    flowers(c, s, a, hz + 60.0, -40.0, 60);
    way(c, s, a, -26.0, 128.0, 0xdcc498);
    // spots of light under the trees
    for i in 0..18 {
        let (x, y) = (s.v.left + rnd(371, i) * s.v.width(), rnd(372, i) * 100.0);
        let r = 14.0 + 26.0 * rnd(373, i);
        c.draw_oval(Rect::from_ltrb(x - r, y - r * 0.2, x + r, y + r * 0.2), &fill(on(a, 0xfff2c4), if a.sun.is_some() { 0.45 } else { 0.0 }));
    }
    meadow(c, s, 156.0, (56.0, 120.0), 380, &grass);
    flowers(c, s, a, 190.0, s.v.bottom, 34);
}
fn flowers(c: &Canvas, s: &Set, a: &Air, y0: f32, y1: f32, n: u32) {
    if a.snow {
        return;
    }
    for i in 0..n {
        let k = rnd(391, i);
        let y = lerp(y0, y1, k);
        let r = lerp(2.0, 6.0, ((y + 230.0) / 700.0).clamp(0.0, 1.0));
        let x = s.v.left + rnd(392, i) * s.v.width() + (s.t * 1.4 + i as f32).sin() * r * 0.6;
        let col = on(a, [0xffffff, 0xffe066, 0xff9ab8, 0xc8a8ff][(rnd(393, i) * 4.0) as usize % 4]);
        for q in 0..5 {
            let an = q as f32 * 1.2566 + i as f32;
            c.draw_circle((x + an.cos() * r, y + an.sin() * r * 0.8), r * 0.62, &fill(col, 1.0));
        }
        c.draw_circle((x, y), r * 0.5, &fill(on(a, 0xf0a030), 1.0));
    }
}

fn outback(c: &Canvas, s: &Set, a: &Air) {
    let hz = -190.0;
    air::sky(c, s, a, hz);
    let red = tones(a, 0x9c4634, 0xd8784a, 0xffbc84);
    mountains(c, s, a, hz + 6.0, 150.0, 11.0, 0.85, 0xa07898);
    // table mountains
    for (i, (x, w, h)) in [(-430.0f32, 330.0f32, 250.0f32), (600.0, 420.0, 190.0), (1150.0, 260.0, 130.0), (-1120.0, 300.0, 150.0)].into_iter().enumerate() {
        let x = x + s.cam * 0.7;
        let mut top = vec![(x - w, hz + 6.0)];
        for q in 0..=14 {
            let k = q as f32 / 14.0;
            top.push((x - w * 0.74 + w * 1.48 * k, hz - h - 14.0 * rnd(400 + i as u32, q)));
        }
        top.push((x + w, hz + 6.0));
        let p = poly(&top);
        let t = red.map(|k| mix(k, a.low, 0.22));
        c.draw_path(&p, &fill(t[1], 1.0));
        inside(c, &p, |c| {
            for q in 0..26 {
                let u = q as f32 / 26.0;
                let px = x - w + 2.0 * w * u;
                let k = 10.0 + 26.0 * rnd(410 + i as u32, q);
                c.draw_path(&poly(&[(px, hz - h - 20.0), (px + k * 0.7, hz - h - 20.0), (px + k * 0.5 + (u - 0.5) * 60.0, hz - h * 0.3), (px + (u - 0.5) * 50.0, hz - h * 0.24)]), &fill(if u < 0.55 { t[0] } else { t[2] }, 0.62));
            }
            c.draw_rect(Rect::from_ltrb(x - w, hz - h * 0.30, x + w, hz + 8.0), &down(hz - h * 0.30, hz, &[(0.0, a.low, 0.0), (1.0, a.low, 0.55)]));
        });
    }
    plain(c, s, hz + 4.0, mix(red[2], a.low, 0.2), red[1]);
    for i in 0..60 {
        let k = rnd(421, i).powf(1.6);
        let y = lerp(hz + 12.0, s.v.bottom, k);
        let (x, w) = (s.v.left + rnd(422, i) * s.v.width(), (18.0 + 120.0 * rnd(423, i)) * (0.3 + k * 1.4));
        c.draw_oval(Rect::from_ltrb(x - w, y - 2.0 - 7.0 * k, x + w, y + 2.0 + 7.0 * k), &fill(if i % 2 == 0 { red[0] } else { red[2] }, 0.34));
    }
    let dry = tones(a, 0x8a7a3a, 0xc4b25a, 0xf4e496);
    for i in 0..34 {
        let k = rnd(431, i).powf(1.3);
        let y = lerp(hz + 20.0, s.v.bottom, k);
        if (-40.0..90.0).contains(&y) {
            continue;
        }
        let (x, h) = (s.v.left + rnd(432, i) * s.v.width() + s.cam * 0.2 * (1.0 - k), lerp(12.0, 110.0, k));
        for q in -5..=5 {
            let w = (s.t * 1.3 + x * 0.01).sin() * h * 0.05;
            let b = q as f32;
            c.draw_path(&ribbon(&smooth(&[(x + b * h * 0.03, y), (x + b * h * 0.08, y - h * 0.5), (x + b * h * 0.15 + w, y - h * (1.0 - b.abs() * 0.07))], 5), |t| h * 0.055 * (1.0 - t * 0.9)), &fill(dry[((q + 5) % 3) as usize], 1.0));
        }
    }
    let gum = tones(a, 0x4a6a4a, 0x7f9c58, 0xc4d488);
    tree(c, a, if s.tall { -440.0 } else { -820.0 } + s.cam * 0.25, -60.0, 1.0, 441, s.t, &gum);
}

fn road(c: &Canvas, s: &Set, a: &Air) {
    let hz = -215.0;
    air::sky(c, s, a, hz);
    mountains(c, s, a, hz + 6.0, 300.0, 21.0, 0.85, 0x6488bc);
    let green = tones(a, GREEN[0], GREEN[1], GREEN[2]);
    let grass = tones(a, 0x4a8c4a, 0x84bc50, 0xd4e874);
    let scroll = s.f("scroll", 0.0) * s.t;
    let moved = |k: f32| Set { cam: s.cam - scroll * k, ..*s };
    wood(c, &moved(0.0), a, hz + 8.0, 60.0, 451, 0.6, &green, 0.36);
    plain(c, s, hz + 4.0, mix(grass[2], a.low, 0.15), grass[1]);
    blades(c, s, hz + 24.0, -40.0, 9, (5.0, 30.0), 456, &grass, None);
    let w = s.v.width() + 900.0;
    for i in 0..if s.tall { 3 } else { 5 } {
        let x = s.v.left - 420.0 + (rnd(461, i) * w - scroll * 0.7 + s.cam * 0.25).rem_euclid(w);
        tree(c, a, x, -84.0 - 40.0 * rnd(462, i), 0.62 + 0.3 * rnd(463, i), 470 + i * 17, s.t, &green);
    }
    way(c, s, a, -30.0, 190.0, 0xd8b888);
    // stones and tracks pass by
    let dust = tones(a, 0x9a7850, 0xc09a6c, 0xf0dcb0);
    for i in 0..30 {
        let k = rnd(481, i);
        let (x, y) = (s.v.left - 200.0 + (rnd(482, i) * w - scroll).rem_euclid(w), lerp(-10.0, 170.0, k));
        let r = 4.0 + 12.0 * rnd(483, i) * (0.5 + k);
        c.draw_oval(Rect::from_ltrb(x - r, y - r * 0.45, x + r, y + r * 0.45), &fill(dust[0], 0.8));
        c.draw_oval(Rect::from_ltrb(x - r * 0.7, y - r * 0.5, x + r * 0.9, y + r * 0.1), &fill(dust[2], 1.0));
    }
    for y in [58.0f32, 132.0] {
        c.draw_path(&ribbon(&smooth(&[(s.v.left - 20.0, y), (0.0, y - 7.0), (s.v.right + 20.0, y + 3.0)], 10), |_| 12.0), &fill(dust[0], 0.42));
    }
    meadow(c, s, 214.0, (56.0, 130.0), 490, &grass);
    if s.has("dust") {
        for i in 0..14 {
            let k = (rnd(115, i) + s.t * 0.22) % 1.0;
            let x = s.v.left + (rnd(116, i) * w - scroll * 0.8 + k * 160.0).rem_euclid(w) - 300.0;
            let r = 70.0 + k * 130.0;
            c.draw_circle((x, 20.0 - k * 170.0), r, &round((x, 20.0 - k * 170.0), r, &[(0.0, dust[2], 0.5 * (1.0 - k)), (1.0, dust[2], 0.0)]));
        }
    }
}

/// Rows of waves with sharp crests, foam and light that comes through the water.
fn sea(c: &Canvas, s: &Set, a: &Air, hz: f32) {
    air::sky(c, s, a, hz);
    water(c, s, a, hz, s.v.bottom, 10);
}
fn water(c: &Canvas, s: &Set, a: &Air, hz: f32, low: f32, rows: u32) {
    let v = &s.v;
    let wild = if a.storm { 2.3 } else if a.rain { 1.4 } else { 1.0 };
    let deep = if a.storm || a.rain { [0x1c3a54, 0x34607a, 0x6fa4ac] } else { [0x14588c, 0x1f86b4, 0x62ccd0] }.map(|k| if a.night { times(under(k, 0x90a4e8), 0.62) } else { under(k, mix(a.light, 0xffffff, 0.3)) });
    let foam = on(a, 0xf4fbff);
    plain(c, s, hz, mix(deep[1], a.low, 0.45), deep[0]);
    // light on the water under the sun
    if let Some(l) = a.sun {
        let sx = if s.has("dusk") || s.has("dawn") { 0.6 } else { 1.0 } * s.f("sunx", if s.tall { 300.0 } else { 560.0 }) + s.cam * 0.9;
        for i in 0..46 {
            let k = i as f32 / 46.0;
            let y = lerp(hz + 3.0, hz + 210.0, k * k);
            let w = (14.0 + 110.0 * k) * (0.4 + rnd(501, i));
            let x = sx + (rnd(502, i) - 0.5) * (90.0 + 260.0 * k) + (s.t * 2.0 + i as f32).sin() * 8.0;
            c.draw_oval(Rect::from_ltrb(x - w, y - 0.8 - 2.2 * k, x + w, y + 0.8 + 2.2 * k), &fill(l, 0.75 * (1.0 - k * 0.7)));
        }
    }
    for r in 0..rows {
        let k = (r as f32 + 0.6) / rows as f32;
        let base = lerp(hz, low + 40.0, k.powf(1.6));
        let (long, amp) = (lerp(70.0, 560.0, k.powf(1.2)), lerp(3.0, 44.0, k.powf(1.15)) * wild);
        let dir = if r % 2 == 0 { 1.0 } else { -0.7 };
        let crest = |x: f32| {
            let q = (x + s.t * dir * lerp(12.0, 80.0, k) * wild.sqrt()) / long + r as f32 * 1.37;
            let bend = 0.55 * vn(q * 1.3, r as f32 + s.t * 0.12);
            let w = 1.0 - ((q + bend) * PI).sin().abs();
            base - amp * (w.powf(1.6) * (0.55 + 0.7 * vn(q * 0.7, r as f32 * 3.0)) + 0.12 * vn(q * 6.0 - s.t * 0.4, 4.0))
        };
        let mut top = vec![];
        let mut x = v.left - 20.0;
        while x < v.right + 30.0 {
            top.push((x, crest(x)));
            x += 9.0;
        }
        let near = mix(deep[1], deep[0], k);
        let near = mix(near, a.low, 0.40 * (1.0 - k).powi(2));
        let p = under_line(v, top.clone(), low + 60.0);
        c.draw_path(&p, &fill(near, 1.0));
        // where the wave is thin the light shines through; the tone ends in a sharp wavy line
        let band = |from: f32, to: f32, f: f32| {
            let mut up: Vec<P> = top.iter().map(|q| (q.0, q.1 + amp * from)).collect();
            up.extend(top.iter().rev().map(|q| (q.0, q.1 + amp * to * (0.55 + 0.9 * vn(q.0 / long * f, r as f32 + 7.0 + s.t * 0.3)))));
            poly(&up)
        };
        c.draw_path(&band(0.0, 0.62, 2.6), &fill(mix(mix(deep[1], deep[2], 0.35 + 0.4 * k), a.low, 0.35 * (1.0 - k)), 1.0));
        c.draw_path(&band(0.0, 0.30, 4.0), &fill(mix(deep[2], a.low, 0.35 * (1.0 - k)), 1.0));
        // foam: broken along the crest
        let thick = |q: &P| {
            let f = vn(q.0 / long * 5.0 - s.t * 0.3, r as f32 + 20.0);
            let high = (base - q.1) / amp.max(0.1);
            (f * 0.9 + high * 0.5 - 0.62).max(0.0) * amp * 0.62 + ((high - 0.4) * 6.0).clamp(0.0, 1.0) * (1.0 + 1.6 * k)
        };
        let mut edge: Vec<P> = top.iter().map(|q| (q.0, q.1 - thick(q) * 0.25)).collect();
        edge.extend(top.iter().rev().map(|q| (q.0, q.1 + thick(q))));
        c.draw_path(&poly(&edge), &fill(mix(foam, a.low, 0.25 * (1.0 - k)), 0.95));
        if k > 0.35 {
            for i in 0..(16.0 * k) as u32 {
                let x = v.left + rnd(520 + r, i) * v.width();
                let y = crest(x) + amp * (0.5 + 1.4 * rnd(530 + r, i));
                let w = long * (0.05 + 0.10 * rnd(540 + r, i));
                ink(c, &[(x - w, y), (x, y - w * 0.10), (x + w, y + w * 0.03)], 2.0 + 4.0 * k, mix(deep[2], foam, 0.55));
            }
        }
    }
}

fn shore(c: &Canvas, s: &Set, a: &Air) {
    let hz = -250.0;
    let mut args = s.args.clone();
    // the sun is on the other side of the tower
    args.entry("sunx".into()).or_insert_with(|| if s.tall { "-280" } else { "-560" }.into());
    let s = &Set { args: &args, ..*s };
    air::sky(c, s, a, hz);
    water(c, s, a, hz, 40.0, 7);
    let (x, top) = crate::backgrounds::tower_at(s);
    let foot = -196.0;
    let rock = tones(a, 0x3c4058, 0x6c6c84, 0xb4acb0);
    let cliff = svg("M-300 150 L-262 40 L-196 -4 L-150 6 L-96 -34 L-20 -40 L70 -38 L132 -22 L186 10 L250 26 L310 90 L340 160 Z").with_offset((x, foot + 40.0));
    c.draw_path(&cliff, &fill(rock[1], 1.0));
    inside(c, &cliff, |c| {
        for i in 0..18 {
            let (px, py) = (x - 280.0 + rnd(551, i) * 580.0, foot + rnd(552, i) * 170.0);
            let k = 26.0 + 60.0 * rnd(553, i);
            c.draw_path(&poly(&[(px, py), (px + k, py - k * 0.32), (px + k * 1.3, py + k * 0.5), (px + k * 0.2, py + k * 0.7)]), &fill(if i % 3 == 0 { rock[2] } else { rock[0] }, 0.38));
        }
        c.draw_rect(Rect::from_ltrb(x - 320.0, foot + 60.0, x + 360.0, foot + 200.0), &down(foot + 60.0, foot + 190.0, &[(0.0, rock[0], 0.0), (1.0, rock[0], 0.7)]));
    });
    // the tower, round: three tones from side to side
    let side = |y: f32| lerp(56.0, 92.0, (y - top) / (foot - top));
    let tower = poly(&[(x - side(top), top), (x + side(top), top), (x + side(foot), foot + 10.0), (x - side(foot), foot + 10.0)]);
    let white = tones(&Air { snow: false, ..*a }, 0x9a9cc4, 0xf2eef0, 0xffffff);
    let red = tones(&Air { snow: false, ..*a }, 0x8a3048, 0xd84a44, 0xff8a6c);
    let sun_left = s.f("sunx", 0.0) < 0.0;
    let d = if sun_left { -1.0 } else { 1.0 };
    c.draw_path(&tower, &line(on(a, 0x2a2440), 1.0, 5.0));
    inside(c, &tower, |c| {
        for i in 0..5 {
            let h = (foot + 10.0 - top) / 5.0;
            let (y0, y1) = (top + i as f32 * h, top + (i + 1) as f32 * h);
            let t = if i % 2 == 0 { &red } else { &white };
            c.draw_rect(Rect::from_ltrb(x - 120.0, y0, x + 120.0, y1), &fill(t[1], 1.0));
            for (f, w, k) in [(-1.0f32, 0.62f32, 0usize), (0.62, 0.26, 2)] {
                let e = |y: f32, q: f32| x + d * side(y) * q;
                let (p, q) = if f < 0.0 { (-1.3, -1.0 + w) } else { (f, f + w) };
                c.draw_path(&poly(&[(e(y0, p), y0), (e(y0, q), y0), (e(y1, q), y1), (e(y1, p), y1)]), &fill(t[k], 1.0));
            }
        }
        c.draw_rect(Rect::from_ltrb(x - 120.0, top, x + 120.0, top + 26.0), &fill(0x1c2048, 0.4));
    });
    let dim = crate::backgrounds::lamp_on(s);
    let glass = if dim { 0xffe9a4 } else { on(a, 0x8fc4dc) };
    for k in [0.3f32, 0.62] {
        let y = lerp(top, foot, k);
        c.draw_path(&crate::gfx::rrect(x - 13.0, y, 26.0, 40.0, 12.0), &fill(if dim { 0xffd36b } else { on(a, 0x41587c) }, 1.0));
        c.draw_path(&crate::gfx::rrect(x - 13.0, y, 26.0, 40.0, 12.0), &line(on(a, 0x2a2440), 1.0, 4.0));
    }
    let iron = Tone::of(on(a, 0x4a4660));
    cel(c, &crate::gfx::rrect(x - 21.0, foot - 62.0, 42.0, 72.0, 18.0), &Tone::of(on(a, 0x6b4a3a)), 4.0, 8.0);
    c.draw_rect(Rect::from_ltrb(x - 40.0, top - 98.0, x + 40.0, top - 14.0), &fill(glass, 1.0));
    for q in [-40.0f32, -14.0, 14.0, 40.0] {
        c.draw_line((x + q, top - 98.0), (x + q, top - 14.0), &line(iron.ink, 1.0, 4.0));
    }
    cel(c, &crate::gfx::rrect(x - 80.0, top - 16.0, 160.0, 20.0, 5.0), &iron, 4.0, 6.0);
    for q in 0..9 {
        let px = x - 76.0 + q as f32 * 19.0;
        c.draw_line((px, top - 48.0), (px, top - 14.0), &line(iron.ink, 1.0, 3.0));
    }
    c.draw_line((x - 78.0, top - 48.0), (x + 78.0, top - 48.0), &line(iron.ink, 1.0, 4.0));
    cel(c, &poly(&[(x - 54.0, top - 96.0), (x - 30.0, top - 134.0), (x, top - 152.0), (x + 30.0, top - 134.0), (x + 54.0, top - 96.0)]), &Tone::of(on(a, 0xc8443e)), 4.0, 18.0);
    c.draw_line((x, top - 152.0), (x, top - 184.0), &line(iron.ink, 1.0, 5.0));
    if dim {
        let y = top - 56.0;
        let turn = (s.t * 0.9).cos();
        for m in [turn, -turn] {
            let far = (x + m * 1700.0, y - 40.0);
            for (open, al, blur) in [(190.0f32, 0.26f32, 22.0f32), (90.0, 0.34, 10.0)] {
                let mut p = between((x, y), far, &[(0.0, 0xfff2c4, al * 2.0), (0.4, 0xffe6a8, al), (1.0, 0xffe6a8, 0.0)]);
                p.set_blend_mode(BlendMode::Screen).set_mask_filter(skia_safe::MaskFilter::blur(skia_safe::BlurStyle::Normal, blur, None));
                c.draw_path(&poly(&[(x, y - 12.0), (far.0, far.1 - open), (far.0, far.1 + open), (x, y + 12.0)]), &p);
            }
        }
        c.draw_circle((x, y), 170.0, &round((x, y), 170.0, &[(0.0, 0xfff4d0, 0.95), (0.25, 0xffe09a, 0.5), (1.0, 0xffe09a, 0.0)]));
    }
    // spray where the water meets the rock
    let wild = if a.storm { 1.0 } else { 0.35 };
    for i in 0..if a.storm { 34 } else { 12 } {
        let k = (s.t * (0.4 + 0.3 * rnd(561, i)) + rnd(562, i)).fract();
        let px = x - 300.0 + rnd(563, i) * 620.0 + (k - 0.5) * 50.0;
        let r = (3.0 + 12.0 * rnd(564, i) * wild) * (1.0 - k * 0.6);
        c.draw_circle((px, -46.0 - (k * PI).sin() * 170.0 * wild * (0.4 + rnd(565, i))), r, &fill(on(a, 0xf4fbff), 0.8 * (1.0 - k)));
    }
    // the rock on which the people stand
    let v = s.v;
    let mut pts = vec![(v.left - 40.0, v.bottom + 40.0), (v.left - 40.0, -14.0)];
    for i in 0..=13 {
        pts.push((v.left + v.width() * i as f32 / 13.0, -12.0 - rnd(571, i) * 30.0));
    }
    pts.push((v.right + 40.0, v.bottom + 40.0));
    let p = poly(&pts);
    c.draw_path(&p, &fill(rock[1], 1.0));
    inside(c, &p, |c| {
        for i in 0..44 {
            let q = rnd(572, i);
            let (px, py) = (v.left + rnd(573, i) * v.width(), lerp(-10.0, v.bottom, q));
            let k = (40.0 + 120.0 * rnd(574, i)) * (0.5 + q);
            let t = [rock[0], rock[2], rock[0]][(i % 3) as usize];
            c.draw_path(&poly(&[(px - k, py), (px - k * 0.3, py - k * 0.20), (px + k * 0.7, py - k * 0.13), (px + k, py + k * 0.08), (px + k * 0.1, py + k * 0.17)]), &fill(t, 0.62));
        }
        for i in 0..12 {
            let (px, py) = (v.left + rnd(576, i) * v.width(), 20.0 + rnd(577, i) * (v.bottom - 20.0).max(10.0));
            ink(c, &[(px, py), (px + 40.0, py + 16.0), (px + 66.0, py + 60.0)], 5.0, times(rock[0], 0.7));
        }
    });
}

/// Light over a place of the paper theatre: indoors from the window, outdoors from the sun.
pub fn light(g: &Pen, name: &str, s: &Set) {
    let (c, v) = (g.c, s.v);
    let a = air::of(s);
    let indoors = matches!(name, "room" | "cellar" | "cave" | "sewer" | "dark" | "desk" | "tech" | "split");
    let mut p = between((v.left, v.top), (v.left + v.width() * 0.75, v.top + v.height() * 0.62), &[(0.0, 0x54488c, if indoors { 0.62 } else { 0.30 }), (1.0, 0x54488c, 0.0)]);
    p.set_blend_mode(BlendMode::Multiply);
    c.draw_rect(v, &p);
    let mut p = down(-40.0, v.bottom.max(60.0), &[(0.0, 0x2a2458, 0.0), (1.0, 0x2a2458, 0.55)]);
    p.set_blend_mode(BlendMode::Multiply);
    c.draw_rect(Rect::from_ltrb(v.left, -40.0, v.right, v.bottom), &p);
    if name == "room" && !s.has("nowindow") && s.s("style") != "class" {
        let (x, y) = if s.tall { (-300.0 + s.cam * 0.2, -800.0) } else { (-690.0 + s.cam * 0.2, -590.0) };
        let (col, k) = if a.night { (0x9ab8ff, 0.55) } else { (0xffeec0, 1.0) };
        let reach = if s.tall { 560.0 } else { 700.0 };
        for (dx, w) in [(0.0f32, 104.0f32), (116.0, 104.0)] {
            let mut p = between((x + dx, y), (x + dx + reach, 60.0), &[(0.0, col, 0.42 * k), (0.8, col, 0.14 * k), (1.0, col, 0.0)]);
            p.set_blend_mode(BlendMode::Screen).set_mask_filter(skia_safe::MaskFilter::blur(skia_safe::BlurStyle::Normal, 12.0, None));
            c.draw_path(&poly(&[(x + dx, y), (x + dx + w, y), (x + dx + w + reach * 1.12, 120.0), (x + dx + reach * 0.86, 120.0)]), &p);
        }
        // the window as light on the floor
        let mut p = fill(col, 0.42 * k);
        p.set_blend_mode(BlendMode::Screen).set_mask_filter(skia_safe::MaskFilter::blur(skia_safe::BlurStyle::Normal, 3.0, None));
        for (i, j) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let q = |u: f32, w: f32| (x + reach * 0.62 + (i + u) * 150.0 + (j + w) * 74.0, 26.0 + (j + w) * 58.0);
            c.draw_path(&poly(&[q(0.05, 0.06), q(0.95, 0.06), q(0.95, 0.94), q(0.05, 0.94)]), &p);
        }
        for i in 0..26 {
            let k2 = (rnd(601, i) + s.t * 0.018) % 1.0;
            let px = x + 40.0 + rnd(602, i) * reach + (s.t * 0.5 + i as f32).sin() * 14.0;
            c.draw_circle((px, y + 80.0 + k2 * -y), 1.6 + 2.0 * rnd(603, i), &fill(col, 0.55 * k));
        }
    }
    if !indoors {
        air::weather(c, s, &Air { snow: false, rain: false, ..a });
    }
}
