//! A street with a depth: houses on both sides run to one point, as the eye sees them.
//! All eras are the same street with other walls, roofs and windows.
use super::air::{self, Air};
use super::ink::*;
use crate::backgrounds::Set;
use crate::gfx::{lerp, mix, rnd};
use skia_safe::{BlendMode, Canvas, Rect};

/// How far away the people stand from the camera; things twice as far are half as large.
const NEAR: f32 = 2400.0;
/// How far the street goes.
const FAR: f32 = 27000.0;

struct Era {
    walls: [u32; 4],
    roof: u32,
    pitched: bool,
    frame: u32,
    door: [u32; 3],
    floors: (u32, u32),
    storey: f32,
    ground: [u32; 2],
    shutters: Option<u32>,
    beams: bool,
    shops: bool,
    wires: bool,
    chimneys: bool,
    arches: bool,
}

fn era(name: &str) -> Era {
    let old = Era {
        walls: [0xb0705c, 0x94604f, 0xc48c6c, 0x86626a], roof: 0x5c5470, pitched: true, frame: 0xf2e8dc, door: [0x2f5d57, 0x7a2f35, 0x394a6d], floors: (2, 4), storey: 1080.0,
        ground: [0xb4a6a0, 0x8c8490], shutters: None, beams: false, shops: true, wires: false, chimneys: true, arches: false,
    };
    match name {
        "modern" => Era { walls: [0xe8e2da, 0xc8d4dc, 0xe4b89c, 0xa8bcc8], roof: 0x5a6078, pitched: false, frame: 0x6c7890, floors: (3, 8), ground: [0xc8c4cc, 0x74788c], wires: true, chimneys: false, ..old },
        "1900" => Era { walls: [0xd49072, 0xe4bc88, 0xb87c68, 0xecd8b0], roof: 0x6a5668, floors: (3, 5), ground: [0xd0bca0, 0xb09a80], ..old },
        "medieval" => Era { walls: [0xf4e6cc, 0xecd8b4, 0xf8efdc, 0xe0c69c], roof: 0xc06a4a, frame: 0x6b4630, door: [0x6b4630, 0x7a4a30, 0x5c4038], floors: (2, 3), storey: 960.0, ground: [0xc4b498, 0xa89880], beams: true, shops: false, ..old },
        "roman" => Era { walls: [0xf0d2a4, 0xe4b480, 0xf8e8cc, 0xd89c70], roof: 0xcc7048, frame: 0xc49468, door: [0x7a4a34, 0x5c3c35, 0x8a5a3c], floors: (2, 3), ground: [0xe0d0b0, 0xc8b490], shops: false, chimneys: false, arches: true, ..old },
        "hanoi" => Era { walls: [0xf6d884, 0xf0c668, 0xf8e8b4, 0xe4b458], roof: 0xb0604a, frame: 0xf4e8cc, door: [0x3f7a60, 0x4b8a6c, 0x6b4a34], floors: (2, 3), ground: [0xd4c09c, 0xb09c7c], shutters: Some(0x4b8a6c), wires: true, chimneys: false, ..old },
        _ => old,
    }
}

