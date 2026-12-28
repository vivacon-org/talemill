//! The people: round toys of soft plastic. One body, many clothes.
//! About 4.7 tall, like the people of the 2D stage (500 points), with the feet at the origin.
use crate::build::{Build, turn, v};
use crate::face::{self, Face};
use crate::hats;
use crate::pose::{Pose, pose};
use crate::stuff::*;
use glam::{Affine3A, Quat, Vec3};
use studio_art::gfx::{BLUE, CREAM, RED, YELLOW, hex, mix, out_back};
use studio_art::person::SKINS;
use studio_art::stage::State;

const SHOULDER: Vec3 = Vec3::new(0.74, 2.12, 0.02);
const NECK: f32 = 2.42;
/// The middle of the head over the neck.
const HEAD_UP: f32 = 0.98;
const GOLD: u32 = 0xe9b44c;

/// Somebody at one moment: everything that is needed to build the body.
#[derive(Clone, Debug)]
pub struct Person {
    pub skin: u32,
    pub top: u32,
    pub legs: u32,
    pub sleeve: u32,
    pub trim: u32,
    pub tie: u32,
    pub hair: u32,
    pub shoes: u32,
    pub wear: String,
    pub style: String,
    pub beard: String,
    /// Hat and its colour (0 = its own); how far it still has to fall.
    pub hat: String,
    pub hat_color: u32,
    pub hat_up: f32,
    pub fat: f32,
    pub glasses: bool,
    pub mask: bool,
    pub patch: bool,
    pub medals: bool,
    pub shorts: bool,
    pub barefoot: bool,
    pub cape: Option<u32>,
    pub number: String,
    /// Seen in a mirror (looks to the left): numbers must be turned back.
    pub mirrored: bool,
    /// Only the upper half, for windows and beds.
    pub bust: bool,
    pub face: Face,
    pub crazy: bool,
    pub sweat: bool,
    pub pose: Pose,
    /// Where the eyes and the head point: -1 to 1 to the side, and up.
    pub look: (f32, f32),
    pub now: f32,
}

/// Where hands ended up, for things that are held.
pub struct Hands {
    pub left: Affine3A,
    pub right: Affine3A,
}

impl Person {
    /// Reads the options of the script language.
    pub fn new(s: &State) -> Self {
        let moving = s.speed.abs() > 40.0;
        let own = if moving { if s.speed.abs() > 420.0 { "run" } else { "walk" } } else { "stand" };
        let name = s.s("pose", own).to_string();
        let (old, k) = s.step("pose", 0.3);
        let mut p = pose(&name, s.t, s.seed);
        if k < 1.0 {
            p = Pose::mix(pose(old.unwrap_or("stand"), s.t, s.seed), p, out_back(k));
        }
        let mood = s.s("face", "neutral").to_string();
        let (old, k) = s.step("face", 0.18);
        let mut f = face::face(&mood);
        if k < 1.0 {
            f = Face::mix(face::face(old.unwrap_or("neutral")), f, k);
        }
        if s.has("blush") {
            f.blush = 1.0;
        }
        f = f.blinking(s.now, s.seed);
        if s.has("talk") {
            f = f.speaking(s.now, s.seed);
        }
        let skin = match s.s("skin", "") {
            "" => SKINS[(s.seed % 2) as usize],
            n if n.len() == 1 => SKINS[n.parse::<usize>().unwrap_or(1).clamp(0, 5)],
            h => hex(h).unwrap_or(SKINS[0]),
        };
        let skin = warm(if mood == "sick" { mix(skin, 0x9cc46a, 0.5) } else { skin });
        let top = s.color("top", 0x4a7c94);
        let wear = s.s("wear", "plain").to_string();
        let sleeve = match wear.as_str() {
            "apron" | "vest" => CREAM,
            "tank" | "toga" | "none" => skin,
            _ => top,
        };
        let bare = matches!(wear.as_str(), "toga" | "gown" | "tunic");
        let word = |k: &str| match s.s(k, "") {
            "0" | "none" | "off" => String::new(),
            v => v.to_string(),
        };
        let look = match s.s("look", "") {
            "l" => -1.0,
            "r" => 1.0,
            "c" => 0.0,
            v => v.parse().unwrap_or(0.3),
        } + studio_art::gfx::wander(s.seed + 3, s.t * 0.7) * 0.15;
        let (_, land) = s.step("hat", 0.35);
        Self {
            skin,
            top,
            legs: s.color("legs", 0x4b4453),
            sleeve: s.color("sleeve", sleeve),
            trim: s.color("trim", if wear == "toga" { 0xa23b52 } else if wear == "tudor" { GOLD } else { CREAM }),
            tie: s.color("tie", RED),
            hair: s.color("hair", 0x5a3a28),
            shoes: s.color("shoes", if bare && wear != "gown" { 0x8a5a3b } else { 0x3a2a2c }),
            style: s.s("style", "short").to_string(),
            beard: word("beard"),
            hat: word("hat"),
            hat_color: s.color("hatc", 0),
            hat_up: (1.0 - studio_art::gfx::out_bounce(land)) * 1.6,
            fat: s.f("fat", 1.0).clamp(0.7, 1.8),
            glasses: s.has("glasses"),
            mask: s.has("mask"),
            patch: s.has("patch"),
            medals: s.has("medals"),
            shorts: s.has("shorts") || bare,
            barefoot: s.has("barefoot"),
            cape: s.has("cape").then(|| s.color("cape", RED)),
            number: if wear == "tank" { s.s("num", "7").to_string() } else { word("num") },
            mirrored: s.has("mirrored"),
            bust: s.has("bust"),
            crazy: mood == "crazy",
            sweat: matches!(mood.as_str(), "worried" | "shock" | "sick") || s.has("sweat"),
            face: f,
            pose: p,
            look: (look, s.f("looky", 0.0)),
            now: s.now,
            wear,
        }
    }

