//! Things that stand outside: houses, trees, hills, lanterns, rocks.
use crate::build::{Build, glowing, turn, v};
use crate::parts::{BRASS, NONE};
use crate::stuff::*;
use glam::{Quat, Vec3};
use std::f32::consts::TAU;
use studio_art::gfx::rnd;

/// Ground that covers everything; small waves of it come at the back.
pub fn ground(b: &mut Build, s: Stuff) {
    crate::parts::floor(b, s);
}
/// Soft hills one behind the other, each a little paler than the one before.
pub fn hills(b: &mut Build, back: f32, colors: [u32; 3], high: f32) {
    for (i, c) in colors.into_iter().enumerate() {
        let k = i as f32;
        let s = cloth(c).like(EARTH, deep(c, 0.18), 1.0, 0.5, 0.6).rough(0.95);
        b.body(|b| {
            b.hill(v(0.0, high * (0.55 + k * 0.5), back - k * 1.3), 0.26 - k * 0.04, high * (0.5 + k * 0.16), 0.6, 1.3 + k * 2.1, s);
        });
    }
}

pub fn tree(b: &mut Build, at: Vec3, size: f32, leaf: u32, seed: u32) {
    let r = |i| rnd(seed, i);
    b.at(at, turn(0.0, r(0) * 360.0, 0.0), Vec3::splat(size), |b| {
        let bark = wood(0x6b4630, 0x3f2618);
        b.body(|b| {
            b.limb(v(0.0, -0.1, 0.0), v(0.15 - r(1) * 0.3, 1.2, 0.0), v(0.0, 2.5, 0.0), 0.34, 0.2, bark);
            b.limb(v(0.0, 1.5, 0.0), v(0.5, 1.9, 0.1), v(0.95, 2.6, 0.1), 0.14, 0.08, bark).melt(0.12);
        });
        for (i, (p, big)) in [(v(0.0, 3.5, 0.0), 1.3), (v(0.95, 3.0, 0.2), 0.88), (v(-0.95, 2.95, 0.1), 0.95), (v(0.2, 4.4, -0.1), 0.85)].into_iter().enumerate() {
            let c = if i % 2 == 0 { leaf } else { deep(leaf, 0.12) };
            b.body(|b| {
                b.ball(p, big, cloth(c).like(FUR, pale(c, 0.14), 0.9, 0.6, 2.0).fuzzy(1.2));
                b.ball(p + v(0.5 * big, 0.35 * big, 0.45 * big), big * 0.55, cloth(c).like(FUR, pale(c, 0.14), 0.9, 0.6, 2.0).fuzzy(1.2)).melt(0.25);
            });
        }
    });
}
pub fn pine(b: &mut Build, at: Vec3, size: f32, c: u32) {
    b.at(at, NONE, Vec3::splat(size), |b| {
        b.body(|b| {
            b.rod(v(0.0, 0.4, 0.0), 0.2, 0.18, 0.5, 0.05, wood(0x6b4630, 0x3f2618));
        });
        b.body(|b| {
            let s = cloth(c).like(FUR, pale(c, 0.16), 0.9, 0.6, 2.0);
            for (y, r) in [(1.25, 1.15), (2.15, 0.9), (2.95, 0.64)] {
                b.rod(v(0.0, y, 0.0), r, 0.12, 0.62, 0.1, s).melt(0.06);
            }
        });
    });
}
pub fn bush(b: &mut Build, at: Vec3, size: f32, c: u32) {
    let s = cloth(c).like(FUR, pale(c, 0.14), 0.9, 0.6, 2.0).fuzzy(1.2);
    b.at(at, NONE, Vec3::splat(size), |b| {
        b.body(|b| {
            for (x, y, r) in [(0.0, 0.5, 0.75), (0.75, 0.35, 0.55), (-0.7, 0.3, 0.58), (0.3, 0.7, 0.5)] {
                b.ball(v(x, y, x * 0.2), r, s).melt(0.1);
            }
        });
    });
}
pub fn cactus(b: &mut Build, at: Vec3, size: f32) {
    let s = plastic(0x5d8a4f).like(RIBS, 0x3f6a3c, 0.5, 0.7, 1.4);
    b.at(at, NONE, Vec3::splat(size), |b| {
        b.body(|b| {
            b.drop(v(0.0, 0.0, 0.0), v(0.0, 3.3, 0.0), 0.42, 0.4, s);
            b.limb(v(0.0, 1.2, 0.0), v(1.15, 1.0, 0.1), v(1.1, 2.4, 0.1), 0.24, 0.26, s).melt(0.12);
            b.limb(v(0.0, 1.7, 0.0), v(-1.1, 1.6, -0.1), v(-1.02, 2.9, -0.1), 0.22, 0.23, s).melt(0.12);
        });
        b.body(|b| {
            b.ball(v(0.0, 3.72, 0.05), 0.16, plastic(0xe5637c));
        });
    });
}
pub fn rock(b: &mut Build, at: Vec3, size: f32, c: u32, seed: u32) {
    let s = paint(c).like(STONE, deep(c, 0.35), 0.8, 0.7, 1.4).rough(0.85);
    b.at(at, turn(0.0, rnd(seed, 1) * 360.0, 0.0), Vec3::splat(size), |b| {
        b.body(|b| {
            b.egg(v(0.0, 0.3, 0.0), v(1.0, 0.72, 0.8), s);
            b.egg(v(0.6, 0.2, 0.2), v(0.6, 0.45, 0.55), s).melt(0.12);
            b.block_turned(v(-0.3, 1.1, 0.0), turn(12.0, 0.0, 24.0), v(1.4, 0.4, 1.4), 0.1, s).melt(0.1).cut();
        });
    });
}
pub fn fence(b: &mut Build, x0: f32, x1: f32, z: f32, s: Stuff) {
    let n = ((x1 - x0) / 1.5) as u32 + 1;
    b.body(|b| {
        b.block(v((x0 + x1) / 2.0, 0.65, z), v(0.11, 0.75, 0.09), 0.05, s).many(n, 1.5);
        for y in [0.5, 1.05] {
            b.block(v((x0 + x1) / 2.0, y, z + 0.1), v((x1 - x0) / 2.0, 0.09, 0.05), 0.03, s);
        }
    });
}
/// A street lamp; its light is part of it when it is dark.
pub fn lantern(b: &mut Build, at: Vec3, high: f32, light: Option<[f32; 3]>) {
    b.moved(at, |b| {
        let iron = metal(0x2b2d33).rough(0.45);
        b.body(|b| {
            b.rod(v(0.0, 0.2, 0.0), 0.3, 0.2, 0.22, 0.05, iron);
            b.drop(v(0.0, 0.2, 0.0), v(0.0, high, 0.0), 0.1, 0.07, iron).melt(0.08);
            b.ball(v(0.0, high * 0.28, 0.0), 0.16, iron).melt(0.06);
            b.rod(v(0.0, high + 0.05, 0.0), 0.12, 0.34, 0.07, 0.03, iron).melt(0.05);
            b.rod(v(0.0, high + 0.98, 0.0), 0.44, 0.08, 0.16, 0.04, iron);
            b.ball(v(0.0, high + 1.2, 0.0), 0.08, iron);
        });
        b.body(|b| {
            b.rod(v(0.0, high + 0.46, 0.0), 0.26, 0.38, 0.36, 0.06, if light.is_some() { glow(0xffd591, 6.0) } else { bead(0xf6ecd2).rough(0.2) });
        });
        if let Some(c) = light {
            b.lamp(v(0.0, high + 0.46, 0.0), 0.45, c, 0.6);
        }
    });
}

