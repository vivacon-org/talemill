//! The face of the drawn people. Nothing sticks out but the nose: eyes, brows and mouth are painted on the
//! skin, as on the figures of a drawn film. The moods are those of the toys (face.rs), so every script works.
use crate::build::{Build, turn, v};
use crate::face::Face;
use crate::stuff::*;
use glam::{Quat, Vec3};
use studio_art::gfx::mix;

/// The skull, the lower face and the chin: middle, radii.
const SKULL: (Vec3, Vec3) = (Vec3::new(0.0, 0.06, 0.0), Vec3::new(0.64, 0.64, 0.65));
const JAW: (Vec3, Vec3) = (Vec3::new(0.0, -0.18, 0.1), Vec3::new(0.5, 0.42, 0.49));
const CHIN: (Vec3, Vec3, f32, f32) = (Vec3::new(0.0, -0.3, 0.2), Vec3::new(0.0, -0.53, 0.35), 0.26, 0.11);
/// Height of the eyes and of the mouth, and how far the eyes are from the middle.
const EYES: f32 = -0.09;
const MOUTH: f32 = -0.4;
const APART: f32 = 0.262;

/// The bare head, its middle at the origin.
pub fn skull(b: &mut Build, skin: Stuff) {
    b.egg(SKULL.0, SKULL.1, skin).melt(0.05);
    b.egg(JAW.0, JAW.1, skin).melt(0.16);
    b.drop(CHIN.0, CHIN.1, CHIN.2, CHIN.3, skin).melt(0.16);
    for m in [-1.0f32, 1.0] {
        b.egg_turned(v(m * 0.635, -0.1, -0.04), turn(0.0, m * 24.0, m * -8.0), v(0.06, 0.15, 0.1), skin).melt(0.05);
    }
    b.egg(at(0.0, -0.235) + v(0.0, 0.0, 0.0), v(0.034, 0.05, 0.05), skin).melt(0.07);
}

/// The point of the skin in front of this place of the face.
pub fn at(x: f32, y: f32) -> Vec3 {
    let mut p = v(x, y, 1.3);
    for _ in 0..24 {
        let two = crate::face::eggs(p, SKULL, JAW, 0.16);
        let chin = p.distance(CHIN.0.lerp(CHIN.1, ((p.y - CHIN.0.y) / (CHIN.1.y - CHIN.0.y)).clamp(0.0, 1.0))) - CHIN.3 - 0.06;
        p.z -= two.min(chin).max(-0.2) * 0.85;
    }
    // beside the head there is no skin
    p.z = p.z.max(0.12);
    p
}

/// A line on the skin through three places; thick at the first end and at the second one.
fn line(b: &mut Build, p: [(f32, f32); 3], r1: f32, r2: f32, s: Stuff) {
    let [a, m, c] = p.map(|p| at(p.0, p.1));
    // the curve runs through the middle one
    b.limb(a, m * 2.0 - (a + c) * 0.5, c, r1, r2, s).paint(0.006);
}
/// A spot on the skin: an egg that goes deep, so the curve of the head does not cut it.
fn spot(b: &mut Build, x: f32, y: f32, tilt: f32, rx: f32, ry: f32, soft: f32, s: Stuff) {
    let p = at(x, y);
    b.egg_turned(p, Quat::from_rotation_z(tilt.to_radians()), v(rx, ry, 0.34), s).paint(soft);
}

pub struct Paints {
    pub skin: u32,
    pub hair: u32,
    pub iris: u32,
}

/// Everything on the skin; called inside the body of the head, after the skull.
pub fn draw(b: &mut Build, f: &Face, p: &Paints, look: (f32, f32), crazy: bool) {
    let shade = inked(mix(p.skin, 0xa8405a, 0.42));
    if f.blush > 0.03 {
        for m in [-1.0f32, 1.0] {
            spot(b, m * 0.37, -0.27, 0.0, 0.11, 0.055, 0.05, drawn(mix(p.skin, 0xff5a5a, 0.5 * f.blush.min(1.0))).soft(1.0));
        }
    }
    for m in [-1.0f32, 1.0] {
        eye(b, f, p, m, if crazy && m > 0.0 { 1.22 } else { 1.0 }, look);
        // the brow
        let (x, y) = (m * APART, EYES + 0.29 + f.brow * 0.3);
        let (s, c) = (f.angle * m).to_radians().sin_cos();
        let to = |dx: f32, dy: f32| (x + dx * c - dy * s, y + dx * s + dy * c);
        line(b, [to(-m * 0.14, -0.012), to(0.0, 0.022), to(m * 0.15, -0.02)], 0.03, 0.016, inked(deep(p.hair, 0.35)));
    }
    // the shadow under the nose
    line(b, [(-0.018, -0.285), (0.0, -0.29), (0.022, -0.283)], 0.012, 0.01, shade);
    mouth(b, f, p);
}

