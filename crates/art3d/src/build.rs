//! Puts round shapes together. Every body, thing and room is made with this.
//! Lengths: 1 here is 100 points of the 2D stage; y goes up, z comes towards the camera.
use crate::gpu::{Light, Look, Shape, Stuff, View};
use crate::relief::Relief;
use glam::{Affine3A, EulerRot, Quat, Vec3, Vec3A};
use std::sync::Arc;

pub const BALL: u32 = 0;
pub const EGG: u32 = 1;
pub const BOX: u32 = 2;
pub const DROP: u32 = 3;
pub const ROD: u32 = 4;
pub const RING: u32 = 5;
pub const LIMB: u32 = 6;
pub const RELIEF: u32 = 7;
pub const DRAPE: u32 = 8;
pub const CURTAIN: u32 = 9;
pub const ROOF: u32 = 10;
pub const DOME: u32 = 11;
pub const STAR: u32 = 12;
pub const HILL: u32 = 13;

const CUT: u32 = 1;
const PAINT: u32 = 3;

/// Bodies with this bit get no lines in the drawn look; the same number is in shader/drawn.wgsl.
const BARE: u32 = 0x8000;

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
/// Turned around x, then y, then z, in degrees.
pub fn turn(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(EulerRot::ZYX, z.to_radians(), y.to_radians(), x.to_radians())
}

/// Everything one picture shows.
#[derive(Default, Clone)]
pub struct Scene {
    pub view: View,
    pub shapes: Vec<Shape>,
    pub stuffs: Vec<Stuff>,
    pub lights: Vec<Light>,
    pub reliefs: Vec<Arc<Relief>>,
    pub look: Look,
}

pub struct Build {
    pub scene: Scene,
    at: Affine3A,
    body: u32,
}

impl Default for Build {
    fn default() -> Self {
        Self::new()
    }
}

/// A shape that was just added, to say more about it.
pub struct Put<'a>(&'a mut Shape, f32);

impl Put<'_> {
    /// Melts into the shapes before it, over this length.
    pub fn melt(self, k: f32) -> Self {
        self.0.c[0] = k * self.1;
        self
    }
    /// Takes away instead of adding.
    pub fn cut(self) -> Self {
        self.0.i[1] = CUT;
        self
    }
    /// Only colours what is already there; soft = how far the edge runs.
    pub fn paint(self, soft: f32) -> Self {
        self.0.i[1] = PAINT;
        self.0.c[3] = soft * self.1;
        self
    }
    /// The border to the shape before it runs over this length.
    pub fn soft(self, k: f32) -> Self {
        self.0.c[3] = k * self.1;
        self
    }
    /// n of them side by side along x.
    pub fn many(self, n: u32, step: f32) -> Self {
        self.0.b[2] = (n.max(1) - 1) as f32 / 2.0;
        self.0.b[3] = step;
        self.0.s[3] += self.0.b[2] * step * self.1 * 1.2;
        self
    }
}

impl Build {
    pub fn new() -> Self {
        // stuff 0 means: keep the colour that is there
        Self { scene: Scene { stuffs: vec![Stuff::default()], ..Default::default() }, at: Affine3A::IDENTITY, body: 0 }
    }

