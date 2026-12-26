//! Many of one kind: small simple bodies, because the graphics chip counts every shape.
use crate::beasts;
use crate::build::{Build, turn, v};
use crate::stuff::*;
use studio_art::gfx::{hex, lerp, out_back, rnd};
use studio_art::person::SKINS;
use studio_art::stage::State;

const MOST: u32 = 26;

/// of=emu n=12 rows=3 w=900
pub fn draw(b: &mut Build, s: &State) {
    let of = s.s("of", "emu");
    let n = (s.f("n", 12.0) as u32).clamp(1, MOST);
    let rows = (s.f("rows", 3.0) as u32).clamp(1, n);
    let wide = s.f("w", if s.tall { 860.0 } else { 1500.0 }) / 100.0;
    let per = n.div_ceil(rows);
    for r in 0..rows {
        let front = (r as f32 + 1.0) / rows as f32;
        for i in 0..per {
            let id = r * 100 + i;
            let x = ((i as f32 + 0.5 + (rnd(s.seed, id) - 0.5) * 0.5) / per as f32 - 0.5) * wide;
            let k = s.f("each", 0.62) * lerp(0.92, 1.06, rnd(s.seed + 7, id));
            let come = if s.track.preset { 1.0 } else { out_back((s.t - rnd(s.seed + 1, id) * 0.45) / 0.25).max(0.0) };
            let t = s.t + rnd(s.seed + 2, id) * 5.0;
            let hop = if s.speed.abs() > 40.0 { (t * 11.0).sin().abs() * 0.25 } else { (t * 2.6).sin().max(0.0) * 0.05 };
            let away = s.speed.abs() < 40.0 && rnd(s.seed + 3, id) > 0.6 && !s.has("same");
            if come < 0.05 {
                continue;
            }
            let side = if away { -1.0 } else { 1.0 };
            b.at(v(x, hop, (front - 1.0) * 3.4 + (rnd(s.seed + 8, id) - 0.5) * 0.4), turn(0.0, 0.0, 0.0), v(k * side, k * come, k), |b| match beasts::name(of) {
                Some(a) => small_animal(b, a, s, t),
                None => small_person(b, s, id),
            });
        }
    }
}

fn small_person(b: &mut Build, s: &State, id: u32) {
    let pick = |k: u32, n: usize| (rnd(s.seed + k, id) * n as f32) as usize % n;
    let mixed = s.has("mixed");
    let top = if mixed { hex(["red", "teal", "gold", "blue", "brown", "purple", "green"][pick(4, 7)]) } else { None }.unwrap_or(s.color("top", 0x4a7c94));
    let skin = plastic(crate::toy::warm(SKINS[if mixed { pick(5, 5) } else { s.f("skin", 1.0) as usize % SKINS.len() }]));
    let hair = plastic([0x5a3a28, 0x2b2126, 0xb57b3a, 0x8a4a2a][pick(6, 4)]);
    let hat = s.s("hat", "");
    let look = (rnd(s.seed + 9, id) - 0.3) * 30.0;
    b.body(|b| {
        b.egg(v(0.0, 1.45, 0.0), v(0.9, 1.05, 0.8), cloth(top));
        b.rod(v(0.0, 0.4, 0.0), 0.5, 0.56, 0.4, 0.2, plastic(s.color("legs", 0x4b4453))).melt(0.1);
        for m in [-1.0f32, 1.0] {
            b.drop(v(m * 0.7, 2.0, 0.0), v(m * 1.08, 1.25, 0.22), 0.25, 0.23, cloth(top)).melt(0.1);
        }
    });
    b.turned(v(0.0, 3.35, 0.0), turn(0.0, look, 0.0), |b| {
        b.body(|b| {
            b.egg(v(0.0, 0.0, 0.0), v(1.08, 1.02, 0.98), skin);
            if hat.is_empty() && pick(3, 6) != 0 {
                b.egg(v(0.0, 0.5, -0.22), v(1.12, 0.78, 0.98), hair).melt(0.03);
            }
        });
        dots(b, 0.4, 0.02, 0.9, 0.14);
        if !hat.is_empty() && hat != "none" {
            crate::hats::hat(b, hat, s.color("hatc", 0), s.now);
        }
    });
}

/// Two bead eyes.
fn dots(b: &mut Build, x: f32, y: f32, z: f32, r: f32) {
    for m in [-1.0f32, 1.0] {
        b.body(|b| drop(b.egg(v(m * x, y, z), v(r, r * 1.2, r * 0.7), bead(0x1c1318))));
    }
}

fn small_animal(b: &mut Build, kind: &str, s: &State, t: f32) {
    let Some(a) = beasts::simple(kind) else { return beasts::draw(b, kind, s) };
    let coat = s.color("top", a.coat);
    let main = plastic(coat).rough(0.55);
    let run = s.speed.abs() > 40.0;
    let swing = if run { (t * 14.0).sin() * 0.35 } else { 0.0 };
    b.turned(v(0.0, 0.0, 0.0), turn(0.0, 48.0, 0.0), |b| {
        let up = a.leg + a.body.1 * 0.8;
        let head = v(0.0, up + a.body.1 * 0.5 + a.neck, a.body.0 * 0.8 + a.head * 0.4);
        b.body(|b| {
            b.egg(v(0.0, up, 0.0), v(a.body.1, a.body.1 * 0.95, a.body.0), main);
            b.drop(v(0.0, up + a.body.1 * 0.2, a.body.0 * 0.5), head, a.body.1 * 0.45, a.head * 0.62, main).melt(0.2);
            b.ball(head, a.head, main).melt(0.08);
            b.drop(v(0.0, up + a.body.1 * 0.3, -a.body.0 * 0.8), v(0.0, up + a.body.1 * 0.7, -a.body.0 * 1.35), 0.2, 0.1, main).melt(0.1);
        });
        b.body(|b| {
            for (m, z) in if a.bird { vec![(-1.0f32, 0.0f32), (1.0, 0.0)] } else { vec![(-1.0, 0.6), (1.0, 0.6), (-1.0, -0.6), (1.0, -0.6)] } {
                let x = m * a.body.1 * 0.45;
                b.drop(v(x, up - a.body.1 * 0.4, z * a.body.0), v(x, 0.12, z * a.body.0 + swing * m), a.thin, a.thin * 0.85, if a.bird { plastic(a.nose) } else { main });
            }
        });
        b.turned(head, turn(0.0, -20.0, 0.0), |b| {
            b.body(|b| drop(b.drop(v(0.0, -a.head * 0.15, a.head * 0.7), v(0.0, -a.head * 0.2, a.head * 0.9 + a.long), a.head * 0.4, a.head * if a.bird { 0.12 } else { 0.34 }, plastic(a.nose))));
            dots(b, a.head * 0.52, a.head * 0.2, a.head * 0.8, a.head * 0.18);
            if !a.bird {
                b.body(|b| {
                    for m in [-1.0f32, 1.0] {
                        b.drop(v(m * a.head * 0.55, a.head * 0.7, 0.0), v(m * a.head * 0.8, a.head * 1.25, 0.0), a.head * 0.28, a.head * 0.12, main);
                    }
                });
            }
        });
    });
}