/// A doctor's mask: cloth over nose and mouth, so that the eyes stay free.
pub fn mask(b: &mut Build) {
    let cloth = 0xcfe6ee;
    for m in [-1.0f32, 1.0] {
        line(b, [(m * 0.36, -0.3), (m * 0.5, -0.2), (m * 0.6, -0.1)], 0.012, 0.012, drawn(0xf4fbff));
    }
    b.block(v(0.0, -0.44, 0.6), v(0.42, 0.17, 0.7), 0.1, drawn(cloth)).paint(0.004);
    for y in [-0.39, -0.47] {
        line(b, [(-0.3, y + 0.015), (0.0, y - 0.01), (0.3, y + 0.015)], 0.007, 0.007, inked(deep(cloth, 0.25)));
    }
}

fn eye(b: &mut Build, f: &Face, p: &Paints, m: f32, big: f32, look: (f32, f32)) {
    let lash = inked(deep(p.hair, 0.72));
    let x0 = m * APART;
    if f.open < 0.0 {
        for q in [-1.0f32, 1.0] {
            line(b, [(x0 - 0.12, EYES - 0.12 * q), (x0, EYES), (x0 + 0.12, EYES + 0.12 * q)], 0.026, 0.026, lash);
        }
        return;
    }
    if f.open < 0.22 {
        // closed: bent up when it is a happy one
        let up = if f.smile > 0.5 { 0.085 } else { -0.055 };
        line(b, [(x0 - 0.155, EYES - 0.03 - up * 0.5), (x0, EYES - 0.03 + up * 0.6), (x0 + 0.155, EYES - 0.03 - up * 0.5)], 0.03, 0.03, lash);
        return;
    }
    let wide = 1.0 + 0.1 * f.white;
    let (rx, ry) = (0.166 * f.size * big * wide, 0.205 * f.size * f.open.min(1.2) * big * wide);
    spot(b, x0, EYES, m * -4.0, rx, ry, 0.006, inked(0xfbf7ff));
    // a shadow of the lid on the white
    spot(b, x0, EYES + ry * 0.86, 0.0, rx * 1.05, ry * 0.42, 0.02, inked(0xc9c4e6));
    let small = 1.0 - 0.42 * f.white;
    let (ix, iy) = (x0 + look.0 * 0.05 - m * 0.012, EYES + look.1 * 0.04 - 0.004);
    let (jx, jy) = (rx * 0.78 * small, ry * 0.9 * small);
    spot(b, ix, iy, 0.0, jx, jy, 0.006, inked(deep(p.iris, 0.62)));
    spot(b, ix, iy - jy * 0.2, 0.0, jx * 0.82, jy * 0.72, 0.03, inked(p.iris));
    spot(b, ix, iy - jy * 0.52, 0.0, jx * 0.56, jy * 0.34, 0.04, inked(pale(p.iris, 0.55)));
    spot(b, ix, iy + jy * 0.06, 0.0, jx * 0.4, jy * 0.42, 0.006, inked(0x1a1020));
    // two lights make it alive
    spot(b, ix - jx * 0.4, iy + jy * 0.42, 14.0, jx * 0.34, jy * 0.27, 0.004, inked(0xffffff).shines(0.5));
    spot(b, ix + jx * 0.42, iy - jy * 0.42, 0.0, jx * 0.15, jy * 0.12, 0.004, inked(0xffffff).shines(0.3));
    let (s, c) = (f.slant * 0.7 * m).to_radians().sin_cos();
    let edge = EYES + ry * (1.0 - 2.0 * f.lid);
    let to = |dx: f32, dy: f32| (x0 + dx * c - dy * s, edge + dx * s + dy * c);
    if f.lid > 0.02 {
        // the lid is skin again
        let q = to(0.0, 0.3);
        b.block_turned(at(x0, EYES) + v(q.0 - x0, q.1 - EYES, 0.0), Quat::from_rotation_z((f.slant * 0.7 * m).to_radians()), v(rx * 1.25, 0.3, 0.3), 0.0, drawn(p.skin).soft(1.0)).paint(0.004);
    }
    let low = if f.lid > 0.02 { 0.02 } else { ry * 0.34 };
    let out = m * rx * 1.12;
    // thin towards the nose: a thick end there looks like an angry brow
    line(b, [to(-out * 0.86, -low * 0.72), to(0.0, 0.012), to(out, -low * 0.9)], 0.01, 0.036, lash);
    // the outer corner runs out in a point
    line(b, [to(out * 0.9, -low * 0.8), to(out * 1.12, -low * 0.8 + 0.012), to(out * 1.3, -low * 0.55 + 0.03)], 0.03, 0.006, lash);
    line(b, [(x0 - rx * 0.6, EYES - ry * 0.94), (x0, EYES - ry * 1.03), (x0 + rx * 0.6, EYES - ry * 0.94)], 0.008, 0.008, inked(mix(p.skin, deep(p.hair, 0.6), 0.6)));
    // the fold over the lid
    line(b, [to(-out * 0.62, 0.05 - low * 0.35), to(0.0, 0.068), to(out * 0.8, 0.05 - low * 0.4)], 0.007, 0.007, inked(mix(p.skin, 0x7a2c40, 0.45)));
}

