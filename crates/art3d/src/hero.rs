//! The people of the drawn look: slim, four heads tall, with elbows and knees. They read the same options
//! as the toys (toy.rs) and stand as high, so a script, a speech bubble and the camera fit both.
use crate::build::{Build, turn, v};
use crate::hero_face::{self, Paints};
use crate::hero_hair::{self, HAT};
use crate::hats;
use crate::pose::Pose;
use crate::stuff::*;
use crate::toy::{Hands, Person};
use glam::{Affine3A, Vec3};
use studio_art::gfx::{BLUE, CREAM, RED, YELLOW, mix};

const HIP: f32 = 1.74;
const SHOULDER: Vec3 = Vec3::new(0.42, 2.79, 0.0);
const NECK: f32 = 3.12;
/// The middle of the head over the neck.
const HEAD_UP: f32 = 0.72;
const ARM: f32 = 0.7;
const LEG: f32 = 0.83;
const GOLD: u32 = 0xf2b83c;
/// Eyes have colours of their own; the hair decides, so somebody always has the same.
const EYES: [u32; 6] = [0x3f7fd8, 0x2f9c7a, 0xa8602c, 0x8a55c8, 0xd08a2a, 0x7a4a34];

/// Two bones of the same length: where the joint is. "to" says on which side.
fn joint(a: Vec3, b: Vec3, bone: f32, to: Vec3) -> Vec3 {
    let d = b - a;
    let far = d.length().clamp(0.05, bone * 1.999);
    let along = d.normalize_or(Vec3::Y);
    let side = (to - along * to.dot(along)).normalize_or(Vec3::Z);
    a + along * far * 0.5 + side * (bone * bone - far * far * 0.25).max(0.0).sqrt()
}
/// As far as the bones reach.
fn within(a: Vec3, b: Vec3, most: f32) -> Vec3 {
    a + (b - a).clamp_length_max(most)
}

impl Person {
    fn slim(&self) -> f32 {
        1.0 + (self.fat - 1.0) * 0.8
    }
    /// The hand of a toy, for arms and shoulders of this body. m = -1 left, 1 right.
    fn hand(&self, h: Vec3, m: f32) -> Vec3 {
        let d = h - v(0.74 * m, 2.12, 0.02);
        let hangs = (-d.y / 0.8).clamp(0.0, 1.0);
        let s = v(SHOULDER.x * m * self.slim(), SHOULDER.y, SHOULDER.z);
        let to = v(d.x * (0.68 - 0.3 * hangs), d.y * if d.y < 0.0 { 1.5 } else { 0.76 }, d.z * 0.74);
        within(s, s + to, ARM * 1.97)
    }

    /// Builds the body with the feet at the origin of the current place.
    pub fn draw_slim(&self, b: &mut Build) -> Hands {
        if self.wear == "creature" {
            // round as it is, it would be a giant among slim people
            let mut hands = None;
            b.at(Vec3::ZERO, turn(0.0, 0.0, 0.0), Vec3::splat(0.78), |b| hands = Some(self.draw(b)));
            return hands.expect("just drawn");
        }
        // clear light skin in a clear light; dark skin stays as dark as it is
        let [r, g, l] = [16, 8, 0].map(|s| (self.skin >> s & 255) as f32 / 255.0);
        let light = r * 0.3 + g * 0.59 + l * 0.11;
        Person { skin: mix(self.skin, 0xffe4d4, (light * light * 1.15 - 0.12).clamp(0.0, 0.6)), ..self.clone() }.slim_body(b)
    }
    fn slim_body(&self, b: &mut Build) -> Hands {
        let p = &self.pose;
        let q = p.stretch * 0.6;
        let lying = p.roll / 86.0;
        let mut hands = Hands { left: b.place(), right: b.place() };
        let place = v(lying * 2.2, lying * 0.55 - if self.bust { 1.75 } else { 0.0 }, 0.0);
        b.at(place, turn(0.0, p.yaw * (1.0 - lying) * 0.9, p.roll), v(1.0 - q * 0.5, 1.0 + q, 1.0 - q * 0.5), |b| {
            // the lower the toy sits, the more these long legs must bend
            let hip = v(0.0, HIP + p.up * if p.up < 0.0 { 1.85 } else { 1.1 }, 0.0);
            if !self.bust {
                self.long_legs(b, hip, p);
            }
            let bent = turn(p.bow, 0.0, p.lean);
            b.turned(hip, bent, |b| {
                b.moved(v(0.0, -HIP, 0.0), |b| {
                    let back = bent.inverse();
                    let own = |h: Vec3| if p.bow > 20.0 { h } else { back * (h - v(0.0, 1.0, 0.0)) + v(0.0, 1.0, 0.0) };
                    self.chest(b);
                    self.clothes(b);
                    hands = self.arms(b, own(p.hl), own(p.hr));
                    b.turned(v(0.0, NECK, 0.02), turn(p.nod - self.look.1 * 8.0, self.look.0 * 20.0, p.tilt), |b| b.moved(v(0.0, HEAD_UP, 0.02), |b| self.head(b)));
                });
            });
        });
        hands
    }