/// How the houses of a town look.
#[derive(Clone, Copy, Debug)]
pub struct Town {
    pub walls: [u32; 4],
    pub roof: u32,
    pub trim: u32,
    /// Flat roofs instead of gables; beams on the walls; columns at the door.
    pub flat: bool,
    pub beams: bool,
    pub columns: bool,
}

/// One house with its front to the camera: half its width, height of the wall, half its depth.
pub fn house(b: &mut Build, at: Vec3, half: Vec3, t: &Town, seed: u32, awake: bool) {
    let r = |i| rnd(seed, i);
    let c = t.walls[(r(1) * 3.99) as usize];
    let wall = paint(c).like(if t.flat { BRICK } else { PLASTER }, deep(c, 0.28), if t.flat { 1.5 } else { 1.0 }, 0.45, 0.8).rough(0.82);
    let trim = paint(t.trim);
    let (w, h, d) = (half.x, half.y, half.z);
    let glass = if awake { glow(0xffc46a, 1.7) } else { bead(0x4a6076).rough(0.14) };
    b.moved(at, |b| {
        b.body(|b| {
            b.block(v(0.0, h / 2.0, -d), v(w, h / 2.0, d), 0.05, wall);
            if !t.flat {
                b.roof(v(0.0, h - 0.02, -d), NONE, v(w, w * 0.72, d - 0.05), wall);
            }
        });
        if t.flat {
            b.body(|b| {
                b.block(v(0.0, h + 0.1, -d), v(w + 0.16, 0.16, d + 0.14), 0.05, trim);
            });
        } else {
            let tiles = paint(t.roof).like(SHINGLES, deep(t.roof, 0.35), 2.2, 0.8, 1.4).rough(0.7);
            let a = 0.72f32.atan();
            let long = w * 1.27 + 0.25;
            for m in [-1.0f32, 1.0] {
                b.body(|b| {
                    let mid = v(m * (w * 0.5 + 0.08), h + w * 0.36 + 0.02, -d);
                    b.block_turned(mid, Quat::from_rotation_z(-m * a), v(long * 0.5, 0.11, d + 0.3), 0.05, tiles);
                });
            }
            if r(5) > 0.4 {
                b.body(|b| {
                    b.block(v(w * 0.45, h + w * 0.7, -d), v(0.24, 0.6, 0.24), 0.04, paint(0xa35a44).like(BRICK, 0x7a3f30, 3.0, 0.7, 1.0));
                });
            }
        }
        let n = ((w * 2.0) / 1.35).floor().max(1.0);
        let rows = ((h - 1.9) / 1.75).floor().max(0.0) as u32;
        let step = w * 2.0 / n;
        for row in 0..rows {
            let y = 3.1 + row as f32 * 1.75;
            b.body(|b| {
                b.block(v(0.0, y, 0.0), v(0.36, 0.52, 0.07), 0.03, trim).many(n as u32, step);
                b.block(v(0.0, y - 0.6, 0.06), v(0.46, 0.06, 0.12), 0.03, trim).many(n as u32, step);
                b.block(v(0.0, y, 0.3), v(0.28, 0.44, 0.3), 0.0, glass).paint(0.004).many(n as u32, step);
                b.block(v(0.0, y, 0.06), v(0.03, 0.46, 0.04), 0.01, trim).many(n as u32, step);
                b.block(v(0.0, y + 0.1, 0.06), v(0.3, 0.03, 0.04), 0.01, trim).many(n as u32, step);
            });
        }
        // the door, and a shop window beside it
        let dx = if r(7) > 0.5 { -w * 0.45 } else { w * 0.45 };
        b.body(|b| {
            let door = wood([0x7a3b2e, 0x2f5d62, 0x4b3a68, 0x5a4a2a][(r(8) * 3.99) as usize], 0x241812);
            b.block(v(dx, 1.0, 0.02), v(0.56, 1.08, 0.08), 0.03, trim);
            b.block(v(dx, 0.94, 0.08), v(0.44, 0.94, 0.06), 0.03, door);
            b.ball(v(dx + 0.3, 0.92, 0.17), 0.06, metal(BRASS));
        });
        if w > 1.4 {
            b.body(|b| {
                b.block(v(-dx * 0.95, 1.1, 0.02), v(w * 0.4, 0.72, 0.08), 0.03, trim);
                b.block(v(-dx * 0.95, 1.1, 0.3), v(w * 0.4 - 0.1, 0.62, 0.3), 0.0, glass).paint(0.004);
                b.block(v(-dx * 0.95, 1.1, 0.08), v(0.03, 0.64, 0.04), 0.01, trim);
            });
        }
        if t.beams {
            let beam = wood(0x4a2f20, 0x2a1810);
            b.body(|b| {
                b.block(v(0.0, 2.2, 0.03), v(w, 0.11, 0.08), 0.02, beam);
                b.block(v(0.0, h - 0.1, 0.03), v(w, 0.11, 0.08), 0.02, beam);
                b.block(v(0.0, h / 2.0 + 1.0, 0.03), v(0.1, h / 2.0 - 1.1, 0.08), 0.02, beam).many(n as u32 + 1, step * 0.98);
            });
        }
        if t.columns {
            b.body(|b| {
                b.rod(v(0.0, h * 0.42, 0.6), 0.22, 0.18, h * 0.42, 0.04, paint(0xf0e4cb).like(MARBLE, 0xd8c4a0, 1.0, 0.5, 0.0)).many(n as u32 + 1, step);
                b.block(v(0.0, h * 0.86, 0.5), v(w + 0.1, 0.16, 0.42), 0.04, paint(0xf0e4cb));
            });
        }
    });
}