fn mouth(b: &mut Build, f: &Face, p: &Paints) {
    let ink = inked(mix(p.skin, 0x5a1424, 0.78));
    let x = f.skew * 0.05;
    if f.mouth <= 0.03 {
        let (w, s) = (f.wide * 0.62, f.smile * 0.05);
        if f.wave > 0.4 {
            line(b, [(x - w, MOUTH), (x - w * 0.5, MOUTH + 0.03), (x, MOUTH)], 0.013, 0.013, ink);
            line(b, [(x, MOUTH), (x + w * 0.5, MOUTH - 0.03), (x + w, MOUTH)], 0.013, 0.013, ink);
        } else {
            line(b, [(x - w, MOUTH + s * 0.7), (x, MOUTH - s * 0.6), (x + w, MOUTH + s * 0.7 + f.skew * 0.03)], 0.013, 0.013, ink);
        }
    } else {
        let (w, h) = (f.wide * 0.68, f.mouth * 0.72);
        let dark = inked(0x5c1526);
        let smile = f.smile > 0.4;
        let mid = at(x, MOUTH);
        if smile {
            let up = MOUTH + h * 0.42;
            b.dome(v(x, up, mid.z), turn(180.0, 0.0, 0.0), v(w + 0.012, h * 1.55, 0.3), 0.0, 0.0, ink).paint(0.005);
            b.dome(v(x, up - 0.008, mid.z), turn(180.0, 0.0, 0.0), v(w, h * 1.45, 0.3), 0.0, 0.0, dark).paint(0.004);
            b.egg(v(x, up - h * 1.2, mid.z), v(w * 0.55, h * 0.5, 0.3), inked(0xf0707a)).paint(0.006);
            if f.teeth > 0.1 {
                b.block(v(x, up - h * 0.2, mid.z), v(w * 0.84, h * 0.2 * f.teeth, 0.3), 0.0, inked(0xfdfaff)).paint(0.004);
            }
        } else {
            b.egg(mid, v(w * 0.92 + 0.012, h + 0.012, 0.3), ink).paint(0.005);
            b.egg(mid, v(w * 0.92, h, 0.3), dark).paint(0.004);
            b.egg(mid - v(0.0, h * 0.62, 0.0), v(w * 0.5, h * 0.34, 0.3), inked(0xf0707a)).paint(0.006);
            if f.teeth > 0.1 {
                b.block(mid + v(0.0, h * 0.66, 0.0), v(w * 0.6, h * 0.16, 0.3), 0.0, inked(0xfdfaff)).paint(0.004);
            }
        }
    }
    if f.tongue > 0.3 {
        spot(b, x + 0.05, MOUTH - 0.05, 0.0, 0.045, 0.07, 0.005, inked(0xf0707a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_lies_on_the_head() {
        for (x, y) in [(0.0, EYES), (APART, EYES), (APART + 0.17, EYES), (0.0, MOUTH), (0.0, 0.3)] {
            let p = at(x, y);
            assert!(p.z > 0.35 && p.z < 0.72, "{x} {y}: {p}");
        }
    }
}