pub fn draw(c: &Canvas, s: &Set, a: &Air) {
    let hz = -236.0;
    let e = era(s.s("era"));
    let v = s.v;
    air::sky(c, s, a, hz);
    let on = |k: u32| under(k, a.light);
    let wide = if s.tall { 1000.0 } else { 1500.0 };
    // x to the side, y up, d = how much farther than the people
    let z = |d: f32| 1.0 + d / NEAR;
    let pr = |x: f32, y: f32, d: f32| -> P { (x / z(d) + s.cam * (1.0 - 1.0 / z(d)), hz + (-hz - y) / z(d)) };
    let haze = |k: u32, d: f32| mix(k, a.low, (1.0 - 1.0 / (1.0 + (d.max(0.0) / 15000.0).powf(1.3))) * if a.night { 0.6 } else { 0.95 });
    let dim = a.night || a.storm || s.has("dusk");
    // what stands at the end of the street
    let far = mix(on(e.walls[1]), a.low, 0.72);
    for i in 0..16 {
        let (x, w, h) = (-560.0 + i as f32 * 74.0 + s.cam * 0.9, 50.0 + 44.0 * rnd(701, i), 40.0 + 110.0 * rnd(702, i).powf(1.5));
        c.draw_rect(Rect::from_ltrb(x, hz - h, x + w, hz + 6.0), &fill(far, 1.0));
        if e.pitched {
            c.draw_path(&poly(&[(x - 4.0, hz - h), (x + w * 0.5, hz - h - 26.0), (x + w + 4.0, hz - h)]), &fill(mix(on(e.roof), a.low, 0.66), 1.0));
        }
    }
    // the ground: a road between two pavements
    let [walk, road] = e.ground.map(|k| if a.snow { mix(on(k), 0xf4f8ff, 0.7) } else { on(k) });
    c.draw_rect(Rect::from_ltrb(v.left - 10.0, hz, v.right + 10.0, v.bottom + 10.0), &down(hz, v.bottom.max(200.0), &[(0.0, mix(road, a.low, 0.7), 1.0), (0.35, mix(road, a.low, 0.12), 1.0), (1.0, times(road, 0.86), 1.0)]));
    let kerb = wide * 0.72;
    let front = -NEAR * if s.tall { 0.81 } else { 0.62 };
    for m in [-1.0f32, 1.0] {
        c.draw_path(&poly(&[pr(m * (wide + 2600.0), 0.0, front), pr(m * kerb, 0.0, front), pr(m * kerb, 0.0, FAR), pr(m * wide, 0.0, FAR)]), &down(hz, v.bottom.max(200.0), &[(0.0, mix(walk, a.low, 0.7), 1.0), (0.4, walk, 1.0), (1.0, walk, 1.0)]));
        c.draw_path(&poly(&[pr(m * kerb, 0.0, front), pr(m * kerb, -46.0, front), pr(m * kerb, -46.0, FAR), pr(m * kerb, 0.0, FAR)]), &fill(times(walk, 0.62), 1.0));
    }
    // stones: rows across that come closer together far away
    let mut d = front;
    let mut i = 0;
    while d < 14000.0 {
        let k = 0.34 / z(d).max(0.5).powf(0.6);
        for m in [-1.0f32, 1.0] {
            c.draw_line(pr(m * kerb, 0.0, d), pr(m * (wide + 1200.0), 0.0, d), &line(times(walk, 0.66), k, 3.2 / z(d)));
        }
        if !e.wires {
            for q in 0..9 {
                let x = lerp(-kerb, kerb, (q as f32 + rnd(711, i * 9 + q)) / 9.0);
                let w = 70.0 + 60.0 * rnd(712, i * 9 + q);
                c.draw_path(&ribbon(&smooth(&[pr(x - w, 0.0, d), pr(x, 0.0, d + 60.0), pr(x + w, 0.0, d)], 4), |k| 4.0 / z(d) * (k * std::f32::consts::PI).sin()), &fill(times(road, 0.66), k * 1.3));
            }
        } else if i % 6 < 3 {
            c.draw_path(&poly(&[pr(-26.0, 0.0, d), pr(26.0, 0.0, d), pr(26.0, 0.0, d + 330.0), pr(-26.0, 0.0, d + 330.0)]), &fill(on(0xf4f0e4), 0.75));
        }
        d += 330.0;
        i += 1;
    }
    // the houses of the left stand in the light, those of the right in the shade; far ones first
    let mut all: Vec<(f32, f32, f32, f32, u32)> = vec![];
    for m in [-1.0f32, 1.0] {
        let (mut d, mut i) = (-NEAR * 0.55, 0u32);
        while d < FAR {
            let id = if m < 0.0 { 1000 } else { 2000 } + i;
            let w = 1700.0 + 1300.0 * rnd(721, id);
            let n = e.floors.0 + (rnd(722, id) * (e.floors.1 - e.floors.0 + 1) as f32) as u32;
            all.push((d, d + w, (n as f32 + 0.25) * e.storey, m, id));
            d += w;
            i += 1;
        }
    }
    all.sort_by(|p, q| q.0.total_cmp(&p.0));
    for (d0, d1, h, m, id) in all {
        house(&Street { c, s, a, e: &e, pr: &pr, haze: &haze, wide, dim }, d0, d1, h, m, id);
    }
    // the shade of the right side lies on the road
    let mut p = fill(0x2a2a68, if dim { 0.12 } else { 0.30 });
    p.set_blend_mode(BlendMode::Multiply);
    let mut edge = vec![pr(wide, 0.0, front), pr(wide * 0.20, 0.0, front)];
    let mut d = front;
    let mut i = 0;
    while d < FAR {
        let w = 1700.0 + 1300.0 * rnd(731, i);
        let x = wide * (0.05 + 0.40 * rnd(732, i));
        edge.push(pr(x, 0.0, d));
        edge.push(pr(x, 0.0, d + w));
        d += w;
        i += 1;
    }
    edge.push(pr(wide, 0.0, FAR));
    c.draw_path(&poly(&edge), &p);
    posts(c, s, a, &e, &pr, wide, dim);
}