    fn long(&self) -> bool {
        matches!(self.wear.as_str(), "toga" | "dress" | "robe" | "gown" | "lab" | "tunic" | "monk")
    }

    /// A round creature with a soft coat, head and body in one piece: "wear=creature top=<coat> trim=<belly>".
    /// It has the poses, faces and hats of people, so it can play in every story.
    fn creature(&self, b: &mut Build) -> Hands {
        const BIG: f32 = 1.46;
        let p = &self.pose;
        let q = p.stretch;
        let lying = p.roll / 86.0;
        let coat = hair(self.top).soft(0.55).fuzzy(1.0);
        let belly = hair(mix(self.trim, self.top, 0.16)).soft(0.55).fuzzy(0.8);
        let paw = plastic(mix(self.top, 0x24141c, 0.45)).rough(0.5);
        let paints = face::Paints { skin: self.top, hair: deep(self.top, 0.4) };
        let mut hands = Hands { left: b.place(), right: b.place() };
        b.at(v(lying * 1.8, lying * 1.3, 0.0), turn(0.0, p.yaw * (1.0 - lying), p.roll), v(1.0 - q * 0.6, 1.0 + q * 1.2, 1.0 - q * 0.6), |b| {
            for (m, foot) in [(-1.0f32, p.fl), (1.0, p.fr)] {
                let end = v(foot.x * 1.25 + m * 0.12, foot.y + 0.17, foot.z);
                b.body(|b| {
                    b.limb(v(m * 0.55, 0.85 + p.up, 0.0), v(m * 0.6, 0.5 + p.up * 0.5, 0.06), end, 0.3, 0.25, coat);
                    b.egg(end + v(0.0, 0.0, 0.2), v(0.34, 0.2, 0.5), paw).melt(0.08);
                });
            }
            b.turned(v(0.0, 0.5 + p.up, 0.0), turn(p.bow * 0.6, 0.0, p.lean), |b| {
                for (m, h, e) in [(-1.0f32, p.hl, p.el), (1.0, p.hr, p.er)] {
                    let s = v(m * 1.38, 1.25, 0.1);
                    let h = v(h.x + m * 0.66, h.y - 0.42, h.z + 0.3);
                    let elbow = (s + h) * 0.5 + v(e.x * m, e.y, e.z);
                    b.body(|b| {
                        b.limb(s, elbow, h, 0.25, 0.2, coat);
                        b.ball(h, 0.25, paw).melt(0.06);
                    });
                    let place = Affine3A::from_translation(h + (h - elbow).normalize_or(Vec3::Y) * 0.05);
                    b.from(b.place() * place, |b| if m < 0.0 { hands.left = b.place() } else { hands.right = b.place() });
                }
                b.at(v(0.0, 1.55, 0.0), turn(p.nod * 0.7 - self.look.1 * 8.0, self.look.0 * 14.0, p.tilt), Vec3::splat(BIG), |b| {
                    b.body(|b| {
                        b.egg(Vec3::ZERO, face::HEAD, coat);
                        b.egg(face::CHEEKS.0, face::CHEEKS.1, coat).melt(face::CHEEKS.2);
                        for m in [-1.0f32, 1.0] {
                            b.egg_turned(v(m * 0.7, 0.9, -0.08), turn(0.0, 0.0, -m * 28.0), v(0.24, 0.31, 0.14), coat).melt(0.12);
                            b.egg_turned(v(m * 0.71, 0.92, 0.06), turn(0.0, 0.0, -m * 28.0), v(0.13, 0.19, 0.1), belly).paint(0.05);
                        }
                        b.egg(v(0.0, -0.78, 0.7), v(0.66, 0.42, 0.62), belly).paint(0.14);
                        face::on_skin(b, &self.face, &paints);
                    });
                    b.body(|b| {
                        let (at, t) = face::on_head(self.look.0 * 3.0, -10.0, 0.03);
                        b.egg_turned(at, t, v(0.13, 0.09, 0.08), bead(0x2a1820));
                    });
                    face::draw(b, &self.face, &paints, self.look, self.crazy);
                    if self.hat.is_empty() {
                        // a tuft that moves a little
                        let w = (self.now * 1.7).sin() * 0.05;
                        for (x, h) in [(-0.12f32, 0.2f32), (0.02, 0.3), (0.14, 0.19)] {
                            b.body(|b| {
                                b.limb(v(x * 0.4, 0.98, 0.02), v(x, 1.1 + h * 0.4, 0.04), v(x * 1.9 + w, 1.06 + h, 0.1), 0.06, 0.012, coat);
                            });
                        }
                    } else {
                        b.moved(v(0.0, self.hat_up, 0.0), |b| hats::hat(b, &self.hat, self.hat_color, self.now));
                    }
                    if self.glasses {
                        hats::glasses(b);
                    }
                    if self.patch {
                        hats::patch(b);
                    }
                });
            });
        });
        hands
    }