    /// What is added inside melts only with itself.
    pub fn body(&mut self, f: impl FnOnce(&mut Self)) {
        self.next();
        f(self);
        self.next();
    }
    /// Small loose things such as snow: lines of ink would make black dots of them.
    pub fn bare(&mut self, f: impl FnOnce(&mut Self)) {
        self.next();
        self.body |= BARE;
        f(self);
        self.next();
        self.body &= !BARE;
    }
    /// The number of the next body, to tell the place from those who stand in it.
    pub fn bodies(&self) -> u32 {
        self.body & !BARE
    }
    /// From here on a new body.
    pub fn next(&mut self) {
        self.body += 1;
    }
    /// Inside, everything is moved, turned and sized.
    pub fn at(&mut self, place: Vec3, turned: Quat, size: Vec3, f: impl FnOnce(&mut Self)) {
        let old = self.at;
        self.at = old * Affine3A::from_scale_rotation_translation(size, turned, place);
        f(self);
        self.at = old;
    }
    pub fn moved(&mut self, place: Vec3, f: impl FnOnce(&mut Self)) {
        self.at(place, Quat::IDENTITY, Vec3::ONE, f);
    }
    pub fn turned(&mut self, place: Vec3, turned: Quat, f: impl FnOnce(&mut Self)) {
        self.at(place, turned, Vec3::ONE, f);
    }
    /// Where a point of the current body is in the room.
    pub fn world(&self, p: Vec3) -> Vec3 {
        self.at.transform_point3(p)
    }
    /// The current place, to put something there later.
    pub fn place(&self) -> Affine3A {
        self.at
    }
    pub fn from(&mut self, at: Affine3A, f: impl FnOnce(&mut Self)) {
        let old = std::mem::replace(&mut self.at, at);
        f(self);
        self.at = old;
    }

    fn stuff(&mut self, s: Stuff) -> u32 {
        let all = &mut self.scene.stuffs;
        if let Some(i) = all.iter().position(|o| *o == s) {
            return i as u32;
        }
        all.push(s);
        all.len() as u32 - 1
    }

