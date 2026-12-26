//! The animals: round toys like the people. Two plans, four legs and two legs, and a table of sizes.
use crate::build::{Build, turn, v};
use crate::face::{self, Face};
use crate::stuff::*;
use glam::Vec3;
use std::f32::consts::{PI, TAU};
use studio_art::gfx::{mix, rnd};
use studio_art::stage::State;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ear {
    Point,
    Round,
    Long,
    Hang,
    Big,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tail {
    Curl,
    Bush,
    Thin,
    Hair,
    Stub,
}
/// An animal with four legs. Lengths as for people: 1 = 100 points of the stage.
#[derive(Clone, Copy, Debug)]
struct Four {
    coat: u32,
    belly: u32,
    /// Half the length of the body and how thick it is.
    body: (f32, f32),
    leg: (f32, f32),
    /// How far the head is over the back and before the chest, and its size.
    neck: (f32, f32),
    head: f32,
    /// Length and thickness of the nose.
    nose: (f32, f32),
    ear: Ear,
    tail: Tail,
    /// 0 = nothing, 1 = hair on the neck, 2 = all around the head.
    mane: u8,
    horns: u8,
    pattern: u32,
}
/// A bird: size of the body, neck, legs, beak.
#[derive(Clone, Copy, Debug)]
struct Bird {
    coat: u32,
    belly: u32,
    body: f32,
    neck: f32,
    leg: f32,
    head: f32,
    beak: (f32, f32, u32),
    comb: bool,
    shaggy: bool,
}

const F: Four = Four { coat: 0xb57b45, belly: 0xf0dcc0, body: (0.95, 0.62), leg: (0.75, 0.2), neck: (0.45, 0.35), head: 0.72, nose: (0.42, 0.34), ear: Ear::Hang, tail: Tail::Curl, mane: 0, horns: 0, pattern: 0 };

fn four(kind: &str) -> Option<Four> {
    Some(match kind {
        "dog" | "guide-dog" | "service-dog" => F,
        "poodle" => Four { coat: 0xe9dccb, belly: 0xf6eee2, pattern: FUR, ..F },
        "cat" | "black-cat" => Four { coat: if kind == "cat" { 0x6f6a78 } else { 0x2f2b33 }, belly: 0xe9e3dc, body: (0.85, 0.52), leg: (0.7, 0.16), neck: (0.5, 0.25), head: 0.74, nose: (0.1, 0.24), ear: Ear::Point, tail: Tail::Thin, ..F },
        "rat" | "mouse" => Four { coat: 0x8b8691, belly: 0xd8d0d0, body: (0.8, 0.6), leg: (0.35, 0.13), neck: (0.1, 0.4), head: 0.6, nose: (0.5, 0.26), ear: Ear::Big, tail: Tail::Thin, ..F },
        "horse" | "racehorse" => Four { coat: 0x8a5230, belly: 0xa86a40, body: (1.35, 0.78), leg: (1.75, 0.22), neck: (1.45, 0.75), head: 0.66, nose: (0.8, 0.4), ear: Ear::Point, tail: Tail::Hair, mane: 1, ..F },
        "unicorn" => Four { coat: 0xf3ecf0, belly: 0xffffff, horns: 3, ..four("horse")? },
        "donkey" => Four { coat: 0x8d8791, belly: 0xd8d2cc, ear: Ear::Long, body: (1.15, 0.72), leg: (1.35, 0.2), ..four("horse")? },
        "zebra" => Four { coat: 0xf3eee6, belly: 0xf3eee6, pattern: STRIPES, ..four("horse")? },
        "cow" | "ox" | "water-buffalo" | "bison" => Four { coat: if kind == "cow" { 0xf3ead8 } else if kind == "ox" { 0x9a5a34 } else { 0x5a463c }, belly: 0xf0dcc8, body: (1.3, 0.95), leg: (1.0, 0.24), neck: (0.65, 0.6), head: 0.74, nose: (0.6, 0.46), ear: Ear::Hang, tail: Tail::Hair, horns: 1, pattern: if kind == "cow" { MARBLE } else { 0 }, ..F },
        "pig" | "boar" => Four { coat: if kind == "pig" { 0xf0a8a4 } else { 0x7a5a48 }, belly: 0xf6c4bc, body: (1.05, 0.86), leg: (0.5, 0.2), neck: (0.25, 0.5), head: 0.76, nose: (0.42, 0.34), ear: Ear::Point, tail: Tail::Stub, ..F },
        "ewe" | "sheep" | "ram" => Four { coat: 0xf6f0e4, belly: 0xf6f0e4, body: (1.0, 0.92), leg: (0.6, 0.15), neck: (0.45, 0.45), head: 0.56, nose: (0.36, 0.32), ear: Ear::Hang, tail: Tail::Stub, horns: (kind == "ram") as u8 * 2, pattern: FUR, ..F },
        "goat" => Four { coat: 0xe6dccb, belly: 0xf6eee2, body: (0.95, 0.62), leg: (0.95, 0.15), neck: (0.75, 0.4), head: 0.56, nose: (0.5, 0.28), horns: 2, tail: Tail::Stub, ..F },
        "deer" | "moose" => Four { coat: 0xa8683c, belly: 0xf0dcc0, body: (1.05, 0.62), leg: (1.45, 0.14), neck: (1.15, 0.5), head: 0.52, nose: (0.5, 0.26), ear: Ear::Point, tail: Tail::Stub, horns: 4, ..F },
        "lion" => Four { coat: 0xd9a04c, belly: 0xf0d8a8, body: (1.2, 0.76), leg: (0.95, 0.24), neck: (0.6, 0.4), head: 0.82, nose: (0.3, 0.36), ear: Ear::Round, tail: Tail::Thin, mane: 2, ..F },
        "tiger" | "leopard" => Four { coat: if kind == "tiger" { 0xe88a34 } else { 0xe0ac4c }, belly: 0xf8eedc, mane: 0, pattern: if kind == "tiger" { STRIPES } else { SPOTS }, ..four("lion")? },
        "bear" | "polar-bear" | "panda" | "koala" => Four { coat: match kind { "bear" => 0x7a4e32, "polar-bear" => 0xf3eee4, "panda" => 0xf3eee4, _ => 0x8d8f9c }, belly: if kind == "panda" { 0x2f2b33 } else { 0xd8c4a8 }, body: (1.2, 1.0), leg: (0.7, 0.32), neck: (0.4, 0.5), head: 0.84, nose: (0.36, 0.34), ear: Ear::Round, tail: Tail::Stub, ..F },
        "fox" | "wolf" => Four { coat: if kind == "fox" { 0xd8642c } else { 0x7d828e }, belly: 0xf6ece0, body: (0.95, 0.54), leg: (0.75, 0.16), neck: (0.45, 0.3), head: 0.68, nose: (0.5, 0.26), ear: Ear::Point, tail: Tail::Bush, ..F },
        "rabbit" => Four { coat: 0xd8c4b0, belly: 0xf6eee4, body: (0.62, 0.62), leg: (0.36, 0.18), neck: (0.45, 0.2), head: 0.62, nose: (0.14, 0.26), ear: Ear::Long, tail: Tail::Stub, ..F },
        "elephant" | "mammoth" => Four { coat: if kind == "elephant" { 0x9a9eac } else { 0x7a5238 }, belly: 0xb8bcc8, body: (1.55, 1.35), leg: (1.1, 0.42), neck: (0.65, 0.75), head: 1.05, nose: (0.0, 0.34), ear: Ear::Big, tail: Tail::Thin, horns: 5, ..F },
        "camel" | "two-hump-camel" => Four { coat: 0xc99a5c, belly: 0xdcb888, body: (1.3, 0.78), leg: (1.6, 0.2), neck: (1.2, 0.95), head: 0.54, nose: (0.55, 0.3), ear: Ear::Round, tail: Tail::Hair, horns: 6, ..F },
        _ => return None,
    })
}
fn bird(kind: &str) -> Option<Bird> {
    let b = Bird { coat: 0x8fa0b3, belly: 0xd4dce4, body: 0.78, neck: 0.55, leg: 0.42, head: 0.44, beak: (0.3, 0.11, 0xe8a03c), comb: false, shaggy: false };
    Some(match kind {
        "emu" => Bird { coat: 0x7a5c47, belly: 0x94745c, body: 1.12, neck: 1.75, leg: 1.75, head: 0.5, beak: (0.62, 0.15, 0x3f3a40), shaggy: true, ..b },
        "pigeon" | "bird" => Bird { coat: if kind == "bird" { 0x4f8fc4 } else { 0x8fa0b3 }, ..b },
        "blackbird" | "crow" => Bird { coat: 0x2b2a33, belly: 0x3a3944, ..b },
        "duck" => Bird { coat: 0x9a7a58, belly: 0xe6dccb, body: 0.85, head: 0.5, beak: (0.42, 0.17, 0xf0a030), ..b },
        "swan" => Bird { coat: 0xf6f2ea, belly: 0xffffff, body: 1.05, neck: 1.5, head: 0.4, beak: (0.4, 0.12, 0xe88030), ..b },
        "flamingo" => Bird { coat: 0xf08a94, belly: 0xf8b4b4, body: 0.72, neck: 1.6, leg: 1.8, head: 0.36, beak: (0.42, 0.14, 0x3f3a40), ..b },
        "chicken" | "rooster" => Bird { coat: if kind == "chicken" { 0xf6ecdc } else { 0xb8502c }, belly: 0xf0d8b0, body: 0.88, neck: 0.65, leg: 0.5, head: 0.46, beak: (0.26, 0.12, 0xf0a030), comb: true, ..b },
        "eagle" => Bird { coat: 0x5f4030, belly: 0x7a563f, body: 0.95, neck: 0.65, head: 0.5, beak: (0.38, 0.17, 0xf0b030), ..b },
        "owl" => Bird { coat: 0x8a6444, belly: 0xd8bc94, body: 0.92, neck: 0.42, leg: 0.3, head: 0.74, beak: (0.16, 0.1, 0xe8a03c), ..b },
        "penguin" => Bird { coat: 0x2f3444, belly: 0xf6f2ea, body: 1.0, neck: 0.6, leg: 0.2, head: 0.62, beak: (0.3, 0.12, 0xf0a030), ..b },
        "parrot" => Bird { coat: 0xc8402c, belly: 0xe9b44c, body: 0.8, head: 0.52, beak: (0.28, 0.18, 0x3f3a40), ..b },
        _ => return None,
    })
}

/// The animal inside a name of the script language: "dog", "icon:horse".
pub fn name(kind: &str) -> Option<&str> {
    let own = matches!(kind, "emu" | "rat" | "cat" | "bat" | "pigeon" | "dog");
    let k = if own { kind } else { kind.strip_prefix("icon:")? };
    (matches!(k, "bat" | "snake") || four(k).is_some() || bird(k).is_some()).then_some(k)
}
/// How tall it stands, without its size on stage.
pub fn tall(kind: &str) -> f32 {
    if let Some(a) = four(kind) {
        return a.leg.0 + a.body.1 * 1.7 + a.neck.0 + a.head;
    }
    bird(kind).map_or(1.7, |a| a.leg + a.body * 1.3 + a.neck + a.head)
}

/// The same animal with only a few shapes, for a crowd.
pub struct Simple {
    pub coat: u32,
    pub nose: u32,
    pub bird: bool,
    pub body: (f32, f32),
    pub leg: f32,
    pub thin: f32,
    pub neck: f32,
    pub head: f32,
    pub long: f32,
}
pub fn simple(kind: &str) -> Option<Simple> {
    if let Some(a) = four(kind) {
        return Some(Simple { coat: a.coat, nose: a.belly, bird: false, body: a.body, leg: a.leg.0, thin: a.leg.1, neck: a.neck.0, head: a.head, long: a.nose.0 });
    }
    bird(kind).map(|a| Simple { coat: a.coat, nose: a.beak.2, bird: true, body: (a.body * 1.1, a.body * 0.86), leg: a.leg, thin: 0.12, neck: a.neck, head: a.head, long: a.beak.0 })
}
/// How large it is drawn, so that it is as high as on the flat stage.
pub fn size(kind: &str) -> f32 {
    match kind {
        "cat" => 1.36,
        "rat" => 1.2,
        "bat" => 1.05,
        "emu" => 1.06,
        // icons are 256 points high; large animals may look a little larger
        k if k.starts_with("icon:") => 2.75 / tall(&k[5..]).max(0.5) * if tall(&k[5..]) > 3.4 { 1.25 } else { 1.0 },
        _ => 1.0,
    }
}

/// What moves it at this moment.
struct Mood {
    face: Face,
    look: f32,
    talk: f32,
    run: bool,
    walk: bool,
    sit: bool,
    lie: bool,
    beat: f32,
    t: f32,
}

pub fn draw(b: &mut Build, kind: &str, s: &State) {
    let speed = s.speed.abs();
    let p = s.s("pose", "");
    let (run, walk) = (p == "run" || p.is_empty() && speed > 420.0, p == "walk" || p.is_empty() && speed > 40.0);
    let mut f = face::face(s.s("face", if kind == "cat" { "smug" } else { "neutral" }));
    let (old, k) = s.step("face", 0.18);
    if k < 1.0 {
        f = Face::mix(face::face(old.unwrap_or("neutral")), f, k);
    }
    let talk = if s.has("talk") { ((s.now * 9.0).sin() * 0.5 + (s.now * 14.3).sin() * 0.3 + 0.4).clamp(0.0, 1.0) } else { (f.mouth * 3.0).min(1.0) };
    let m = Mood {
        face: f.blinking(s.now, s.seed),
        look: s.f("look", 0.2) + studio_art::gfx::wander(s.seed + 3, s.t * 0.7) * 0.2,
        talk,
        run,
        walk,
        sit: !(run || walk) && (p == "sit" || p.is_empty() && kind == "cat"),
        lie: matches!(p, "lie" | "sleep") || s.s("face", "") == "dead",
        beat: s.t * if run { 3.0 } else { 1.5 } * TAU,
        t: s.t + (s.seed % 9) as f32,
    };
    let yaw = if run || walk { 72.0 } else if m.sit { 24.0 } else { 52.0 };
    let (at, roll) = if m.lie { (v(0.0, 0.5, 0.0), 82.0) } else { (Vec3::ZERO, 0.0) };
    b.turned(at, turn(0.0, yaw, 0.0) * turn(0.0, 0.0, roll), |b| match kind {
        "snake" => snake(b, s, &m),
        "bat" => bat(b, s, &m),
        _ => {
            if let Some(a) = four(kind) {
                on_four(b, kind, &Four { coat: s.color("top", a.coat), belly: s.color("trim", a.belly), ..a }, s, &m, yaw);
            } else if let Some(a) = bird(kind) {
                on_two(b, kind, &Bird { coat: s.color("top", a.coat), ..a }, s, &m, yaw);
            }
        }
    });
}

/// Eyes on a round head of this size: how far apart and how high, in degrees.
fn eyes(b: &mut Build, r: Vec3, apart: f32, up: f32, size: f32, m: &Mood, coat: u32) {
    for q in [-1.0f32, 1.0] {
        let (a, u) = ((apart * q + m.look * 4.0).to_radians(), up.to_radians());
        let d = v(a.sin() * u.cos(), u.sin(), a.cos() * u.cos());
        let n = (d / r).normalize();
        let t = turn(-n.y.asin().to_degrees(), n.x.atan2(n.z).to_degrees(), 0.0);
        b.at(d * r - n * 0.01, t, Vec3::splat(size), |b| {
            face::eye(b, &m.face, q, 1.0, (m.look, 0.0), coat);
            if m.face.angle.abs() > 5.0 {
                b.body(|b| {
                    b.turned(v(0.0, 0.3 + m.face.brow * 0.5, 0.0), turn(0.0, 0.0, m.face.angle * q), |b| {
                        b.limb(v(-0.17, 0.0, -0.03), v(0.0, 0.05, 0.03), v(0.17, 0.0, -0.03), 0.05, 0.05, hair(deep(coat, 0.5)));
                    });
                });
            }
        });
    }
}

fn coat(a: &Four) -> Stuff {
    let s = plastic(a.coat).rough(0.55);
    match a.pattern {
        FUR => cloth(a.coat).like(FUR, pale(a.coat, 0.3), 1.0, 0.7, 2.6).fuzzy(1.4),
        STRIPES => s.like(MARBLE, 0x2f2b33, 1.7, 1.0, 0.0),
        MARBLE => s.like(SPOTS, 0x4a3a36, 0.9, 1.0, 0.0),
        SPOTS => s.like(SPOTS, 0x4a2f1c, 3.0, 0.9, 0.0),
        _ => s.like(SKIN, pale(a.coat, 0.14), 1.2, 0.5, 0.5),
    }
}

fn on_four(b: &mut Build, kind: &str, a: &Four, s: &State, m: &Mood, yaw: f32) {
    let main = coat(a);
    let soft = plastic(a.belly).rough(0.5);
    let (long, thick) = a.body;
    let (leg, lr) = a.leg;
    let bob = if m.run { m.beat.sin().abs() * 0.25 } else if m.walk { m.beat.sin().abs() * 0.07 } else { (m.t * 2.2).sin() * 0.012 };
    let hip = leg + thick * 0.72 + bob;
    // a sitting animal puts its back down and its head up
    let (back, chest) = if m.sit { (v(0.0, thick * 0.95, -long * 0.42), v(0.0, thick * 1.25 + leg * 0.75, long * 0.12)) } else { (v(0.0, hip, -long * 0.55), v(0.0, hip + 0.06, long * 0.5)) };
    let head = chest + v(0.0, thick * 0.35 + a.neck.0 + a.head * 0.32, a.neck.1 * if m.sit { 0.5 } else { 1.0 } + a.head * 0.3) + if m.walk || m.run { v(0.0, (m.beat * 2.0).sin() * 0.04, 0.05) } else { Vec3::ZERO };
    b.body(|b| {
        b.egg(back, v(thick * 1.02, thick * 1.04, thick * 1.08), main);
        b.egg(chest, v(thick * 0.92, thick, thick * 0.94), main).melt(thick * 0.6);
        b.drop(chest + v(0.0, thick * 0.25, thick * 0.25), head - v(0.0, a.head * 0.2, a.head * 0.2), thick * 0.62, a.head * 0.55, main).melt(thick * 0.45);
        if a.horns == 6 {
            for z in if kind == "camel" { vec![0.0] } else { vec![-0.5, 0.5] } {
                b.egg(v(0.0, hip + thick * 0.95, z * long), v(0.42, 0.62, 0.42), main).melt(0.35);
            }
        }
        let dark_leg = if kind == "panda" { plastic(0x2f2b33) } else { main };
        for (i, (x, z)) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
            let phase = m.beat + if m.run { [0.0, 0.5, 3.1, 3.6][i] } else { [0.0, PI, PI, 0.0][i] };
            let go = if m.run { 0.75 } else if m.walk { 0.42 } else { 0.0 } * leg.clamp(0.6, 1.3);
            let (dz, up) = (phase.sin() * go, (phase.cos()).max(0.0) * go * 0.5);
            let from = if m.sit && z < 0.0 { back + v(x * thick * 0.72, -thick * 0.35, thick * 0.2) } else { v(x * thick * 0.52, if m.sit { chest.y - 0.1 } else { hip - thick * 0.3 }, z * long * 0.62) };
            let to = if m.sit { v(x * thick * if z < 0.0 { 0.85 } else { 0.42 }, lr * 0.9, if z < 0.0 { long * 0.35 } else { long * 0.55 }) } else { v(x * thick * 0.55, lr * 0.85 + up, z * long * 0.68 + dz) };
            let knee = (from + to) * 0.5 + v(0.0, 0.0, if z < 0.0 { -0.12 } else { 0.08 } * leg - dz * 0.2);
            b.limb(from, knee, to, lr * 1.35, lr, dark_leg).melt(0.12);
            b.egg(to + v(0.0, -lr * 0.1, lr * 0.4), v(lr * 1.1, lr * 0.78, lr * 1.35), if a.horns == 1 || a.mane == 1 || a.horns == 4 { plastic(0x3a2a2c) } else { soft }).melt(0.04);
        }
        // a pale belly
        b.egg(chest + v(0.0, -thick * 0.75, thick * 0.35), v(thick * 0.6, thick * 1.0, thick * 0.62), soft).paint(0.06);
        tail(b, a, main, back, thick, m);
    });
    b.turned(head, turn(m.talk * -4.0 + if m.run { 8.0 } else { 0.0 }, m.look * 14.0 - yaw * 0.42, s.f("tilt", 0.0) + (m.t * 0.8).sin() * 2.0), |b| head_of(b, kind, a, main, soft, m, s));
}

