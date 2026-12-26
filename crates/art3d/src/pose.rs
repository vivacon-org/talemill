//! How a toy stands, sits, walks and waves. The body looks at the camera; +x is where it turns to.
use crate::build::v;
use glam::Vec3;
use std::f32::consts::TAU;
use studio_art::gfx::{lerp, wander};

/// Where hands and feet are, and how the body leans. All in the body's own lengths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub hl: Vec3,
    pub hr: Vec3,
    pub fl: Vec3,
    pub fr: Vec3,
    /// How far the elbows are pushed out (and down).
    pub el: Vec3,
    pub er: Vec3,
    /// Degrees: to the side, forward, and the head to the side and forward.
    pub lean: f32,
    pub bow: f32,
    pub tilt: f32,
    pub nod: f32,
    /// Turned towards where it looks, in degrees.
    pub yaw: f32,
    /// The body higher or lower than standing.
    pub up: f32,
    /// Lying down: degrees.
    pub roll: f32,
    /// Taller and thinner (more than 0) or flatter and wider.
    pub stretch: f32,
}

const OUT: Vec3 = Vec3::new(0.42, -0.12, 0.0);
const REST: Pose = Pose {
    hl: Vec3::new(-1.3, 1.3, 0.22),
    hr: Vec3::new(1.3, 1.3, 0.22),
    fl: Vec3::new(-0.44, 0.0, 0.05),
    fr: Vec3::new(0.44, 0.0, 0.05),
    el: OUT,
    er: OUT,
    lean: 0.0,
    bow: 0.0,
    tilt: 0.0,
    nod: 0.0,
    yaw: 16.0,
    up: 0.0,
    roll: 0.0,
    stretch: 0.0,
};