    fn put(&mut self, kind: u32, at: Vec3, turned: Quat, a: [f32; 4], b: [f32; 4], reach: f32, s: Stuff) -> Put<'_> {
        let m = self.at * Affine3A::from_rotation_translation(turned, at);
        let (small, large, mean) = sizes(&m);
        let back = m.inverse();
        let (x, y, z, t) = (back.x_axis, back.y_axis, back.z_axis, back.translation);
        let row = |i: usize| [x[i], y[i], z[i], t[i]];
        let stuff = self.stuff(s);
        let c = m.translation;
        self.scene.shapes.push(Shape { m: [row(0), row(1), row(2)], a, b, c: [0.0, small, 0.0, 0.0], s: [c.x, c.y, c.z, reach * large], i: [kind, 0, stuff, self.body] });
        Put(self.scene.shapes.last_mut().expect("just added"), mean)
    }

    pub fn ball(&mut self, at: Vec3, r: f32, s: Stuff) -> Put<'_> {
        self.put(BALL, at, Quat::IDENTITY, [r, 0.0, 0.0, 0.0], [0.0; 4], r, s)
    }
    pub fn egg(&mut self, at: Vec3, r: Vec3, s: Stuff) -> Put<'_> {
        self.put(EGG, at, Quat::IDENTITY, [r.x, r.y, r.z, 0.0], [0.0; 4], r.max_element(), s)
    }
    pub fn egg_turned(&mut self, at: Vec3, t: Quat, r: Vec3, s: Stuff) -> Put<'_> {
        self.put(EGG, at, t, [r.x, r.y, r.z, 0.0], [0.0; 4], r.max_element(), s)
    }
    /// A box by its middle and half its size, with round edges.
    pub fn block(&mut self, at: Vec3, half: Vec3, round: f32, s: Stuff) -> Put<'_> {
        self.block_turned(at, Quat::IDENTITY, half, round, s)
    }
    pub fn block_turned(&mut self, at: Vec3, t: Quat, half: Vec3, round: f32, s: Stuff) -> Put<'_> {
        self.put(BOX, at, t, [half.x, half.y, half.z, 0.0], [round.min(half.min_element()), 0.0, 0.0, 0.0], half.length(), s)
    }
    /// From one point to another, thick at one end and thin at the other.
    pub fn drop(&mut self, from: Vec3, to: Vec3, r1: f32, r2: f32, s: Stuff) -> Put<'_> {
        let d = to - from;
        let h = d.length().max(0.001);
        let t = Quat::from_rotation_arc(Vec3::Y, d / h);
        self.put(DROP, from, t, [r1, h, r2, 0.0], [0.0; 4], h + r1.max(r2), s)
    }
    /// A round thing standing upright by its middle: radius below, radius above, half its height.
    pub fn rod(&mut self, at: Vec3, r1: f32, r2: f32, half: f32, round: f32, s: Stuff) -> Put<'_> {
        self.rod_turned(at, Quat::IDENTITY, r1, r2, half, round, s)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn rod_turned(&mut self, at: Vec3, t: Quat, r1: f32, r2: f32, half: f32, round: f32, s: Stuff) -> Put<'_> {
        let round = round.min(half).min(r1.min(r2));
        self.put(ROD, at, t, [r1, half, r2, 0.0], [round, 0.0, 0.0, 0.0], half.hypot(r1.max(r2)), s)
    }
    /// A ring that faces the camera; open = half of the missing part at the top, in degrees.
    pub fn ring(&mut self, at: Vec3, t: Quat, big: f32, thin: f32, open: f32, s: Stuff) -> Put<'_> {
        // the shader counts the part that is there
        let angle = if open > 0.0 { (180.0 - open).to_radians() } else { 0.0 };
        let t = if open > 0.0 { t * Quat::from_rotation_z(std::f32::consts::PI) } else { t };
        self.put(RING, at, t, [big, thin, angle, 0.0], [0.0; 4], big + thin, s)
    }
    /// A bent tube through a (thick r1) and c (thick r2), pulled towards b.
    pub fn limb(&mut self, a: Vec3, b: Vec3, c: Vec3, r1: f32, r2: f32, s: Stuff) -> Put<'_> {
        let (_, _, mean) = sizes(&self.at);
        // a perfectly straight line has no bend to calculate with
        let least = 0.05 * a.distance(c).max(0.05);
        let b = if (a - b * 2.0 + c).length() < least { b + v(0.4, 0.4, 0.7) * least } else { b };
        let [a, b, c] = [a, b, c].map(|p| self.world(p));
        let stuff = self.stuff(s);
        let mid = (a + c) * 0.5 * 0.5 + b * 0.5;
        let reach = [a, b, c].iter().map(|p| p.distance(mid)).fold(0.0, f32::max) + r1.max(r2) * mean;
        let row = |p: Vec3| [p.x, p.y, p.z, 0.0];
        self.scene.shapes.push(Shape { m: [row(a), row(b), row(c)], a: [r1 * mean, r2 * mean, 0.0, 0.0], b: [0.0; 4], c: [0.0, 1.0, 0.0, 0.0], s: [mid.x, mid.y, mid.z, reach], i: [LIMB, 0, stuff, self.body] });
        Put(self.scene.shapes.last_mut().expect("just added"), mean)
    }
    /// A drawing as a thick piece of plastic: half its width and height, half its thickness.
    pub fn relief(&mut self, at: Vec3, t: Quat, half: (f32, f32), thick: f32, r: &Arc<Relief>, s: Stuff) -> Put<'_> {
        let place = self.scene.reliefs.iter().position(|o| o.key == r.key).unwrap_or_else(|| {
            self.scene.reliefs.push(r.clone());
            self.scene.reliefs.len() - 1
        });
        let p = self.put(RELIEF, at, t, [half.0, half.1, thick, thick * 0.5], [thick * 0.9, 0.0, 0.0, 0.0], half.0.hypot(half.1) + thick, s);
        p.0.c[2] = place as f32;
        p
    }
    /// A skirt or a robe: like a rod, with folds that get deeper towards the hem.
    #[allow(clippy::too_many_arguments)]
    pub fn drape(&mut self, at: Vec3, r1: f32, r2: f32, half: f32, folds: f32, deep: f32, round: f32, s: Stuff) -> Put<'_> {
        self.put(DRAPE, at, Quat::IDENTITY, [r1, half, r2, deep], [round, folds, 0.0, 0.0], half.hypot(r1.max(r2) + deep), s)
    }
    pub fn curtain(&mut self, at: Vec3, half: Vec3, folds: f32, deep: f32, s: Stuff) -> Put<'_> {
        self.put(CURTAIN, at, Quat::IDENTITY, [half.x, half.y, half.z, deep], [half.z * 0.9, folds, 0.0, 0.0], half.length() + deep * 2.0, s)
    }
    /// A gable: half its width, its height, half its depth. It stands on its place.
    pub fn roof(&mut self, at: Vec3, t: Quat, half: Vec3, s: Stuff) -> Put<'_> {
        self.put(ROOF, at, t, [half.x, half.y, half.z, 0.0], [0.04, 0.0, 0.0, 0.0], half.length(), s)
    }
    /// The part of an egg above "cut"; hollow = thickness of the shell, 0 = full.
    pub fn dome(&mut self, at: Vec3, t: Quat, r: Vec3, cut: f32, hollow: f32, s: Stuff) -> Put<'_> {
        self.put(DOME, at, t, [r.x, r.y, r.z, 0.0], [cut, hollow, 0.0, 0.0], r.max_element() + hollow, s)
    }
    pub fn star(&mut self, at: Vec3, t: Quat, r: f32, inner: f32, thick: f32, s: Stuff) -> Put<'_> {
        self.put(STAR, at, t, [r, inner, thick, 0.0], [thick * 0.6, 0.0, 0.0, 0.0], r + thick, s)
    }
    /// Ground lifted by waves: how many, how high, half its depth, where the waves begin.
    pub fn hill(&mut self, at: Vec3, waves: f32, high: f32, deep: f32, begin: f32, s: Stuff) -> Put<'_> {
        self.put(HILL, at, Quat::IDENTITY, [waves, high, deep, 0.0], [begin, 0.0, 0.0, 0.0], 60.0, s)
    }

    /// A round lamp: the larger it is, the softer its shadows. inside = its shade throws no shadow up to here.
    pub fn lamp(&mut self, at: Vec3, r: f32, color: [f32; 3], inside: f32) {
        let p = self.world(at);
        self.scene.lights.push(Light { at: [p.x, p.y, p.z, r], color: [color[0], color[1], color[2], 0.0], dir: [0.0; 4], more: [inside, 0.0, 0.0, 0.0] });
    }
    /// Sun or moon: from very far away, "to" points at it.
    pub fn sun(&mut self, to: Vec3, soft: f32, color: [f32; 3]) {
        let d = to.normalize();
        self.scene.lights.push(Light { at: [0.0, 0.0, 0.0, soft], color: [color[0], color[1], color[2], 1.0], dir: [d.x, d.y, d.z, 0.0], more: [0.0; 4] });
    }
    /// A lamp that shines in one direction; open = half of its cone in degrees.
    pub fn spot(&mut self, at: Vec3, to: Vec3, r: f32, open: f32, color: [f32; 3]) {
        let d = (to - at).normalize();
        self.scene.lights.push(Light { at: [at.x, at.y, at.z, r], color: [color[0], color[1], color[2], 2.0], dir: [d.x, d.y, d.z, open.to_radians().cos()], more: [0.0, 0.08, 0.0, 0.0] });
    }
}

