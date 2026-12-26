//! What people wear on their heads: hair, beards, glasses and hats.
//! The middle of the head is the origin; see face::HEAD for its size.
use crate::face;
use crate::build::{Build, turn, v};
use crate::face::on_head;
use crate::stuff::{self, *};
use glam::{Quat, Vec3};
use studio_art::gfx::{CREAM, RED, TEAL, YELLOW};

/// Where the edge of a hat lies.
const BROW: f32 = 0.5;
const GOLD: u32 = 0xe9b44c;

/// Hats that leave the top of the hair free.
fn open(hat: &str) -> bool {
    matches!(hat, "" | "crown" | "laurel" | "party" | "halo" | "headphones")
}

pub fn hair(b: &mut Build, style: &str, color: u32, hat: &str) {
    let h = stuff::hair(color);
    let free = open(hat);
    // under a hat the hair must not come out at the top
    let under = |b: &mut Build| {
        if !free {
            b.block(v(0.0, BROW + 1.1, 0.0), v(3.0, 1.0, 3.0), 0.0, Stuff::default()).cut();
        }
    };
    let cap = |b: &mut Build, tilt: f32, cut: f32| {
        b.dome(v(0.0, 0.03, -0.05), turn(tilt, 0.0, 0.0), v(1.22, 1.14, 1.1), cut, 0.0, h);
    };
    b.body(|b| {
        match style {
            "bald" => {}
            "thin" => {
                for m in [-1.0f32, 1.0] {
                    b.egg(v(m * 1.03, 0.1, -0.3), v(0.2, 0.42, 0.55), h);
                }
                b.egg(v(0.0, -0.1, -0.85), v(0.85, 0.5, 0.3), h).melt(0.2);
            }
            "side" => {
                cap(b, -30.0, 0.12);
                b.egg_turned(v(0.26, 0.82, 0.6), turn(-24.0, 14.0, -16.0), v(0.78, 0.24, 0.36), h).melt(0.16);
                b.egg_turned(v(-0.66, 0.74, 0.5), turn(-20.0, -20.0, 30.0), v(0.36, 0.18, 0.3), h).melt(0.12);
            }
            "slick" => {
                let s = h.rough(0.24).gloss(1.4);
                b.dome(v(0.0, 0.03, -0.08), turn(-36.0, 0.0, 0.0), v(1.2, 1.13, 1.1), 0.1, 0.0, s);
                for i in 0..5 {
                    let x = (i as f32 - 2.0) * 0.3;
                    b.limb(v(x, 0.88 - x * x * 0.3, 0.52), v(x * 1.1, 1.36 - x * x * 0.3, -0.1), v(x * 1.05, 0.6, -0.98), 0.09, 0.07, s).melt(0.1);
                }
            }
            "bowl" => {
                b.dome(v(0.0, 0.0, -0.02), turn(-7.0, 0.0, 0.0), v(1.27, 1.17, 1.16), 0.24, 0.0, h);
                for i in 0..7 {
                    let (at, _) = on_head((i as f32 - 3.0) * 21.0, 20.0, 0.05);
                    b.egg(at, v(0.24, 0.13, 0.12), h).melt(0.12);
                }
            }
            "bun" => {
                cap(b, -34.0, 0.06);
                b.ball(v(0.0, 1.32, -0.3), 0.42, h).melt(0.08);
                b.at(v(0.0, 1.02, -0.26), turn(76.0, 0.0, 0.0), Vec3::ONE, |b| {
                    b.ring(Vec3::ZERO, Quat::IDENTITY, 0.3, 0.07, 0.0, plastic(0xd1495b));
                });
            }
            "long" | "wavy" => {
                cap(b, -31.0, 0.08);
                b.egg(v(0.0, -0.55, -0.62), v(1.16, 1.15, 0.52), h).melt(0.3);
                for m in [-1.0f32, 1.0] {
                    if style == "wavy" {
                        for (i, y) in [0.35, -0.1, -0.55, -0.98].into_iter().enumerate() {
                            b.ball(v(m * (1.12 + 0.06 * (i % 2) as f32), y, 0.08 - i as f32 * 0.03), 0.3, h).melt(0.16);
                        }
                    } else {
                        b.limb(v(m * 0.95, 0.52, 0.28), v(m * 1.38, -0.2, 0.2), v(m * 1.05, -1.22, 0.02), 0.24, 0.17, h).melt(0.14);
                    }
                }
                b.egg_turned(v(0.36, 0.84, 0.55), turn(-26.0, 16.0, -22.0), v(0.62, 0.2, 0.32), h).melt(0.16);
                b.egg_turned(v(-0.5, 0.82, 0.5), turn(-26.0, -16.0, 30.0), v(0.5, 0.18, 0.3), h).melt(0.16);
            }
            "curly" => {
                cap(b, -26.0, 0.16);
                for i in 0..19 {
                    // points spread over the upper back of the head
                    let k = (i as f32 + 0.5) / 19.0;
                    let (up, a) = (1.0 - k * 0.95, i as f32 * 2.4);
                    let r = (1.0 - up * up).max(0.0).sqrt();
                    let p = turn(-24.0, 0.0, 0.0) * v(r * a.cos() * 1.16, up * 1.08, r * a.sin() * 1.06);
                    b.ball(p, 0.36, h).melt(0.07);
                }
            }
            "wild" => {
                cap(b, -26.0, 0.12);
                for i in 0..13 {
                    let k = (i as f32 + 0.5) / 13.0;
                    let (up, a) = (1.0 - k * 0.92, i as f32 * 2.4 + 0.4);
                    let r = (1.0 - up * up).max(0.0).sqrt();
                    let d = turn(-22.0, 0.0, 0.0) * v(r * a.cos(), up, r * a.sin());
                    b.drop(d * 0.95, d * (1.52 + 0.16 * (i % 3) as f32) + v(0.0, 0.06, 0.0), 0.36, 0.07, h).melt(0.12);
                }
            }
            _ => {
                cap(b, -36.0, 0.12);
                // a few thick locks from the crown over the forehead, parted at one side
                for (from, bend, to, r, end) in [
                    (v(-0.1, 1.0, -0.3), v(-0.5, 1.3, 0.62), v(-0.98, 0.44, 0.62), 0.36, 0.13),
                    (v(-0.1, 1.05, -0.2), v(0.1, 1.36, 0.86), v(0.72, 0.66, 0.92), 0.38, 0.12),
                    (v(0.2, 1.0, -0.2), v(0.7, 1.24, 0.5), v(1.08, 0.36, 0.5), 0.36, 0.13),
                    (v(-0.3, 1.0, 0.1), v(-0.36, 1.24, 0.9), v(-0.12, 0.72, 1.03), 0.28, 0.07),
                ] {
                    b.limb(from, bend, to, r, end, h).melt(0.1);
                }
                b.limb(v(0.0, 1.1, -0.3), v(0.02, 1.4, -0.24), v(0.26, 1.42, -0.12), 0.16, 0.04, h).melt(0.14);
            }
        }
        if style != "bald" {
            under(b);
        }
    });
}

