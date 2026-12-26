//! Moving diagrams for the engineering series. Centred on the origin.
use crate::gfx::*;
use crate::stage::State;
use skia_safe::{BlendMode, Paint, Rect, SamplingOptions};
use std::f32::consts::{PI, TAU};

pub const NAMES: &[&str] = &["battery", "seats", "chargecurve", "phonebat", "rgbmix", "subpixel", "lcd", "cones", "tvzoom"];

pub fn extent(kind: &str) -> Rect {
    let (w, h) = match kind {
        "battery" => (500.0, 240.0),
        "seats" => (440.0, 290.0),
        "chargecurve" => (400.0, 270.0),
        "phonebat" => (150.0, 260.0),
        "rgbmix" => (330.0, 310.0),
        "subpixel" => (440.0, 250.0),
        "lcd" => (460.0, 250.0),
        "cones" => (380.0, 230.0),
        _ => (430.0, 290.0),
    };
    Rect::from_ltrb(-w, -h, w, h)
}

fn ion(g: &Pen, x: f32, y: f32, r: f32, mood: f32) {
    g.at(x, y, 0.0, r / 20.0, r / 20.0, |g| {
        g.shape(&oval(0.0, 0.0, 20.0, 20.0), YELLOW);
        for m in [-6.5, 6.5] {
            g.fill(&oval(m, -3.0, 2.8, 3.6), INK);
        }
        let b = 7.0 + mood * 3.5;
        g.line(&curve(&[(-6.0, 7.0), (0.0, b + mood * 3.0), (6.0, 7.0)], false), INK, 3.0);
    });
}

fn rgb(r: f32, g: f32, b: f32) -> u32 {
    let c = |v: f32| v.clamp(0.0, 255.0) as u32;
    (c(r) << 16) | (c(g) << 8) | c(b)
}