fn tail(b: &mut Build, a: &Four, main: Stuff, back: Vec3, thick: f32, m: &Mood) {
    let wag = (m.t * if m.talk > 0.05 || m.run { 9.0 } else { 3.0 }).sin();
    let from = back + v(0.0, thick * 0.45, -thick * 0.8);
    match a.tail {
        Tail::Curl => drop(b.limb(from, from + v(wag * 0.2, 0.35, -0.65), from + v(wag * 0.4, 0.95, -0.35), 0.16, 0.1, main).melt(0.1)),
        Tail::Thin => drop(b.limb(from - v(0.0, 0.2, 0.0), from + v(0.35, -0.5, -1.2), from + v(0.6 + wag * 0.25, 1.0, -1.1), 0.12, 0.08, if a.ear == Ear::Big && a.horns == 0 { plastic(0xe0a0a0) } else { main }).melt(0.08)),
        Tail::Bush => {
            b.limb(from, from + v(wag * 0.2, 0.1, -0.7), from + v(wag * 0.5, 0.75, -1.15), 0.18, 0.34, main).melt(0.1);
            b.ball(from + v(wag * 0.55, 0.95, -1.2), 0.3, plastic(a.belly)).melt(0.12);
        }
        Tail::Hair => {
            let h = hair(if a.pattern == STRIPES { 0x2f2b33 } else { deep(a.coat, 0.5) });
            b.limb(from, from + v(wag * 0.15, 0.0, -0.55), from + v(wag * 0.35, -1.15, -0.5), 0.13, 0.2, h).melt(0.06);
        }
        Tail::Stub => drop(b.ball(from + v(0.0, 0.0, -0.05), 0.2, main).melt(0.08)),
    }
}