    /// Builds the body with the feet at the origin of the current place.
    pub fn draw(&self, b: &mut Build) -> Hands {
        if self.wear == "creature" {
            return self.creature(b);
        }
        let p = &self.pose;
        let q = p.stretch;
        let lying = p.roll / 86.0;
        let mut hands = Hands { left: b.place(), right: b.place() };
        // lying down turns around the feet: keep the body over its place
        let place = v(lying * 2.2, lying * 0.95 - if self.bust { 1.05 } else { 0.0 }, 0.0);
        b.at(place, turn(0.0, p.yaw * (1.0 - lying), p.roll), v(1.0 - q * 0.5, 1.0 + q, 1.0 - q * 0.5), |b| {
            let hip = v(0.0, 1.0 + p.up, 0.0);
            if !self.bust {
                self.legs(b, hip);
            }
            let bent = turn(p.bow, 0.0, p.lean);
            b.turned(hip, bent, |b| {
                b.moved(v(0.0, -1.0, 0.0), |b| {
                    let back = bent.inverse();
                    // hands were given for a body that stands straight
                    let hand = |h: Vec3| if p.bow > 20.0 { h } else { back * (h - v(0.0, 1.0, 0.0)) + v(0.0, 1.0, 0.0) };
                    hands = self.trunk(b, hand(p.hl), hand(p.hr));
                    self.on_top(b);
                    b.turned(v(0.0, NECK, 0.02), turn(p.nod - self.look.1 * 8.0, self.look.0 * 17.0, p.tilt), |b| b.moved(v(0.0, HEAD_UP, 0.0), |b| self.on_head(b)));
                });
            });
        });
        hands
    }

    fn legs(&self, b: &mut Build, hip: Vec3) {
        let w = 0.86 + 0.14 * self.fat;
        let cover = cloth(self.legs);
        let skin = plastic(self.skin);
        for (m, foot) in [(-1.0f32, self.pose.fl), (1.0, self.pose.fr)] {
            let top = hip + v(m * 0.4 * w, 0.12, 0.0);
            let end = v(foot.x * w, foot.y + 0.2, foot.z);
            let knee = (top + end) * 0.5 + v(m * 0.05, 0.05, 0.16 + (top.distance(end) < 0.75) as i32 as f32 * 0.25);
            b.body(|b| {
                b.limb(top, knee, end, 0.33, 0.25, if self.shorts { skin } else { cover });
                if self.shorts && !self.long() {
                    b.limb(top, (top + knee) * 0.5, top.lerp(end, 0.42), 0.36, 0.37, cover).melt(0.03);
                }
                let toe = v(0.0, 0.0, 0.17);
                if self.barefoot {
                    b.egg(end + toe - v(0.0, 0.04, 0.0), v(0.27, 0.17, 0.42), skin).melt(0.12);
                } else {
                    let shoe = plastic(self.shoes).rough(0.32);
                    b.egg(end + toe - v(0.0, 0.0, 0.0), v(0.32, 0.24, 0.47), shoe).melt(0.05);
                    b.block(end + toe - v(0.0, 0.5, 0.0), v(0.6, 0.31, 0.9), 0.0, Stuff::default()).cut().melt(0.04);
                }
            });
        }
    }

