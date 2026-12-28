//! What a place gets on top in the drawn look: the light from behind, and small things that make it full:
//! lamps on a string, posters, power lines, paper lanterns, petals in the wind.
use crate::build::{Build, glowing, turn, v};
use crate::places::{Kind, Room, kind};
use crate::stuff::*;
use glam::Vec3;
use std::f32::consts::TAU;
use studio_art::gfx::rnd;
use studio_domain::script::Args;
use studio_domain::style::Style;

/// The two colours behind people: warm places get a cold edge, and the other way round.
fn behind(k: Kind, args: &Args) -> (u32, u32, f32) {
    let has = |n: &str| args.contains_key(n);
    match k {
        _ if has("night") => (0x5fb4ff, 0xff5fae, 1.0),
        _ if has("dusk") => (0xff9550, 0xb06cff, 1.0),
        _ if has("dawn") => (0x9fc4ff, 0xffa060, 0.9),
        _ if has("rain") || has("fog") || has("snow") => (0xbfe0ff, 0xd0c8ff, 0.7),
        Kind::Home | Kind::Office | Kind::Hotel | Kind::Palace => (0x6fd0ff, 0xff8a5a, 0.85),
        Kind::Lab => (0x62f0e0, 0xb48cff, 0.9),
        Kind::Vault => (0x4fe0c8, 0xffa040, 1.0),
        Kind::Stage | Kind::Space => (0x58b8ff, 0xff4fa8, 1.2),
        Kind::Reef => (0x6ff0ff, 0xb090ff, 0.9),
        _ => (0xfff0c8, 0x9fd8ff, 0.8),
    }
}

/// Called after the place is built and before anybody stands in it.
pub fn dress(b: &mut Build, bg: &str, args: &Args, tall: bool, now: f32, style: &Style) {
    let (k, r) = (kind(bg, args), Room::new(tall));
    let dark = args.contains_key("night") || args.contains_key("dusk");
    let calm = args.contains_key("rain") || args.contains_key("snow") || args.contains_key("fog");
    match k {
        Kind::Home | Kind::Hotel => {
            lamps(b, r.half - 0.3, r.high - 0.9, r.back + 0.35, if tall { 9 } else { 15 });
            posters(b, &r, tall);
            motes(b, &r, now, 0xffe2a8);
        }
        Kind::Office | Kind::Palace | Kind::Stage => motes(b, &r, now, 0xffdf9a),
        Kind::Lab | Kind::Vault => motes(b, &r, now, 0x9dffd8),
        Kind::Street => {
            wires(b, tall, -4.6);
            if dark {
                lanterns(b, tall, now);
            }
        }
        Kind::Road | Kind::Country => {
            wires(b, tall, -7.5);
            if !calm {
                petals(b, now, tall, if k == Kind::Road { 0xffe9b0 } else { 0xfff4d8 });
            }
        }
        Kind::Park | Kind::Shore if !calm => petals(b, now, tall, 0xffb4cc),
        Kind::Reef | Kind::Space => motes(b, &r, now, 0xbfeaff),
        _ => {}
    }
    let (left, right, strong) = behind(k, args);
    let w = &mut b.scene.view;
    let of = |c: u32| glowing(c, 1.0);
    let ([a, c, d], [e, f, g]) = (of(left), of(right));
    w.rim = [a, c, d, strong * style.glow];
    w.wash = [e, f, g, 0.0];
    let [x, y, z] = glowing(studio_art::gfx::hex(&style.ink).unwrap_or(0x2a1a2c), 0.5);
    w.ink = [x, y, z, (style.outline * 1.6).clamp(0.0, 1.0)];
    // the light of the style, a wide opening for a soft background, its corners and its colours
    w.lens = [w.lens[0] * 1.15, w.lens[1] * style.light, 0.5 * style.vignette, 0.0];
    w.grade[3] *= style.saturation;
    // light one can see in the air
    w.high[3] *= 1.35;
}

/// The last step: the number of the first body on stage, and no fine patterns on anybody.
pub fn finish(b: &mut Build, first: u32) {
    b.scene.view.wash[3] = first as f32;
    for s in &mut b.scene.stuffs {
        *s = s.smooth();
    }
}

fn lamps(b: &mut Build, half: f32, y: f32, z: f32, n: usize) {
    let at = |x: f32| y - 0.42 * (1.0 - ((x / half).fract().abs() * 2.0 - 1.0).powi(2));
    b.body(|b| {
        for m in [-1.0f32, 1.0] {
            b.limb(v(0.0, y, z), v(m * half * 0.5, y - 0.84, z), v(m * half, y, z), 0.018, 0.018, drawn(0x3a2c34));
        }
    });
    for i in 0..n {
        let x = ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0) * half;
        let c = [0xffc46a, 0xff8fb0, 0x8fe0ff, 0xc9ff9a][i % 4];
        b.body(|b| drop(b.egg(v(x, at(x) - 0.12, z + 0.02), v(0.075, 0.1, 0.075), glow(c, 2.6))));
    }
}