fn head_of(b: &mut Build, kind: &str, a: &Four, main: Stuff, soft: Stuff, m: &Mood, s: &State) {
    let r = a.head;
    let (nl, nr) = a.nose;
    let face_color = if a.pattern == FUR && kind != "poodle" { 0x4a3f40 } else { a.coat };
    let skin = if face_color == a.coat { main } else { plastic(face_color) };
    let ink = bead(0x241a20);
    let shape = v(r, r * 0.92, r * 0.92);
    let tip = v(0.0, -r * 0.28, r * 0.72 + nl);
    b.body(|b| {
        b.egg(Vec3::ZERO, shape, skin);
        if a.mane == 1 {
            // a long head
            b.drop(v(0.0, -r * 0.05, r * 0.2), tip, r * 0.72, nr, skin).melt(0.2);
            b.egg(tip + v(0.0, 0.0, nr * 0.4), v(nr * 1.1, nr * 1.0, nr * 0.8), soft).paint(0.05);
        } else {
            b.drop(v(0.0, -r * 0.22, r * 0.5), tip, nr * 1.15, nr * 0.86, soft).melt(0.14);
        }
        for q in [-1.0f32, 1.0] {
            let inner = plastic(0xe8a8a4);
            match a.ear {
                Ear::Point => {
                    let base = v(q * r * 0.56, r * 0.6, 0.0);
                    b.drop(base, base + v(q * r * 0.22, r * 0.72, 0.0), r * 0.32, 0.05, skin).melt(0.08);
                    b.drop(base + v(0.0, 0.02, r * 0.2), base + v(q * r * 0.2, r * 0.6, r * 0.12), r * 0.16, 0.03, inner).paint(0.02);
                }
                Ear::Round => drop(b.ball(v(q * r * 0.72, r * 0.68, -0.02), r * 0.3, if kind == "panda" { plastic(0x2f2b33) } else { skin }).melt(0.05)),
                Ear::Long => {
                    let tip = v(q * r * 0.7, r * 2.0, -r * 0.1);
                    b.limb(v(q * r * 0.4, r * 0.7, 0.0), v(q * r * 0.4, r * 1.4, 0.0), tip, r * 0.22, r * 0.2, skin).melt(0.06);
                    b.limb(v(q * r * 0.4, r * 0.9, r * 0.18), v(q * r * 0.4, r * 1.4, r * 0.2), tip + v(0.0, -0.05, r * 0.16), r * 0.09, r * 0.1, inner).paint(0.02);
                }
                Ear::Hang => drop(b.limb(v(q * r * 0.66, r * 0.55, 0.0), v(q * r * 1.35, r * 0.62, 0.05), v(q * r * 1.18, -r * 0.3, 0.12), r * 0.2, r * 0.26, plastic(deep(face_color, 0.25))).melt(0.05)),
                Ear::Big => {
                    let k = if a.horns == 5 { 1.05 } else { 0.62 };
                    let at = v(q * r * (0.75 + k * 0.5), r * if a.horns == 5 { 0.1 } else { 0.78 }, -r * 0.15);
                    b.egg_turned(at, turn(0.0, q * 24.0, 0.0), v(r * k, r * k * 1.05, r * 0.16), skin).melt(0.06);
                    b.egg_turned(at + v(0.0, 0.0, r * 0.12), turn(0.0, q * 24.0, 0.0), v(r * k * 0.72, r * k * 0.76, r * 0.14), if a.horns == 5 { plastic(deep(a.coat, 0.12)) } else { inner }).paint(0.03);
                }
            }
        }
        if a.horns == 5 {
            // the trunk
            let sway = (m.t * 1.3).sin() * 0.16;
            b.limb(v(0.0, -r * 0.2, r * 0.75), v(sway, -r * 1.3, r * 1.7), v(sway * 2.0, -r * 1.75 + m.talk * 0.4, r * 0.95 + m.talk * 0.3), 0.36, 0.19, main).melt(0.16);
        }
        if m.talk > 0.05 && a.horns != 5 {
            b.egg(tip + v(0.0, -nr * 0.62, 0.02), v(nr * 0.52, nr * 0.42 * m.talk + 0.02, nr * 0.7), plastic(0x5a1a20)).cut();
        }
        if kind == "panda" {
            for q in [-1.0f32, 1.0] {
                b.egg_turned(v(q * r * 0.4, r * 0.05, r * 0.8), turn(0.0, 0.0, q * 24.0), v(0.2, 0.26, 0.2), plastic(0x2f2b33)).paint(0.02);
            }
        }
    });
    // nose
    b.body(|b| match kind {
        "pig" | "boar" => {
            b.egg(tip + v(0.0, 0.02, nr * 0.75), v(nr * 0.86, nr * 0.72, 0.13), plastic(deep(a.coat, 0.16)));
            for q in [-1.0f32, 1.0] {
                b.egg(tip + v(q * nr * 0.3, 0.02, nr * 0.75 + 0.12), v(0.055, 0.09, 0.06), ink).cut();
            }
        }
        _ if a.horns == 5 => {}
        _ if a.mane == 1 || a.horns == 1 => {
            for q in [-1.0f32, 1.0] {
                b.egg(tip + v(q * nr * 0.45, nr * 0.2, nr * 0.72), v(0.06, 0.075, 0.05), ink);
            }
        }
        _ => {
            b.egg(tip + v(0.0, nr * 0.5, nr * 0.5), v(nr * 0.42, nr * 0.32, nr * 0.32), if kind == "cat" || kind == "rabbit" || kind == "rat" || kind == "mouse" { plastic(0xe07a86).rough(0.25) } else { ink });
        }
    });
    if kind != "pig" && a.mane != 1 && m.talk <= 0.05 && a.horns != 5 {
        // a small smile
        b.body(|b| {
            for q in [-1.0f32, 1.0] {
                let at = tip + v(0.0, -nr * 0.05, nr * 0.86);
                b.limb(at, at + v(q * nr * 0.25, -nr * 0.3, -0.01), at + v(q * nr * 0.52, -nr * 0.12, -nr * 0.18), 0.026, 0.022, ink);
            }
        });
    }
    eyes(b, shape, if a.mane == 1 { 44.0 } else { 27.0 }, if a.mane == 1 { 22.0 } else { 12.0 }, (r * if a.mane == 1 { 1.25 } else { 1.0 }).clamp(0.56, 0.95), m, face_color);
    if matches!(kind, "cat" | "rat" | "mouse" | "black-cat") {
        for q in [-1.0f32, 1.0] {
            for u in [-1.0f32, 1.0] {
                b.body(|b| {
                    let from = tip + v(q * nr * 0.7, 0.02 + u * 0.03, nr * 0.2);
                    b.limb(from, from + v(q * 0.3, u * 0.05, 0.05), from + v(q * 0.55, u * 0.14, -0.05), 0.012, 0.006, plastic(0xf0e8e0));
                });
            }
        }
    }
    if a.mane > 0 {
        let h = hair(if a.pattern == STRIPES { 0x2f2b33 } else if kind == "unicorn" { 0xe08ab0 } else if a.mane == 2 { 0x8a4a24 } else { deep(a.coat, 0.5) });
        b.body(|b| {
            if a.mane == 2 {
                for i in 0..11 {
                    let k = (i as f32 / 11.0) * TAU;
                    b.ball(v(k.sin() * r * 1.05, k.cos() * r * 0.98 - 0.05, -r * 0.35), r * 0.46, h).melt(0.1);
                }
            } else {
                for i in 0..5 {
                    let k = i as f32;
                    b.egg_turned(v(0.0, r * (0.95 - k * 0.42), -r * (0.35 + k * 0.32)), turn(-30.0, 0.0, 0.0), v(0.17, 0.4, 0.28), h).melt(0.12);
                }
                b.drop(v(0.0, r * 0.95, 0.05), v(0.1, r * 0.4, r * 0.8), 0.18, 0.07, h).melt(0.1);
            }
        });
    }
    horns(b, a, r);
    let hat = s.s("hat", "");
    if !hat.is_empty() && hat != "0" && hat != "none" {
        // hats are made for the heads of people
        b.at(v(0.0, r * 0.34, 0.0), turn(-6.0, 0.0, 0.0), Vec3::splat(r * 0.78), |b| crate::hats::hat(b, hat, s.color("hatc", 0), s.now));
    }
}