/// The pose with this name at a moment. "seed" gives everybody their own rhythm.
pub fn pose(name: &str, t: f32, seed: u32) -> Pose {
    let s = |f: f32| (t * f * TAU).sin();
    let r = REST;
    let mut p = match name {
        "hips" => Pose { hl: v(-0.98, 1.42, 0.42), hr: v(0.98, 1.42, 0.42), el: v(1.1, 0.0, -0.1), er: v(1.1, 0.0, -0.1), ..r },
        "point" => Pose { hr: v(1.98, 2.55 + s(0.9) * 0.05, 0.85), er: v(0.1, -0.1, 0.0), tilt: -3.0, yaw: 26.0, ..r },
        "pointup" => Pose { hr: v(1.32, 3.5 + s(1.2) * 0.06, 0.5), er: v(0.5, -0.3, 0.1), ..r },
        "up" | "cheer" => {
            let j = s(2.2).abs();
            Pose { hl: v(-1.5, 3.5 + s(2.2) * 0.12, 0.25), hr: v(1.5, 3.5 - s(2.2) * 0.12, 0.25), el: v(0.3, -0.2, 0.0), er: v(0.3, -0.2, 0.0), up: j * 0.4, stretch: j * 0.1 - 0.04, yaw: 6.0, ..r }
        }
        "panic" => Pose { hl: v(-1.36 + s(5.0) * 0.1, 3.2 + s(4.1) * 0.12, 0.6), hr: v(1.36 + s(5.3) * 0.1, 3.2 - s(4.4) * 0.12, 0.6), el: v(0.6, -0.3, 0.0), er: v(0.6, -0.3, 0.0), tilt: s(4.0) * 5.0, lean: s(2.6) * 3.0, yaw: 4.0, ..r },
        "shrug" => Pose { hl: v(-1.66, 2.25, 0.62), hr: v(1.66, 2.25, 0.62), el: v(0.35, -0.75, 0.0), er: v(0.35, -0.75, 0.0), tilt: -8.0, yaw: 6.0, ..r },
        "salute" => Pose { hr: v(1.0, 3.78, 0.86), er: v(1.15, 0.1, 0.1), tilt: -2.0, stretch: 0.03, ..r },
        "think" => Pose { hr: v(0.42, 2.5, 1.18), er: v(0.75, -0.5, 0.3), hl: v(0.42, 1.8, 1.02), el: v(0.5, -0.3, 0.5), tilt: 7.0, nod: 4.0, ..r },
        "facepalm" => Pose { hr: v(0.24, 3.28, 1.36), er: v(1.0, -0.25, 0.3), tilt: -7.0, nod: 14.0, yaw: 8.0, ..r },
        "cross" => Pose { hl: v(0.5, 1.92, 1.02), hr: v(-0.46, 2.08, 1.06), el: v(0.75, -0.25, 0.5), er: v(0.75, -0.25, 0.6), ..r },
        "hold" => Pose { hr: v(1.42, 2.0 + s(0.6) * 0.03, 0.85), er: v(0.25, -0.35, 0.0), ..r },
        "carry" => Pose { hr: v(0.72, 1.75, 1.14), hl: v(-0.6, 1.75, 1.14), er: v(0.7, -0.1, 0.2), el: v(0.7, -0.1, 0.2), yaw: 14.0, ..r },
        "present" => Pose { hr: v(1.86, 2.75, 0.55), hl: v(-1.86, 2.75, 0.55), er: v(0.2, -0.4, 0.0), el: v(0.2, -0.4, 0.0), yaw: 4.0, ..r },
        "give" => Pose { hr: v(1.76, 2.05, 1.0), er: v(0.1, -0.3, 0.0), lean: -4.0, bow: 5.0, yaw: 30.0, ..r },
        "drink" => Pose { hr: v(0.5, 2.85, 1.34), er: v(1.0, -0.3, 0.2), nod: -13.0, ..r },
        "reach" => Pose { hr: v(1.92, 2.75, 0.9), hl: v(0.74, 2.3, 1.24), er: v(0.1, -0.1, 0.0), el: v(-0.2, -0.2, 0.6), lean: -8.0, fr: v(0.66, 0.0, 0.2), yaw: 34.0, stretch: 0.05, ..r },
        "tap" => Pose { hr: v(1.5, 2.95 + s(2.4).max(-0.2) * 0.18, 0.75), er: v(0.5, -0.4, 0.0), yaw: 30.0, ..r },
        "wave" => Pose { hr: v(1.58 + s(2.0) * 0.22, 3.35 - s(2.0).abs() * 0.06, 0.4), er: v(0.45, -0.4, 0.0), tilt: -4.0 + s(1.0) * 2.0, yaw: 8.0, ..r },
        "write" => Pose { hr: v(0.62 + s(3.0) * 0.09, 1.86 + s(5.1) * 0.03, 1.16), hl: v(-0.3, 1.8, 1.12), er: v(0.8, -0.2, 0.2), el: v(0.8, -0.2, 0.2), nod: 12.0, ..r },
        "bow" => Pose { bow: 36.0, nod: 12.0, hl: v(-1.2, 1.2, -0.4), hr: v(0.3, 1.75, 1.05), er: v(0.8, 0.0, 0.3), yaw: 34.0, ..r },
        "sneak" => Pose { bow: 13.0, hl: v(-0.62, 2.3 + s(0.8) * 0.1, 1.2), hr: v(0.72, 2.3 - s(0.8) * 0.1, 1.2), el: v(0.7, -0.2, 0.0), er: v(0.7, -0.2, 0.0), fl: v(-0.44, (-s(0.8)).max(0.0) * 0.16, 0.05 + s(0.8) * 0.3), fr: v(0.44, s(0.8).max(0.0) * 0.16, 0.05 - s(0.8) * 0.3), up: -0.14, yaw: 46.0, ..r },
        "sit" => Pose { up: -0.72, fl: v(-0.54, 0.12, 1.0), fr: v(0.54, 0.12, 1.0), hl: v(-0.86, 1.1, 0.8), hr: v(0.86, 1.1, 0.8), yaw: 14.0, ..r },
        "kneel" => Pose { up: -0.66, fl: v(-0.46, 0.0, -0.4), fr: v(0.52, 0.0, 0.42), hl: v(-0.95, 1.15, 0.7), hr: v(0.8, 1.35, 1.0), bow: 9.0, yaw: 32.0, ..r },
        "lie" => Pose { roll: 86.0, hl: v(-1.2, 1.5, 0.3), hr: v(1.2, 1.5, 0.3), yaw: 0.0, ..r },
        "slump" => Pose { bow: 15.0, nod: 20.0, up: -0.12, hl: v(-1.02, 1.0, 0.75), hr: v(1.02, 1.0, 0.75), el: v(0.2, 0.1, 0.0), er: v(0.2, 0.1, 0.0), tilt: 5.0, stretch: -0.05, ..r },
        "strut" => Pose { hl: v(-0.98, 1.42, 0.42), hr: v(0.98, 1.42, 0.42), el: v(1.1, 0.0, -0.1), er: v(1.1, 0.0, -0.1), up: s(1.0).abs() * 0.08, tilt: s(1.0) * 5.0, lean: s(1.0) * 2.5, nod: -5.0, ..r },
        "walk" | "run" | "limp" => going(name, t, seed),
        _ => r,
    };
    if !matches!(name, "walk" | "run" | "limp" | "lie") {
        // nobody stands like a stone: they breathe and shift a little
        let breath = (t * 0.45 * TAU + seed as f32 % 6.0).sin();
        p.stretch += breath * 0.012;
        p.hl.y += breath * 0.025;
        p.hr.y += breath * 0.025;
        p.tilt += wander(seed, t * 0.5) * 2.0;
        p.lean += wander(seed ^ 77, t * 0.35) * 0.9;
    }
    p
}