    /// Chest, clothes, arms, neck and the skin of the head: all one soft piece.
    fn trunk(&self, b: &mut Build, hl: Vec3, hr: Vec3) -> Hands {
        let f = self.fat;
        let main = if self.wear == "none" { plastic(self.skin) } else { knit(self.top) };
        let sleeve = if self.sleeve == self.skin { plastic(self.skin) } else { cloth(self.sleeve) };
        let skin = plastic(self.skin);
        let (chest, belly) = (0.74 + (f - 1.0) * 0.34, 0.94 * (0.42 + 0.58 * f));
        let mut hands = Hands { left: b.place(), right: b.place() };
        b.body(|b| {
            b.egg(v(0.0, 1.38, 0.03), v(belly, 0.74, belly * 0.92), main);
            b.egg(v(0.0, 2.02, 0.0), v(chest, 0.72, chest * 0.88), main).melt(0.5);
            if self.long() {
                let hem = if matches!(self.wear.as_str(), "lab" | "tunic") { 0.62 } else { 0.2 };
                let half = (1.5 - hem) / 2.0;
                b.drape(v(0.0, hem + half, 0.02), belly * 1.16, belly * 0.86, half, 9.0, 0.055, 0.09, main).melt(0.24);
            }
            self.painted(b, belly);
            for (m, h, e) in [(-1.0f32, hl, self.pose.el), (1.0, hr, self.pose.er)] {
                let s = v(SHOULDER.x * m * (0.72 + 0.28 * f), SHOULDER.y, SHOULDER.z);
                let elbow = (s + h) * 0.5 + v(e.x * m, e.y, e.z);
                let puff = if self.wear == "tudor" { 0.4 } else { 0.0 };
                if puff > 0.0 {
                    b.ball(s + v(0.1 * m, 0.02, 0.0), puff, main).melt(0.12);
                }
                b.limb(s, elbow, h, 0.27, 0.215, sleeve).melt(0.14);
                if matches!(self.wear.as_str(), "peasant" | "vest" | "apron" | "tunic") {
                    // rolled up sleeves
                    b.limb(s.lerp(h, 0.72) + (elbow - (s + h) * 0.5) * 0.4, h.lerp(s, 0.14) + (elbow - (s + h) * 0.5) * 0.24, h, 0.21, 0.2, skin).melt(0.02);
                }
                if matches!(self.wear.as_str(), "hoodie" | "stripes" | "military" | "robe" | "suit" | "lab") {
                    // the end of the sleeve
                    let near = h.lerp(elbow, 0.3);
                    b.drop(near, h.lerp(elbow, 0.2), 0.245, 0.245, if self.wear == "robe" { ermine() } else { cloth(deep(self.sleeve, 0.12)) }).melt(0.03);
                }
                b.ball(h, 0.26, skin).melt(0.03);
                let away = (h - elbow).normalize_or(Vec3::Y);
                let thumb = Vec3::new(-m, 0.6, 0.5).normalize();
                b.drop(h + thumb * 0.1, h + thumb * 0.27 + away * 0.05, 0.12, 0.09, skin).melt(0.09);
                let place = Affine3A::from_translation(h + away * 0.05);
                b.from(b.place() * place, |b| if m < 0.0 { hands.left = b.place() } else { hands.right = b.place() });
            }
            let p = &self.pose;
            b.drop(v(0.0, NECK - 0.2, 0.0), v(0.0, NECK + 0.3, 0.03), 0.42, 0.45, skin).melt(0.12);
            b.turned(v(0.0, NECK, 0.02), turn(p.nod - self.look.1 * 8.0, self.look.0 * 17.0, p.tilt), |b| b.moved(v(0.0, HEAD_UP, 0.0), |b| self.skull(b, skin)));
        });
        hands
    }

