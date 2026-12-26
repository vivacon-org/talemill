//! Things rooms and streets are built from.
use crate::build::{Build, turn, v};
use crate::stuff::*;
use glam::{Quat, Vec3};
use studio_art::gfx::rnd;

pub const NONE: Quat = Quat::IDENTITY;
pub const BRASS: u32 = 0xc9a050;

pub fn floor(b: &mut Build, s: Stuff) {
    b.body(|b| {
        b.block(v(0.0, -1.0, 6.0), v(80.0, 1.0, 60.0), 0.0, s);
    });
}

/// A round carpet.
pub fn rug(b: &mut Build, at: Vec3, r: f32, c: u32, other: u32) {
    b.body(|b| {
        b.moved(at, |b| {
            b.rod(v(0.0, 0.03, 0.0), r, r * 0.99, 0.05, 0.05, cloth(c).like(RUG, other, 4.0 / r, 0.9, 1.6).fuzzy(1.2));
        });
    });
}

/// Wood panels along a wall: from x0 to x1, this high, at the wall z.
pub fn panels(b: &mut Build, x0: f32, x1: f32, high: f32, z: f32, s: Stuff) {
    let (mid, half) = ((x0 + x1) / 2.0, (x1 - x0) / 2.0);
    let n = (half * 2.0 / 1.9).round().max(1.0);
    let step = half * 2.0 / n;
    b.body(|b| {
        b.block(v(mid, high / 2.0, z), v(half, high / 2.0, 0.12), 0.01, s);
        // frames that stand out, and a raised field in each
        b.block(v(mid, high / 2.0, z + 0.14), v(0.17, high / 2.0, 0.07), 0.03, s).many(n as u32 + 1, step);
        b.block(v(mid, high - 0.3, z + 0.14), v(half, 0.17, 0.07), 0.03, s);
        b.block(v(mid, 0.85, z + 0.14), v(half, 0.15, 0.07), 0.03, s);
        b.block(v(mid, (high + 0.6) / 2.0, z + 0.1), v(step / 2.0 - 0.34, (high - 1.5) / 2.0 - 0.14, 0.07), 0.06, s).many(n as u32, step);
        // the rail on top and the board at the floor
        b.block(v(mid, high + 0.06, z + 0.16), v(half, 0.09, 0.2), 0.05, s);
        b.block(v(mid, 0.32, z + 0.2), v(half, 0.33, 0.09), 0.04, s);
    });
}

/// A window with a cross; its light is added by the room. "outside" is what shines through.
pub fn window(b: &mut Build, at: Vec3, w: f32, h: f32, frame: Stuff, outside: Stuff) {
    b.moved(at, |b| {
        b.body(|b| {
            b.block(v(0.0, 0.0, -0.55), v(w + 0.4, h + 0.4, 0.06), 0.0, outside);
        });
        b.body(|b| {
            for m in [-1.0f32, 1.0] {
                b.block(v(m * w, 0.0, 0.08), v(0.16, h + 0.16, 0.18), 0.05, frame);
                b.block(v(0.0, m * h, 0.08), v(w + 0.16, 0.16, 0.18), 0.05, frame);
            }
            b.block(v(0.0, 0.0, 0.0), v(0.07, h, 0.08), 0.03, frame);
            b.block(v(0.0, h * 0.28, 0.0), v(w, 0.07, 0.08), 0.03, frame);
            b.block(v(0.0, -h * 0.38, 0.0), v(w, 0.05, 0.06), 0.03, frame);
            b.block(v(0.0, -h - 0.26, 0.2), v(w + 0.42, 0.09, 0.32), 0.05, frame);
        });
    });
}
pub fn curtains(b: &mut Build, at: Vec3, w: f32, h: f32, s: Stuff) {
    b.moved(at, |b| {
        for m in [-1.0f32, 1.0] {
            b.body(|b| {
                b.curtain(v(m * (w + 0.35), -0.3, 0.86), v(0.72, h + 0.5, 0.09), 9.0, 0.13, s);
            });
        }
        b.body(|b| {
            b.drop(v(-w - 1.3, h + 0.35, 0.86), v(w + 1.3, h + 0.35, 0.86), 0.07, 0.07, metal(BRASS));
            for m in [-1.0f32, 1.0] {
                b.ball(v(m * (w + 1.35), h + 0.35, 0.86), 0.15, metal(BRASS));
            }
        });
    });
}

