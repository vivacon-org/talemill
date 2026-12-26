//! Faces of the toys: glossy bead eyes, small brows and a mouth that can do everything.
use crate::build::{Build, turn, v};
use crate::stuff::{self, Stuff, bead, deep, plastic};
use glam::{Quat, Vec3};
use studio_art::gfx::{lerp, rnd};

/// The head is an egg with these radii, melted together with a second one for the cheeks.
pub const HEAD: Vec3 = Vec3::new(1.12, 1.08, 1.02);
pub const CHEEKS: (Vec3, Vec3, f32) = (Vec3::new(0.0, -0.24, 0.12), Vec3::new(0.99, 0.72, 0.86), 0.4);
const INK: u32 = 0x1c1318;

/// How a face looks at one moment. All numbers can be mixed, so one face runs into the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Height of the eyes: 1 is normal, 0 is closed.
    pub open: f32,
    /// How much of the eye the upper lid hides, 0-1, and how slanted it is in degrees (more = angry).
    pub lid: f32,
    pub slant: f32,
    pub size: f32,
    /// Brows: how high, and how slanted.
    pub brow: f32,
    pub angle: f32,
    /// Mouth: half its width, how far open, how much it smiles, how crooked it is.
    pub wide: f32,
    pub mouth: f32,
    pub smile: f32,
    pub skew: f32,
    /// White ring around the eyes, teeth, cheeks, tongue: 0-1.
    pub white: f32,
    pub teeth: f32,
    pub blush: f32,
    pub tongue: f32,
    pub wave: f32,
}

const CALM: Face = Face { open: 1.0, lid: 0.0, slant: 0.0, size: 1.0, brow: 0.0, angle: 0.0, wide: 0.17, mouth: 0.0, smile: 0.25, skew: 0.0, white: 0.0, teeth: 0.0, blush: 0.25, tongue: 0.0, wave: 0.0 };

/// The faces of the script language.
pub fn face(name: &str) -> Face {
    let c = CALM;
    match name {
        "happy" => Face { smile: 1.0, wide: 0.24, mouth: 0.13, brow: 0.05, blush: 1.0, ..c },
        "grin" => Face { smile: 1.0, wide: 0.33, mouth: 0.2, teeth: 1.0, brow: 0.08, blush: 0.9, ..c },
        "smug" => Face { lid: 0.42, slant: -4.0, smile: 0.5, wide: 0.2, skew: 1.0, brow: 0.05, angle: 6.0, blush: 0.5, ..c },
        "proud" => Face { open: 0.0, smile: 0.9, wide: 0.22, brow: 0.12, angle: -6.0, blush: 0.9, ..c },
        "sus" => Face { lid: 0.52, slant: 7.0, smile: -0.1, wide: 0.15, skew: 0.4, brow: -0.07, angle: 9.0, blush: 0.0, ..c },
        "angry" => Face { lid: 0.34, slant: 24.0, smile: -0.9, wide: 0.2, brow: -0.11, angle: 25.0, blush: 0.4, ..c },
        "yell" => Face { lid: 0.24, slant: 24.0, smile: -0.3, wide: 0.27, mouth: 0.3, brow: -0.08, angle: 26.0, teeth: 0.5, blush: 0.6, ..c },
        "shock" => Face { size: 1.0, white: 1.0, smile: 0.0, wide: 0.14, mouth: 0.22, brow: 0.24, angle: -6.0, blush: 0.0, ..c },
        "worried" => Face { size: 0.92, white: 0.5, smile: -0.5, wide: 0.2, brow: 0.1, angle: -20.0, blush: 0.0, wave: 1.0, ..c },
        "sad" => Face { lid: 0.24, slant: -22.0, smile: -1.0, wide: 0.19, brow: 0.05, angle: -25.0, blush: 0.0, ..c },
        "tired" => Face { lid: 0.6, slant: -5.0, smile: -0.3, wide: 0.13, brow: -0.02, angle: -8.0, blush: 0.0, ..c },
        "sick" => Face { lid: 0.46, slant: -14.0, smile: -0.4, wide: 0.22, brow: 0.02, angle: -16.0, blush: 0.0, wave: 1.0, ..c },
        "crazy" => Face { white: 1.0, size: 0.85, smile: 1.0, wide: 0.36, mouth: 0.18, teeth: 1.0, brow: 0.16, angle: 14.0, ..c },
        "sleep" => Face { open: 0.0, smile: 0.0, wide: 0.07, mouth: 0.05, brow: 0.0, angle: -4.0, ..c },
        "dead" => Face { open: -1.0, smile: -0.2, wide: 0.2, brow: 0.02, angle: -8.0, blush: 0.0, tongue: 1.0, ..c },
        _ => c,
    }
}