pub fn draw(g: &Pen, kind: &str, s: &State) -> bool {
    let t = s.t;
    match kind {
        "battery" => battery(g, s),
        "seats" => {
            let v = s.glide("v", 0.0, 1.0);
            let (rows, cols) = (5u32, 9u32);
            let n = rows * cols;
            // every seat has a number: people arrive in that order
            let mut order: Vec<u32> = (0..n).collect();
            order.sort_by(|a, b| rnd(5, *a).total_cmp(&rnd(5, *b)));
            let mut rank = vec![0u32; n as usize];
            for (i, o) in order.iter().enumerate() {
                rank[*o as usize] = i as u32;
            }
            g.shape(&cut_rect(-430.0, -280.0, 860.0, 560.0, 3, 6.0), 0x3a2f45);
            g.shape(&poly(&[(-230.0, -262.0), (230.0, -262.0), (210.0, -196.0), (-210.0, -196.0)]), 0xf4f0e2);
            for r in 0..rows {
                let y = -96.0 + r as f32 * 82.0;
                let k = 0.80 + r as f32 * 0.05;
                for c in 0..cols {
                    let id = r * cols + c;
                    let x = (c as f32 - (cols as f32 - 1.0) / 2.0) * 98.0 * k;
                    let fill = v / 100.0 * n as f32 - rank[id as usize] as f32;
                    if fill > 0.0 {
                        let up = out_back(fill.min(1.0)) * 40.0;
                        let skin = [0xf6cfae, 0xe0a878, 0xb87848, 0x8a5533][(rnd(8, id) * 4.0) as usize % 4];
                        let hair = [0x3a2a20, 0x8a5230, 0xd9a441, 0x2b2126][(rnd(9, id) * 4.0) as usize % 4];
                        g.shape(&oval(x, y - up + 12.0, 24.0, 27.0), skin);
                        g.fill(&svg("M-23 0 C-26 -34 26 -34 23 0 C16 -14 -16 -14 -23 0 Z").with_offset((x, y - up + 8.0)), hair);
                    }
                    g.shape(&rrect(x - 37.0 * k, y, 74.0 * k, 68.0, 16.0), if (id % 2) == 0 { 0xb8393b } else { 0xa93135 });
                }
            }
        }
        "chargecurve" => {
            let k = s.glide("v", 100.0, 1.6) / 100.0 * if s.track.changes.is_empty() { smooth(t / 2.2) } else { 1.0 };
            g.shape(&cut_rect(-390.0, -260.0, 780.0, 520.0, 4, 6.0), CREAM);
            let f = |x: f32| if x < 0.42 { 0.84 } else { 0.84 * (-(x - 0.42) * 4.6).exp() };
            let at = |x: f32| (-300.0 + x * 620.0, 170.0 - f(x) * 340.0);
            let n = 60;
            let pts: Vec<_> = (0..=n).map(|i| at(i as f32 / n as f32 * k)).collect();
            let mut area = pts.clone();
            area.push((at(k).0, 170.0));
            area.push((-300.0, 170.0));
            g.filla(&poly(&area), TEAL, 0.35);
            if k > 0.42 {
                for i in 0..12 {
                    g.seg((at(0.42).0, -150.0 + i as f32 * 27.0), (at(0.42).0, -138.0 + i as f32 * 27.0), RED, 6.0);
                }
                g.text("80%", at(0.42).0, -172.0, Face::Title, 52.0, RED, Align::Center);
            }
            let mut b = skia_safe::PathBuilder::new();
            b.move_to(pts[0]);
            for p in &pts[1..] {
                b.line_to(*p);
            }
            g.line(&b.detach(), 0x1f7f78, 15.0);
            g.shape(&oval(at(k).0, at(k).1, 17.0, 17.0), YELLOW);
            g.line(&poly(&[(-300.0, -200.0), (-300.0, 170.0)]), INK, 8.0);
            g.seg((-300.0, 170.0), (330.0, 170.0), INK, 8.0);
            g.text("time", 300.0, 222.0, Face::Hand, 48.0, INK, Align::Center);
            g.at(-338.0, 0.0, -90.0, 1.0, 1.0, |g| g.text("charging speed", 0.0, 12.0, Face::Hand, 48.0, INK, Align::Center));
        }
        "phonebat" => {
            let v = s.glide("v", 50.0, s.f("dur", 0.9)).clamp(0.0, 100.0);
            g.shape(&rrect(-140.0, -250.0, 280.0, 500.0, 40.0), 0x3a3d4a);
            g.shape(&rrect(-122.0, -228.0, 244.0, 456.0, 24.0), if s.has("hot") { 0x7a2f35 } else { 0x20344a });
            g.fill(&rrect(-36.0, -216.0, 72.0, 16.0, 8.0), INK);
            g.linea(&rrect(-70.0, -130.0, 140.0, 216.0, 18.0), 0xffffff, 9.0, 1.0);
            g.fill(&rrect(-26.0, -150.0, 52.0, 16.0, 6.0), 0xffffff);
            let c = if v < 21.0 { RED } else if v < 80.5 { 0x7ccf6a } else { YELLOW };
            g.inside(&rrect(-58.0, -118.0, 116.0, 192.0, 10.0), |g| g.fill(&rect(-60.0, 74.0 - 192.0 * v / 100.0, 120.0, 200.0), c));
            if s.has("charge") {
                let p = 1.0 + (s.now * 5.0).sin() * 0.06;
                g.at(0.0, -22.0, 0.0, p, p, |g| g.shape(&svg("M14 -62 L-34 12 H-4 L-14 62 L34 -14 H4 Z"), CREAM));
            }
            g.text(&format!("{}%", v.round()), 0.0, 176.0, Face::Title, 76.0, 0xffffff, Align::Center);
        }
        "rgbmix" => {
            g.shape(&cut_rect(-320.0, -300.0, 640.0, 600.0, 9, 6.0), 0x17151d);
            let v = [s.glide("r", 255.0, 0.6), s.glide("g", 255.0, 0.6), s.glide("b", 255.0, 0.6)];
            let gap = s.glide("gap", 1.0, 0.7);
            let col = [rgb(v[0], 0.0, 0.0), rgb(0.0, v[1], 0.0), rgb(0.0, 0.0, v[2])];
            for (i, c) in col.iter().enumerate() {
                let a = -PI / 2.0 + i as f32 / 3.0 * TAU;
                let mut p = Paint::default();
                p.set_anti_alias(true);
                p.set_color(cola(*c, 1.0));
                p.set_blend_mode(BlendMode::Screen);
                g.c.draw_circle((a.cos() * 98.0 * gap, a.sin() * 98.0 * gap + 22.0), 160.0, &p);
            }
        }
        "subpixel" => {
            let v = [s.glide("r", 0.0, 0.5), s.glide("g", 0.0, 0.5), s.glide("b", 0.0, 0.5)];
            g.shape(&rrect(-430.0, -240.0, 470.0, 480.0, 26.0), 0x17151d);
            for (i, x) in [-405.0, -262.0, -119.0].into_iter().enumerate() {
                let on = v[i] / 255.0;
                let full = [0xff2a2a, 0x25e03c, 0x2f5bff][i];
                g.fill(&rrect(x, -216.0, 130.0, 360.0, 18.0), mix(0x2a2733, full, on));
                g.filla(&rrect(x + 16.0, -200.0, 22.0, 328.0, 11.0), 0xffffff, 0.22 * on);
                g.text(&format!("{}", v[i].round()), x + 65.0, 204.0, Face::Tech, 56.0, full, Align::Center);
            }
            for y in [-22.0, 22.0] {
                g.seg((78.0, y), (150.0, y), INK, 14.0);
            }
            g.shape(&oval(300.0, 0.0, 128.0, 128.0), rgb(v[0], v[1], v[2]));
        }
        "lcd" => lcd(g, s),
        "cones" => {
            let v = [s.glide("r", 0.0, 0.4), s.glide("g", 0.0, 0.4), s.glide("b", 0.0, 0.4)];
            for i in 0..3 {
                let on = (v[i] / 255.0).clamp(0.0, 1.0);
                let x = (i as f32 - 1.0) * 250.0;
                let hop = (s.now * 9.0 + i as f32).sin().abs() * 26.0 * on;
                let full = [0xef4a45, 0x4fb84e, 0x4a7de0][i];
                g.at(x, 200.0 - hop, 0.0, 1.0, 1.0, |g| {
                    g.shape(&svg("M-82 0 C-96 -120 -48 -330 0 -372 C48 -330 96 -120 82 0 C40 22 -40 22 -82 0 Z"), mix(0xb9b2bd, full, 0.25 + 0.75 * on));
                    for m in [-28.0, 28.0] {
                        g.shape(&oval(m, -150.0, 21.0, if on > 0.3 { 25.0 } else { 7.0 }), 0xffffff);
                        if on > 0.3 {
                            g.fill(&oval(m, -146.0, 8.0, 11.0), INK);
                        }
                    }
                    if on > 0.3 {
                        g.shape(&svg("M-26 -96 Q0 -50 26 -96 Z"), 0x7a2430);
                    } else {
                        g.seg((-16.0, -86.0), (16.0, -86.0), INK, 6.0);
                    }
                });
            }
        }
        "tvzoom" => tvzoom(g, s),
        _ => return false,
    }
    true
}