pub fn radiator(b: &mut Build, at: Vec3, n: u32, high: f32, s: Stuff) {
    let step = 0.3;
    b.moved(at, |b| {
        b.body(|b| {
            b.block(v(0.0, high / 2.0 + 0.2, 0.0), v(0.115, high / 2.0, 0.3), 0.11, s).many(n, step);
            let w = n as f32 * step / 2.0;
            for y in [0.42, high] {
                b.drop(v(-w, y, 0.0), v(w, y, 0.0), 0.13, 0.13, s).melt(0.06);
            }
            for m in [-1.0f32, 1.0] {
                b.block(v(m * (w - 0.2), 0.12, 0.0), v(0.08, 0.14, 0.2), 0.04, s);
            }
            b.drop(v(w, 0.42, 0.0), v(w + 0.5, 0.42, 0.0), 0.07, 0.07, metal(BRASS));
            b.rod(v(w + 0.42, 0.62, 0.0), 0.12, 0.1, 0.12, 0.04, plastic(0xf3e7cf));
        });
    });
}

/// A lamp on a stand: its light is part of it.
pub fn floor_lamp(b: &mut Build, at: Vec3, high: f32, color: u32, light: [f32; 3]) {
    b.moved(at, |b| {
        b.body(|b| {
            let s = metal(BRASS);
            b.rod(v(0.0, 0.08, 0.0), 0.62, 0.56, 0.08, 0.05, s);
            b.drop(v(0.0, 0.1, 0.0), v(0.0, high - 0.4, 0.0), 0.06, 0.05, s);
            b.ball(v(0.0, 0.3, 0.0), 0.14, s).melt(0.1);
            b.ball(v(0.0, high * 0.5, 0.0), 0.1, s).melt(0.1);
        });
        shade_of(b, v(0.0, high, 0.0), 1.05, 0.62, 0.78, color);
        b.lamp(v(0.0, high, 0.0), 0.7, light, 1.35);
    });
}
/// The shade alone: radius below and above, half its height.
fn shade_of(b: &mut Build, at: Vec3, r1: f32, r2: f32, half: f32, color: u32) {
    b.body(|b| {
        b.moved(at, |b| {
            b.rod(Vec3::ZERO, r1, r2, half, 0.04, shade(color, deep(color, 0.4), 2.6, half));
            b.rod(v(0.0, 0.0, 0.0), r1 - 0.06, r2 - 0.06, half + 0.1, 0.0, glow(0xffe2ae, 5.0)).cut();
        });
    });
}
pub fn table_lamp(b: &mut Build, at: Vec3, foot: u32, color: u32, light: [f32; 3]) {
    b.moved(at, |b| {
        b.body(|b| {
            let s = plastic(foot).rough(0.22);
            b.rod(v(0.0, 0.06, 0.0), 0.34, 0.3, 0.06, 0.04, s);
            b.egg(v(0.0, 0.42, 0.0), v(0.32, 0.36, 0.32), s).melt(0.1);
            b.rod(v(0.0, 0.85, 0.0), 0.06, 0.06, 0.2, 0.02, metal(BRASS)).melt(0.05);
        });
        shade_of(b, v(0.0, 1.35, 0.0), 0.72, 0.44, 0.46, color);
        b.lamp(v(0.0, 1.35, 0.0), 0.5, light, 0.95);
    });
}
/// Hangs from the ceiling at y = "from".
pub fn hanging_lamp(b: &mut Build, at: Vec3, from: f32, color: u32, light: [f32; 3]) {
    b.body(|b| {
        b.drop(v(at.x, from, at.z), at + v(0.0, 0.5, 0.0), 0.03, 0.03, plastic(0x2a2024));
    });
    b.body(|b| {
        b.moved(at, |b| {
            let s = plastic(color).rough(0.3);
            b.dome(v(0.0, -0.35, 0.0), NONE, v(1.25, 0.95, 1.25), 0.05, 0.05, s);
            b.rod(v(0.0, 0.62, 0.0), 0.2, 0.12, 0.16, 0.04, metal(BRASS));
        });
    });
    b.body(|b| {
        b.ball(at + v(0.0, -0.22, 0.0), 0.3, glow(0xffe0a8, 9.0));
    });
    b.lamp(at + v(0.0, -0.45, 0.0), 0.45, light, 0.55);
}