    /// The bare head with everything that is cut into it.
    fn skull(&self, b: &mut Build, skin: Stuff) {
        b.egg(Vec3::ZERO, face::HEAD, skin).melt(0.16);
        b.egg(face::CHEEKS.0, face::CHEEKS.1, skin).melt(face::CHEEKS.2);
        for m in [-1.0f32, 1.0] {
            b.egg(v(m * 1.13, -0.08, -0.02), v(0.15, 0.22, 0.14), skin).melt(0.08);
        }
        if self.beard == "stubble" {
            b.egg(v(0.0, -0.62, 0.62), v(0.86, 0.5, 0.62), plastic(mix(self.skin, self.hair, 0.38))).paint(0.1);
        }
        face::on_skin(b, &self.face, &face::Paints { skin: self.skin, hair: self.hair });
        let (at, _) = face::on_head(self.look.0 * 3.0, -11.0, 0.04);
        b.egg(at, v(0.13, 0.11, 0.12), plastic(mix(self.skin, 0xd9604a, 0.3))).melt(0.05);
    }

    fn on_head(&self, b: &mut Build) {
        let paints = face::Paints { skin: self.skin, hair: self.hair };
        face::draw(b, &self.face, &paints, self.look, self.crazy);
        hats::hair(b, &self.style, self.hair, &self.hat);
        hats::beard(b, &self.beard, self.hair);
        if self.glasses {
            hats::glasses(b);
        }
        if self.patch {
            hats::patch(b);
        }
        if self.mask {
            hats::mask(b);
        }
        if !self.hat.is_empty() {
            b.moved(v(0.0, self.hat_up, 0.0), |b| hats::hat(b, &self.hat, self.hat_color, self.now));
        }
        if self.sweat {
            for i in 0..2 {
                let k = (self.now * 0.9 + i as f32 * 0.5) % 1.0;
                let size = (1.0 - k) * (k * 8.0).min(1.0);
                let x = if i == 0 { -1.0 } else { 1.04 };
                if size > 0.05 {
                    b.body(|b| {
                        let at = v(x, 0.55 - k * 0.7, 0.6);
                        b.drop(at, at + v(0.0, 0.16 * size, 0.0), 0.085 * size, 0.01, bead(0x8fd3ea));
                    });
                }
            }
        }
    }

    /// Clothes that are only another colour on the body.
    fn painted(&self, b: &mut Build, belly: f32) {
        let cream = cloth(CREAM);
        let ink = cloth(deep(self.top, 0.45));
        let front = 1.0;
        let line = |b: &mut Build, y0: f32, y1: f32| {
            b.block(v(0.0, (y0 + y1) / 2.0, front), v(0.018, (y1 - y0).abs() / 2.0, 0.8), 0.0, ink).paint(0.006);
        };
        match self.wear.as_str() {
            "suit" | "lab" => {
                line(b, 0.2, 1.9);
                b.roof(v(0.0, 2.86, front), turn(0.0, 0.0, 180.0), v(0.5, 1.16, 0.85), cream).paint(0.004);
            }
            "military" => {
                line(b, 0.8, 2.6);
                b.block(v(0.0, 1.42, 0.0), v(3.0, 0.1, 3.0), 0.0, plastic(0x5f412a).rough(0.35)).paint(0.004);
            }
            "robe" => {
                b.block(v(0.0, 1.4, front), v(0.27, 1.5, 0.9), 0.0, ermine()).paint(0.006);
                b.block(v(0.0, 0.26, 0.0), v(3.0, 0.16, 3.0), 0.0, ermine()).paint(0.006);
            }
            "tudor" => {
                b.block(v(0.0, 1.9, front), v(0.055, 0.5, 0.8), 0.03, cloth(self.trim)).paint(0.004).many(5, 0.27);
                b.block(v(0.0, 1.4, 0.0), v(3.0, 0.08, 3.0), 0.0, plastic(0x3a2a2e)).paint(0.004);
            }
            "toga" => {
                b.block_turned(v(0.06, 2.02, front), turn(0.0, 0.0, -38.0), v(1.5, 0.12, 0.95), 0.0, cloth(self.trim)).paint(0.006);
            }
            "hoodie" => {
                // the pocket, with a dark slit for each hand
                b.block(v(0.0, 1.24, front), v(0.45, 0.25, 0.8), 0.13, cloth(deep(self.top, 0.16))).paint(0.004);
                for m in [-1.0f32, 1.0] {
                    b.block_turned(v(m * 0.4, 1.28, front), turn(0.0, 0.0, m * 24.0), v(0.026, 0.17, 0.8), 0.02, cloth(deep(self.top, 0.6))).paint(0.006);
                }
            }
            "tank" => {
                for m in [-1.0f32, 1.0] {
                    b.egg(v(m * 0.92, 2.36, 0.0), v(0.46, 0.62, 1.2), plastic(self.skin)).paint(0.004);
                }
            }
            "stripes" => {
                b.block_turned(v(0.0, 1.75, 0.0), turn(0.0, 0.0, 90.0), v(0.085, 3.0, 3.0), 0.0, cloth(self.trim)).many(7, 0.34).paint(0.004);
            }
            "apron" | "dress" => {
                b.block(v(0.0, 1.1, belly * 0.9), v(0.6, 1.0, 0.7), 0.24, cloth(self.trim)).paint(0.004);
                for m in [-1.0f32, 1.0] {
                    b.block_turned(v(m * 0.42, 2.3, 0.6), turn(0.0, 0.0, m * 12.0), v(0.07, 0.5, 0.8), 0.0, cloth(self.trim)).paint(0.004);
                }
                b.block(v(0.0, 1.6, 0.0), v(3.0, 0.07, 3.0), 0.0, cloth(deep(self.top, 0.3))).paint(0.004);
            }
            "peasant" | "tunic" | "monk" => {
                b.roof(v(0.0, 2.8, front), turn(0.0, 0.0, 180.0), v(0.3, 0.55, 0.85), plastic(self.skin)).paint(0.004);
            }
            "vest" => {
                b.block(v(0.0, 1.8, front), v(0.24, 1.2, 0.85), 0.0, cream).paint(0.004);
            }
            _ => {}
        }
        if !self.number.is_empty() {
            let plate = self.wear == "tank";
            if plate {
                b.block(v(0.0, 1.78, front), v(0.42, 0.34, 0.8), 0.1, cream).paint(0.004);
            }
            let side = if self.mirrored { -1.0 } else { 1.0 };
            b.at(Vec3::ZERO, Quat::IDENTITY, v(side, 1.0, 1.0), |b| digits(b, &self.number, v(0.0, 1.78, front), if plate { 0.4 } else { 0.46 }, cloth(if plate { 0x2b2126 } else { CREAM })));
        }
    }