struct Street<'a> {
    c: &'a Canvas,
    s: &'a Set<'a>,
    a: &'a Air,
    e: &'a Era,
    pr: &'a dyn Fn(f32, f32, f32) -> P,
    haze: &'a dyn Fn(u32, f32) -> u32,
    wide: f32,
    dim: bool,
}

/// One house: its front along the street, its side towards us, its roof.
fn house(t: &Street, d0: f32, d1: f32, h: f32, m: f32, id: u32) {
    let (c, a, e) = (t.c, t.a, t.e);
    let z = |d: f32| 1.0 + d / NEAR;
    let mid = (d0 + d1) / 2.0;
    let x = m * t.wide;
    let raw = e.walls[(rnd(741, id) * 4.0) as usize % 4];
    let lit = m < 0.0;
    let tone = |k: u32| (t.haze)(under(if lit { k } else { mix(times(k, 0.66), 0x5a5a9c, 0.26) }, a.light), mid);
    let wall = tone(raw);
    let shade = (t.haze)(under(mix(times(raw, 0.60), 0x4c4c8c, 0.30), a.light), d0);
    let edge = (t.haze)(under(mix(times(raw, 0.30), 0x2a2048, 0.5), a.light), mid);
    let near = z(mid) < 5.5;
    let quad = |x0: f32, y0: f32, f0: f32, x1: f32, y1: f32, f1: f32| poly(&[(t.pr)(x0, y0, f0), (t.pr)(x0, y1, f0), (t.pr)(x1, y1, f1), (t.pr)(x1, y0, f1)]);
    let ink_ = |w: f32| line(edge, 1.0, (w / z(d0).max(0.6)).clamp(0.6, 6.0));
    // the roof falls towards the street
    if e.pitched {
        let r = tone(if a.snow { 0xf0f6ff } else { e.roof });
        let up = h + t.e.storey * 0.62;
        let back = x + m * 760.0;
        let p = poly(&[(t.pr)(x - m * 90.0, h - 30.0, d0), (t.pr)(back, up, d0), (t.pr)(back, up, d1), (t.pr)(x - m * 90.0, h - 30.0, d1)]);
        let gable = poly(&[(t.pr)(x, h - 10.0, d0), (t.pr)(back, up, d0), (t.pr)(back + m * 760.0, h - 10.0, d0)]);
        c.draw_path(&gable, &fill(shade, 1.0));
        c.draw_path(&p, &fill(r, 1.0));
        if near {
            for q in 1..7 {
                let k = q as f32 / 7.0;
                c.draw_line((t.pr)(lerp(x, back, k), lerp(h, up, k), d0), (t.pr)(lerp(x, back, k), lerp(h, up, k), d1), &line(times(r, 0.78), 0.8, 3.0 / z(mid)));
            }
        }
        c.draw_path(&p, &ink_(3.6));
        if e.chimneys {
            let (cd, cx) = (lerp(d0, d1, 0.6), x + m * 420.0);
            for (f, k) in [(quad(cx, h, cd, cx + m * 260.0, up + 420.0, cd), shade), (quad(cx, h, cd, cx, up + 420.0, cd + 260.0), wall)] {
                c.draw_path(&f, &fill(k, 1.0));
                c.draw_path(&f, &ink_(2.6));
            }
        }
    }
    // the side that looks at us
    let side = quad(x, 0.0, d0, x + m * 2600.0, h, d0);
    c.draw_path(&side, &fill(shade, 1.0));
    c.draw_path(&side, &ink_(3.6));
    let front = quad(x, 0.0, d0, x, h, d1);
    c.draw_path(&front, &fill(wall, 1.0));
    let on_wall = |f0: f32, f1: f32, y0: f32, y1: f32| quad(x, y0, lerp(d0, d1, f0), x, y1, lerp(d0, d1, f1));
    let white = tone(e.frame);
    let st = e.storey;
    let floors = (h / st) as u32;
    let cols = ((d1 - d0) / 760.0).max(2.0) as u32;
    // bands between the floors, or the beams of the frame
    for q in 1..=floors {
        let y = q as f32 * st;
        c.draw_path(&on_wall(0.0, 1.0, y - if e.beams { 80.0 } else { 36.0 }, y + 14.0), &fill(if e.beams { white } else { mix(wall, if lit { 0xffffff } else { 0x9a9ad0 }, 0.30) }, 1.0));
    }
    if e.beams && near {
        for q in 0..=cols {
            let f = q as f32 / cols as f32;
            c.draw_path(&on_wall((f - 0.02).max(0.0), (f + 0.02).min(1.0), st, h), &fill(white, 1.0));
        }
    }
    let glow_ = 0xffd98c;
    let sky_ = tone(mix(0x6f9cc8, 0xffffff, 0.1));
    for fl in 1..floors.max(1) {
        for q in 0..cols {
            let f = (q as f32 + 0.5) / cols as f32;
            let half = (0.5 / cols as f32) * 0.52;
            let (y0, y1) = (fl as f32 * st + st * 0.24, fl as f32 * st + st * 0.80);
            let wid = id * 41 + fl * 7 + q;
            let shines = t.dim && !t.s.has("sleeping") && rnd(751, wid) > 0.42;
            let g = if shines { (t.haze)(glow_, mid * 0.6) } else if t.dim { tone(0x3c4c78) } else { sky_ };
            if near {
                c.draw_path(&on_wall(f - half * 1.22, f + half * 1.22, y0 - 60.0, y1 + 40.0), &fill(white, 1.0));
            }
            let pane = on_wall(f - half, f + half, y0, y1);
            c.draw_path(&pane, &fill(g, 1.0));
            if !near {
                continue;
            }
            if !shines {
                // the sky in the glass
                c.draw_path(&poly(&[(t.pr)(x, y1, lerp(d0, d1, f - half)), (t.pr)(x, y1, lerp(d0, d1, f + half * 0.4)), (t.pr)(x, y0 + (y1 - y0) * 0.35, lerp(d0, d1, f - half))]), &fill(mix(g, 0xffffff, if lit { 0.5 } else { 0.25 }), 0.8));
            }
            let w = 2.6 / z(mid);
            c.draw_line((t.pr)(x, y0, lerp(d0, d1, f)), (t.pr)(x, y1, lerp(d0, d1, f)), &line(white, 1.0, w * 2.0));
            c.draw_line((t.pr)(x, lerp(y0, y1, 0.55), lerp(d0, d1, f - half)), (t.pr)(x, lerp(y0, y1, 0.55), lerp(d0, d1, f + half)), &line(white, 1.0, w * 2.0));
            c.draw_path(&pane, &line(edge, 0.9, w));
            // the sill throws a small shadow
            c.draw_path(&on_wall(f - half * 1.3, f + half * 1.3, y0 - 130.0, y0 - 60.0), &fill(times(wall, 0.72), 0.8));
            if let Some(k) = e.shutters {
                for o in [-1.0f32, 1.0] {
                    let (p, q) = (f + o * half * 1.15, f + o * half * 1.95);
                    let leaf = on_wall(p.min(q), p.max(q), y0 - 30.0, y1 + 20.0);
                    c.draw_path(&leaf, &fill(tone(k), 1.0));
                    c.draw_path(&leaf, &line(edge, 0.9, w));
                }
            } else if rnd(752, wid) > 0.78 && !e.arches {
                // flowers at the window
                for b in 0..5 {
                    let at_ = (t.pr)(x - m * 60.0, y0 - 10.0 + 40.0 * rnd(753, wid * 5 + b), lerp(d0, d1, f - half + half * 0.5 * b as f32));
                    c.draw_circle(at_, 46.0 / z(mid), &fill(tone(if b % 2 == 0 { 0x4e9a4c } else { 0xf07a8c }), 1.0));
                }
            }
        }
    }
    // the ground floor: a shop, a door, an arch
    if near {
        let shop = e.shops && rnd(761, id) > 0.35;
        let door = tone(e.door[(rnd(762, id) * 3.0) as usize % 3]);
        if shop {
            let paint_ = tone([0x3a6c64, 0x8a3440, 0x3c5480, 0xc48a3c][(rnd(763, id) * 4.0) as usize % 4]);
            c.draw_path(&on_wall(0.06, 0.94, 0.0, st * 0.92), &fill(paint_, 1.0));
            for (f0, f1) in [(0.10, 0.40), (0.60, 0.90)] {
                let p = on_wall(f0, f1, st * 0.16, st * 0.70);
                c.draw_path(&p, &fill(if t.dim { (t.haze)(glow_, mid * 0.6) } else { mix(sky_, 0x3a4668, 0.35) }, 1.0));
                c.draw_path(&poly(&[(t.pr)(x, st * 0.70, lerp(d0, d1, f0)), (t.pr)(x, st * 0.70, lerp(d0, d1, f0 + 0.14)), (t.pr)(x, st * 0.16, lerp(d0, d1, f0 + 0.04)), (t.pr)(x, st * 0.16, lerp(d0, d1, f0))]), &fill(0xffffff, 0.24));
                c.draw_path(&p, &line(edge, 1.0, 3.0 / z(mid)));
            }
            c.draw_path(&on_wall(0.44, 0.56, 0.0, st * 0.70), &fill(times(paint_, 0.6), 1.0));
            // the awning, in stripes
            let stripe = [0xd8514a, 0x3f8a7a, 0xe0a63c][(rnd(764, id) * 3.0) as usize % 3];
            for q in 0..10 {
                let (f0, f1) = (0.06 + q as f32 * 0.088, 0.06 + (q + 1) as f32 * 0.088);
                let (g0, g1) = (lerp(d0, d1, f0), lerp(d0, d1, f1));
                let p = poly(&[(t.pr)(x, st * 0.90, g0), (t.pr)(x - m * 430.0, st * 0.70, g0), (t.pr)(x - m * 430.0, st * 0.70, g1), (t.pr)(x, st * 0.90, g1)]);
                let k = tone(if q % 2 == 0 { stripe } else { 0xf8f0e0 });
                c.draw_path(&p, &fill(k, 1.0));
                c.draw_path(&poly(&[(t.pr)(x - m * 430.0, st * 0.70, g0), (t.pr)(x - m * 430.0, st * 0.62, g0), (t.pr)(x - m * 430.0, st * 0.62, g1), (t.pr)(x - m * 430.0, st * 0.70, g1)]), &fill(times(k, 0.80), 1.0));
            }
        } else {
            let (f0, f1) = (0.40, 0.60);
            if e.arches {
                let n = cols + 1;
                for q in 0..n {
                    let (g0, g1) = ((q as f32 + 0.18) / n as f32, (q as f32 + 0.82) / n as f32);
                    let mut pts = vec![(t.pr)(x, 0.0, lerp(d0, d1, g0))];
                    for i in 0..=8 {
                        let u = i as f32 / 8.0 * std::f32::consts::PI;
                        pts.push((t.pr)(x, st * (0.52 + 0.26 * u.sin()), lerp(d0, d1, lerp(g0, g1, 0.5 - 0.5 * u.cos()))));
                    }
                    pts.push((t.pr)(x, 0.0, lerp(d0, d1, g1)));
                    c.draw_path(&poly(&pts), &fill(tone(0x6a4440), 1.0));
                }
            } else {
                c.draw_path(&on_wall(f0 - 0.03, f1 + 0.03, 0.0, st * 0.78), &fill(white, 1.0));
                c.draw_path(&on_wall(f0, f1, 0.0, st * 0.72), &fill(door, 1.0));
                c.draw_path(&on_wall(f0, f1, 0.0, st * 0.72), &line(edge, 1.0, 3.0 / z(mid)));
                for (g0, g1) in [(0.10, 0.28), (0.72, 0.90)] {
                    c.draw_path(&on_wall(g0 - 0.02, g1 + 0.02, st * 0.20, st * 0.76), &fill(white, 1.0));
                    c.draw_path(&on_wall(g0, g1, st * 0.24, st * 0.72), &fill(if t.dim { (t.haze)(glow_, mid * 0.6) } else { sky_ }, 1.0));
                }
            }
        }
        if e.wires && rnd(765, id) > 0.4 {
            // a sign that sticks out over the street
            let (sd, k) = (lerp(d0, d1, 0.85), tone([0xe0584c, 0x3c8ac4, 0xf0b440, 0x54a878][(rnd(766, id) * 4.0) as usize % 4]));
            let p = quad(x, st * 1.25, sd, x - m * 300.0, st * 2.5, sd);
            c.draw_path(&p, &fill(k, 1.0));
            c.draw_path(&p, &line(edge, 1.0, 4.0 / z(sd)));
            for q in 0..3 {
                c.draw_path(&quad(x - m * 70.0, st * (1.42 + 0.34 * q as f32), sd, x - m * 230.0, st * (1.62 + 0.34 * q as f32), sd), &fill(0xfff8ec, 0.9));
            }
        }
    }
    // darker towards the ground, and the line where the wall ends
    c.draw_path(&on_wall(0.0, 1.0, 0.0, st * 0.10), &fill(times(wall, 0.62), 0.7));
    if !e.pitched {
        let top = quad(x - m * 70.0, h - 60.0, d0, x - m * 70.0, h + 90.0, d1);
        c.draw_path(&top, &fill(mix(wall, 0xffffff, 0.25), 1.0));
        c.draw_path(&top, &ink_(2.6));
    }
    c.draw_path(&front, &ink_(3.6));
}