pub fn beard(b: &mut Build, kind: &str, color: u32) {
    let h = stuff::hair(color);
    let lip = |b: &mut Build, end: Vec3, bend: Vec3, thick: f32| {
        for m in [-1.0f32, 1.0] {
            let f = |p: Vec3| v(p.x * m, p.y, p.z);
            b.limb(f(v(0.03, -0.29, 1.03)), f(bend), f(end), thick, 0.045, h).melt(0.05);
        }
    };
    match kind {
        "mustache" => b.body(|b| lip(b, v(0.44, -0.4, 0.9), v(0.26, -0.24, 1.08), 0.12)),
        "handlebar" => b.body(|b| lip(b, v(0.62, -0.14, 0.84), v(0.42, -0.56, 1.1), 0.12)),
        "goatee" => b.body(|b| {
            b.drop(v(0.0, -0.78, 0.74), v(0.0, -1.16, 0.84), 0.22, 0.07, h);
        }),
        "full" => {
            b.body(|b| {
                // like a scarf around the chin, with a hole for the mouth
                b.egg(v(0.0, -0.62, 0.34), v(1.03, 0.6, 0.78), h);
                for (x, y, z, r) in [(-0.5, -0.98, 0.62, 0.32), (0.0, -1.14, 0.7, 0.38), (0.5, -0.98, 0.62, 0.32), (-0.9, -0.52, 0.34, 0.26), (0.9, -0.52, 0.34, 0.26)] {
                    b.ball(v(x, y, z), r, h).melt(0.14);
                }
                b.egg(v(0.0, -0.4, 1.12), v(0.34, 0.2, 0.36), Stuff::default()).melt(0.08).cut();
                b.block(v(0.0, 0.62, 0.0), v(3.0, 0.82, 3.0), 0.0, Stuff::default()).melt(0.12).cut();
            });
            b.body(|b| lip(b, v(0.5, -0.38, 0.92), v(0.28, -0.22, 1.1), 0.12));
        }
        _ => {}
    }
}