    /// Clothes that stand out from the body.
    fn on_top(&self, b: &mut Build) {
        let f = self.fat;
        let chest = 0.74 + (f - 1.0) * 0.34;
        let belly = 0.94 * (0.42 + 0.58 * f);
        let z = chest * 0.88;
        let dark = cloth(deep(self.top, 0.24));
        match self.wear.as_str() {
            "suit" | "lab" => {
                b.body(|b| {
                    // the tie, with its knot
                    b.egg(v(0.0, 1.98, z * 0.99), v(0.125, 0.3, 0.07), cloth(self.tie));
                    b.egg(v(0.0, 2.3, z * 0.9), v(0.1, 0.09, 0.09), cloth(deep(self.tie, 0.12))).melt(0.03);
                });
                for m in [-1.0f32, 1.0] {
                    b.body(|b| {
                        self.strap(b, [(m * 0.44, 2.5), (m * 0.36, 2.08), (m * 0.05, 1.7)], 0.085, dark);
                    });
                }
                self.buttons(b, &[1.5, 1.2], bead(deep(self.top, 0.6)));
                if self.wear == "lab" {
                    b.body(|b| {
                        b.block_turned(v(chest * 0.56, 1.98, z * 0.86), turn(-8.0, 26.0, 0.0), v(0.17, 0.16, 0.05), 0.04, cloth(deep(self.top, 0.08)));
                    });
                    for (i, c) in [BLUE, RED].into_iter().enumerate() {
                        b.body(|b| {
                            let x = chest * 0.5 + i as f32 * 0.11;
                            b.drop(v(x, 2.06, z * 0.92), v(x, 2.26, z * 0.86), 0.03, 0.03, bead(c));
                        });
                    }
                }
                if self.mask {
                    self.stethoscope(b);
                }
            }
            "military" => {
                b.body(|b| {
                    b.block(v(0.0, 1.42, belly * 0.94), v(0.16, 0.13, 0.05), 0.04, metal(GOLD));
                });
                for m in [-1.0f32, 1.0] {
                    b.body(|b| {
                        b.block_turned(v(m * chest * 0.52, 1.92, z * 0.9), turn(-6.0, m * 26.0, 0.0), v(0.19, 0.17, 0.05), 0.04, dark);
                        b.ball(v(m * chest * 0.55, 1.98, z * 0.96), 0.04, metal(GOLD));
                    });
                    b.body(|b| {
                        let gold = if self.medals { metal(GOLD) } else { dark };
                        b.egg_turned(v(m * (chest + 0.05), 2.52, 0.0), turn(0.0, 0.0, m * -24.0), v(0.3, 0.09, 0.24), gold);
                    });
                }
                self.buttons(b, &[2.2, 1.95, 1.7], metal(GOLD));
            }
            "robe" => {
                b.body(|b| {
                    // the collar of a king is thick and white
                    b.at(v(0.0, 2.44, 0.0), turn(90.0, 0.0, 0.0), v(1.0, 0.92, 1.0), |b| {
                        b.ring(Vec3::ZERO, Quat::IDENTITY, 0.66 + (f - 1.0) * 0.2, 0.25, 0.0, ermine());
                    });
                });
                b.body(|b| {
                    b.limb(v(-0.5, 2.3, z * 0.8), v(0.0, 1.5, z * 1.6), v(0.5, 2.3, z * 0.8), 0.045, 0.045, metal(GOLD));
                    b.ball(v(0.0, 1.9, z * 1.24), 0.13, bead(0xc0283a));
                });
            }
            "toga" => b.body(|b| {
                // folds from one shoulder to the other side
                self.strap(b, [(-0.42, 2.5), (-0.1, 1.98), (0.5, 1.62)], 0.1, cloth(deep(self.top, 0.05)));
                self.strap(b, [(-0.5, 2.36), (-0.2, 1.62), (0.5, 1.22)], 0.09, cloth(deep(self.top, 0.05)));
            }),
            "hoodie" => {
                b.body(|b| {
                    b.at(v(0.0, 2.5, -0.1), turn(76.0, 0.0, 0.0), v(1.0, 0.9, 1.0), |b| {
                        b.ring(Vec3::ZERO, Quat::IDENTITY, 0.62, 0.2, 0.0, dark);
                    });
                });
                b.body(|b| {
                    b.at(v(0.0, 0.86, 0.03), turn(90.0, 0.0, 0.0), v(1.0, 0.92, 1.0), |b| {
                        b.ring(Vec3::ZERO, Quat::IDENTITY, belly * 0.68, 0.11, 0.0, dark);
                    });
                });
                for m in [-1.0f32, 1.0] {
                    b.body(|b| {
                        b.limb(v(m * 0.17, 2.36, z * 1.0), v(m * 0.2, 2.2, z * 1.2), v(m * 0.19, 1.92, z * 1.08), 0.032, 0.032, cloth(CREAM));
                        b.ball(v(m * 0.19, 1.9, z * 1.08), 0.055, bead(CREAM));
                    });
                }
            }
            "vest" => {
                for m in [-1.0f32, 1.0] {
                    b.body(|b| {
                        self.strap(b, [(m * 0.24, 2.48), (m * 0.25, 1.8), (m * 0.25, 1.05)], 0.05, dark);
                    });
                }
                self.buttons(b, &[2.1, 1.8, 1.5], bead(0x6b4a2f));
            }
            "peasant" | "tunic" | "monk" => b.body(|b| {
                let rope = cloth(0xc9a26b).like(RIBS, 0x8a6a34, 1.0, 0.5, 1.0);
                b.at(v(0.0, 1.52, 0.03), turn(90.0, 0.0, 0.0), v(1.0, 0.92, 1.0), |b| {
                    b.ring(Vec3::ZERO, Quat::IDENTITY, belly * 0.95, 0.075, 0.0, rope);
                });
                b.drop(v(0.2, 1.5, belly * 0.9), v(0.27, 1.05, belly * 1.0), 0.07, 0.06, rope).melt(0.04);
            }),
            "apron" => self.buttons(b, &[], bead(CREAM)),
            "plain" | "" if self.top != self.skin => b.body(|b| {
                // a soft collar
                b.at(v(0.0, 2.5, 0.02), turn(84.0, 0.0, 0.0), v(1.0, 0.95, 1.0), |b| {
                    b.ring(Vec3::ZERO, Quat::IDENTITY, 0.5, 0.075, 0.0, dark);
                });
            }),
            _ => {}
        }
        if self.medals {
            for i in 0..3 {
                let x = 0.2 + i as f32 * 0.21;
                let at = v(x * (0.8 + 0.2 * f), 2.3 - i as f32 * 0.015, z * (0.99 - i as f32 * 0.09));
                b.body(|b| {
                    b.block_turned(at, turn(-14.0, x * 40.0, 0.0), v(0.075, 0.1, 0.035), 0.02, cloth([RED, BLUE, YELLOW][i]));
                });
                b.body(|b| {
                    b.star(at + v(0.0, -0.2, 0.05), turn(-4.0, x * 40.0, 0.0), 0.12, 0.45, 0.035, metal(GOLD));
                });
            }
        }
        if let Some(c) = self.cape {
            let sway = (self.now * 2.0).sin() * 0.08;
            b.body(|b| {
                b.at(v(sway, 1.45, -0.2), turn(7.0, 0.0, 0.0), v(1.0, 1.0, 0.55), |b| {
                    b.drape(Vec3::ZERO, 1.5, 0.75, 1.15, 8.0, 0.08, 0.05, cloth(c));
                    b.block(v(0.0, 0.0, 1.5), v(3.0, 3.0, 1.4), 0.0, Stuff::default()).cut();
                });
            });
        }
    }