fn going(name: &str, t: f32, seed: u32) -> Pose {
    let run = name == "run";
    let f = if run { 2.3 } else if name == "limp" { 1.0 } else { 1.35 };
    let a = t * f * TAU + (seed % 7) as f32;
    let (step, lift) = if run { (0.95, 0.62) } else { (0.55, 0.3) };
    let up = |c: f32| c.max(0.0) * lift;
    // the body is lowest when both feet are on the ground, and gets flat there
    let high = a.cos().abs();
    let swing = if run { 0.95 } else { 0.55 };
    let hand = if run { 1.95 } else { 1.38 };
    Pose {
        fl: v(-0.36, up(a.cos()), a.sin() * step),
        fr: v(0.36, up(-a.cos()), -a.sin() * step),
        hl: v(-1.12, hand - a.sin() * 0.2, 0.2 - a.sin() * swing),
        hr: v(1.12, hand + a.sin() * 0.2, 0.2 + a.sin() * swing),
        el: v(0.45, if run { -0.55 } else { -0.1 }, -0.35),
        er: v(0.45, if run { -0.55 } else { -0.1 }, -0.35),
        bow: if run { 13.0 } else if name == "limp" { 12.0 + a.sin() * 5.0 } else { 4.0 },
        lean: a.sin() * if run { 2.0 } else { 3.5 },
        tilt: if name == "limp" { a.sin() * 10.0 } else { -a.sin() * 2.5 },
        yaw: 58.0,
        up: (high - 0.4) * if run { 0.3 } else { 0.13 },
        stretch: (high - 0.55) * if run { 0.13 } else { 0.07 },
        ..REST
    }
}

impl Pose {
    pub fn mix(a: Self, b: Self, k: f32) -> Self {
        let l = |x: f32, y: f32| lerp(x, y, k);
        Self {
            hl: a.hl.lerp(b.hl, k),
            hr: a.hr.lerp(b.hr, k),
            fl: a.fl.lerp(b.fl, k),
            fr: a.fr.lerp(b.fr, k),
            el: a.el.lerp(b.el, k),
            er: a.er.lerp(b.er, k),
            lean: l(a.lean, b.lean),
            bow: l(a.bow, b.bow),
            tilt: l(a.tilt, b.tilt),
            nod: l(a.nod, b.nod),
            yaw: l(a.yaw, b.yaw),
            up: l(a.up, b.up),
            roll: l(a.roll, b.roll),
            stretch: l(a.stretch, b.stretch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_domain::catalog::POSES;

    #[test]
    fn every_pose_of_the_language_is_its_own() {
        // at 0.3 s even the moving ones are somewhere else than standing still
        let all: Vec<Pose> = POSES.iter().map(|p| pose(p.0, 0.3, 4)).collect();
        for i in 0..all.len() {
            for j in 0..i {
                assert_ne!(all[i], all[j], "{} looks like {}", POSES[i].0, POSES[j].0);
            }
        }
    }

    #[test]
    fn hands_stay_where_an_arm_can_reach() {
        for (name, _) in POSES {
            for i in 0..40 {
                let p = pose(name, i as f32 * 0.07, 3);
                for (h, x) in [(p.hl, -0.8), (p.hr, 0.8)] {
                    let far = h.distance(v(x, 2.15, 0.0));
                    assert!(far < 2.0, "{name}: {far}");
                }
                assert!(p.fl.y >= 0.0 && p.fr.y >= 0.0, "{name}: a foot is under the ground");
            }
        }
    }
}