    fn covered(&self) -> bool {
        matches!(self.wear.as_str(), "toga" | "robe" | "gown" | "monk")
    }

    fn long_legs(&self, b: &mut Build, hip: Vec3, p: &Pose) {
        let w = self.slim();
        let skin = drawn(self.skin);
        let cover = if self.shorts || matches!(self.wear.as_str(), "dress" | "none") { skin } else { drawn(self.legs) };
        let bones = [(-1.0f32, p.fl), (1.0, p.fr)].map(|(m, foot)| {
            let top = hip + v(m * 0.17 * w, 0.0, 0.0);
            let end = within(top, v(foot.x * 0.5 * w, foot.y * 1.1 + 0.15, foot.z * 1.12), LEG * 1.985);
            (m, top, joint(top, end, LEG, v(m * 0.12, 0.0, 1.0)), end)
        });
        // hips and legs are one pair of trousers
        b.body(|b| {
            b.egg(hip + v(0.0, 0.07, 0.0), v(0.335 * w, 0.29, 0.26 * w), if self.wear == "none" { skin } else { drawn(self.legs) });
            for (_, top, knee, end) in bones {
                b.drop(top, knee, 0.185 * w, 0.13, cover).melt(0.05);
                b.drop(knee, end, 0.13, 0.095, cover).melt(0.04);
                if self.shorts && !self.covered() && self.wear != "tunic" {
                    b.drop(top, top.lerp(knee, 0.62), 0.215 * w, 0.2, drawn(self.legs)).melt(0.01);
                }
            }
        });
        for (m, _, _, end) in bones {
            b.body(|b| {
                // toes point a little outward
                b.turned(end, turn(0.0, m * 9.0, 0.0), |b| {
                    if self.barefoot {
                        b.egg(v(0.0, -0.06, 0.1), v(0.1, 0.075, 0.22), skin);
                    } else {
                        let shoe = drawn(self.shoes);
                        b.drop(v(0.0, 0.02, -0.03), v(0.0, -0.045, 0.2), 0.125, 0.105, shoe);
                        b.block(v(0.0, -0.35, 0.0), v(0.6, 0.2, 0.9), 0.0, Stuff::default()).cut();
                        b.block(v(0.0, -0.13, 0.0), v(0.6, 0.032, 0.9), 0.0, drawn(pale(self.shoes, 0.75))).paint(0.004);
                    }
                });
            });
        }
    }