    /// How far the front of the chest stands out here: things that lie on it need to know.
    fn front(&self, x: f32, y: f32) -> f32 {
        let f = self.fat;
        let (chest, belly) = (0.74 + (f - 1.0) * 0.34, 0.94 * (0.42 + 0.58 * f));
        let mut z = 2.4;
        for _ in 0..30 {
            z -= face::eggs(v(x, y, z), (v(0.0, 1.38, 0.03), v(belly, 0.74, belly * 0.92)), (v(0.0, 2.02, 0.0), v(chest, 0.72, chest * 0.88)), 0.5) * 0.8;
        }
        // beside the body there is no front
        z.max(0.0)
    }
    fn buttons(&self, b: &mut Build, at: &[f32], s: Stuff) {
        for y in at {
            b.body(|b| drop(b.ball(v(0.07, *y, self.front(0.07, *y) + 0.02), 0.055, s)));
        }
    }
    /// A band that lies on the chest, through three points of it.
    fn strap(&self, b: &mut Build, through: [(f32, f32); 3], thick: f32, s: Stuff) {
        let [a, m, c] = through.map(|(x, y)| v(x, y, self.front(x, y) + thick * 0.3));
        b.limb(a, m * 2.0 - (a + c) * 0.5, c, thick, thick * 0.85, s).melt(0.02);
    }