/// The box around a shape in the room: its middle, and half its size.
pub fn around(s: &Shape) -> (Vec3, Vec3) {
    let [x, y, z, _] = s.a;
    if s.i[0] == LIMB {
        let [a, b, c] = s.m.map(|p| v(p[0], p[1], p[2]));
        let on = |k: f32| a.lerp(b, k).lerp(b.lerp(c, k), k);
        let all = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0].map(on);
        let (lo, hi) = all.iter().fold((a, a), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        return ((lo + hi) * 0.5, (hi - lo) * 0.5 + Vec3::splat(x.max(y)));
    }
    let round = |r: f32, h: f32| v(r, h, r);
    let (mid, mut half) = match s.i[0] {
        BALL => (Vec3::ZERO, Vec3::splat(x)),
        EGG | DOME | BOX | RELIEF => (Vec3::ZERO, v(x, y, z)),
        ROD => (Vec3::ZERO, round(x.max(z), y)),
        DRAPE => (Vec3::ZERO, round(x.max(z) + s.a[3], y)),
        DROP => (v(0.0, (y + z - x) * 0.5, 0.0), round(x.max(z), (y + z + x) * 0.5)),
        RING => (Vec3::ZERO, v(x + y, x + y, y)),
        STAR => (Vec3::ZERO, v(x, x, z)),
        _ => return (v(s.s[0], s.s[1], s.s[2]), Vec3::splat(s.s[3])),
    };
    half.x += s.b[2] * s.b[3];
    let [r0, r1, r2] = s.m.map(|r| v(r[0], r[1], r[2]));
    let out = glam::Mat3::from_cols(r0, r1, r2).transpose().inverse();
    let (cx, cy, cz) = (out.x_axis * half.x, out.y_axis * half.y, out.z_axis * half.z);
    let size = match s.i[0] {
        BALL | EGG | DOME => (cx * cx + cy * cy + cz * cz).map(f32::sqrt),
        ROD | DRAPE | DROP => (cx * cx + cz * cz).map(f32::sqrt) + cy.abs(),
        _ => cx.abs() + cy.abs() + cz.abs(),
    };
    (v(s.s[0], s.s[1], s.s[2]) + out * mid, size)
}