fn horns(b: &mut Build, a: &Four, r: f32) {
    let bone = plastic(0xf0e2c4).rough(0.3);
    for q in [-1.0f32, 1.0] {
        b.body(|b| match a.horns {
            1 => drop(b.limb(v(q * r * 0.45, r * 0.75, 0.0), v(q * r * 1.2, r * 0.8, 0.0), v(q * r * 1.1, r * 1.45, 0.1), 0.13, 0.04, bone)),
            2 => {
                b.limb(v(q * r * 0.4, r * 0.8, 0.0), v(q * r * 1.0, r * 1.7, -0.5), v(q * r * 1.35, r * 0.6, -0.55), 0.17, 0.12, bone);
                b.limb(v(q * r * 1.35, r * 0.6, -0.55), v(q * r * 1.4, -r * 0.1, -0.2), v(q * r * 1.45, r * 0.2, 0.25), 0.12, 0.04, bone).melt(0.04);
            }
            3 if q > 0.0 => drop(b.drop(v(0.0, r * 0.8, r * 0.35), v(0.0, r * 2.1, r * 0.8), 0.11, 0.015, metal(0xf0c04a))),
            4 => {
                let c = plastic(0x8a6644);
                b.limb(v(q * r * 0.35, r * 0.8, 0.0), v(q * r * 1.5, r * 1.3, -0.1), v(q * r * 1.2, r * 2.8, 0.0), 0.08, 0.05, c);
                b.drop(v(q * r * 0.95, r * 1.5, 0.0), v(q * r * 0.6, r * 2.2, 0.15), 0.06, 0.04, c).melt(0.04);
                b.drop(v(q * r * 1.18, r * 2.0, 0.0), v(q * r * 1.75, r * 2.5, 0.1), 0.06, 0.04, c).melt(0.04);
            }
            5 => drop(b.limb(v(q * r * 0.42, -r * 0.35, r * 0.75), v(q * r * 0.55, -r * 0.8, r * 1.2), v(q * r * 0.5, -r * 0.45, r * 1.75), 0.12, 0.04, bone)),
            _ => {}
        });
    }
}