    fn stethoscope(&self, b: &mut Build) {
        let tube = plastic(0x2f3440).rough(0.3);
        b.body(|b| {
            self.strap(b, [(-0.42, 2.56), (-0.5, 2.1), (-0.2, 1.78)], 0.055, tube);
            self.strap(b, [(0.42, 2.56), (0.54, 2.1), (0.36, 1.66)], 0.055, tube);
            b.rod_turned(v(0.36, 1.56, self.front(0.36, 1.56) + 0.03), turn(82.0, 20.0, 0.0), 0.16, 0.16, 0.05, 0.03, metal(0xc9ced6));
        });
    }
}

/// Skins of the 2D people are pale on white paper; under warm lamps they need more colour.
pub fn warm(c: u32) -> u32 {
    mix(c, 0xe07b4a, 0.14)
}
fn ermine() -> Stuff {
    cloth(0xf6f0e4).like(SPOTS, 0x241c20, 3.0, 1.0, 0.5).fuzzy(1.4)
}
/// Numbers made of strokes, painted on a shirt.
pub(crate) fn digits(b: &mut Build, text: &str, at: Vec3, high: f32, s: Stuff) {
    // top, upper left, upper right, middle, lower left, lower right, bottom
    const LINES: [u8; 10] = [0b1110111, 0b0010010, 0b1011101, 0b1011011, 0b0111010, 0b1101011, 0b1101111, 0b1010010, 0b1111111, 0b1111011];
    let all: Vec<u32> = text.chars().filter_map(|c| c.to_digit(10)).take(3).collect();
    let (h, w) = (high / 2.0, high * 0.26);
    for (i, d) in all.iter().enumerate() {
        let x = (i as f32 - (all.len() as f32 - 1.0) / 2.0) * high * 0.78;
        let on = |k: u8| LINES[*d as usize] >> (6 - k) & 1 == 1;
        let strokes = [(0, 0.0, h, true), (1, -w, h / 2.0, false), (2, w, h / 2.0, false), (3, 0.0, 0.0, true), (4, -w, -h / 2.0, false), (5, w, -h / 2.0, false), (6, 0.0, -h, true)];
        for (_, dx, dy, flat) in strokes.into_iter().filter(|s| on(s.0)) {
            let half = if flat { v(w + 0.035, 0.038, 0.8) } else { v(0.038, h / 2.0 + 0.035, 0.8) };
            b.block(at + v(x + dx, dy, 0.0), half, 0.02, s).paint(0.004);
        }
    }
}