impl Face {
    pub fn mix(a: Self, b: Self, k: f32) -> Self {
        let l = |x, y| lerp(x, y, k);
        Self {
            // crossed eyes cannot be half crossed
            open: if a.open < 0.0 || b.open < 0.0 { if k < 0.5 { a.open } else { b.open } } else { l(a.open, b.open) },
            lid: l(a.lid, b.lid),
            slant: l(a.slant, b.slant),
            size: l(a.size, b.size),
            brow: l(a.brow, b.brow),
            angle: l(a.angle, b.angle),
            wide: l(a.wide, b.wide),
            mouth: l(a.mouth, b.mouth),
            smile: l(a.smile, b.smile),
            skew: l(a.skew, b.skew),
            white: l(a.white, b.white),
            teeth: l(a.teeth, b.teeth),
            blush: l(a.blush, b.blush),
            tongue: l(a.tongue, b.tongue),
            wave: l(a.wave, b.wave),
        }
    }
    /// The mouth while somebody speaks: it follows a rhythm of its own, not the letters.
    pub fn speaking(mut self, now: f32, seed: u32) -> Self {
        let beat = (now * 9.0 + seed as f32 % 5.0).sin() * 0.5 + (now * 14.3 + 1.0).sin() * 0.3 + 0.35;
        let k = beat.clamp(0.0, 1.0);
        self.mouth = self.mouth.max(0.04) + k * 0.15;
        self.wide = (self.wide * (1.0 - 0.18 * k)).max(0.15);
        self.wave = 0.0;
        self
    }
    /// Everybody blinks, each at their own time.
    pub fn blinking(mut self, now: f32, seed: u32) -> Self {
        let c = (now + rnd(seed, 1) * 3.0) % 3.4;
        if self.open > 0.0 && c < 0.16 {
            self.open *= 1.0 - (c / 0.16 * std::f32::consts::PI).sin();
        }
        self
    }
}