fn on_two(b: &mut Build, kind: &str, a: &Bird, s: &State, m: &Mood, yaw: f32) {
    let feather = if a.shaggy { cloth(a.coat).like(FUR, pale(a.coat, 0.3), 0.55, 0.9, 3.2).fuzzy(1.6) } else { plastic(a.coat).rough(0.6).like(FUR, pale(a.coat, 0.2), 0.8, 0.6, 0.9) };
    let belly = plastic(a.belly).rough(0.6);
    let r = a.body;
    let bob = if m.run { m.beat.sin().abs() * 0.3 } else if m.walk { m.beat.sin().abs() * 0.1 } else { (m.t * 2.0).sin() * 0.015 };
    let up = a.leg + r * 0.86 + bob - if m.sit { a.leg * 0.8 } else { 0.0 };
    let upright = matches!(kind, "penguin" | "owl" | "parrot" | "eagle");
    let nod = if m.walk || m.run { (m.beat * 2.0).sin() * 0.14 } else { 0.0 };
    let head = v(0.0, up + r * 0.55 + a.neck + a.head * 0.4, if upright { 0.12 } else { r * 0.72 } + nod);
    b.body(|b| {
        if upright {
            b.egg(v(0.0, up, 0.0), v(r * 0.92, r * 1.12, r * 0.86), feather);
            b.egg(v(0.0, up - r * 0.12, r * 0.6), v(r * 0.68, r * 0.95, r * 0.5), belly).paint(0.05);
        } else {
            b.egg_turned(v(0.0, up, -0.08), turn(-14.0, 0.0, 0.0), v(r * 0.86, r * 0.84, r * 1.14), feather);
            b.egg(v(0.0, up - r * 0.35, r * 0.75), v(r * 0.6, r * 0.7, r * 0.5), belly).paint(0.08);
        }
        // tail
        let t = v(0.0, up + r * if upright { -0.7 } else { 0.35 }, -r * 0.9);
        if kind == "rooster" {
            for i in 0..3 {
                b.limb(t, t + v(0.0, 0.8 + i as f32 * 0.25, -0.35), t + v(0.0, 0.5 + i as f32 * 0.4, -1.0 + i as f32 * 0.15), 0.16, 0.08, plastic([0x1f5a50, 0x2f3a5a, 0x1f5a50][i])).melt(0.05);
            }
        } else {
            b.egg_turned(t, turn(if upright { 40.0 } else { 22.0 }, 0.0, 0.0), v(r * 0.42, r * 0.16, r * 0.62), plastic(deep(a.coat, 0.2))).melt(0.12);
        }
        // the neck bends like a question mark
        let from = v(0.0, up + r * 0.4, if upright { 0.0 } else { r * 0.55 });
        b.limb(from, (from + head) * 0.5 + v(0.0, 0.0, a.neck * 0.32), head, r * if a.neck > 1.0 { 0.42 } else { 0.62 }, a.head * if a.neck > 1.0 { 0.55 } else { 0.8 }, feather).melt(0.25);
    });
    for q in [-1.0f32, 1.0] {
        // wings
        b.body(|b| {
            let flap = if s.s("pose", "") == "cheer" || s.has("fly") { (m.t * 14.0).sin() * 45.0 - 30.0 } else if m.run { (m.t * 11.0).sin() * 12.0 - 12.0 } else { 0.0 };
            b.turned(v(q * r * 0.78, up + r * 0.35, -0.05), turn(0.0, 0.0, q * (12.0 - flap)), |b| {
                let k = if a.shaggy { 0.7 } else { 1.0 };
                b.egg_turned(v(0.0, -r * 0.4 * k, -r * 0.1), turn(-26.0, 0.0, 0.0), v(r * 0.17, r * 0.62 * k, r * 0.5 * k), plastic(deep(a.coat, 0.14)).rough(0.6));
            });
        });
        // legs
        let c = plastic(if kind == "emu" { 0x6a5a58 } else { a.beak.2 });
        let phase = m.beat + if q > 0.0 { PI } else { 0.0 };
        let go = if m.run { 0.75 } else if m.walk { 0.42 } else { 0.0 } * a.leg.clamp(0.4, 1.4);
        let foot = v(q * r * 0.36, 0.08 + phase.cos().max(0.0) * go * 0.7, phase.sin() * go + 0.05);
        let hip = v(q * r * 0.36, up - r * 0.5, -0.05);
        b.body(|b| {
            let thin = (a.leg * 0.09).clamp(0.07, 0.15);
            b.limb(hip, (hip + foot) * 0.5 + v(0.0, 0.1, if a.leg > 1.0 { -0.35 } else { -0.06 }), foot, thin * if a.leg > 1.0 { 2.6 } else { 1.3 }, thin, c);
            for (x, z) in [(-0.16, 0.26), (0.0, 0.34), (0.16, 0.26), (0.0, -0.16)] {
                let k = r.clamp(0.7, 1.1);
                b.drop(foot, foot + v(x * k, -0.03, z * k), 0.075, 0.05, c).melt(0.03);
            }
        });
    }
    b.turned(head, turn(m.talk * -6.0, m.look * 16.0 - yaw * 0.4, s.f("tilt", 0.0)), |b| {
        let h = a.head;
        let shape = v(h, h * 0.94, h * 0.98);
        let coat = if kind == "eagle" { 0xf3ead8 } else { a.coat };
        b.body(|b| {
            b.ball(Vec3::ZERO, h, if kind == "eagle" { plastic(coat) } else { feather });
            if kind == "penguin" || kind == "owl" {
                for q in [-1.0f32, 1.0] {
                    b.egg(v(q * h * 0.36, 0.0, h * 0.8), v(h * 0.42, h * 0.46, h * 0.5), belly).paint(0.03);
                }
            }
        });
        let (bl, br, bc) = a.beak;
        let beak = plastic(bc).rough(0.25);
        let gape = m.talk * 16.0;
        let at = v(0.0, -h * 0.16, h * 0.82);
        b.body(|b| {
            b.turned(at, turn(-gape, 0.0, 0.0), |b| {
                b.at(Vec3::ZERO, turn(0.0, 0.0, 0.0), v(1.3, 0.8, 1.0), |b| drop(b.drop(Vec3::ZERO, v(0.0, if kind == "eagle" || kind == "parrot" { -0.12 } else { 0.0 }, bl), br * 1.15, br * 0.34, beak)));
            });
        });
        b.body(|b| {
            b.turned(at - v(0.0, br * 0.5, 0.02), turn(gape, 0.0, 0.0), |b| {
                b.at(Vec3::ZERO, turn(0.0, 0.0, 0.0), v(1.2, 0.6, 1.0), |b| drop(b.drop(Vec3::ZERO, v(0.0, 0.0, bl * 0.82), br * 0.95, br * 0.3, plastic(deep(bc, 0.14)).rough(0.3))));
            });
        });
        eyes(b, shape, 40.0, 14.0, (h * 1.25).clamp(0.5, 0.9), m, coat);
        if a.comb {
            b.body(|b| {
                for (z, y, k) in [(0.22, 0.95, 0.13), (0.0, 1.05, 0.16), (-0.22, 0.95, 0.14)] {
                    b.ball(v(0.0, h * y, z), k, plastic(0xc8302c)).melt(0.05);
                }
                b.egg(at + v(0.0, -0.24, 0.04), v(0.09, 0.15, 0.08), plastic(0xc8302c));
            });
        }
        if a.shaggy {
            b.body(|b| {
                for i in 0..5 {
                    let x = (i as f32 - 2.0) * 0.09;
                    let w = rnd(s.seed, i) * 0.1 + (m.t * 3.0 + i as f32).sin() * 0.03;
                    b.limb(v(x, h * 0.8, -0.05), v(x * 1.6, h * 1.35, -0.05), v(x * 2.6 + w, h * 1.5, 0.0), 0.05, 0.015, hair(deep(coat, 0.3)));
                }
            });
        }
        if s.has("shades") {
            b.body(|b| {
                for q in [-1.0f32, 1.0] {
                    b.egg_turned(v(q * h * 0.52, h * 0.2, h * 0.86), turn(0.0, q * 32.0, 0.0), v(0.22, 0.17, 0.05), bead(0x17141c));
                }
                b.limb(v(-h * 0.4, h * 0.26, h * 0.9), v(0.0, h * 0.3, h * 1.08), v(h * 0.4, h * 0.26, h * 0.9), 0.03, 0.03, bead(0x17141c)).melt(0.02);
            });
        }
        let hat = s.s("hat", "");
        if !hat.is_empty() && hat != "0" && hat != "none" {
            b.at(v(0.0, h * 0.4, 0.0), turn(-6.0, 0.0, 0.0), Vec3::splat(h * 0.86), |b| crate::hats::hat(b, hat, s.color("hatc", 0), s.now));
        }
    });
    if s.has("medal") {
        b.body(|b| {
            b.star(v(0.0, up + r * 0.1, r * 1.12), turn(-10.0, 0.0, 0.0), 0.2, 0.45, 0.05, metal(0xe9b44c));
        });
    }
}