/// Lithium ions leave the left side and look for a free place on the right.
fn battery(g: &Pen, s: &State) {
    let v = s.glide("v", 20.0, 1.4).clamp(0.0, 100.0);
    let rate = s.glide("rate", 1.0, 0.6);
    let t = s.now;
    g.shape(&rrect(456.0, -80.0, 36.0, 160.0, 12.0), 0x8d9aa8);
    g.shape(&rrect(-470.0, -220.0, 930.0, 440.0, 40.0), 0x4b5566);
    g.shape(&rrect(-444.0, -194.0, 878.0, 388.0, 24.0), 0xe4f1ee);
    let (rows, cols) = (5usize, 5usize);
    let full = rows * cols;
    let filled = (v / 100.0 * full as f32).round() as usize;
    for r in 0..6 {
        g.shape(&rrect(-426.0, -178.0 + r as f32 * 61.0, 196.0, 44.0, 10.0), 0x9a8fb5);
    }
    let slot = |i: usize| {
        // the back fills first
        let (c, r) = (cols - 1 - i / rows, (i * 3 + i / rows) % rows);
        (120.0 + c as f32 * 66.0, -142.0 + r as f32 * 72.0)
    };
    for r in 0..=rows {
        g.shape(&rrect(80.0, -182.0 + r as f32 * 71.5, 336.0, 12.0, 6.0), 0x5b5560);
    }
    for i in 0..9 {
        g.seg((-60.0, -172.0 + i as f32 * 42.0), (-60.0, -152.0 + i as f32 * 42.0), 0x8fb5b0, 9.0);
    }
    // ions still at home
    for i in filled..full {
        let (c, r) = (i % 4, (i / 4) % 6);
        ion(g, -400.0 + c as f32 * 48.0, -156.0 + r as f32 * 61.0, 17.0, 1.0);
    }
    for i in 0..filled {
        let (x, y) = slot(i);
        ion(g, x, y + (t * 3.0 + i as f32).sin() * 2.0, 22.0, 0.6);
    }
    // ions on the way
    let crowd = v > 74.0;
    let n = if rate < 0.05 { 0 } else { (6.0 * rate).ceil() as usize };
    for i in 0..n {
        let k = (t * (0.25 + 0.5 * rate) + i as f32 / n as f32) % 1.0;
        let y0 = -150.0 + ((i * 7) % 6) as f32 * 60.0;
        let end = if crowd { (28.0 + (i % 2) as f32 * 14.0, y0 * 0.9 + (t * 5.0 + i as f32 * 2.0).sin() * 22.0) } else { slot((filled + i).min(full - 1)) };
        let q = smooth(k);
        ion(g, lerp(-230.0, end.0, q), lerp(y0, end.1, q) - (q * PI).sin() * 16.0, 20.0, if crowd { -1.0 } else { 1.0 });
    }
    if s.has("plating") {
        // metal grows on the surface like frost
        let k = out_cubic((s.now - s.since("plating")) / 1.6);
        for i in 0..9u32 {
            let y = -168.0 + i as f32 * 42.0;
            let l = (60.0 + rnd(4, i) * 100.0) * k;
            g.shape(&poly(&[(82.0, y - 17.0), (82.0 - l * 0.6, y - 9.0), (82.0 - l, y + 3.0), (82.0 - l * 0.45, y + 8.0), (82.0, y + 18.0)]), 0xc3ccd6);
        }
    }
}