/// Smallest, largest and middle size of a transform.
fn sizes(m: &Affine3A) -> (f32, f32, f32) {
    let l = [m.matrix3.x_axis, m.matrix3.y_axis, m.matrix3.z_axis].map(|a: Vec3A| a.length());
    let (lo, hi) = (l.iter().copied().fold(f32::MAX, f32::min), l.iter().copied().fold(0.0, f32::max));
    (lo.max(1e-3), hi, (l[0] * l[1] * l[2]).abs().cbrt().max(1e-3))
}

/// 0xrrggbb as light, for lamps.
pub fn glowing(c: u32, strength: f32) -> [f32; 3] {
    [16, 8, 0].map(|s| ((c >> s & 255) as f32 / 255.0).powf(2.2) * strength)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_around_a_shape_is_tight() {
        let mut b = Build::new();
        let s = Stuff::default();
        b.at(v(1.0, 2.0, 0.0), Quat::IDENTITY, v(2.0, 1.0, 1.0), |b| {
            b.egg(v(0.5, 0.0, 0.0), v(1.0, 0.5, 0.2), s);
            b.block_turned(Vec3::ZERO, turn(0.0, 0.0, 90.0), v(1.0, 0.5, 0.2), 0.0, s);
            b.drop(Vec3::ZERO, v(0.0, -2.0, 0.0), 0.1, 0.1, s);
        });
        b.limb(Vec3::ZERO, v(1.0, 0.0, 0.0), v(2.0, 0.0, 0.0), 0.1, 0.1, s);
        let near = |(m, h): (Vec3, Vec3), m1: Vec3, h1: Vec3| assert!(m.distance(m1) < 0.1 && h.distance(h1) < 0.1, "{m} {h}");
        let all: Vec<_> = b.scene.shapes.iter().map(around).collect();
        near(all[0], v(2.0, 2.0, 0.0), v(2.0, 0.5, 0.2));
        near(all[1], v(1.0, 2.0, 0.0), v(1.0, 1.0, 0.2));
        near(all[2], v(1.0, 1.0, 0.0), v(0.2, 1.1, 0.1));
        near(all[3], v(1.0, 0.0, 0.0), v(1.1, 0.1, 0.1));
    }
}