fn snake(b: &mut Build, s: &State, m: &Mood) {
    let c = s.color("top", 0x5f9a48);
    let skin = plastic(c).like(SPOTS, deep(c, 0.4), 2.4, 0.9, 0.3).rough(0.35);
    let at = |i: f32| {
        // a wave that runs along the body, and the front part looks up
        let z = 1.3 - i * 0.62 + (1.0 - i * 0.6).max(0.0) * 0.1;
        let y = 0.24 + (1.0 - i * 0.5).max(0.0) * 1.7;
        v((i * 1.25 - m.t * if m.walk || m.run { 7.0 } else { 1.0 }).sin() * 0.55 * (i * 0.5).min(1.0), y, z)
    };
    b.body(|b| {
        for i in 0..6 {
            let k = i as f32;
            let (p, q, r) = (at(k), at(k + 0.5), at(k + 1.0));
            // pulled so that the curve goes through the point in the middle
            b.limb(p, q * 2.0 - (p + r) * 0.5, r, 0.27 - k * 0.032, 0.27 - (k + 1.0) * 0.032, skin).melt(0.05);
        }
    });
    b.turned(at(0.0), turn(-6.0, m.look * 14.0 - 14.0, 0.0), |b| {
        let shape = v(0.42, 0.33, 0.5);
        b.body(|b| {
            b.egg(v(0.0, 0.05, 0.1), shape, skin);
        });
        b.moved(v(0.0, 0.05, 0.1), |b| eyes(b, shape, 42.0, 26.0, 0.62, m, c));
        let k = ((m.t * 1.3).sin() * 3.0 - 1.6).clamp(0.0, 1.0);
        if k > 0.05 {
            b.body(|b| {
                let red = plastic(0xd03a3a);
                let e = v(0.0, -0.05, 0.6 + 0.3 * k);
                b.drop(v(0.0, -0.05, 0.5), e, 0.03, 0.025, red);
                for q in [-1.0f32, 1.0] {
                    b.drop(e, e + v(q * 0.08, 0.03, 0.13 * k), 0.022, 0.012, red).melt(0.02);
                }
            });
        }
    });
}