/// Side view of a screen: lamp, shutters, coloured glass.
fn lcd(g: &Pen, s: &State) {
    let v = [s.glide("r", 255.0, 0.7), s.glide("g", 255.0, 0.7), s.glide("b", 255.0, 0.7)];
    g.shape(&cut_rect(-450.0, -240.0, 900.0, 480.0, 6, 6.0), 0x23202b);
    g.shape(&rrect(-430.0, -216.0, 54.0, 432.0, 14.0), 0xfff6d8);
    for i in 0..3 {
        let y = -146.0 + i as f32 * 146.0;
        let on = (v[i] / 255.0).clamp(0.0, 1.0);
        let c = [0xff3030, 0x2fe04a, 0x3a66ff][i];
        g.filla(&rect(-376.0, y - 50.0, 196.0, 100.0), 0xfff6d8, 0.75);
        g.filla(&rect(-120.0, y - 50.0, 190.0, 100.0), 0xfff6d8, 0.75 * on);
        g.filla(&rect(96.0, y - 50.0, 220.0, 100.0), c, 0.9 * on);
        // liquid crystal: slats that turn
        for j in 0..4 {
            let yy = y - 40.0 + j as f32 * 27.0;
            g.at(-150.0, yy, 90.0 - 88.0 * on, 1.0, 1.0, |g| g.shape(&rrect(-25.0, -6.0, 50.0, 12.0, 6.0), 0xb9c7d6));
        }
        g.shape(&rrect(66.0, y - 60.0, 32.0, 120.0, 8.0), c);
        g.shape(&rrect(316.0, y - 60.0, 110.0, 120.0, 16.0), mix(0x2a2733, c, on));
    }
}