fn posters(b: &mut Build, r: &Room, tall: bool) {
    let z = r.back + 0.05;
    let spots: &[(f32, f32, f32, f32)] = if tall { &[(0.4, 9.1, 0.62, 0.86), (1.9, 9.4, 0.5, 0.5), (3.6, 9.0, 0.7, 0.94)] } else { &[(-2.6, 6.6, 0.5, 0.7), (-1.3, 6.8, 0.42, 0.42), (3.1, 6.7, 0.62, 0.44)] };
    for (i, (x, y, w, h)) in spots.iter().enumerate() {
        let c = [0x2f6fa8, 0xd8485a, 0x3f9c8a][i % 3];
        b.body(|b| {
            b.block_turned(v(*x, *y, z), turn(0.0, 0.0, [2.0, -3.0, 1.5][i % 3]), v(*w, *h, 0.03), 0.01, paint(0xf6efe0));
            b.block(v(*x, *y + h * 0.12, z), v(w * 0.84, h * 0.68, 0.2), 0.0, paint(c)).paint(0.004);
            b.egg(v(x + w * 0.2, y + h * 0.2, z), v(w * 0.42, w * 0.42, 0.2), paint(0xffd46a)).paint(0.004);
            b.roof(v(x - w * 0.1, y - h * 0.5, z), glam::Quat::IDENTITY, v(w * 0.7, h * 0.7, 0.2), paint(deep(c, 0.45))).paint(0.004);
        });
    }
}

/// Dust in the light. It hangs in the air and hardly moves.
fn motes(b: &mut Build, r: &Room, now: f32, c: u32) {
    b.bare(|b| {
        for i in 0..22 {
            let q = |k: u32| rnd(733, i * 5 + k);
            let p = v((q(0) * 2.0 - 1.0) * r.half * 0.92, 0.6 + q(1) * (r.high - 2.0), r.back + 1.0 + q(2) * 9.0);
            let drift = v((now * 0.3 + q(3) * TAU).sin() * 0.3, (now * 0.21 + q(4) * TAU).sin() * 0.35, 0.0);
            b.next();
            b.ball(p + drift, 0.02 + 0.022 * q(3), glow(c, 1.6 + 1.2 * (now * 1.7 + q(4) * TAU).sin()));
        }
    });
}

fn wires(b: &mut Build, tall: bool, z: f32) {
    let (x0, x1, high) = if tall { (-4.4, 5.4, 10.4) } else { (-10.5, 9.0, 8.6) };
    let pole = drawn(0x5a5262);
    for x in [x0, x1] {
        b.body(|b| {
            b.drop(v(x, 0.0, z), v(x, high, z), 0.15, 0.11, pole);
            b.block(v(x, high - 0.7, z), v(0.95, 0.07, 0.07), 0.03, pole);
            b.block(v(x, high - 1.5, z), v(0.7, 0.07, 0.07), 0.03, pole);
            b.rod(v(x + 0.34, high - 2.4, z + 0.1), 0.26, 0.26, 0.42, 0.06, drawn(0x8a8494));
        });
    }
    b.body(|b| {
        for (dx, dy, sag) in [(-0.8, 0.7, 1.1), (0.8, 0.7, 1.35), (-0.55, 1.5, 1.6)] {
            let (a, c) = (v(x0 + dx, high - dy, z), v(x1 + dx, high - dy, z));
            b.limb(a, (a + c) * 0.5 - v(0.0, sag * 2.0, 0.0), c, 0.022, 0.022, drawn(0x3a3444));
            // and on, out of the picture
            b.limb(a, a - v(3.0, sag, 0.0), a - v(7.0, sag * 0.6, 0.0), 0.022, 0.022, drawn(0x3a3444));
            b.limb(c, c + v(3.0, -sag, 0.0), c + v(7.0, -sag * 0.6, 0.0), 0.022, 0.022, drawn(0x3a3444));
        }
    });
}

fn lanterns(b: &mut Build, tall: bool, now: f32) {
    let (half, y, n) = if tall { (4.6, 7.4, 6) } else { (10.0, 6.4, 11) };
    b.body(|b| drop(b.limb(v(-half - 1.0, y + 0.8, -2.2), v(0.0, y - 0.7, -2.2), v(half + 1.0, y + 0.8, -2.2), 0.02, 0.02, drawn(0x3a2c34))));
    for i in 0..n {
        let u = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
        let hang = v(u * half, y + 0.05 + 0.75 * (u * half / (half + 1.0)).powi(2) - 0.02, -2.2);
        b.turned(hang, turn(0.0, 0.0, (now * 1.2 + i as f32).sin() * 4.0), |b| {
            b.body(|b| {
                b.egg(v(0.0, -0.42, 0.0), v(0.27, 0.32, 0.27), glow([0xff6a4a, 0xffb84a][i % 2], 1.5).like(STRIPES, 0xd83a34, 9.0, 0.35, 0.0));
                b.rod(v(0.0, -0.1, 0.0), 0.12, 0.12, 0.035, 0.01, drawn(0x2a2030));
                b.rod(v(0.0, -0.74, 0.0), 0.12, 0.12, 0.035, 0.01, drawn(0x2a2030));
            });
        });
    }
}

fn petals(b: &mut Build, now: f32, tall: bool, c: u32) {
    let (wide, high) = if tall { (5.5, 12.0) } else { (11.0, 8.5) };
    b.bare(|b| {
        for i in 0..26 {
            let q = |k: u32| rnd(911, i * 7 + k);
            let t = now * (0.55 + 0.5 * q(0));
            let x = (q(1) * 2.0 * wide + t * 1.5) % (2.0 * wide) - wide;
            let y = high - (q(2) * high + t * 0.8) % high;
            let p = v(x, y + (t * 2.0 + q(3) * TAU).sin() * 0.25, -4.5 + q(4) * 10.0);
            b.next();
            b.egg_turned(p, turn(t * 130.0 + q(5) * 360.0, t * 90.0, q(6) * 360.0), Vec3::new(0.085, 0.05, 0.016), drawn(c));
        }
    });
}