/// A cloud of soft cotton.
pub fn cloud(b: &mut Build, at: Vec3, size: f32, c: u32, seed: u32) {
    let s = cloth(c).rough(1.0).soft(0.9).like(FUR, pale(c, 0.4), 0.5, 0.3, 0.8).fuzzy(1.4);
    b.at(at, NONE, Vec3::splat(size), |b| {
        b.body(|b| {
            for i in 0..5 {
                let x = i as f32 - 2.0;
                let r = 1.0 - x.abs() * 0.24 + rnd(seed, i) * 0.2;
                b.ball(v(x * 0.85, r * 0.5, rnd(seed, i + 9) * 0.5), r, s).melt(0.25);
            }
        });
    });
}
/// Falls through the picture: snow, rain or dust. Every piece comes back at the top.
pub fn weather(b: &mut Build, kind: &str, now: f32, wide: f32, high: f32) {
    let (n, speed, drift) = match kind {
        "snow" => (70, 1.5, 0.5),
        "rain" => (70, 17.0, 0.0),
        _ => (34, 0.12, 0.35),
    };
    for i in 0..n {
        let r = |k: u32| rnd(417, i * 7 + k);
        let fall = speed * (0.7 + 0.6 * r(1));
        let y = high - (r(0) * high + now * fall) % high;
        let x = (r(2) * 2.0 - 1.0) * wide + (now * (0.4 + r(3)) + r(4) * TAU).sin() * drift;
        let p = v(x, y, -5.0 + r(5) * 13.0);
        b.body(|b| match kind {
            "snow" => drop(b.ball(p, 0.05 + 0.05 * r(6), plastic(0xffffff).soft(1.0))),
            "rain" => drop(b.drop(p, p + v(0.05, 0.62, 0.0), 0.014, 0.008, glow(0xa9c4de, 0.25))),
            _ => drop(b.ball(p, 0.022 + 0.02 * r(6), glow(0xffd9a0, 0.7))),
        });
    }
}