/// The distance to two eggs (middle, radii) that melt together over k, as the shader measures it.
pub fn eggs(p: Vec3, one: (Vec3, Vec3), two: (Vec3, Vec3), k: f32) -> f32 {
    let egg = |q: Vec3, r: Vec3| {
        let (a, b) = ((q / r).length(), (q / (r * r)).length());
        a * (a - 1.0) / b.max(1e-5)
    };
    let (a, b) = (egg(p - one.0, one.1), egg(p - two.0, two.1));
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
/// The distance to the bare head.
fn skin_at(p: Vec3) -> f32 {
    eggs(p, (Vec3::ZERO, HEAD), (CHEEKS.0, CHEEKS.1), CHEEKS.2)
}

/// A point on the front of the head, in degrees to the side and up, and how it is turned there.
pub fn on_head(side: f32, up: f32, out: f32) -> (Vec3, Quat) {
    let (u, w) = (side.to_radians(), up.to_radians());
    let d = v(u.sin() * w.cos(), w.sin(), u.cos() * w.cos());
    // walk from outside to the skin
    let mut t = 1.7;
    for _ in 0..24 {
        t -= skin_at(d * t) * 0.9;
    }
    let p = d * t;
    let e = 0.01;
    let g = |a: Vec3| skin_at(p + a * e) - skin_at(p - a * e);
    let n = v(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(Vec3::Z);
    (p + n * out, Quat::from_rotation_y(n.x.atan2(n.z)) * Quat::from_rotation_x(-n.y.asin()))
}

/// What the face is made of.
pub struct Paints {
    pub skin: u32,
    pub hair: u32,
}

/// Cuts and colours that belong to the skin of the head; called inside the body of the head.
pub fn on_skin(b: &mut Build, f: &Face, p: &Paints) {
    for m in [-1.0f32, 1.0] {
        if f.blush > 0.03 {
            let (at, t) = on_head(m * 40.0, -19.0, 0.0);
            b.egg_turned(at, t, v(0.2, 0.13, 0.16), plastic(studio_art::gfx::mix(p.skin, 0xe8503c, 0.42 * f.blush.min(1.0)))).paint(0.07);
        }
    }
    if f.mouth > 0.03 {
        // an open mouth is a hole
        let (at, t) = on_head(f.skew * 4.0, -24.0, 0.02);
        let dark = plastic(0x4a141c).rough(0.6);
        if f.smile > 0.4 {
            let up = f.mouth * 0.62;
            b.dome(at + v(0.0, up, 0.0), t * turn(180.0, 0.0, 0.0), v(f.wide, f.mouth * 1.7, 0.3), 0.0, 0.0, dark).melt(0.03).cut();
        } else {
            b.egg_turned(at, t, v(f.wide * 0.92, f.mouth * 0.82, 0.3), dark).melt(0.03).cut();
        }
    }
}

/// Eyes, brows and what is in the mouth.
pub fn draw(b: &mut Build, f: &Face, p: &Paints, look: (f32, f32), crazy: bool) {
    let brow = stuff::hair(deep(p.hair, 0.35));
    for m in [-1.0f32, 1.0] {
        let (at, t) = on_head(m * 23.0 + look.0 * 4.0, -3.0 + look.1 * 5.0, -0.012);
        b.turned(at, t, |b| eye(b, f, m, if crazy && m > 0.0 { 1.45 } else { 1.0 }, look, p.skin));
        let (at, t) = on_head(m * 23.0 + look.0 * 3.0, 16.0 + f.brow * 52.0, 0.015);
        b.body(|b| {
            b.turned(at, t * turn(0.0, 0.0, f.angle * m), |b| {
                b.limb(v(-0.15, -0.015, -0.02), v(0.0, 0.05, 0.02), v(0.15, -0.015, -0.02), 0.038, 0.038, brow);
            });
        });
    }
    mouth(b, f);
}

/// One eye at the origin, looking at +z; m = -1 left, 1 right.
pub fn eye(b: &mut Build, f: &Face, m: f32, big: f32, look: (f32, f32), skin: u32) {
    let ink = bead(INK).gloss(0.9);
    if f.open < 0.0 {
        b.body(|b| {
            for q in [-1.0f32, 1.0] {
                b.drop(v(-0.11, -0.11 * q, 0.02), v(0.11, 0.11 * q, 0.02), 0.034, 0.034, ink);
            }
        });
        return;
    }
    if f.open < 0.22 {
        // closed: a small line, bent up when it is a happy one
        let up = if f.smile > 0.5 { 0.09 } else { -0.07 };
        b.body(|b| {
            b.limb(v(-0.14, -up * 0.4, 0.0), v(0.0, up, 0.05), v(0.14, -up * 0.4, 0.0), 0.03, 0.03, ink);
        });
        return;
    }
    let (rx, ry) = (0.155 * f.size * big, 0.19 * f.size * f.open.min(1.2) * big);
    if f.white > 0.05 {
        let k = f.white.min(1.0);
        b.body(|b| {
            b.egg(v(0.0, 0.0, -0.05), v(0.13 + 0.1 * k, 0.16 + 0.1 * k, 0.1) * v(big.sqrt(), big.sqrt(), 1.0), bead(0xfbf6ee).rough(0.2));
        });
    }
    let small = 1.0 - 0.38 * f.white;
    b.body(|b| {
        let out = 0.035 * f.white;
        b.egg(v(look.0 * 0.03, look.1 * 0.03, out), v(rx * small, ry * small, 0.075), ink);
        if f.lid > 0.02 {
            // the lid: what is above it is gone
            let edge = ry * (1.0 - 2.0 * f.lid);
            b.turned(v(0.0, edge, 0.0), turn(0.0, 0.0, f.slant * m), |b| {
                b.block(v(0.0, 0.3, 0.0), v(0.5, 0.3, 0.3), 0.0, Stuff::default()).cut();
            });
        }
    });
    if f.lid > 0.02 {
        let edge = ry * (1.0 - 2.0 * f.lid);
        b.body(|b| {
            b.turned(v(0.0, edge + 0.012, 0.0), turn(0.0, 0.0, f.slant * m), |b| {
                b.limb(v(-rx * 1.12, -0.02, 0.0), v(0.0, 0.03, 0.09), v(rx * 1.12, -0.02, 0.0), 0.03, 0.03, plastic(deep(skin, 0.2)));
            });
        });
    }
    // the small light that makes an eye alive
    if f.lid < 0.5 {
        b.body(|b| {
            b.ball(v(-rx * 0.34 * small, ry * (0.36 - f.lid * 0.9) * small, 0.066 + 0.035 * f.white), 0.034 * big.sqrt(), stuff::glow(0xffffff, 1.6));
        });
    }
}

fn mouth(b: &mut Build, f: &Face) {
    let ink = plastic(0x35141a).rough(0.4);
    let (at, t) = on_head(f.skew * 4.0, -24.0, 0.0);
    b.turned(at, t * turn(0.0, 0.0, f.skew * 9.0), |b| {
        if f.mouth <= 0.03 {
            let (w, s) = (f.wide, f.smile * 0.1);
            b.body(|b| {
                if f.wave > 0.4 {
                    b.limb(v(-w, 0.0, -0.01), v(-w * 0.5, 0.11, 0.02), v(0.0, 0.0, 0.02), 0.028, 0.028, ink);
                    b.limb(v(0.0, 0.0, 0.02), v(w * 0.5, -0.11, 0.02), v(w, 0.0, -0.01), 0.028, 0.028, ink).melt(0.02);
                } else {
                    b.limb(v(-w, s * 0.7, -0.02), v(0.0, -s * 1.3, 0.035), v(w, s * 0.7 + f.skew * 0.04, -0.02), 0.03, 0.03, ink);
                }
            });
        } else {
            let (up, down) = if f.smile > 0.4 { (f.mouth * 0.62, -f.mouth) } else { (f.mouth * 0.8, -f.mouth * 0.8) };
            if f.teeth > 0.1 {
                b.body(|b| {
                    let h = f.mouth * 0.3 * f.teeth;
                    b.block(v(0.0, up - h * 0.55, -0.1), v(f.wide * 0.86, h, 0.06), 0.03, bead(0xfbf6ee).rough(0.25));
                });
            }
            if f.mouth > 0.09 {
                b.body(|b| {
                    b.egg(v(0.0, down * 0.86, -0.12), v(f.wide * 0.6, f.mouth * 0.5, 0.13), plastic(0xe0565a).rough(0.3));
                });
            }
        }
        if f.tongue > 0.3 {
            b.body(|b| {
                b.drop(v(0.08, -0.01, 0.0), v(0.1, -0.16, 0.05), 0.07, 0.075, plastic(0xe8705f).rough(0.3));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_domain::catalog::FACES;

    #[test]
    fn every_face_of_the_language_is_its_own() {
        let all: Vec<Face> = FACES.iter().map(|f| face(f.0)).collect();
        for i in 0..all.len() {
            for j in 0..i {
                assert_ne!(all[i], all[j], "{} looks like {}", FACES[i].0, FACES[j].0);
            }
        }
    }

    #[test]
    fn a_blink_is_short_and_the_mouth_moves() {
        let closed = (0..340).filter(|i| CALM.blinking(*i as f32 * 0.01, 5).open < 0.5).count();
        assert!((4..20).contains(&closed), "{closed}");
        let open: Vec<f32> = (0..30).map(|i| CALM.speaking(i as f32 / 30.0, 1).mouth).collect();
        assert!(open.iter().copied().fold(0.0, f32::max) - open.iter().copied().fold(1.0, f32::min) > 0.1);
    }
}
