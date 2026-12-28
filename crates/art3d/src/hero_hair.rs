//! Hair of the drawn people: a cap and locks that end in points. The middle of the head is the origin.
use crate::build::{Build, turn, v};
use crate::stuff::{Stuff, plastic, strand};
use glam::{Quat, Vec3};

/// Hats are made for the heads of the toys; so much smaller they fit here.
pub const HAT: f32 = 0.625;

/// A lock: where it grows, where it bends to, its end, how thick it is.
type Lock = (Vec3, Vec3, Vec3, f32);

pub fn hair(b: &mut Build, style: &str, color: u32, hat: bool, now: f32) {
    let h = strand(color);
    if style == "bald" {
        return;
    }
    // locks in front of each other look like hair only with lines between them, so they are several bodies
    let under = |b: &mut Build| {
        if hat {
            b.block(v(0.0, 0.31 + 0.7, 0.0), v(2.0, 0.68, 2.0), 0.0, Stuff::default()).cut();
        }
    };
    let part = |b: &mut Build, locks: &[Lock]| {
        b.body(|b| {
            for (from, bend, to, r) in locks {
                // broad almost to the end, then a point: two tubes make one lock
                let pull = *bend * 2.0 - (*from + *to) * 0.5;
                let on = |k: f32| from.lerp(pull, k).lerp(pull.lerp(*to, k), k);
                b.limb(*from, pull, *to, *r, 0.012, h).melt(0.025);
                b.limb(on(0.3), on(0.55), on(0.86), r * 0.78, r * 0.2, h).melt(0.05);
            }
            under(b);
        });
    };
    let cap = |b: &mut Build, tilt: f32, cut: f32| {
        b.body(|b| {
            b.dome(v(0.0, 0.1, -0.05), turn(tilt, 0.0, 0.0), v(0.71, 0.72, 0.72), cut, 0.0, h);
            under(b);
        });
    };
    let both = |l: &[Lock]| -> Vec<Lock> { l.iter().flat_map(|(a, m, c, r)| [1.0f32, -1.0].map(|s| (v(a.x * s, a.y, a.z), v(m.x * s, m.y, m.z), v(c.x * s, c.y, c.z), *r))).collect() };
    // loose hair is never quite still
    let sway = |i: f32| (now * 1.3 + i * 1.7).sin() * 0.035;
    let burns = both(&[(v(0.58, 0.3, 0.2), v(0.69, 0.0, 0.3), v(0.57, -0.42, 0.36), 0.12)]);
    let parted: &[Lock] = &[
        (v(-0.1, 0.7, 0.16), v(-0.44, 0.52, 0.5), v(-0.6, 0.02, 0.42), 0.21),
        (v(-0.06, 0.72, 0.2), v(-0.32, 0.52, 0.62), v(-0.44, 0.1, 0.6), 0.19),
        (v(-0.02, 0.73, 0.2), v(-0.14, 0.54, 0.7), v(-0.2, 0.17, 0.7), 0.18),
        (v(0.04, 0.73, 0.2), v(0.1, 0.55, 0.71), v(0.06, 0.2, 0.72), 0.17),
        (v(0.08, 0.73, 0.2), v(0.28, 0.54, 0.66), v(0.34, 0.14, 0.65), 0.19),
        (v(0.12, 0.7, 0.16), v(0.46, 0.5, 0.5), v(0.6, 0.02, 0.42), 0.21),
    ];
    match style {
        "thin" => b.body(|b| {
            for m in [-1.0f32, 1.0] {
                b.egg(v(m * 0.61, 0.02, -0.16), v(0.1, 0.24, 0.32), h);
            }
            b.egg(v(0.0, -0.1, -0.5), v(0.5, 0.34, 0.2), h).melt(0.12);
        }),
        "side" => {
            cap(b, -16.0, 0.02);
            part(b, &[
                (v(0.34, 0.66, 0.16), v(0.2, 0.64, 0.7), v(-0.3, 0.2, 0.68), 0.21),
                (v(0.3, 0.7, 0.1), v(-0.1, 0.72, 0.62), v(-0.56, 0.12, 0.5), 0.22),
                (v(0.36, 0.64, 0.2), v(0.34, 0.5, 0.66), v(0.12, 0.22, 0.71), 0.15),
                (v(0.38, 0.62, 0.16), v(0.56, 0.44, 0.48), v(0.58, 0.08, 0.44), 0.16),
            ]);
            part(b, &burns);
        }
        "slick" => {
            cap(b, -34.0, 0.04);
            let all: Vec<Lock> = (0..5).map(|i| (i as f32 - 2.0) * 0.21).map(|x| (v(x, 0.5 - x * x * 0.4, 0.52), v(x * 1.15, 0.88 - x * x * 0.4, 0.08), v(x * 1.2, 0.36, -0.86 - 0.04 * (x * 9.0).sin()), 0.13)).collect();
            part(b, &all);
        }
        "bowl" => {
            cap(b, -10.0, 0.0);
            let all: Vec<Lock> = (0..9).map(|i| (i as f32 - 4.0) * 21.0).map(|a| a.to_radians().sin_cos()).map(|(s, c)| (v(s * 0.34, 0.66, c * 0.3), v(s * 0.74, 0.48, c * 0.74), v(s * 0.72, 0.13, c * 0.73), 0.17)).collect();
            part(b, &all);
        }
        "bun" => {
            cap(b, -16.0, 0.0);
            b.body(|b| {
                b.ball(v(0.0, 0.86, -0.34), 0.29, h);
                b.limb(v(0.1, 0.96, -0.2), v(0.42, 1.14, -0.4), v(0.12, 0.74, -0.62), 0.09, 0.03, h).melt(0.03);
                under(b);
            });
            if !hat {
                b.body(|b| {
                    b.at(v(0.0, 0.7, -0.26), turn(64.0, 0.0, 0.0), Vec3::ONE, |b| {
                        b.ring(Vec3::ZERO, Quat::IDENTITY, 0.2, 0.05, 0.0, plastic(0xd1495b));
                    });
                });
            }
            part(b, parted);
            part(b, &both(&[(v(0.56, 0.24, 0.24), v(0.7 , -0.2, 0.34), v(0.56 + sway(0.0), -0.72, 0.3), 0.085)]));
        }
        "long" | "wavy" => {
            let w = if style == "wavy" { 0.13 } else { 0.0 };
            b.body(|b| {
                // the back of the hair falls to the shoulder blades
                b.dome(v(0.0, 0.1, -0.05), turn(-14.0, 0.0, 0.0), v(0.72, 0.73, 0.73), -0.04, 0.0, h);
                b.limb(v(0.0, 0.3, -0.4), v(0.0, -0.5, -0.85), v(sway(1.0), -1.5, -0.52), 0.52, 0.2, h).melt(0.1);
                for m in [-1.0f32, 1.0] {
                    b.limb(v(m * 0.46, 0.2, -0.24), v(m * (0.84 + w), -0.5, -0.5), v(m * (0.4 + w) + sway(m), -1.46, -0.4), 0.3, 0.03, h).melt(0.08);
                }
                under(b);
            });
            part(b, parted);
            let side = both(&[(v(0.57, 0.26, 0.2), v(0.72 + w, -0.3, 0.32), v(0.56 - w * 0.6, -1.0, 0.3), 0.13), (v(0.62, 0.2, 0.02), v(0.78 - w, -0.4, 0.06), v(0.64 + w, -1.28, 0.1), 0.15)]);
            part(b, &side.iter().enumerate().map(|(i, l)| (l.0, l.1, l.2 + v(sway(i as f32), 0.0, 0.0), l.3)).collect::<Vec<_>>());
        }
        "curly" => {
            cap(b, -14.0, 0.02);
            for (n, r) in [(0, 0.24f32), (1, 0.21)] {
                b.body(|b| {
                    for i in (n..24).step_by(2) {
                        let k = (i as f32 + 0.5) / 24.0;
                        let (up, a) = (1.0 - k * 1.02, i as f32 * 2.4);
                        let q = (1.0 - up * up).max(0.0).sqrt();
                        let p = turn(-26.0, 0.0, 0.0) * v(q * a.cos() * 0.72, up * 0.7 + 0.1, q * a.sin() * 0.7 - 0.04);
                        b.ball(p, r, h).melt(0.03);
                    }
                    under(b);
                });
            }
        }
        "wild" => {
            cap(b, -14.0, 0.0);
            let all: Vec<Lock> = (0..17).map(|i| {
                let k = (i as f32 + 0.5) / 17.0;
                let (up, a) = (1.0 - k * 0.86, i as f32 * 2.4 + 0.4);
                let q = (1.0 - up * up).max(0.0).sqrt();
                let d = turn(-30.0, 0.0, 0.0) * v(q * a.cos(), up, q * a.sin());
                let end = d * (0.98 + 0.12 * (i % 3) as f32) + v(0.0, 0.24, -0.08);
                (d * 0.42, d * 0.84 - v(0.0, 0.05, 0.0), end, 0.34)
            }).collect();
            part(b, &all);
            part(b, &[
                (v(-0.16, 0.68, 0.14), v(-0.5, 0.52, 0.5), v(-0.68, -0.02, 0.42), 0.23),
                (v(-0.12, 0.72, 0.18), v(-0.36, 0.56, 0.64), v(-0.48, 0.05, 0.62), 0.21),
                (v(-0.04, 0.74, 0.2), v(-0.14, 0.58, 0.74), v(-0.22, 0.09, 0.72), 0.2),
                (v(0.04, 0.74, 0.2), v(0.1, 0.58, 0.75), v(0.08, 0.15, 0.74), 0.19),
                (v(0.12, 0.72, 0.18), v(0.34, 0.56, 0.65), v(0.4, 0.07, 0.65), 0.21),
                (v(0.16, 0.68, 0.14), v(0.5, 0.52, 0.5), v(0.68, -0.04, 0.4), 0.23),
            ]);
            part(b, &burns);
        }
        _ => {
            cap(b, -14.0, 0.0);
            part(b, &both(&[
                (v(0.3, 0.6, -0.2), v(0.62, 0.72, -0.24), v(0.86, 0.36, -0.36), 0.22),
                (v(0.4, 0.3, -0.34), v(0.72, 0.2, -0.42), v(0.8, -0.24, -0.42), 0.22),
                (v(0.2, 0.2, -0.5), v(0.34, 0.0, -0.76), v(0.34, -0.5, -0.62), 0.24),
            ]));
            part(b, &[
                (v(-0.16, 0.7, 0.12), v(-0.48, 0.54, 0.5), v(-0.64, 0.0, 0.4), 0.22),
                (v(-0.14, 0.73, 0.16), v(-0.38, 0.56, 0.62), v(-0.42, 0.1, 0.62), 0.2),
                (v(-0.1, 0.74, 0.18), v(-0.2, 0.57, 0.72), v(-0.2, 0.15, 0.71), 0.19),
                (v(-0.06, 0.74, 0.18), v(0.04, 0.58, 0.74), v(0.06, 0.12, 0.73), 0.19),
                (v(0.0, 0.73, 0.16), v(0.28, 0.58, 0.66), v(0.36, 0.13, 0.65), 0.2),
                (v(0.08, 0.7, 0.12), v(0.48, 0.55, 0.5), v(0.62, 0.02, 0.42), 0.22),
            ]);
            part(b, &burns);
            if !hat {
                // one lock never lies flat
                part(b, &[(v(0.0, 0.74, -0.1), v(0.04, 1.0, -0.12), v(0.24 + sway(0.0), 1.06, -0.02), 0.07)]);
            }
        }
    }
}