    /// Chest, waist and hips, and what is only another colour on them.
    fn chest(&self, b: &mut Build) {
        let w = self.slim();
        let skin = drawn(self.skin);
        let main = if self.wear == "none" { skin } else { drawn(self.top) };
        let dark = drawn(deep(self.top, 0.3));
        let cream = drawn(CREAM);
        b.body(|b| {
            // the shirt ends at the belt
            b.egg(v(0.0, 2.2, 0.01), v(0.31 * w, 0.42, 0.25 * w), main);
            b.rod(v(0.0, 2.0, 0.0), 0.325 * w, 0.3 * w, 0.09, 0.03, main).melt(0.1);
            b.egg(v(0.0, 2.58, 0.0), v(0.39 * w, 0.36, 0.28 * w), main).melt(0.18);
            b.drop(v(-0.27 * w, 2.83, 0.0), v(0.27 * w, 2.83, 0.0), 0.13, 0.13, main).melt(0.16);
            b.drop(v(0.0, 2.86, 0.0), v(0.0, NECK + 0.2, 0.03), 0.15, 0.135, skin).melt(0.02);
            let front = 0.75;
            let stripe = |b: &mut Build, y0: f32, y1: f32, s: Stuff| drop(b.block(v(0.0, (y0 + y1) / 2.0, front), v(0.012, (y1 - y0).abs() / 2.0, 0.7), 0.0, s).paint(0.004));
            let neckline = |b: &mut Build, wide: f32, low: f32, s: Stuff| drop(b.roof(v(0.0, 2.98, front), turn(0.0, 0.0, 180.0), v(wide, 2.98 - low, 0.72), s).paint(0.004));
            match self.wear.as_str() {
                "suit" | "lab" => {
                    neckline(b, 0.24, 2.12, cream);
                    stripe(b, 1.4, 2.14, dark);
                }
                "military" => {
                    stripe(b, 1.5, 2.9, dark);
                    b.block(v(0.0, 2.13, 0.0), v(1.5, 0.045, 1.5), 0.0, drawn(0x3a2a2e)).paint(0.004);
                }
                "robe" => drop(b.block(v(0.0, 2.2, front), v(0.12, 1.0, 0.7), 0.0, drawn(0xf6f0e4)).paint(0.004)),
                "tudor" => {
                    b.block(v(0.0, 2.5, front), v(0.028, 0.32, 0.7), 0.02, drawn(self.trim)).paint(0.004).many(5, 0.14);
                    b.block(v(0.0, 2.13, 0.0), v(1.5, 0.045, 1.5), 0.0, drawn(0x3a2a2e)).paint(0.004);
                }
                "toga" => drop(b.block_turned(v(0.03, 2.5, front), turn(0.0, 0.0, -42.0), v(0.9, 0.07, 0.8), 0.0, drawn(self.trim)).paint(0.004)),
                "tank" => {
                    for m in [-1.0f32, 1.0] {
                        b.egg(v(m * 0.52 * w, 2.86, 0.0), v(0.25, 0.42, 0.8), skin).paint(0.004);
                    }
                }
                "stripes" => drop(b.block_turned(v(0.0, 2.3, 0.0), turn(0.0, 0.0, 90.0), v(0.045, 1.5, 1.5), 0.0, drawn(self.trim)).many(7, 0.18).paint(0.004)),
                "apron" => drop(b.block(v(0.0, 2.3, front), v(0.24, 0.42, 0.7), 0.06, drawn(self.trim)).paint(0.004)),
                "dress" => {
                    neckline(b, 0.16, 2.66, skin);
                    b.block(v(0.0, 2.13, 0.0), v(1.5, 0.045, 1.5), 0.0, drawn(self.trim)).paint(0.004);
                }
                "peasant" | "tunic" | "monk" => neckline(b, 0.17, 2.6, skin),
                "vest" => {
                    neckline(b, 0.2, 2.2, cream);
                    stripe(b, 1.7, 2.2, dark);
                }
                "plain" | "" => drop(b.block(v(0.0, 1.93, 0.0), v(1.5, 0.03, 1.5), 0.0, drawn(deep(self.top, 0.3))).paint(0.004)),
                _ => {}
            }
            if !self.number.is_empty() {
                let side = if self.mirrored { -1.0 } else { 1.0 };
                b.at(Vec3::ZERO, glam::Quat::IDENTITY, v(side, 1.0, 1.0), |b| crate::toy::digits(b, &self.number, v(0.0, 2.48, front), 0.3, drawn(if self.wear == "tank" { 0x2b2126 } else { CREAM })));
            }
        });
    }

    /// Where the front of the chest is here.
    fn before(&self, x: f32, y: f32) -> f32 {
        let w = self.slim();
        let mut z = 1.4;
        for _ in 0..24 {
            z -= crate::face::eggs(v(x, y, z), (v(0.0, 2.2, 0.01), v(0.31 * w, 0.42, 0.25 * w)), (v(0.0, 2.58, 0.0), v(0.39 * w, 0.36, 0.28 * w)), 0.18) * 0.8;
        }
        z.max(0.0)
    }
    fn band(&self, b: &mut Build, through: [(f32, f32); 3], thick: f32, s: Stuff) {
        let [a, m, c] = through.map(|(x, y)| v(x, y, self.before(x, y) + thick * 0.2));
        b.limb(a, m * 2.0 - (a + c) * 0.5, c, thick, thick * 0.85, s);
    }