/// What the sky gives: colours, stars, the moon, the sun and the light in the shadows.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub up: u32,
    pub low: u32,
    pub stars: f32,
    pub moon: Option<(f32, f32, f32, f32)>,
    pub clouds: f32,
    pub sun: (Vec3, [f32; 3]),
    pub fill: (u32, f32),
    pub dark: bool,
}
pub fn sky(time: &str) -> Sky {
    let sun = |x: f32, y: f32, z: f32, c, k| (v(x, y, z), glowing(c, k));
    match time {
        "night" => Sky { up: 0x0d1638, low: 0x33497f, stars: 1.0, moon: Some((-0.13, 0.33, 0.042, 0.8)), clouds: 0.25, sun: sun(-0.6, 1.0, 0.75, 0x9db8ff, 0.62), fill: (0x33426e, 0.34), dark: true },
        "dusk" => Sky { up: 0x4c4a86, low: 0xf08a55, stars: 0.12, moon: None, clouds: 0.6, sun: sun(-1.0, 0.42, 0.55, 0xff9a55, 3.0), fill: (0x7a6a9c, 0.55), dark: true },
        "dawn" => Sky { up: 0x86a8d6, low: 0xf9cba4, stars: 0.0, moon: None, clouds: 0.5, sun: sun(1.0, 0.5, 0.6, 0xffc48a, 3.0), fill: (0x9aa4c4, 0.62), dark: false },
        "fog" => Sky { up: 0xaab4b8, low: 0xd3d2c6, stars: 0.0, moon: None, clouds: 0.0, sun: sun(-0.5, 1.0, 0.6, 0xf0ead8, 1.7), fill: (0xb4bcc0, 0.85), dark: false },
        "snow" => Sky { up: 0x8fa9c4, low: 0xe3e6ea, stars: 0.0, moon: None, clouds: 0.3, sun: sun(-0.7, 0.8, 0.7, 0xffe9cc, 2.4), fill: (0xa8b8d0, 0.75), dark: false },
        "rain" => Sky { up: 0x5a6a7c, low: 0xa3adb2, stars: 0.0, moon: None, clouds: 0.4, sun: sun(-0.5, 1.0, 0.6, 0xcdd8e4, 1.3), fill: (0x7d8b9c, 0.7), dark: false },
        // late in the afternoon everything looks best
        _ => Sky { up: 0x5fa3d6, low: 0xf6dfb8, stars: 0.0, moon: None, clouds: 0.7, sun: sun(-0.85, 0.78, 0.72, 0xffdcae, 3.7), fill: (0x86a4c8, 0.62), dark: false },
    }
}