pub fn glasses(b: &mut Build) {
    let frame = plastic(0x2a2026).rough(0.2);
    for m in [-1.0f32, 1.0] {
        let (at, t) = on_head(m * 23.0, -3.0, 0.11);
        b.body(|b| {
            b.ring(at, t, 0.29, 0.034, 0.0, frame);
            b.limb(at + v(m * 0.28, 0.03, -0.08), v(m * 1.02, 0.08, 0.7), v(m * 1.16, 0.04, 0.05), 0.03, 0.03, frame).melt(0.02);
        });
    }
    b.body(|b| {
        b.limb(v(-0.12, 0.05, 1.13), v(0.0, 0.12, 1.18), v(0.12, 0.05, 1.13), 0.03, 0.03, frame);
    });
}

pub fn patch(b: &mut Build) {
    let black = cloth(0x241c22);
    let (at, t) = on_head(23.0, -2.0, 0.05);
    b.body(|b| {
        b.egg_turned(at, t, v(0.28, 0.27, 0.08), black);
    });
    b.body(|b| {
        b.at(v(0.0, 0.18, 0.0), turn(90.0, 0.0, 0.0) * turn(0.0, 14.0, 0.0), v(1.14, 1.02, 1.0), |b| {
            b.ring(Vec3::ZERO, Quat::IDENTITY, 1.02, 0.035, 0.0, black);
        });
    });
}

pub fn mask(b: &mut Build) {
    let c = cloth(0xbfe0e6).like(PLASTER, 0xdff2f4, 2.0, 0.4, 0.3);
    b.body(|b| {
        // the same head, a little larger, and only the part around the mouth is left
        b.egg(Vec3::ZERO, face::HEAD * 1.05, c);
        b.egg(face::CHEEKS.0, face::CHEEKS.1 * 1.07, c).melt(face::CHEEKS.2);
        b.block(v(0.0, 1.06, 0.0), v(3.0, 1.2, 3.0), 0.0, Stuff::default()).melt(0.06).cut();
        b.block(v(0.0, -1.94, 0.0), v(3.0, 1.2, 3.0), 0.0, Stuff::default()).melt(0.06).cut();
        b.block(v(0.0, 0.0, -2.5), v(3.0, 3.0, 3.0), 0.0, Stuff::default()).melt(0.06).cut();
    });
    for m in [-1.0f32, 1.0] {
        b.body(|b| {
            b.limb(v(m * 0.96, -0.24, 0.5), v(m * 1.24, -0.12, 0.32), v(m * 1.2, 0.02, 0.0), 0.03, 0.03, cloth(CREAM));
        });
    }
}

fn brim(b: &mut Build, r: f32, s: Stuff) {
    b.rod(v(0.0, BROW + 0.04, 0.0), r, r * 0.98, 0.055, 0.055, s);
}