    /// Clothes that stand out from the body. Coats and skirts swing a little.
    fn clothes(&self, b: &mut Build) {
        let w = self.slim();
        let main = drawn(self.top);
        let dark = drawn(deep(self.top, 0.26));
        let wind = (self.now * 1.6).sin() * 0.02;
        let skirt = |b: &mut Build, top: f32, hem: f32, wide: f32, folds: f32, s: Stuff| {
            let half = (top - hem) / 2.0;
            b.drape(v(wind, hem + half, 0.0), wide * w, 0.31 * w, half, folds, 0.035, 0.03, s);
        };
        match self.wear.as_str() {
            "dress" => b.body(|b| {
                skirt(b, 2.06, 0.98, 0.72, 11.0, main);
                b.block(v(0.0, 1.09, 0.0), v(2.0, 0.03, 2.0), 0.0, drawn(self.trim)).paint(0.004);
            }),
            "gown" | "toga" | "monk" | "robe" => b.body(|b| {
                skirt(b, 2.1, 0.16, if self.wear == "gown" { 0.92 } else { 0.62 }, 9.0, main);
                if self.wear == "robe" {
                    b.block(v(0.0, 1.2, 0.9), v(0.13, 1.2, 0.85), 0.0, drawn(0xf6f0e4)).paint(0.004);
                    b.block(v(0.0, 0.24, 0.0), v(2.0, 0.09, 2.0), 0.0, drawn(0xf6f0e4)).paint(0.004);
                } else if self.wear != "monk" {
                    b.block(v(0.0, 0.24, 0.0), v(2.0, 0.045, 2.0), 0.0, drawn(self.trim)).paint(0.004);
                }
            }),
            "lab" | "tunic" | "suit" | "military" | "tudor" => {
                let hem = match self.wear.as_str() {
                    "lab" => 0.86,
                    "tunic" => 1.22,
                    _ => 1.5,
                };
                b.body(|b| {
                    skirt(b, 2.12, hem, if hem < 1.0 { 0.56 } else { 0.45 }, if hem < 1.4 { 7.0 } else { 0.0 }, main);
                    if self.wear == "lab" || self.wear == "suit" {
                        // open in front
                        b.roof(v(0.0, hem - 0.04, 0.5), turn(0.0, 0.0, 0.0), v(0.17, 0.52, 0.4), Stuff::default()).cut();
                    }
                });
            }
            _ => {}
        }
        match self.wear.as_str() {
            "suit" | "lab" => {
                b.body(|b| {
                    let z = self.before(0.0, 2.6);
                    b.egg(v(0.0, 2.8, z - 0.05), v(0.05, 0.045, 0.05), drawn(deep(self.tie, 0.15)));
                    b.drop(v(0.0, 2.36, self.before(0.0, 2.36) + 0.0), v(0.0, 2.76, z - 0.04), 0.062, 0.03, drawn(self.tie)).melt(0.01);
                });
                for m in [-1.0f32, 1.0] {
                    b.body(|b| self.band(b, [(m * 0.2, 2.92), (m * 0.17, 2.56), (m * 0.02, 2.14)], 0.045, dark));
                }
                if self.mask {
                    b.body(|b| self.band(b, [(-0.2, 2.94), (-0.2, 2.6), (0.12, 2.34)], 0.025, drawn(0x2f3440)));
                }
            }
            "military" => {
                for m in [-1.0f32, 1.0] {
                    b.body(|b| drop(b.egg_turned(v(m * 0.46 * w, 2.98, 0.0), turn(0.0, 0.0, m * -20.0), v(0.17, 0.05, 0.14), drawn(if self.medals { GOLD } else { deep(self.top, 0.4) }))));
                }
                for y in [2.72, 2.5, 2.28] {
                    b.body(|b| drop(b.ball(v(0.05, y, self.before(0.05, y) + 0.01), 0.032, metal(GOLD))));
                }
            }
            "robe" => b.body(|b| {
                b.at(v(0.0, 2.92, 0.0), turn(82.0, 0.0, 0.0), v(1.0, 0.8, 1.0), |b| drop(b.ring(Vec3::ZERO, glam::Quat::IDENTITY, 0.34 * w, 0.13, 0.0, drawn(0xf6f0e4))));
            }),
            "toga" => b.body(|b| {
                self.band(b, [(-0.26, 2.92), (-0.04, 2.5), (0.3, 2.14)], 0.06, drawn(deep(self.top, 0.07)));
                self.band(b, [(-0.32, 2.8), (-0.12, 2.36), (0.26, 2.0)], 0.055, drawn(deep(self.top, 0.07)));
            }),
            "hoodie" => {
                b.body(|b| {
                    // the hood lies on the back
                    b.at(v(0.0, 2.95, -0.09), turn(116.0, 0.0, 0.0), v(1.0, 0.95, 1.0), |b| drop(b.ring(Vec3::ZERO, glam::Quat::IDENTITY, 0.28, 0.1, 0.0, dark)));
                });
                b.body(|b| {
                    // and hangs loosely over the hips
                    b.rod(v(0.0, 1.98, 0.0), 0.385 * w, 0.33 * w, 0.24, 0.05, drawn(self.top));
                    b.block(v(0.0, 1.76, 0.0), v(1.5, 0.045, 1.5), 0.0, dark).paint(0.004);
                    b.block(v(0.0, 2.0, 1.0), v(0.2, 0.12, 0.95), 0.05, drawn(deep(self.top, 0.13))).paint(0.004);
                });
                for m in [-1.0f32, 1.0] {
                    b.body(|b| self.band(b, [(m * 0.08, 2.86), (m * 0.1, 2.68), (m * 0.09, 2.46)], 0.018, drawn(CREAM)));
                }
            }
            "peasant" | "tunic" | "monk" => b.body(|b| {
                b.at(v(0.0, 2.03, 0.0), turn(90.0, 0.0, 0.0), v(1.0, 0.8, 1.0), |b| drop(b.ring(Vec3::ZERO, glam::Quat::IDENTITY, 0.36 * w, 0.04, 0.0, drawn(0xa9793f))));
            }),
            "apron" => b.body(|b| {
                skirt(b, 2.08, 1.16, 0.46, 5.0, drawn(self.trim));
                // only the front half
                b.block(v(0.0, 1.6, -1.0), v(2.0, 1.0, 1.02), 0.0, Stuff::default()).cut();
            }),
            "plain" | "" if self.top != self.skin => b.body(|b| {
                for m in [-1.0f32, 1.0] {
                    self.band(b, [(m * 0.19, 2.95), (m * 0.15, 2.84), (m * 0.03, 2.75)], 0.042, drawn(pale(self.top, 0.3)));
                }
            }),
            _ => {}
        }
        if self.medals {
            for i in 0..3 {
                let x = 0.12 + i as f32 * 0.09;
                let at = v(x, 2.66, self.before(x, 2.66) + 0.01);
                b.body(|b| drop(b.block(at, v(0.034, 0.05, 0.02), 0.01, drawn([RED, BLUE, YELLOW][i]))));
                b.body(|b| drop(b.star(at - v(0.0, 0.1, -0.01), glam::Quat::IDENTITY, 0.055, 0.45, 0.02, metal(GOLD))));
            }
        }
        if let Some(c) = self.cape {
            let s = (self.now * 2.0).sin() * 0.06;
            b.body(|b| {
                b.at(v(s, 1.75, -0.16), turn(9.0, 0.0, 0.0), v(1.0, 1.0, 0.5), |b| {
                    b.drape(Vec3::ZERO, 0.98, 0.4, 1.2, 8.0, 0.06, 0.03, drawn(c));
                    b.block(v(0.0, 0.0, 1.35), v(2.0, 2.0, 1.3), 0.0, Stuff::default()).cut();
                });
            });
        }
    }