/// A screen that shows a banana, and what it is made of when you get close.
fn tvzoom(g: &Pen, s: &State) {
    let z = s.glide("zoom", 0.0, s.f("dur", 1.8)).clamp(0.0, 1.0);
    g.shape(&svg("M-120 262 L-150 288 H-70 L-60 262 Z M120 262 L150 288 H70 L60 262 Z"), 0x4b4d56);
    g.shape(&rrect(-425.0, -285.0, 850.0, 550.0, 22.0), 0x2f3240);
    let (w, h) = (400i32, 250i32);
    // the picture gets 260 times bigger; pixels stay sharp
    let zoom = 260f32.powf(z);
    let (fx, fy) = (0.02, 0.035);
    let mut px = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 / w as f32 - 0.5) / zoom + fx, ((y as f32 / h as f32 - 0.5) * h as f32 / w as f32) / zoom + fy);
            // 1920 pixels across the whole screen
            let (cx, cy) = (u * 1920.0, v * 1920.0);
            let size = w as f32 / 1920.0 * zoom;
            let c = banana(cx.floor() / 1920.0, cy.floor() / 1920.0);
            let out = if size < 5.0 {
                c
            } else {
                let k = clamp01((size - 5.0) / 7.0);
                let (qx, qy) = (cx.rem_euclid(1.0), cy.rem_euclid(1.0));
                let sub = (qx * 3.0) as usize;
                let dark = !(0.05..0.95).contains(&qy) || (qx * 3.0).fract() < 0.10 || (qx * 3.0).fract() > 0.90;
                let mut o = [18.0f32; 3];
                if !dark {
                    o[sub.min(2)] = c[sub.min(2)].max(18.0);
                }
                [lerp(c[0], o[0], k), lerp(c[1], o[1], k), lerp(c[2], o[2], k)]
            };
            let i = ((y * w + x) * 4) as usize;
            for j in 0..3 {
                px[i + j] = out[j] as u8;
            }
        }
    }
    let info = skia_safe::ImageInfo::new((w, h), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Opaque, None);
    if let Some(img) = skia_safe::images::raster_from_data(&info, skia_safe::Data::new_copy(&px), (w * 4) as usize) {
        g.c.draw_image_rect_with_sampling_options(&img, None, Rect::from_ltrb(-400.0, -260.0, 400.0, 240.0), SamplingOptions::from(skia_safe::FilterMode::Linear), &Paint::default());
    }
    g.line(&rect(-400.0, -260.0, 800.0, 500.0), INK, 6.0);
}

fn banana(u: f32, v: f32) -> [f32; 3] {
    // the space between two circles
    let (a, b) = ((u).hypot(v + 0.10), (u).hypot(v + 0.21));
    let (inside, tip) = (a < 0.215 && b > 0.235, u.abs() > 0.185);
    if inside {
        if tip { [92.0, 62.0, 30.0] } else if a > 0.188 { [226.0, 176.0, 20.0] } else { [255.0, 214.0, 10.0] }
    } else if v > 0.13 {
        [196.0, 122.0, 70.0]
    } else {
        [92.0, 176.0, 178.0]
    }
}