fn bat(b: &mut Build, s: &State, m: &Mood) {
    let c = s.color("top", 0x6a4c5e);
    let fur = cloth(c).like(FUR, pale(c, 0.2), 1.0, 0.6, 2.0).fuzzy(1.4);
    let flap = (m.t * 9.0).sin();
    b.moved(v(0.0, 0.75 + flap * 0.08, 0.0), |b| {
        b.body(|b| {
            b.egg(v(0.0, 0.0, 0.0), v(0.5, 0.58, 0.45), fur);
            b.ball(v(0.0, 0.62, 0.1), 0.46, fur).melt(0.1);
            for q in [-1.0f32, 1.0] {
                b.drop(v(q * 0.26, 0.92, 0.05), v(q * 0.42, 1.36, 0.05), 0.17, 0.04, plastic(c)).melt(0.06);
                b.drop(v(q * 0.16, -0.5, 0.05), v(q * 0.18, -0.68, 0.08), 0.07, 0.04, plastic(deep(c, 0.3))).melt(0.03);
            }
        });
        for q in [-1.0f32, 1.0] {
            let wing = plastic(mix(c, 0xa0506a, 0.25)).soft(0.9);
            b.body(|b| {
                b.turned(v(q * 0.4, 0.2, -0.1), turn(0.0, q * -8.0, q * (flap * 26.0 + 8.0)), |b| {
                    b.egg(v(q * 0.85, 0.0, 0.0), v(1.0, 0.56, 0.05), wing);
                    // the wavy lower edge
                    for i in 0..3 {
                        b.ball(v(q * (0.35 + i as f32 * 0.55), -0.66, 0.0), 0.34, Stuff::default()).cut().melt(0.03);
                    }
                    b.limb(v(0.0, 0.1, 0.0), v(q * 0.7, 0.75, 0.0), v(q * 1.75, 0.12, 0.0), 0.07, 0.035, plastic(deep(c, 0.2))).melt(0.03);
                });
            });
        }
        b.moved(v(0.0, 0.62, 0.1), |b| eyes(b, Vec3::splat(0.46), 24.0, 8.0, 0.72, m, c));
        b.body(|b| {
            for q in [-1.0f32, 1.0] {
                b.drop(v(q * 0.08, 0.46, 0.54), v(q * 0.08, 0.37, 0.56), 0.035, 0.008, bead(0xffffff));
            }
        });
        if s.has("bomb") {
            b.body(|b| {
                b.egg(v(0.0, -1.0, 0.1), v(0.26, 0.4, 0.26), plastic(0x3a3a44));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_domain::catalog::ANIMALS;
    use studio_domain::storyboard::ActorTrack;

    #[test]
    fn every_animal_has_a_body() {
        for (a, _) in ANIMALS {
            assert_eq!(name(a), Some(*a));
        }
        assert_eq!(name("icon:horse"), Some("horse"));
        assert_eq!(name("icon:octopus"), None);
        assert_eq!(name("horse"), None);
    }

    #[test]
    fn animals_stay_within_their_height() {
        for k in ["emu", "cat", "dog", "rat", "horse", "elephant", "pigeon", "penguin"] {
            let track = ActorTrack { id: "a".into(), kind: k.into(), preset: true, ..Default::default() };
            let mut b = Build::new();
            draw(&mut b, k, &State::new(&track, 1.0, true));
            let top = b.scene.shapes.iter().filter(|s| s.i[1] == 0).map(|s| s.s[1] + s.s[3]).fold(0.0, f32::max);
            assert!(top < tall(k) * 1.75 && top > tall(k) * 0.6, "{k}: {top} for {}", tall(k));
        }
    }
}