    fn arms(&self, b: &mut Build, hl: Vec3, hr: Vec3) -> Hands {
        let w = self.slim();
        let skin = drawn(self.skin);
        let sleeve = drawn(self.sleeve);
        let short = matches!(self.wear.as_str(), "peasant" | "vest" | "apron" | "tunic" | "dress");
        let mut hands = Hands { left: b.place(), right: b.place() };
        for (m, h, e) in [(-1.0f32, hl, self.pose.el), (1.0, hr, self.pose.er)] {
            let s = v(SHOULDER.x * m * w, SHOULDER.y, SHOULDER.z);
            let h = self.hand(h, m);
            let elbow = joint(s, h, ARM, v(e.x * m * 1.4, e.y - 0.35, e.z - 0.3));
            b.body(|b| {
                if self.wear == "tudor" {
                    b.ball(s + v(0.05 * m, 0.0, 0.0), 0.23, sleeve);
                }
                b.drop(s, elbow, 0.135, 0.11, sleeve).melt(0.05);
                if short {
                    b.drop(s.lerp(elbow, 0.62), elbow, 0.1, 0.092, skin).melt(0.01);
                    b.drop(s, s.lerp(elbow, 0.6), 0.145, 0.14, sleeve);
                    b.drop(elbow, h, 0.092, 0.07, skin).melt(0.03);
                } else {
                    b.drop(elbow, elbow.lerp(h, 0.9), 0.115, if matches!(self.wear.as_str(), "robe" | "monk" | "gown") { 0.2 } else { 0.1 }, sleeve).melt(0.04);
                }
            });
            let away = (h - elbow).normalize_or(Vec3::Y);
            b.body(|b| {
                // a palm, a thumb and fingers that stay together
                let thumb = Vec3::new(-m * 0.8, 0.5, 0.5).normalize();
                b.drop(h - away * 0.02, h + away * 0.07, 0.085, 0.09, skin);
                b.drop(h + away * 0.08, h + away * 0.2 + v(0.0, 0.0, 0.03), 0.078, 0.05, skin).melt(0.03);
                b.drop(h + away * 0.02 + thumb * 0.05, h + away * 0.1 + thumb * 0.13, 0.036, 0.028, skin).melt(0.02);
            });
            let place = Affine3A::from_translation(h + away * 0.12);
            b.from(b.place() * place, |b| if m < 0.0 { hands.left = b.place() } else { hands.right = b.place() });
        }
        hands
    }