pub fn table(b: &mut Build, at: Vec3, r: f32, high: f32, s: Stuff) {
    b.moved(at, |b| {
        b.body(|b| {
            b.rod(v(0.0, high - 0.07, 0.0), r, r, 0.08, 0.06, s);
            b.drop(v(0.0, 0.2, 0.0), v(0.0, high - 0.2, 0.0), 0.13, 0.1, s);
            b.ball(v(0.0, high * 0.45, 0.0), 0.19, s).melt(0.12);
            for i in 0..3 {
                let a = i as f32 * 2.0944 + 0.5;
                let d = v(a.sin(), 0.0, a.cos()) * r * 0.75;
                b.limb(v(0.0, 0.5, 0.0), d * 0.7 + v(0.0, 0.55, 0.0), d + v(0.0, 0.08, 0.0), 0.1, 0.07, s).melt(0.08);
            }
        });
    });
}
/// A table with four legs; half its width and depth.
pub fn desk(b: &mut Build, at: Vec3, half: (f32, f32), high: f32, s: Stuff) {
    b.moved(at, |b| {
        b.body(|b| {
            b.block(v(0.0, high - 0.1, 0.0), v(half.0, 0.1, half.1), 0.05, s);
            for mz in [-1.0f32, 1.0] {
                for mx in [-1.0f32, 1.0] {
                    b.drop(v(mx * (half.0 - 0.18), high - 0.2, mz * (half.1 - 0.16)), v(mx * (half.0 - 0.12), 0.07, mz * (half.1 - 0.12)), 0.12, 0.07, s);
                }
            }
            b.block(v(0.0, high - 0.38, 0.0), v(half.0 - 0.2, 0.2, half.1 - 0.15), 0.03, s);
        });
        b.body(|b| {
            b.ball(v(0.0, high - 0.38, half.1 - 0.1), 0.08, metal(BRASS));
        });
    });
}
pub fn cup(b: &mut Build, at: Vec3, c: u32) {
    b.moved(at, |b| {
        let s = plastic(c).rough(0.18);
        b.body(|b| {
            b.rod(v(0.0, 0.03, 0.0), 0.34, 0.38, 0.03, 0.02, s);
            b.rod(v(0.0, 0.26, 0.0), 0.18, 0.25, 0.2, 0.05, s).melt(0.02);
            b.rod(v(0.0, 0.34, 0.0), 0.15, 0.21, 0.2, 0.02, bead(0x4a2412)).cut();
            b.ring(v(0.28, 0.27, 0.0), NONE, 0.1, 0.03, 0.0, s).melt(0.02);
        });
    });
}

/// An arm chair by its middle; turned like a body.
pub fn chair(b: &mut Build, at: Vec3, t: Quat, s: Stuff, wood: Stuff) {
    b.turned(at, t, |b| {
        b.body(|b| {
            b.block(v(0.0, 0.95, 0.0), v(1.5, 0.55, 1.4), 0.16, s);
            b.block_turned(v(0.0, 2.35, -1.15), turn(-9.0, 0.0, 0.0), v(1.55, 1.35, 0.42), 0.36, s).melt(0.06);
        });
        b.body(|b| {
            b.block(v(0.0, 1.55, 0.2), v(1.12, 0.32, 1.22), 0.26, s);
        });
        for m in [-1.0f32, 1.0] {
            b.body(|b| {
                b.block(v(m * 1.55, 1.25, 0.08), v(0.4, 0.85, 1.45), 0.2, s);
                b.drop(v(m * 1.55, 2.05, -1.2), v(m * 1.55, 2.02, 1.32), 0.5, 0.5, s).melt(0.12);
            });
            for z in [-1.1, 1.2] {
                b.body(|b| {
                    b.drop(v(m * 1.5, 0.5, z), v(m * 1.6, 0.06, z * 1.06), 0.14, 0.08, wood);
                });
            }
        }
    });
}