/// A hat, for a head whose brow is at BROW. c = 0: the hat has its own colour.
pub fn hat(b: &mut Build, name: &str, c: u32, now: f32) {
    let or = |d: u32| if c == 0 { d } else { c };
    let felt = |d: u32| cloth(or(d));
    let y = BROW;
    match name {
        "cap" => {
            let s = felt(0x6c5a4a);
            b.body(|b| {
                b.egg_turned(v(0.0, y + 0.2, 0.0), turn(9.0, 0.0, -3.0), v(1.3, 0.46, 1.25), s);
                b.egg_turned(v(0.0, y - 0.02, 0.95), turn(14.0, 0.0, 0.0), v(0.78, 0.09, 0.5), cloth(deep(or(0x6c5a4a), 0.2))).melt(0.05);
                b.ball(v(0.0, y + 0.66, -0.05), 0.09, s).melt(0.05);
            });
        }
        "bowler" => {
            let s = felt(0x3a3038);
            b.body(|b| {
                b.dome(v(0.0, y - 0.1, 0.0), Quat::IDENTITY, v(1.13, 1.0, 1.1), 0.05, 0.0, s);
                b.block(v(0.0, y + 0.13, 0.0), v(3.0, 0.1, 3.0), 0.0, cloth(0x7d656b)).paint(0.004);
                brim(b, 1.46, s);
            });
            b.body(|b| {
                b.at(v(0.0, y + 0.07, 0.0), turn(90.0, 0.0, 0.0), Vec3::ONE, |b| {
                    b.ring(Vec3::ZERO, Quat::IDENTITY, 1.45, 0.075, 0.0, s);
                });
            });
        }
        "tophat" => {
            let s = felt(0x2f2a36).rough(0.5).gloss(0.9);
            b.body(|b| {
                b.rod(v(0.0, y + 0.82, 0.0), 0.99, 1.1, 0.82, 0.08, s);
                b.block(v(0.0, y + 0.24, 0.0), v(3.0, 0.16, 3.0), 0.0, cloth(0xa23b52)).paint(0.004);
                brim(b, 1.54, s);
            });
        }
        "fedora" | "slouch" => {
            let slouch = name == "slouch";
            let base = if slouch { 0xa88f5c } else { 0x5a4a42 };
            let s = felt(base);
            b.body(|b| {
                b.rod(v(0.0, y + 0.42, 0.0), 1.08, 0.88, 0.46, 0.2, s);
                b.egg(v(0.0, y + 1.02, 0.0), v(0.34, 0.24, 0.86), s).melt(0.2).cut();
                for m in [-1.0f32, 1.0] {
                    b.egg(v(m * 0.62, y + 0.86, 0.72), v(0.2, 0.34, 0.3), s).melt(0.2).cut();
                }
                b.block(v(0.0, y + 0.19, 0.0), v(3.0, 0.12, 3.0), 0.0, cloth(if slouch { 0x5b4630 } else { 0x2b2126 })).paint(0.004);
                if slouch {
                    // one side of the brim is folded up
                    b.rod(v(0.12, y + 0.03, 0.05), 1.68, 1.66, 0.06, 0.06, s);
                    b.block(v(-1.75, y, 0.0), v(0.6, 0.4, 3.0), 0.0, Stuff::default()).cut();
                    b.egg_turned(v(-1.12, y + 0.3, 0.1), turn(0.0, 0.0, 14.0), v(0.08, 0.42, 0.78), s).melt(0.08);
                } else {
                    b.egg_turned(v(0.0, y + 0.03, 0.1), turn(5.0, 0.0, 0.0), v(1.6, 0.08, 1.52), s).melt(0.04);
                }
            });
        }
        "crown" => {
            let g = metal(or(0xf0bd42)).rough(0.24);
            b.body(|b| {
                b.rod(v(0.0, y + 0.3, 0.0), 1.03, 1.12, 0.3, 0.05, g);
                for i in 0..8 {
                    let a = i as f32 / 8.0 * std::f32::consts::TAU;
                    let d = v(a.sin(), 0.0, a.cos());
                    b.drop(d * 1.02 + v(0.0, y + 0.45, 0.0), d * 1.2 + v(0.0, y + 1.0, 0.0), 0.24, 0.05, g).melt(0.05);
                }
                b.rod(v(0.0, y + 0.8, 0.0), 0.94, 1.02, 0.62, 0.02, Stuff::default()).cut();
            });
            b.body(|b| {
                b.egg(v(0.0, y + 0.3, 0.0), v(0.95, 0.42, 0.95), cloth(0x9c2236).fuzzy(1.5));
            });
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                let d = v(a.sin(), 0.0, a.cos());
                b.body(|b| {
                    b.ball(d * 1.22 + v(0.0, y + 1.06, 0.0), 0.1, bead([RED, CREAM][i % 2]));
                });
                b.body(|b| {
                    b.egg(d * 1.07 + v(0.0, y + 0.26, 0.0), v(0.1, 0.12, 0.1), bead([RED, TEAL, 0x3d6fb6, TEAL][i % 4]));
                });
            }
        }
        "laurel" => {
            let s = plastic(or(0x6da34d));
            for m in [-1.0f32, 1.0] {
                b.body(|b| {
                    for i in 0..7 {
                        let a = (12.0 + i as f32 * 21.0).to_radians();
                        let at = v(m * a.sin() * 1.16, y + 0.12 + (i as f32 * 0.5).sin() * 0.05, a.cos() * 1.1);
                        let t = turn(0.0, m * a.to_degrees(), 0.0) * turn(0.0, 0.0, m * -52.0);
                        b.egg_turned(at, t, v(0.13, 0.3, 0.06), s).melt(0.03);
                    }
                });
            }
        }
        "roman" => {
            let s = metal(or(0xc9a24a));
            b.body(|b| {
                b.dome(v(0.0, y - 0.24, 0.0), Quat::IDENTITY, v(1.27, 1.18, 1.22), 0.12, 0.0, s);
                b.egg(v(0.0, y, 1.08), v(0.8, 0.09, 0.24), s).melt(0.06);
                for m in [-1.0f32, 1.0] {
                    b.egg_turned(v(m * 1.12, -0.32, 0.28), turn(0.0, m * 70.0, m * 8.0), v(0.3, 0.62, 0.07), s).melt(0.06);
                }
            });
            b.body(|b| {
                b.egg(v(0.0, y + 0.92, -0.12), v(0.17, 0.74, 1.12), cloth(RED).like(RIBS, 0x9a2018, 0.5, 0.8, 2.5));
                b.egg(v(0.0, y - 0.1, 0.0), v(1.3, 1.02, 1.0), Stuff::default()).cut();
            });
        }
        "pirate" => {
            let s = felt(0x2f2a36);
            b.body(|b| {
                b.dome(v(0.0, y - 0.05, 0.0), Quat::IDENTITY, v(1.12, 0.8, 1.08), 0.0, 0.0, s);
                b.egg_turned(v(0.0, y + 0.42, 0.78), turn(-12.0, 0.0, 0.0), v(1.62, 0.66, 0.13), s).melt(0.1);
                b.egg_turned(v(0.0, y + 0.42, -0.8), turn(12.0, 0.0, 0.0), v(1.62, 0.66, 0.13), s).melt(0.1);
                b.block(v(0.0, y - 0.24, 0.0), v(3.0, 0.24, 3.0), 0.0, Stuff::default()).melt(0.05).cut();
            });
            b.body(|b| {
                b.limb(v(-1.52, y + 0.3, 0.9), v(0.0, y + 1.78, 0.62), v(1.52, y + 0.3, 0.9), 0.05, 0.05, metal(GOLD));
            });
            b.body(|b| {
                let bone = plastic(CREAM);
                b.ball(v(0.0, y + 0.56, 0.95), 0.2, bone);
                b.block(v(0.0, y + 0.38, 0.98), v(0.11, 0.1, 0.1), 0.04, bone).melt(0.06);
                for m in [-1.0f32, 1.0] {
                    b.ball(v(m * 0.08, y + 0.56, 1.14), 0.055, bead(0x241c22)).paint(0.004);
                    b.drop(v(m * 0.3, y + 0.28, 0.93), v(-m * 0.1, y + 0.42, 0.93), 0.05, 0.05, bone).melt(0.02);
                }
            });
        }
        "bandana" => {
            let s = cloth(or(RED)).like(SPOTS, CREAM, 3.4, 0.9, 0.4);
            b.body(|b| {
                b.dome(v(0.0, 0.02, 0.0), turn(-12.0, 0.0, 0.0), v(1.24, 1.13, 1.12), 0.36, 0.0, s);
                b.ball(v(1.16, y - 0.16, -0.36), 0.16, s).melt(0.06);
                b.limb(v(1.18, y - 0.18, -0.36), v(1.5, y - 0.1, -0.3), v(1.6, y - 0.54, -0.2), 0.1, 0.13, s).melt(0.05);
                b.limb(v(1.18, y - 0.2, -0.4), v(1.4, y - 0.4, -0.4), v(1.34, y - 0.84, -0.3), 0.1, 0.12, s).melt(0.05);
            });
        }
        "bonnet" => {
            let s = cloth(or(CREAM));
            b.body(|b| {
                b.egg(v(0.0, 0.16, -0.28), v(1.34, 1.24, 1.1), s);
                b.egg(v(0.0, -0.05, 0.4), v(1.12, 1.06, 1.1), Stuff::default()).melt(0.06).cut();
                b.block(v(0.0, -1.5, 0.0), v(3.0, 0.75, 3.0), 0.0, Stuff::default()).melt(0.1).cut();
            });
            b.body(|b| {
                // the frill around the face
                b.at(v(0.0, 0.05, 0.36), turn(-16.0, 0.0, 0.0), v(1.0, 0.98, 1.0), |b| {
                    b.ring(Vec3::ZERO, Quat::IDENTITY, 1.18, 0.13, 38.0, s.like(RIBS, 0xd9cbb0, 0.35, 0.5, 2.0)).melt(0.02);
                });
            });
            b.body(|b| {
                b.egg_turned(v(-0.16, -1.02, 0.86), turn(0.0, 0.0, 24.0), v(0.2, 0.11, 0.08), cloth(RED));
                b.egg_turned(v(0.16, -1.02, 0.86), turn(0.0, 0.0, -24.0), v(0.2, 0.11, 0.08), cloth(RED)).melt(0.03);
            });
        }
        "nightcap" => {
            let s = cloth(or(0x7fa6c9)).like(STRIPES, CREAM, 2.4, 0.55, 0.6);
            let w = (now * 2.0).sin() * 0.07;
            b.body(|b| {
                b.dome(v(0.0, y - 0.1, 0.0), Quat::IDENTITY, v(1.16, 0.9, 1.12), 0.04, 0.0, s);
                b.limb(v(0.1, y + 0.45, 0.0), v(0.7, y + 1.6, 0.0), v(1.62 + w, y + 0.36, 0.1), 0.62, 0.12, s).melt(0.3);
            });
            b.body(|b| {
                b.at(v(0.0, y - 0.02, 0.0), turn(90.0, 0.0, 0.0), v(1.03, 0.98, 1.0), |b| {
                    b.ring(Vec3::ZERO, Quat::IDENTITY, 1.12, 0.17, 0.0, cloth(CREAM).fuzzy(1.6));
                });
            });
            b.body(|b| {
                b.ball(v(1.68 + w, y + 0.22, 0.1), 0.23, cloth(CREAM).fuzzy(1.6));
            });
        }
        "pith" => {
            let s = felt(0xe9dcbb);
            b.body(|b| {
                b.dome(v(0.0, y - 0.08, 0.0), Quat::IDENTITY, v(1.2, 1.02, 1.2), 0.02, 0.0, s);
                b.block(v(0.0, y + 0.13, 0.0), v(3.0, 0.1, 3.0), 0.0, cloth(0xb59a64)).paint(0.004);
                b.dome(v(0.0, y - 0.42, 0.06), Quat::IDENTITY, v(1.66, 0.52, 1.74), 0.2, 0.05, s).melt(0.06);
                b.ball(v(0.0, y + 0.96, 0.0), 0.12, s).melt(0.06);
            });
        }
        "conical" => {
            let s = cloth(or(0xdcbf7a)).like(RIBS, 0x9a7638, 0.6, 0.7, 1.2);
            b.body(|b| {
                b.rod(v(0.0, y + 0.42, 0.0), 1.85, 0.12, 0.52, 0.05, s);
                b.rod(v(0.0, y + 0.18, 0.0), 1.75, 0.06, 0.5, 0.02, Stuff::default()).cut();
            });
        }
        "tudorcap" => {
            let s = cloth(or(0x2f2a36)).fuzzy(1.6);
            b.body(|b| {
                b.egg(v(0.0, y + 0.3, -0.04), v(1.5, 0.34, 1.42), s);
                b.rod(v(0.0, y + 0.06, 0.0), 1.13, 1.18, 0.14, 0.08, s).melt(0.08);
            });
            for i in 0..5 {
                let a = (i as f32 - 2.0) * 0.36;
                b.body(|b| {
                    b.ball(v(a.sin() * 1.17, y + 0.07, a.cos() * 1.17), 0.075, metal(0xf0bd42));
                });
            }
            b.body(|b| {
                b.limb(v(0.75, y + 0.36, 0.6), v(1.5, y + 1.35, 0.4), v(1.9, y + 0.74, -0.3), 0.1, 0.26, cloth(CREAM).like(FUR, 0xffffff, 1.4, 0.5, 2.0).fuzzy(1.4));
            });
        }
        "helmet" => {
            let s = plastic(or(0x6d7a4f)).rough(0.55);
            b.body(|b| {
                b.dome(v(0.0, y - 0.26, 0.0), Quat::IDENTITY, v(1.32, 1.12, 1.32), 0.2, 0.0, s);
                b.egg_turned(v(0.0, y - 0.05, 0.06), turn(4.0, 0.0, 0.0), v(1.48, 0.13, 1.52), s).melt(0.12);
            });
            for m in [-1.0f32, 1.0] {
                b.body(|b| {
                    b.limb(v(m * 1.16, y - 0.1, 0.2), v(m * 1.3, -0.4, 0.3), v(m * 0.5, -1.02, 0.66), 0.045, 0.045, plastic(0x4a3626));
                });
            }
        }
        "party" => {
            let s = plastic(or(0xf28c38)).like(SPOTS, CREAM, 3.6, 0.95, 0.0);
            b.body(|b| {
                b.rod_turned(v(0.1, y + 1.05, 0.0), turn(0.0, 0.0, -6.0), 0.62, 0.05, 0.72, 0.03, s);
            });
            b.body(|b| {
                b.ball(v(0.18, y + 1.8, 0.0), 0.17, cloth(YELLOW).fuzzy(1.6));
            });
        }
        "officer" => {
            let base = or(0x4d5b3f);
            // smooth cloth: threads would lie on the flat top like rings
            let s = cloth(base).like(PLASTER, pale(base, 0.14), 2.0, 0.4, 0.4);
            b.body(|b| {
                b.rod(v(0.0, y + 0.1, 0.0), 1.12, 1.16, 0.2, 0.05, cloth(deep(base, 0.3)));
                b.egg_turned(v(0.0, y + 0.48, 0.06), turn(-9.0, 0.0, 0.0), v(1.58, 0.33, 1.5), s).melt(0.12);
            });
            b.body(|b| {
                b.egg_turned(v(0.0, y - 0.08, 0.98), turn(24.0, 0.0, 0.0), v(0.86, 0.07, 0.52), bead(0x241c22));
            });
            b.body(|b| {
                b.limb(v(-0.82, y + 0.02, 0.86), v(0.0, y - 0.06, 1.5), v(0.82, y + 0.02, 0.86), 0.05, 0.05, metal(GOLD));
            });
            b.body(|b| {
                b.star(v(0.0, y + 0.42, 1.52), turn(-14.0, 0.0, 0.0), 0.25, 0.45, 0.06, metal(0xf0bd42));
            });
        }
        "headphones" => {
            let s = plastic(or(0x3a3a48)).rough(0.3);
            b.body(|b| {
                b.ring(v(0.0, 0.0, 0.0), turn(0.0, 0.0, 180.0), 1.26, 0.1, 80.0, s);
            });
            for m in [-1.0f32, 1.0] {
                b.body(|b| {
                    b.egg(v(m * 1.26, -0.06, 0.02), v(0.2, 0.4, 0.38), s);
                    b.egg(v(m * 1.42, -0.06, 0.02), v(0.1, 0.24, 0.22), plastic(RED)).melt(0.02);
                });
            }
        }
        "halo" => {
            let up = (now * 2.0).sin() * 0.05;
            b.body(|b| {
                b.at(v(0.0, y + 1.15 + up, 0.0), turn(78.0, 0.0, 0.0), Vec3::ONE, |b| {
                    b.ring(Vec3::ZERO, Quat::IDENTITY, 0.72, 0.075, 0.0, glow(YELLOW, 3.0));
                });
            });
        }
        _ => {}
    }
}