    fn head(&self, b: &mut Build) {
        let skin = drawn(self.skin);
        let paints = Paints { skin: self.skin, hair: self.hair, iris: EYES[(self.hair as usize ^ self.top as usize >> 3) % EYES.len()] };
        b.body(|b| {
            hero_face::skull(b, skin.soft(1.0));
            if self.beard == "stubble" {
                b.egg(v(0.0, -0.42, 0.3), v(0.5, 0.26, 0.4), drawn(mix(self.skin, self.hair, 0.3))).paint(0.04);
            }
            hero_face::draw(b, &self.face, &paints, self.look, self.crazy);
            if self.mask {
                hero_face::mask(b);
            }
        });
        let open = matches!(self.hat.as_str(), "" | "crown" | "laurel" | "party" | "halo" | "headphones");
        hero_hair::hair(b, &self.style, self.hair, !open, self.now);
        let sized = |b: &mut Build, at: Vec3, k: f32, f: &dyn Fn(&mut Build)| b.at(at, glam::Quat::IDENTITY, Vec3::splat(k), |b| f(b));
        if self.beard != "stubble" && !self.beard.is_empty() {
            sized(b, v(0.0, -0.13, -0.08), 0.6, &|b| hats::beard(b, &self.beard, self.hair));
        }
        if self.glasses {
            for m in [-1.0f32, 1.0] {
                b.body(|b| {
                    let at = hero_face::at(m * 0.26, -0.1) + v(0.0, 0.0, 0.07);
                    b.ring(at, turn(0.0, m * 14.0, 0.0), 0.2, 0.017, 0.0, drawn(0x2a2030));
                    b.limb(at + v(m * 0.19, 0.03, -0.03), v(m * 0.68, 0.0, 0.42), v(m * 0.67, -0.02, 0.0), 0.016, 0.016, drawn(0x2a2030));
                });
            }
        }
        if self.patch {
            sized(b, v(0.0, -0.05, 0.0), 0.63, &|b| hats::patch(b));
        }
        if !self.hat.is_empty() {
            let up = v(0.0, 0.05 + self.hat_up * HAT, -0.02);
            sized(b, up, HAT * 1.05, &|b| hats::hat(b, &self.hat, self.hat_color, self.now));
        }
        if self.sweat {
            for i in 0..2 {
                let k = (self.now * 0.9 + i as f32 * 0.5) % 1.0;
                let size = (1.0 - k) * (k * 8.0).min(1.0);
                if size > 0.05 {
                    b.body(|b| {
                        let at = v(if i == 0 { -0.62 } else { 0.64 }, 0.3 - k * 0.45, 0.42);
                        b.drop(at, at + v(0.0, 0.12 * size, 0.0), 0.055 * size, 0.008, drawn(0x8fd8f4));
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bones_keep_their_length() {
        for h in [v(0.3, 1.8, 0.4), v(1.4, 3.0, 0.3), v(0.1, 3.3, 0.8)] {
            let s = SHOULDER;
            let h = within(s, h, ARM * 1.97);
            let e = joint(s, h, ARM, v(1.0, -0.3, -0.3));
            assert!((s.distance(e) - ARM).abs() < 0.02 && (h.distance(e) - ARM).abs() < 0.02, "{h}");
        }
    }
}