/// Books side by side from x0 to x1; the same "seed" gives the same books.
pub fn books(b: &mut Build, at: Vec3, wide: f32, high: f32, seed: u32) {
    const COLORS: [u32; 8] = [0x9c3b34, 0x2f5d62, 0xd9a441, 0x3b4a6b, 0x7a9a6a, 0xcf7a4a, 0x6a4260, 0xe2d2b0];
    let mut x = 0.0;
    let mut i = 0u32;
    while x < wide - 0.12 {
        let r = |k| rnd(seed, i * 5 + k);
        let (w, h) = (0.075 + r(0) * 0.09, high * (0.68 + 0.3 * r(1)));
        // some are missing, and the last ones lean
        if r(2) > 0.1 {
            let lean = if r(3) > 0.88 { 9.0 } else { 0.0 };
            let s = cloth(COLORS[(r(4) * 7.99) as usize]).rough(0.55).like(WEAVE, 0xf0d8a0, 1.0, 0.12, 0.3);
            b.body(|b| {
                b.block_turned(at + v(x + w, h / 2.0, 0.0), turn(0.0, 0.0, lean), v(w - 0.008, h / 2.0, 0.34 + 0.06 * r(1)), 0.025, s);
            });
        }
        x += w * 2.0 + if r(3) > 0.88 { 0.12 } else { 0.0 };
        i += 1;
    }
}

pub fn picture_frame(b: &mut Build, at: Vec3, w: f32, h: f32, frame: Stuff, inside: Stuff) {
    b.moved(at, |b| {
        b.body(|b| {
            b.block(Vec3::ZERO, v(w, h, 0.07), 0.05, frame);
            b.block(v(0.0, 0.0, 0.1), v(w - 0.14, h - 0.14, 0.1), 0.01, paint(0xefe4cc)).cut();
            b.block(v(0.0, 0.0, 0.0), v(w - 0.34, h - 0.34, 0.3), 0.0, inside).paint(0.004);
        });
    });
}

/// A plant in a pot: thick soft leaves.
pub fn plant(b: &mut Build, at: Vec3, size: f32, pot: u32, leaf: u32, seed: u32) {
    b.at(at, NONE, Vec3::splat(size), |b| {
        b.body(|b| {
            let s = plastic(pot).rough(0.5);
            b.rod(v(0.0, 0.42, 0.0), 0.42, 0.58, 0.42, 0.08, s);
            b.rod(v(0.0, 0.8, 0.0), 0.62, 0.64, 0.1, 0.06, s).melt(0.04);
            b.rod(v(0.0, 0.92, 0.0), 0.5, 0.5, 0.1, 0.02, paint(0x3a2618)).cut();
        });
        for i in 0..9 {
            let a = i as f32 * 2.4 + rnd(seed, i);
            let up = 1.25 + rnd(seed, i + 20) * 1.5;
            let out = 0.6 + rnd(seed, i + 40) * 0.75;
            let d = v(a.sin(), 0.0, a.cos());
            let c = plastic(if i % 2 == 0 { leaf } else { deep(leaf, 0.2) });
            b.body(|b| {
                let end = d * out + v(0.0, 0.8 + up, 0.0);
                b.limb(v(0.0, 0.75, 0.0), d * out * 0.3 + v(0.0, 0.8 + up, 0.0), end, 0.05, 0.05, c);
                let t = Quat::from_rotation_arc(Vec3::Y, (d + v(0.0, 0.25, 0.0)).normalize());
                b.egg_turned(end + d * 0.3, t, v(0.3, 0.55, 0.1), c).melt(0.08);
            });
        }
    });
}