/// Lamps on the pavement; in our time also poles, and wires from one to the next.
fn posts(c: &Canvas, s: &Set, a: &Air, e: &Era, pr: &dyn Fn(f32, f32, f32) -> P, wide: f32, dim: bool) {
    let iron = Tone::of(under(0x3c4258, a.light));
    let z = |d: f32| 1.0 + d / NEAR;
    let x = wide * 0.80;
    if e.wires {
        let ds = [900.0f32, 4300.0, 7900.0, 12000.0, 17000.0];
        for w in ds.windows(2).rev() {
            for (dx, y) in [(-330.0f32, 3560.0f32), (0.0, 3620.0), (330.0, 3560.0), (120.0, 3050.0)] {
                let (p, q) = (pr(x + dx, y, w[0]), pr(x + dx, y, w[1]));
                let sag = pr(x + dx, y - 330.0, (w[0] + w[1]) / 2.2);
                c.draw_path(&ribbon(&smooth(&[p, sag, q], 12), |k| lerp(4.0 / z(w[0]), 4.0 / z(w[1]), k)), &fill(iron.ink, 0.9));
            }
        }
        for d in ds.iter().rev() {
            let (p, q) = (pr(x, 0.0, *d), pr(x, 3800.0, *d));
            let w = 105.0 / z(*d);
            c.draw_path(&ribbon(&[p, q], |k| w * (1.0 - 0.3 * k)), &fill(under(0x8c8494, a.light), 1.0));
            c.draw_path(&ribbon(&[(p.0 - w * 0.25, p.1), (q.0 - w * 0.2, q.1)], |_| w * 0.4), &fill(under(0x5c5478, a.light), 1.0));
            for y in [3600.0f32, 3300.0] {
                c.draw_line(pr(x - 380.0, y, *d), pr(x + 380.0, y, *d), &line(iron.ink, 1.0, 60.0 / z(*d)));
            }
        }
        return;
    }
    if !e.chimneys || e.beams {
        // no lamps in the streets of Rome or of the Middle Ages
        return;
    }
    for (d, m) in [(9800.0f32, -1.0f32), (8200.0, 1.0), (6100.0, -1.0), (4700.0, 1.0), (2900.0, -1.0), (1500.0, 1.0)] {
        let (p, q) = (pr(m * x, 0.0, d), pr(m * x, 1420.0, d));
        let k = 1.0 / z(d);
        c.draw_path(&ribbon(&smooth(&[p, ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0), q], 8), |t| (46.0 + 70.0 * (1.0 - t).powi(6)) * k), &fill(iron.base, 1.0));
        c.draw_path(&ribbon(&[(p.0 - 10.0 * k, p.1), (q.0 - 10.0 * k, q.1)], |_| 18.0 * k), &fill(iron.dark, 1.0));
        at(c, q.0, q.1, 0.0, k, k, |c| {
            c.draw_path(&poly(&[(-60.0, 0.0), (60.0, 0.0), (92.0, -190.0), (-92.0, -190.0)]), &fill(if dim { 0xffe9a8 } else { under(0xe8f0f0, a.light) }, 1.0));
            c.draw_path(&poly(&[(-60.0, 0.0), (60.0, 0.0), (92.0, -190.0), (-92.0, -190.0)]), &line(iron.ink, 1.0, 14.0));
            c.draw_path(&poly(&[(-112.0, -186.0), (112.0, -186.0), (0.0, -290.0)]), &fill(iron.base, 1.0));
            c.draw_circle((0.0, -304.0), 22.0, &fill(iron.base, 1.0));
        });
        if dim {
            let l = (q.0, q.1 - 95.0 * k);
            c.draw_circle(l, 760.0 * k, &round(l, 760.0 * k, &[(0.0, 0xffe6a4, 0.85), (0.3, 0xffcf80, 0.32), (1.0, 0xffcf80, 0.0)]));
        }
    }
    let _ = s;
}
