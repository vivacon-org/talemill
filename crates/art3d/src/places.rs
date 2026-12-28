//! The rooms and streets. Each fills what the camera sees, in tall and in wide pictures.
use crate::build::{Build, glowing, turn, v};
use crate::parts::*;
use crate::parts_out::*;
use crate::stuff::*;
use glam::Vec3;
use studio_art::gfx::{hex, mix, rnd};
use studio_domain::script::Args;

/// Every background of the script language is played by one of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Home,
    Office,
    Lab,
    Palace,
    Hotel,
    Street,
    Country,
    Park,
    Road,
    Stadium,
    Sea,
    Shore,
    Marsh,
    Reef,
    Vault,
    Stage,
    Paper,
    Clouds,
    Space,
    Split,
}

pub fn kind(bg: &str, args: &Args) -> Kind {
    let style = args.get("style").map(String::as_str).unwrap_or("");
    match bg {
        "room" => match style {
            "office" => Kind::Office,
            "lab" => Kind::Lab,
            "palace" | "thermae" => Kind::Palace,
            "hotel" => Kind::Hotel,
            _ => Kind::Home,
        },
        "desk" => Kind::Office,
        "city" | "roof" => Kind::Street,
        "road" => Kind::Road,
        "farm" | "outback" => Kind::Country,
        "park" => Kind::Park,
        "stadium" | "pitch" | "kick" => Kind::Stadium,
        "sea" | "deck" => Kind::Sea,
        "shore" => Kind::Shore,
        "marsh" => Kind::Marsh,
        "reef" => Kind::Reef,
        "cave" | "sewer" | "cellar" => Kind::Vault,
        "dark" => Kind::Stage,
        "space" => Kind::Space,
        "sky" => Kind::Clouds,
        "split" => Kind::Split,
        _ => Kind::Paper,
    }
}

/// The size of a place, for the picture it is built for.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub tall: bool,
    /// Half the width between the side walls, the height of the ceiling, where the back wall stands.
    pub half: f32,
    pub high: f32,
    pub back: f32,
    /// How far things in front go aside for people on the left and on the right.
    pub aside: (f32, f32),
}

impl Room {
    pub fn new(tall: bool) -> Self {
        if tall { Self { tall, half: 6.2, high: 12.6, back: -6.0, aside: (0.0, 0.0) } } else { Self { tall, half: 11.2, high: 8.8, back: -6.0, aside: (0.0, 0.0) } }
    }
    /// Places at the side stand closer together in a tall picture.
    fn x(&self, x: f32) -> f32 {
        x * if self.tall { 0.54 } else { 1.0 }
    }
    /// The place of something near the camera, next to the people.
    fn near(&self, x: f32) -> f32 {
        if x < 0.0 { x - self.aside.0 } else { x + self.aside.1 }
    }
    fn front(&self) -> f32 {
        if self.tall { 18.8 } else { 13.5 }
    }
    fn pick2(&self, tall: (f32, f32), wide: (f32, f32)) -> (f32, f32) {
        if self.tall { tall } else { wide }
    }
    fn pick(&self, tall: f32, wide: f32) -> f32 {
        if self.tall { tall } else { wide }
    }
}

/// Builds the place with this name. "people" is how far they stand to the left and to the right; both less than 0 = nobody is there.
pub fn build(b: &mut Build, bg: &str, args: &Args, tall: bool, now: f32, people: (f32, f32)) {
    let mut r = Room::new(tall);
    let away = |x: f32| if tall { ((x - 2.2) * 1.3).clamp(0.0, 2.2) } else { ((x - 3.8) * 0.8).clamp(0.0, 3.6) };
    r.aside = (away(people.0), away(people.1));
    match kind(bg, args) {
        Kind::Home => home(b, &r, args),
        Kind::Office => office(b, &r, args),
        Kind::Lab => lab(b, &r, args),
        Kind::Palace => palace(b, &r, args),
        Kind::Hotel => hotel(b, &r, args),
        Kind::Street => street(b, &r, args, bg == "roof"),
        Kind::Country => country(b, &r, args, bg == "farm"),
        Kind::Park => park(b, &r, args),
        Kind::Road => road(b, &r, args),
        Kind::Stadium => stadium(b, &r, args),
        Kind::Sea => sea(b, &r, args, bg == "deck", args.contains_key("open") || people.0 < 0.0 && people.1 < 0.0, now),
        Kind::Shore => shore(b, &r, args, now),
        Kind::Marsh => marsh(b, &r, args, now),
        Kind::Reef => reef(b, &r, now),
        Kind::Vault => vault(b, &r, bg),
        Kind::Stage => stage(b, &r, args),
        Kind::Paper => paper(b, &r, bg, args),
        Kind::Clouds => clouds(b, &r, args),
        Kind::Space => space(b, &r),
        Kind::Split => split(b, &r, args),
    }
    for w in ["snow", "rain", "dust"] {
        if args.contains_key(w) && bg != "room" {
            b.bare(|b| weather(b, w, now, r.pick(6.0, 11.0), r.pick(14.0, 10.0)));
        }
    }
}

/// Tells the view how large the scene is and how it is lit from everywhere.
fn indoors(b: &mut Build, r: &Room, fill: u32, strength: f32, bounce: f32) {
    let w = &mut b.scene.view;
    w.low = [-r.half - 0.9, -0.6, r.back - 2.6, 0.0];
    w.high = [r.half + 0.9, r.high + 0.9, r.front(), 1.0];
    let [x, y, z] = glowing(fill, strength);
    w.fill = [x, y, z, bounce];
    // opening of the lens, exposure, dark corners, grain
    w.lens = [22.0, 1.0, 0.55, 0.016];
    w.grade = [1.0, 1.0, 1.0, 1.22];
}

/// Under the sky. Answers what the sky is like.
fn outdoors(b: &mut Build, r: &Room, args: &Args) -> Sky {
    let time = ["night", "dusk", "dawn", "fog", "snow", "rain"].into_iter().find(|t| args.contains_key(*t)).unwrap_or("");
    let s = sky(time);
    let w = &mut b.scene.view;
    let half = r.pick(10.0, 16.5);
    w.low = [-half, -0.7, -14.5, 1.0];
    w.high = [half, r.pick(16.5, 13.0), r.front(), if time == "fog" { 5.0 } else { 1.0 }];
    let of = |c: u32, k: f32, a: f32| {
        let [x, y, z] = glowing(c, k);
        [x, y, z, a]
    };
    w.sky_up = of(s.up, 1.0, s.stars);
    w.sky_low = of(s.low, 1.0, s.clouds);
    w.fill = of(s.fill.0, s.fill.1, 1.0);
    let (mx, my, size, full) = s.moon.unwrap_or_default();
    w.moon = [mx * r.pick(1.0, 1.9), my * r.pick(1.0, 0.75), size, full];
    w.lens = [20.0, 1.0, 0.45, 0.016];
    w.grade = [1.0, 1.0, 1.0, 1.2];
    b.sun(s.sun.0, 0.05, s.sun.1);
    s
}

/// The large soft light of the film crew, from the left above the camera.
fn key(b: &mut Build, r: &Room, c: u32, strength: f32) {
    // inside the room, or its own walls throw a shadow over everything
    // tall pictures show the floor almost up to the camera, so the lamp stands behind it
    let at = if r.tall { v(-4.4, 12.0, 20.0) } else { v(-7.0, 8.2, 12.0) };
    b.spot(at, v(0.0, 1.8, 0.0), 2.4, 64.0, glowing(c, strength * r.pick(2.1, 1.0)));
}

/// Floor, two side walls and the ceiling; the back wall is made by the room, because it has holes.
fn shell(b: &mut Build, r: &Room, floor_: Stuff, wall: Stuff, ceiling: Stuff) {
    floor(b, floor_);
    for m in [-1.0f32, 1.0] {
        b.body(|b| {
            b.block(v(m * (r.half + 0.5), r.high / 2.0, 0.0), v(0.5, r.high / 2.0 + 1.0, 11.0), 0.0, wall);
        });
    }
    b.body(|b| {
        b.block(v(0.0, r.high + 0.5, -2.0), v(r.half + 1.0, 0.5, 9.0), 0.0, ceiling);
        b.block(v(0.0, r.high - 0.12, r.back + 0.14), v(r.half, 0.16, 0.18), 0.08, ceiling);
    });
}
/// A back wall with a hole for a window: its middle, half its size. No size = no hole.
fn back_wall(b: &mut Build, r: &Room, wall: Stuff, hole: (f32, f32, f32, f32)) {
    b.body(|b| {
        b.block(v(0.0, r.high / 2.0, r.back - 1.0), v(r.half + 1.0, r.high / 2.0 + 1.0, 1.0), 0.0, wall);
        if hole.2 > 0.0 {
            b.block(v(hole.0, hole.1, r.back), v(hole.2, hole.3, 0.62), 0.0, wall).cut();
        }
    });
}
/// A window in that hole with the light of the time of day.
fn day_window(b: &mut Build, r: &Room, at: (f32, f32, f32, f32), night: bool, curtain: Option<u32>) {
    let (x, y, w, h) = at;
    let out = if night { glow(0x2c4a86, 0.75).like(PLASTER, 0x6f8fd0, 0.5, 0.7, 0.0) } else { glow(0xcfe4ee, 1.5).like(PLASTER, 0xf6ead0, 0.5, 0.7, 0.0) };
    window(b, v(x, y, r.back - 0.1), w, h, paint(0xf0e2c6), out);
    if let Some(c) = curtain {
        curtains(b, v(x, y, r.back + 0.1), w, h, cloth(c).like(WEAVE, deep(c, 0.3), 1.0, 0.5, 0.8));
    }
    b.lamp(v(x, y, r.back + 0.9), 1.3, if night { glowing(0x6f9cff, 30.0) } else { glowing(0xe4efff, 60.0) }, 0.0);
}
fn color(args: &Args, k: &str, d: u32) -> u32 {
    args.get(k).and_then(|c| hex(c)).unwrap_or(d)
}

fn home(b: &mut Build, r: &Room, args: &Args) {
    let style = args.get("style").map(String::as_str).unwrap_or("");
    match style {
        "bedroom" => bedroom(b, r, args),
        "kitchen" | "bath" | "cafe" | "shop" => kitchen(b, r, args, style),
        "class" => class(b, r),
        "attic" => attic(b, r),
        _ => living(b, r, args),
    }
}

fn bedroom(b: &mut Build, r: &Room, args: &Args) {
    let wall = color(args, "wall", 0x6f86a6);
    let paper_ = paint(wall).like(PLASTER, deep(wall, 0.2), 1.0, 0.5, 0.6).rough(0.85);
    shell(b, r, wood(0x8a5a3a, 0x4a2a18).like(PLANKS, 0x4a2a18, 1.1, 0.7, 0.6).rough(0.36), paper_, paint(0xe6dcc8));
    let hole = if r.tall { (-2.9, 7.4, 1.5, 2.0) } else { (-6.4, 5.2, 1.8, 1.7) };
    back_wall(b, r, paper_, hole);
    day_window(b, r, hole, true, Some(0xe0b04c));
    panels(b, -r.half, r.half, 2.2, r.back + 0.1, wood(0xe8dcc4, 0xcdbb98));
    // the bed: head at the wall, a thick blanket
    let x = r.pick(3.4, 5.4);
    let oak = wood(0x7a4a2c, 0x3c2012);
    b.body(|b| {
        b.block(v(x, 1.6, r.back + 0.5), v(2.4, 1.6, 0.2), 0.18, oak);
        b.block(v(x, 0.6, r.back + 2.9), v(2.3, 0.35, 2.4), 0.1, oak);
    });
    b.body(|b| {
        b.block(v(x, 1.25, r.back + 2.9), v(2.15, 0.4, 2.3), 0.3, cloth(0xf3ead8));
        b.block(v(x, 1.45, r.back + 3.5), v(2.32, 0.42, 1.9), 0.34, cloth(0xb8473a).like(PLAID, 0xe9c890, 0.8, 0.8, 0.8)).melt(0.05);
    });
    for m in [-1.0f32, 1.0] {
        b.body(|b| {
            b.egg_turned(v(x + m * 1.0, 1.85, r.back + 1.15), turn(-24.0, 0.0, 0.0), v(0.95, 0.4, 0.6), cloth(0xfaf4e6));
        });
    }
    let side = x - 3.3;
    desk(b, v(side, 0.0, r.back + 1.2), (0.7, 0.6), 1.7, oak);
    table_lamp(b, v(side, 1.7, r.back + 1.2), 0x3d7f86, 0xffcf8a, glowing(0xffa850, 34.0));
    picture_frame(b, v(r.pick(1.6, 1.0), r.pick(6.2, 5.6), r.back + 0.08), 0.9, 0.7, metal(BRASS), paint(0x27506a).like(MARBLE, 0xe9c46a, 1.2, 0.9, 0.0));
    rug(b, v(0.0, 0.0, 0.8), r.pick(3.6, 4.6), 0x3d6f86, 0xe8dcc0);
    if !r.tall {
        plant(b, v(-9.4, 0.0, r.back + 2.2), 1.2, 0xe0b04c, 0x4f7a4a, 8);
    }
    let _ = args;
    key(b, r, 0xffe4c4, 640.0);
    indoors(b, r, 0x6a78a8, 0.26, 1.0);
}

/// Rooms with tiles and a counter: kitchen, bathroom, restaurant, shop.
fn kitchen(b: &mut Build, r: &Room, args: &Args, style: &str) {
    let (wall, low, floor_, front) = match style {
        "bath" => (0xbfdcdc, 0x5fa3a8, 0xe4e6e0, 0xf4efe4),
        "cafe" => (0x9a4b3f, 0x4a2a24, 0x6b4a3a, 0x3f5a4c),
        "shop" => (0xd8c69a, 0x2f5d54, 0xa87a4f, 0x7a4a2c),
        _ => (0xf0d9a8, 0x7fa89a, 0xd8d0bc, 0x4f7f78),
    };
    let wall = color(args, "wall", wall);
    let top = if style == "cafe" { paint(wall).like(BRICK, deep(wall, 0.35), 1.3, 0.7, 1.2) } else { paint(wall).like(PLASTER, deep(wall, 0.18), 1.0, 0.5, 0.6) };
    let ground_ = if style == "cafe" || style == "shop" { wood(floor_, deep(floor_, 0.5)).like(PLANKS, deep(floor_, 0.5), 1.0, 0.7, 0.6).rough(0.34) } else { paint(floor_).like(CHECKER, low, 0.62, 0.9, 0.3).rough(0.22).gloss(1.2) };
    shell(b, r, ground_, top, paint(0xeee4cf));
    let hole = if style == "kitchen" { (r.pick(-2.7, -5.6), r.pick(6.6, 5.4), 1.5, 1.4) } else { (0.0, 0.0, 0.0, 0.0) };
    back_wall(b, r, top, hole);
    if style == "kitchen" {
        day_window(b, r, hole, args.contains_key("night"), None);
    }
    let z = r.back;
    // tiles behind the counter
    b.body(|b| {
        b.block(v(0.0, 2.0, z + 0.05), v(r.half, 2.0, 0.1), 0.0, paint(low).like(BRICK, pale(low, 0.25), 1.6, 0.6, 1.0).rough(0.18).gloss(1.4));
        b.block(v(0.0, 4.05, z + 0.12), v(r.half, 0.08, 0.14), 0.03, wood(front, deep(front, 0.4)));
    });
    let (x0, x1) = if r.tall { (0.4, r.half) } else { (1.6, r.half) };
    let (mid, half) = ((x0 + x1) / 2.0, (x1 - x0) / 2.0);
    b.body(|b| {
        b.block(v(mid, 1.0, z + 1.1), v(half, 1.0, 0.95), 0.04, wood(front, deep(front, 0.45)));
        b.block(v(mid, 1.1, z + 2.07), v(0.62, 0.72, 0.05), 0.04, wood(pale(front, 0.08), deep(front, 0.35))).many((half / 0.75) as u32, 1.5);
    });
    b.body(|b| {
        b.block(v(mid, 2.1, z + 1.15), v(half + 0.08, 0.1, 1.08), 0.05, paint(0xefe4d0).like(MARBLE, 0xbfae94, 0.9, 0.6, 0.0).rough(0.16).gloss(1.4));
    });
    let n = r.pick(2.0, 3.0) as u32;
    for i in 0..n {
        let x = r.pick(-2.6, -5.0) + i as f32 * 5.0;
        hanging_lamp(b, v(x, r.pick(8.6, 6.6), z + 3.4), r.high, [0xc8553d, 0x2f6d68, 0xd9a441][i as usize % 3], glowing(0xffc078, 40.0));
    }
    let shelf = |b: &mut Build, y: f32, seed: u32| {
        b.body(|b| {
            b.block(v(mid, y, z + 0.5), v(half * 0.9, 0.07, 0.4), 0.03, wood(0x8a5a3a, 0x4a2a18));
        });
        for i in 0..(half * 1.7) as u32 {
            let k = |j: u32| rnd(seed, i * 4 + j);
            let c = [0xc8553d, 0xe9b44c, 0x3d7f86, 0xe8dcc4, 0x7a9a6a][(k(0) * 4.99) as usize];
            let h = 0.28 + k(1) * 0.24;
            let x = mid - half * 0.8 + i as f32 * 0.98;
            b.body(|b| {
                b.rod(v(x, y + 0.07 + h, z + 0.5), 0.24 + k(2) * 0.1, 0.2 + k(3) * 0.1, h, 0.06, plastic(c).rough(0.2));
                b.rod(v(x, y + 0.12 + h * 2.0, z + 0.5), 0.12, 0.13, 0.08, 0.03, wood(0x8a5a3a, 0x4a2a18));
            });
        }
    };
    if style != "bath" {
        shelf(b, 5.0, 11);
        shelf(b, 6.5, 12);
    }
    match style {
        "bath" => {
            let x = r.pick(-2.6, -5.0);
            b.body(|b| {
                let s = plastic(0xf6f2e8).rough(0.12).gloss(1.6);
                b.egg(v(x, 1.0, z + 2.2), v(2.9, 1.3, 1.4), s);
                b.block(v(x, 2.6, z + 2.2), v(4.0, 1.0, 3.0), 0.0, s).cut();
                b.egg(v(x, 1.3, z + 2.2), v(2.6, 1.1, 1.15), bead(0x9fd0d8)).cut();
            });
            for i in 0..9 {
                let k = |j: u32| rnd(31, i * 3 + j);
                b.body(|b| {
                    b.ball(v(x - 2.0 + i as f32 * 0.5, 1.6 + k(0) * 0.2, z + 1.8 + k(1) * 0.8), 0.24 + k(2) * 0.2, plastic(0xffffff).soft(1.0));
                });
            }
        }
        "cafe" => {
            for (x, zz) in if r.tall { [(-3.4, 1.2), (4.4, 6.2)] } else { [(-6.6, 0.4), (7.0, 4.6)] } {
                let x = if zz > 3.0 { r.near(x) } else { x };
                table(b, v(x, 0.0, zz - 2.0), 1.1, 2.0, wood(0x7a4524, 0x3a1c0c));
                cup(b, v(x - 0.3, 2.02, zz - 1.8), 0xf0e4cb);
                table_lamp(b, v(x + 0.4, 2.0, zz - 2.2), 0xb8473a, 0xffd08a, glowing(0xffa850, 9.0));
            }
        }
        _ => {
            // pots, and a kettle on the counter
            let k = x0 + 0.9;
            b.body(|b| {
                let s = metal(0xc77a4a).rough(0.22);
                b.egg(v(k, 2.62, z + 1.2), v(0.55, 0.46, 0.55), s);
                b.limb(v(k + 0.4, 2.6, z + 1.2), v(k + 0.85, 2.7, z + 1.2), v(k + 0.95, 3.1, z + 1.2), 0.13, 0.07, s).melt(0.06);
                b.ring(v(k, 3.0, z + 1.2), NONE, 0.38, 0.05, 60.0, plastic(0x2a2024)).melt(0.02);
            });
            plant(b, v(r.x(-9.4), 0.0, z + 1.8), 1.1, 0xcf7a4a, 0x4f7a4a, 5);
        }
    }
    key(b, r, 0xffecd4, 700.0);
    indoors(b, r, 0x9a9aa4, 0.24, 1.0);
}

fn class(b: &mut Build, r: &Room) {
    let wall = paint(0xdccf9c).like(PLASTER, 0xb9a874, 1.0, 0.5, 0.6);
    shell(b, r, wood(0xa8703f, 0x6a4020).like(PARQUET, 0x6a4020, 1.3, 0.7, 0.6).rough(0.34), wall, paint(0xf0e8d2));
    back_wall(b, r, wall, (0.0, 0.0, 0.0, 0.0));
    panels(b, -r.half, r.half, 1.9, r.back + 0.1, wood(0x5a7a68, 0x3a5a4a));
    let y = r.pick(5.6, 4.9);
    let w = r.pick(3.6, 5.2);
    b.body(|b| {
        b.block(v(0.0, y, r.back + 0.16), v(w, 1.9, 0.14), 0.05, wood(0x8a5a34, 0x4a2a18));
        b.block(v(0.0, y, r.back + 0.4), v(w - 0.18, 1.72, 0.2), 0.0, paint(0x24483e).like(PLASTER, 0x3a6456, 0.7, 0.8, 0.2).rough(0.9)).paint(0.004);
        b.block(v(0.0, y - 2.0, r.back + 0.42), v(w, 0.06, 0.18), 0.03, wood(0x8a5a34, 0x4a2a18));
    });
    globe(b, v(r.pick(3.9, 7.6), 0.0, r.back + 1.8));
    hanging_lamp(b, v(r.pick(-2.4, -4.6), r.pick(9.2, 7.0), -1.0), r.high, 0x2f6d68, glowing(0xffc888, 36.0));
    if !r.tall {
        hanging_lamp(b, v(4.6, 7.0, -1.0), r.high, 0x2f6d68, glowing(0xffc888, 36.0));
    }
    for (x, z) in if r.tall { [(-3.6, 7.4), (3.9, 9.0)] } else { [(-6.4, 5.4), (6.6, 5.6)] } {
        let x = r.near(x);
        desk(b, v(x, 0.0, z), (1.3, 0.8), 1.8, wood(0xb07a48, 0x6a4020));
        books(b, v(x - 0.5, 1.82, z - 0.2), 0.9, 0.6, (x * 10.0) as i32 as u32);
    }
    key(b, r, 0xffecd4, 720.0);
    indoors(b, r, 0x9a9484, 0.26, 1.0);
}
/// A globe on a stand of brass.
fn globe(b: &mut Build, at: Vec3) {
    b.moved(at, |b| {
        table(b, Vec3::ZERO, 0.9, 1.6, wood(0x7a4524, 0x3a1c0c));
        b.body(|b| {
            let s = metal(BRASS);
            b.rod(v(0.0, 1.68, 0.0), 0.45, 0.4, 0.07, 0.04, s);
            b.ring(v(0.0, 2.75, 0.0), turn(0.0, 0.0, -112.0), 0.98, 0.05, 80.0, s);
            b.drop(v(0.0, 1.7, 0.0), v(0.1, 1.9, 0.0), 0.08, 0.08, s);
        });
        b.body(|b| {
            b.ball(v(0.0, 2.75, 0.0), 0.86, paint(0x3f7f9c).like(MARBLE, 0xe0c27a, 1.0, 1.0, 0.0).rough(0.25));
        });
    });
}

fn attic(b: &mut Build, r: &Room) {
    let boards = wood(0xb98a5a, 0x7a5230).like(PLANKS, 0x7a5230, 0.9, 0.7, 0.8).rough(0.7);
    floor(b, wood(0x8a5f3a, 0x4a3018).like(PLANKS, 0x4a3018, 0.9, 0.8, 0.8).rough(0.6));
    back_wall(b, r, paint(0xc79a6a).like(BRICK, 0x9a6a44, 1.2, 0.7, 1.2), (0.0, r.pick(7.6, 5.8), 1.2, 1.2));
    let night = glow(0x2c4a86, 0.8).like(PLASTER, 0x6f8fd0, 0.5, 0.7, 0.0);
    window(b, v(0.0, r.pick(7.6, 5.8), r.back - 0.1), 1.2, 1.2, wood(0x6a4326, 0x3a2010), night);
    // the roof comes down on both sides
    let a = r.pick(64.0, 46.0);
    for m in [-1.0f32, 1.0] {
        b.body(|b| {
            b.block_turned(v(m * r.half * 0.62, r.high * 0.72, 0.0), turn(0.0, 0.0, -m * a), v(r.half * 1.3, 0.3, 11.0), 0.0, boards);
        });
        b.body(|b| {
            for z in [-5.0, -1.8] {
                b.block_turned(v(m * (r.half * 0.62 - 0.3), r.high * 0.72 - 0.3, z), turn(0.0, 0.0, -m * a), v(r.half * 1.3, 0.22, 0.2), 0.04, wood(0x6a4326, 0x3a2010));
            }
        });
    }
    b.body(|b| {
        b.block(v(0.0, r.pick(9.6, 7.4), -1.8), v(r.half, 0.2, 0.2), 0.04, wood(0x6a4326, 0x3a2010));
    });
    for (x, z, s, seed) in [(-9.0, -4.2, 1.1, 1), (-6.6, -4.6, 0.8, 2), (8.0, -4.0, 1.2, 3), (6.0, -4.8, 0.75, 4)] {
        crate_box(b, v(r.x(x), 0.0, z), s, seed);
    }
    let x = r.x(8.0);
    hanging_lamp(b, v(r.pick(2.2, 4.0), r.pick(8.0, 6.0), -1.6), r.high, 0x4a3626, glowing(0xffb868, 46.0));
    floor_lamp(b, v(-x * 0.92, 0.0, -2.6), 4.4, 0xffcf8a, glowing(0xffa04a, 42.0));
    rug(b, v(0.0, 0.0, 0.8), r.pick(3.4, 4.4), 0x7a4a3a, 0xd9b98c);
    b.lamp(v(0.0, r.pick(7.6, 5.8), r.back + 0.9), 1.0, glowing(0x6f9cff, 26.0), 0.0);
    key(b, r, 0xffe0b8, 560.0);
    indoors(b, r, 0x7a6a78, 0.2, 1.0);
}
/// A wooden box with boards nailed across.
pub fn crate_box(b: &mut Build, at: Vec3, s: f32, seed: u32) {
    let wood_ = wood(0xa8753f, 0x5a3a1c);
    b.at(at, turn(0.0, rnd(seed, 1) * 30.0 - 15.0, 0.0), Vec3::splat(s), |b| {
        b.body(|b| {
            b.block(v(0.0, 0.8, 0.0), v(0.78, 0.78, 0.78), 0.03, wood_);
            for y in [0.12, 1.5] {
                b.block(v(0.0, y, 0.0), v(0.84, 0.11, 0.84), 0.03, wood_);
            }
            for m in [-1.0f32, 1.0] {
                b.block(v(m * 0.74, 0.8, 0.0), v(0.11, 0.8, 0.85), 0.03, wood_);
            }
            b.block_turned(v(0.0, 0.8, 0.76), turn(0.0, 0.0, 42.0), v(0.86, 0.09, 0.07), 0.02, wood_);
        });
    });
}

fn office(b: &mut Build, r: &Room, args: &Args) {
    let c = color(args, "wall", 0x4f6f68);
    let wall = paint(c).like(PLASTER, deep(c, 0.25), 1.0, 0.5, 0.6).rough(0.8);
    let oak = wood(0x7a4526, 0x3a1c0c);
    shell(b, r, wood(0x8a5a38, 0x452716).like(PARQUET, 0x452716, 1.2, 0.8, 0.6).rough(0.32), wall, paint(0xe8dcc0));
    let hole = if r.tall { (2.7, 7.0, 1.7, 2.3) } else { (5.8, 5.2, 2.1, 1.9) };
    back_wall(b, r, wall, hole);
    let night = !args.contains_key("dawn");
    day_window(b, r, hole, night, None);
    // blinds
    b.body(|b| {
        for i in 0..5 {
            b.block_turned(v(hole.0, hole.1 + hole.3 - 0.12 - i as f32 * 0.24, r.back + 0.34), turn(38.0, 0.0, 0.0), v(hole.2 + 0.1, 0.02, 0.12), 0.01, paint(0xe8d9b8));
        }
    });
    panels(b, -r.half, r.half, 3.0, r.back + 0.1, oak);
    // a bookcase that is full
    let x = r.pick(-3.0, -5.6);
    let (w, h) = (r.pick(2.0, 2.9), r.pick(7.6, 6.6));
    b.body(|b| {
        b.block(v(x, h / 2.0, r.back + 0.75), v(w, h / 2.0, 0.62), 0.06, oak);
        b.block(v(x, h / 2.0 + 0.12, r.back + 1.1), v(w - 0.16, h / 2.0 - 0.3, 0.8), 0.02, wood(0x5a3018, 0x2a140a)).cut();
        b.block(v(x, h, r.back + 0.8), v(w + 0.12, 0.12, 0.74), 0.05, oak);
    });
    let rows = (h / 1.5) as u32;
    for i in 0..rows {
        let y = 0.35 + i as f32 * (h - 0.6) / rows as f32;
        b.body(|b| {
            b.block(v(x, y, r.back + 0.72), v(w - 0.1, 0.06, 0.5), 0.02, oak);
        });
        books(b, v(x - w + 0.2, y + 0.06, r.back + 0.72), (w - 0.25) * if i % 2 == 0 { 2.0 } else { 1.3 }, 1.02, 70 + i);
    }
    // the desk stands a little behind the middle
    let dx = r.pick(3.0, 6.2);
    desk(b, v(dx, 0.0, -2.9), (r.pick(1.9, 2.6), 0.95), 2.2, oak);
    table_lamp(b, v(dx + r.pick(1.1, 1.7), 2.2, -3.0), 0x2f6d5a, 0x9fd0a0, glowing(0xffc070, 26.0));
    b.body(|b| {
        for i in 0..4 {
            b.block_turned(v(dx - 0.9, 2.26 + i as f32 * 0.07, -2.7), turn(0.0, i as f32 * 9.0 - 10.0, 0.0), v(0.55, 0.03, 0.4), 0.01, paint(0xf4ecd8));
        }
    });
    wall_clock(b, v(r.pick(0.1, 0.4), r.pick(8.6, 6.4), r.back + 0.1), 0.72);
    floor_lamp(b, v(r.x(9.4), 0.0, -4.0), 5.0, 0xffcf8a, glowing(0xffa04a, 40.0));
    rug(b, v(0.0, 0.0, 0.9), r.pick(3.5, 4.6), 0x7a2f2c, 0xd9b26a);
    let (cx, cz) = if r.tall { (-4.5, 9.4) } else { (-6.8, 7.0) };
    chair(b, v(r.near(cx), 0.0, cz), turn(0.0, 128.0, 0.0), plastic(0x5a2f22).rough(0.3).like(SKIN, 0x7a4430, 2.0, 0.6, 0.6), oak);
    key(b, r, 0xffe6c8, 700.0);
    indoors(b, r, 0x7a8490, 0.2, 1.0);
}
pub fn wall_clock(b: &mut Build, at: Vec3, r: f32) {
    b.moved(at, |b| {
        b.body(|b| {
            b.rod_turned(Vec3::ZERO, turn(90.0, 0.0, 0.0), r, r, 0.14, 0.06, wood(0x6a3d20, 0x33180a));
            b.rod_turned(v(0.0, 0.0, 0.16), turn(90.0, 0.0, 0.0), r - 0.12, r - 0.12, 0.09, 0.0, paint(0xf6ecd4)).cut();
        });
        b.body(|b| {
            b.drop(v(0.0, 0.0, 0.12), v(0.02, r * 0.62, 0.12), 0.035, 0.02, plastic(0x2a2024));
            b.drop(v(0.0, 0.0, 0.12), v(r * 0.4, -r * 0.12, 0.12), 0.04, 0.03, plastic(0x2a2024)).melt(0.02);
        });
    });
}

fn lab(b: &mut Build, r: &Room, args: &Args) {
    let c = color(args, "wall", 0xa9c4be);
    let wall = paint(c).like(PLASTER, deep(c, 0.18), 1.0, 0.5, 0.5).rough(0.7);
    shell(b, r, paint(0xcfd2c6).like(CHECKER, 0x55706c, 0.55, 0.85, 0.3).rough(0.2).gloss(1.3), wall, paint(0xe2e6dc));
    back_wall(b, r, wall, (0.0, 0.0, 0.0, 0.0));
    let z = r.back;
    b.body(|b| {
        b.block(v(0.0, 1.7, z + 0.05), v(r.half, 1.7, 0.1), 0.0, paint(0x3f7a78).like(BRICK, 0x5f9a94, 1.6, 0.6, 0.9).rough(0.16).gloss(1.4));
        b.block(v(0.0, 3.45, z + 0.1), v(r.half, 0.08, 0.14), 0.04, metal(0xb8bcc0));
    });
    // a long bench with flasks
    let (x, w) = (r.pick(2.9, 5.4), r.pick(2.9, 4.8));
    b.body(|b| {
        b.block(v(x, 1.0, z + 1.2), v(w, 1.0, 0.9), 0.05, paint(0xe8e2d0).rough(0.35));
        b.block(v(x, 1.05, z + 2.12), v(0.66, 0.7, 0.05), 0.04, paint(0xcfe0da).rough(0.35)).many((w / 0.8) as u32, 1.6);
        b.block(v(x, 2.08, z + 1.2), v(w + 0.1, 0.1, 1.0), 0.04, paint(0x2c3538).rough(0.2).gloss(1.3));
    });
    let n = (w * 1.05) as u32;
    for i in 0..n {
        let c = [0x4fd1a5, 0xf28c38, 0x5fa8f0, 0xe0567a, 0xf0d050][i as usize % 5];
        let k = |j: u32| rnd(23, i * 3 + j);
        let at = v(x - w + 0.9 + i as f32 * (w * 2.0 - 1.4) / n as f32, 2.18, z + 1.0 + k(0) * 0.4);
        b.body(|b| {
            let s = bead(c).rough(0.08).shines(0.6);
            if k(1) > 0.45 {
                b.egg(at + v(0.0, 0.36, 0.0), v(0.4, 0.38, 0.4), s);
                b.rod(at + v(0.0, 0.88, 0.0), 0.12, 0.12, 0.3, 0.03, bead(0xdfeef0)).melt(0.08);
                b.rod(at + v(0.0, 1.18, 0.0), 0.17, 0.17, 0.04, 0.03, bead(0xdfeef0));
            } else {
                b.rod(at + v(0.0, 0.42, 0.0), 0.2, 0.2, 0.42, 0.08, s);
                b.rod(at + v(0.0, 0.92, 0.0), 0.2, 0.2, 0.12, 0.03, bead(0xdfeef0));
            }
        });
    }
    // shelves with jars, and a machine with a round eye
    for y in [r.pick(5.4, 4.7), r.pick(7.0, 6.2)] {
        b.body(|b| {
            b.block(v(x, y, z + 0.5), v(w * 0.92, 0.06, 0.42), 0.03, metal(0xb8bcc0));
        });
        for i in 0..(w * 1.6) as u32 {
            let k = |j: u32| rnd((y * 10.0) as u32, i * 3 + j);
            let c = [0x3f7a78, 0xc8553d, 0xe9c46a, 0xdfeef0][(k(0) * 3.99) as usize];
            b.body(|b| {
                b.rod(v(x - w * 0.84 + i as f32 * 1.08, y + 0.44, z + 0.5), 0.26, 0.24, 0.36, 0.08, bead(c).rough(0.12));
            });
        }
    }
    let m = r.pick(-3.6, -6.4);
    b.body(|b| {
        let s = metal(0x8fa09c).rough(0.35);
        b.block(v(m, 2.2, z + 1.4), v(1.7, 2.2, 1.1), 0.2, s);
        b.rod_turned(v(m, 3.0, z + 2.5), turn(90.0, 0.0, 0.0), 0.95, 0.95, 0.14, 0.05, metal(BRASS)).melt(0.05);
        b.rod_turned(v(m, 3.0, z + 2.66), turn(90.0, 0.0, 0.0), 0.72, 0.72, 0.12, 0.0, glow(0x5ff0c0, 2.6).like(MARBLE, 0x1f8a70, 1.0, 0.8, 0.0)).cut();
        b.drop(v(m - 1.0, 4.3, z + 1.4), v(m - 1.0, r.high, z + 1.4), 0.24, 0.24, metal(BRASS));
    });
    for i in 0..3 {
        b.body(|b| {
            b.ball(v(m - 0.8 + i as f32 * 0.8, 1.35, z + 2.52), 0.17, glow([0xff5a4a, 0xffc04a, 0x5ff0a0][i], 2.5));
        });
    }
    b.lamp(v(m, 3.0, z + 3.6), 0.7, glowing(0x5ff0c0, 15.0), 0.0);
    for x in if r.tall { vec![0.4] } else { vec![-2.0, 5.6] } {
        hanging_lamp(b, v(x, r.pick(9.4, 7.2), -1.4), r.high, 0x3f7a78, glowing(0xffe2b8, 46.0));
    }
    key(b, r, 0xfff0dc, 700.0);
    indoors(b, r, 0x8fa8ac, 0.26, 1.0);
}

fn palace(b: &mut Build, r: &Room, args: &Args) {
    let bath = args.get("style").is_some_and(|s| s == "thermae");
    let c = color(args, "wall", if bath { 0xd9b98a } else { 0x9c2f3a });
    let wall = paint(c).like(if bath { PLASTER } else { STRIPES }, deep(c, 0.22), if bath { 1.0 } else { 0.0 }, 0.5, 0.4).rough(0.75);
    let gold = metal(0xe0ab46).rough(0.3);
    let marble = paint(0xefe4d0).like(MARBLE, 0xb59a78, 0.7, 0.7, 0.0).rough(0.18).gloss(1.3);
    shell(b, r, paint(0xeadcc4).like(CHECKER, if bath { 0x7a9a94 } else { 0x5a2a2c }, 0.5, 0.9, 0.2).rough(0.14).gloss(1.5), wall, paint(0xf0e4cc));
    back_wall(b, r, wall, (0.0, 0.0, 0.0, 0.0));
    b.body(|b| {
        b.block(v(0.0, 1.0, r.back + 0.06), v(r.half, 1.0, 0.12), 0.03, marble);
        b.block(v(0.0, 2.05, r.back + 0.1), v(r.half, 0.08, 0.2), 0.05, gold);
        b.block(v(0.0, r.high - 0.7, r.back + 0.1), v(r.half, 0.12, 0.2), 0.06, gold);
    });
    let n = if r.tall { 2 } else { 4 };
    let step = r.pick(8.4, 5.6);
    b.body(|b| {
        let y = r.high / 2.0;
        b.rod(v(0.0, y, r.back + 1.2), 0.56, 0.48, y, 0.02, marble).many(n, step);
        b.rod(v(0.0, 0.35, r.back + 1.2), 0.86, 0.74, 0.35, 0.1, marble).many(n, step).melt(0.05);
        b.rod(v(0.0, r.high - 0.5, r.back + 1.2), 0.56, 0.9, 0.3, 0.08, gold).many(n, step);
    });
    // red cloth hangs between the columns
    if !bath {
        for m in [-1.0f32, 1.0] {
            b.body(|b| {
                b.curtain(v(m * r.pick(2.75, 2.0), r.high * 0.52, r.back + 0.55), v(r.pick(0.85, 0.75), r.high * 0.42, 0.12), 8.0, 0.15, cloth(0xc9973a).like(WEAVE, 0x8a6020, 1.0, 0.6, 0.7));
            });
        }
        // the throne
        b.moved(v(0.0, 0.0, r.back + 2.0), |b| {
            b.body(|b| {
                b.block(v(0.0, 0.25, 0.4), v(2.3, 0.25, 1.7), 0.06, marble);
            });
            b.body(|b| {
                b.block(v(0.0, 2.9, -0.3), v(1.25, 2.4, 0.22), 0.16, gold);
                b.rod_turned(v(0.0, 5.3, -0.3), turn(90.0, 0.0, 0.0), 1.25, 1.25, 0.22, 0.14, gold).melt(0.05);
                b.block(v(0.0, 1.1, 0.5), v(1.3, 0.6, 0.95), 0.1, gold);
                for m in [-1.0f32, 1.0] {
                    b.block(v(m * 1.2, 2.0, 0.5), v(0.2, 0.16, 0.95), 0.1, gold);
                    b.ball(v(m * 1.25, 5.4, -0.3), 0.26, gold);
                }
            });
            b.body(|b| {
                b.block(v(0.0, 3.3, -0.06), v(0.98, 1.75, 0.12), 0.12, cloth(0xa3222f).fuzzy(1.6));
                b.block(v(0.0, 1.78, 0.55), v(1.0, 0.16, 0.85), 0.14, cloth(0xa3222f).fuzzy(1.6));
            });
            b.body(|b| {
                b.ball(v(0.0, 6.7, -0.3), 0.3, bead(0xc0283a));
            });
        });
    } else {
        b.body(|b| {
            b.block(v(0.0, 0.3, r.back + 3.0), v(r.half * 0.62, 0.32, 1.4), 0.1, marble);
            b.block(v(0.0, 0.7, r.back + 3.0), v(r.half * 0.62 - 0.35, 0.35, 1.08), 0.0, bead(0x4fb0b8).rough(0.05)).cut();
        });
    }
    // a carpet to the front
    b.body(|b| {
        b.block(v(0.0, 0.03, 5.0), v(r.pick(2.0, 2.6), 0.05, 14.0), 0.03, cloth(if bath { 0x2f7a78 } else { 0xa3222f }).fuzzy(1.4));
        for m in [-1.0f32, 1.0] {
            b.block(v(m * r.pick(1.75, 2.3), 0.05, 5.0), v(0.09, 0.2, 14.0), 0.0, cloth(0xe0ab46)).paint(0.004);
        }
    });
    for m in [-1.0f32, 1.0] {
        candles(b, v(m * r.pick(3.9, 6.8), 0.0, r.back + 3.4), 4.4);
    }
    let y = r.pick(9.6, 6.9);
    b.body(|b| {
        b.drop(v(0.0, r.high, 0.0), v(0.0, y, 0.0), 0.05, 0.05, gold);
        b.at(v(0.0, y, 0.0), turn(90.0, 0.0, 0.0), Vec3::ONE, |b| {
            b.ring(Vec3::ZERO, NONE, 1.8, 0.09, 0.0, gold);
        });
        for i in 0..3 {
            let a = i as f32 * std::f32::consts::PI / 3.0;
            b.drop(v(a.cos() * 1.8, y, a.sin() * 1.8), v(-a.cos() * 1.8, y, -a.sin() * 1.8), 0.05, 0.05, gold);
        }
    });
    for i in 0..6 {
        let a = i as f32 * std::f32::consts::PI / 3.0;
        candle(b, v(a.cos() * 1.8, y + 0.05, a.sin() * 1.8), 0.4);
    }
    b.lamp(v(0.0, y + 0.8, 0.0), 1.2, glowing(0xffb868, 70.0), 0.0);
    key(b, r, 0xffe8cc, 720.0);
    indoors(b, r, 0x8a7078, 0.22, 1.0);
}
/// The hall of an old hotel: a lift with brass doors, dark wood, a floor that mirrors the lamps.
fn hotel(b: &mut Build, r: &Room, args: &Args) {
    let c = color(args, "wall", 0x2f5a52);
    let wall = cloth(c).like(RUG, pale(c, 0.12), 0.8, 0.35, 0.3).rough(0.8);
    let brass = metal(BRASS).rough(0.22);
    let dark = wood(0x6a3a22, 0x3a1c12).rough(0.24).gloss(1.4);
    let marble = paint(0xe9dcc6).like(MARBLE, 0xa88a66, 0.6, 0.6, 0.0).rough(0.08).gloss(1.7);
    shell(b, r, marble, wall, paint(0xf1e3c8));
    back_wall(b, r, wall, (0.0, 0.0, 0.0, 0.0));
    let z = r.back;
    // wood up to the shoulder, all around, with a brass line on it
    let high = r.pick(3.6, 3.2);
    panels(b, -r.half, r.half, high, z, dark);
    b.body(|b| {
        b.block(v(0.0, high + 0.1, z + 0.12), v(r.half, 0.07, 0.17), 0.04, brass);
        b.block(v(0.0, r.high - 0.75, z + 0.12), v(r.half, 0.2, 0.22), 0.08, paint(0xf1e3c8));
        for m in [-1.0f32, 1.0] {
            b.block(v(m * (r.half - 0.06), high / 2.0, 2.0), v(0.1, high / 2.0, 8.0), 0.03, dark);
            b.block(v(m * (r.half - 0.1), high + 0.1, 2.0), v(0.14, 0.07, 8.0), 0.04, brass);
        }
    });
    // the lift
    let (w, h) = r.pick2((1.95, 5.9), (1.85, 5.3));
    let x = r.pick(0.0, -4.6);
    b.moved(v(x, 0.0, z), |b| {
        b.body(|b| {
            b.block(v(0.0, h / 2.0 + 0.15, 0.16), v(w + 0.42, h / 2.0 + 0.32, 0.24), 0.06, marble.rough(0.2));
            b.block(v(0.0, h / 2.0, 0.3), v(w, h / 2.0, 0.3), 0.0, dark).cut();
        });
        for m in [-1.0f32, 1.0] {
            b.body(|b| {
                b.block(v(m * w * 0.5, h / 2.0, 0.08), v(w * 0.5 - 0.02, h / 2.0, 0.07), 0.02, metal(0xb88a42).rough(0.3).like(BRUSHED, 0x8a6228, 1.0, 0.5, 0.2));
                for k in 0..3 {
                    // rays of the rising sun, as in the hotels of 1930
                    let t = turn(0.0, 0.0, -m * (18.0 + k as f32 * 24.0));
                    b.block_turned(v(m * (0.28 + k as f32 * 0.42), h * 0.62 - k as f32 * 0.36, 0.16), t, v(0.035, 0.95, 0.03), 0.02, brass);
                }
            });
        }
        // the arrow over the door shows the floor
        b.body(|b| {
            b.rod_turned(v(0.0, h + 0.55, 0.2), turn(90.0, 0.0, 0.0), 0.95, 0.95, 0.1, 0.04, brass);
            b.rod_turned(v(0.0, h + 0.55, 0.3), turn(90.0, 0.0, 0.0), 0.78, 0.78, 0.06, 0.02, glow(0xffe2ac, 1.1));
            b.block_turned(v(0.18, h + 0.85, 0.38), turn(0.0, 0.0, -32.0), v(0.035, 0.36, 0.02), 0.02, paint(0x2a1614));
        });
        // the button beside it
        b.body(|b| {
            b.block(v(w + 0.95, 2.35, 0.14), v(0.2, 0.36, 0.05), 0.05, brass);
            b.ball(v(w + 0.95, 2.48, 0.2), 0.085, glow(0xff9a4a, 5.0));
            b.ball(v(w + 0.95, 2.22, 0.2), 0.085, bead(0xf3e8d2));
        });
    });
    // lamps on the wall: half shells of milk glass
    let spots: &[f32] = if r.tall { &[-4.4, 4.4] } else { &[-9.0, -0.2, 9.2] };
    for x in spots {
        let at = v(*x, r.pick(6.6, 5.4), z + 0.42);
        b.body(|b| {
            b.rod(at - v(0.0, 0.5, 0.1), 0.05, 0.34, 0.16, 0.03, brass);
            b.dome(at, turn(180.0, 0.0, 0.0), v(0.62, 0.52, 0.42), 0.0, 0.06, shade(0xffdca0, 0xffb066, 4.2, 0.5));
        });
        b.lamp(at + v(0.0, 0.4, 0.4), 0.7, glowing(0xffbe78, 34.0), 0.9);
    }
    // somebody has decorated: two plants and a bench of red velvet
    let velvet = cloth(0xa02c34).fuzzy(1.5);
    let px = r.pick(4.7, 9.4);
    plant(b, v(r.near(-px), 0.0, z + 2.2), r.pick(1.15, 1.3), 0xb98a44, 0x3f7a4c, 3);
    plant(b, v(r.near(px), 0.0, z + 2.0), r.pick(1.0, 1.25), 0xb98a44, 0x4a8a50, 8);
    if !r.tall {
        b.moved(v(3.9, 0.0, z + 1.3), |b| {
            b.body(|b| {
                b.block(v(0.0, 1.05, 0.0), v(2.0, 0.26, 0.72), 0.2, velvet);
                b.block(v(0.0, 2.05, -0.62), v(2.0, 0.85, 0.2), 0.18, velvet);
            });
            b.body(|b| {
                for x in [-1.75f32, 1.75] {
                    b.rod(v(x, 0.4, 0.45), 0.07, 0.12, 0.42, 0.03, brass);
                    b.rod(v(x, 0.4, -0.45), 0.07, 0.12, 0.42, 0.03, brass);
                }
            });
        });
        picture_frame(b, v(3.9, 5.2, z + 0.12), 1.5, 1.0, brass, paint(0x7fa6a0).like(PLASTER, 0xe8c68a, 0.5, 0.9, 0.0));
    }
    // a long carpet leads to the door
    b.body(|b| {
        b.block(v(x, 0.03, 5.5), v(r.pick(1.9, 2.1), 0.05, 11.2), 0.03, cloth(0x9a2832).fuzzy(1.4));
        for m in [-1.0f32, 1.0] {
            b.block(v(x + m * r.pick(1.68, 1.86), 0.05, 5.5), v(0.07, 0.2, 11.2), 0.0, cloth(0xe0ab46)).paint(0.004);
        }
    });
    hanging_lamp(b, v(r.pick(0.0, 1.0), r.pick(9.4, 7.0), 1.0), r.high, 0xf2d7a4, glowing(0xffc888, 46.0));
    key(b, r, 0xffe4c4, 560.0);
    indoors(b, r, 0x6a6070, 0.2, 1.1);
}
fn candle(b: &mut Build, at: Vec3, high: f32) {
    b.body(|b| {
        b.rod(at + v(0.0, high / 2.0, 0.0), 0.1, 0.1, high / 2.0, 0.03, plastic(0xf6ecd4));
    });
    b.body(|b| {
        b.drop(at + v(0.0, high + 0.12, 0.0), at + v(0.0, high + 0.34, 0.0), 0.075, 0.012, glow(0xffb450, 14.0));
    });
}
/// A tall candlestick with three flames.
fn candles(b: &mut Build, at: Vec3, high: f32) {
    let gold = metal(0xe0ab46).rough(0.3);
    b.moved(at, |b| {
        b.body(|b| {
            b.rod(v(0.0, 0.1, 0.0), 0.6, 0.4, 0.1, 0.05, gold);
            b.drop(v(0.0, 0.1, 0.0), v(0.0, high, 0.0), 0.09, 0.08, gold).melt(0.1);
            b.limb(v(-0.75, high, 0.0), v(0.0, high - 1.0, 0.0), v(0.75, high, 0.0), 0.06, 0.06, gold).melt(0.05);
        });
        for x in [-0.75, 0.0, 0.75] {
            candle(b, v(x, high, 0.0), 0.5);
        }
        b.lamp(v(0.0, high + 0.9, 0.0), 0.5, glowing(0xffa04a, 24.0), 0.0);
    });
}

fn street(b: &mut Build, r: &Room, args: &Args, roof: bool) {
    // a street is best in the evening, when the lamps are on
    let mut own = args.clone();
    if !["night", "dawn", "fog", "snow", "rain", "day"].iter().any(|k| args.contains_key(*k)) {
        own.insert("dusk".into(), "1".into());
    }
    let s = outdoors(b, r, &own);
    let era = args.get("era").map(String::as_str).unwrap_or("");
    let town = |walls, roof, trim, flat, beams, columns| Town { walls, roof, trim, flat, beams, columns };
    let t = match era {
        "roman" => town([0xe8c391, 0xdba56b, 0xf0d9b0, 0xcf8f5c], 0xb9573a, 0xf0e4cb, false, false, true),
        "hanoi" => town([0xf2c84a, 0xe9b03f, 0xf6dc92, 0xdba94d], 0xa14a3a, 0x3f7a5f, false, false, false),
        "medieval" => town([0xf0e0bf, 0xe6cfa2, 0xf4e8cf, 0xd9bb8c], 0xa8503a, 0xc9a878, false, true, false),
        "modern" => town([0x7fa3b8, 0xc8705a, 0x9ab6a5, 0xd9b65f], 0x44485c, 0xf0ece2, true, false, false),
        "1900" => town([0xa85a44, 0xc08a5a, 0x8a4a3c, 0xb8a080], 0x4a4a5a, 0xefe0c4, true, false, false),
        _ => town([0xb0563e, 0xd0a068, 0x5f7f86, 0xc47a4c], 0x4f4a5c, 0xefe0c4, false, false, false),
    };
    let awake = s.dark && !args.contains_key("sleeping");
    let stone = if era == "modern" { paint(0x8a8d94).like(TILES, 0x5f636c, 0.35, 0.7, 0.4).rough(0.4) } else { paint(0x8f8074).like(TILES, 0x4f4640, 0.95, 0.8, 1.2).rough(0.42).gloss(1.1) };
    ground(b, stone);
    let halfs = if r.tall { vec![1.9, 2.2, 1.7] } else { vec![2.3, 1.8, 2.5, 2.0, 2.2, 1.9] };
    let mut x = -halfs.iter().sum::<f32>() - 0.1;
    for (i, w) in halfs.iter().enumerate() {
        let h = r.pick(6.4, 4.4) + rnd(61, i as u32) * r.pick(5.0, 1.8) + if roof { -3.4 } else { 0.0 };
        house(b, v(x + w, if roof { -0.4 } else { 0.0 }, -5.6 - rnd(62, i as u32) * 0.8), v(*w - 0.03, h, 2.2), &t, 100 + i as u32, awake);
        x += w * 2.0;
    }
    if roof {
        // a row of chimneys on the flat roof where people stand
        b.body(|b| {
            b.block(v(0.0, 0.3, -4.6), v(20.0, 0.45, 0.25), 0.05, paint(0xa35a44).like(BRICK, 0x7a3f30, 2.0, 0.7, 1.0));
        });
        for x in [-8.2, 7.4] {
            b.body(|b| {
                b.block(v(r.x(x), 1.4, -3.4), v(0.7, 1.4, 0.6), 0.05, paint(0xa35a44).like(BRICK, 0x7a3f30, 2.0, 0.7, 1.0));
                b.rod(v(r.x(x), 3.1, -3.4), 0.34, 0.28, 0.4, 0.05, paint(0xc47a54));
            });
        }
    } else {
        // the pavement along the houses
        b.body(|b| {
            b.block(v(0.0, 0.0, -4.6), v(20.0, 0.16, 1.3), 0.05, paint(0xa39484).like(TILES, 0x6f6458, 0.6, 0.7, 0.8));
        });
        let light = s.dark.then(|| glowing(0xffa850, 46.0));
        for x in if r.tall { vec![-3.7, 3.9] } else { vec![-7.6, 0.9 + 6.2] } {
            lantern(b, v(x, 0.1, -3.7), 5.0, light);
        }
        let hx = r.pick(4.6, 9.4);
        bush(b, v(hx, 0.1, -4.0), 0.8, 0x5a7a48);
        crate::places::crate_box(b, v(r.pick(-4.9, -10.0), 0.15, -3.9), 0.75, 5);
    }
    if s.dark {
        // warm light from the windows on the people
        b.spot(v(-6.0, 8.0, 11.0), v(0.0, 1.8, 0.0), 1.8, 36.0, glowing(0xffdcb4, 330.0));
        b.lamp(v(r.pick(3.0, 6.0), 3.4, -3.2), 1.4, glowing(0xffa850, 18.0), 0.0);
    }
}

fn country(b: &mut Build, r: &Room, args: &Args, farm: bool) {
    let s = outdoors(b, r, args);
    if farm {
        ground(b, cloth(0x8a9a4c).like(EARTH, 0xb0a45a, 1.0, 0.8, 1.2).rough(0.95));
        hills(b, -11.2, [0x7f9a4f, 0x8faa68, 0xa3b98a], 1.5);
        // a barn, red as it should be
        let x = r.pick(3.6, 6.8);
        let red = paint(0xa83a2c).like(PLANKS, 0x7a2418, 1.4, 0.8, 1.0).rough(0.75);
        b.moved(v(x, 0.0, -7.0), |b| {
            b.body(|b| {
                b.block(v(0.0, 2.0, -1.6), v(2.6, 2.0, 1.6), 0.04, red);
                b.roof(v(0.0, 3.98, -1.6), NONE, v(2.6, 1.9, 1.55), red);
            });
            for m in [-1.0f32, 1.0] {
                b.body(|b| {
                    b.block_turned(v(m * 1.42, 5.0, -1.6), turn(0.0, 0.0, -m * 36.2), v(1.85, 0.12, 1.95), 0.05, paint(0x5a5058).like(SHINGLES, 0x3a343c, 2.0, 0.8, 1.2));
                });
            }
            b.body(|b| {
                let white = paint(0xf3ead8);
                b.block(v(0.0, 1.3, 0.05), v(1.15, 1.35, 0.07), 0.02, white);
                b.block(v(0.0, 1.25, 0.3), v(1.0, 1.2, 0.3), 0.0, red).paint(0.004);
                for a in [-40.0, 40.0] {
                    b.block_turned(v(0.0, 1.25, 0.1), turn(0.0, 0.0, a), v(0.08, 1.5, 0.05), 0.01, white);
                }
                b.block(v(0.0, 4.3, 0.05), v(0.42, 0.5, 0.07), 0.02, white);
            });
        });
        tree(b, v(r.pick(-3.9, -7.6), 0.0, -6.4), 1.25, 0x6f8f3f, 4);
        fence(b, -r.pick(6.0, 12.0), r.pick(1.0, 3.0), -4.2, wood(0xc9a878, 0x8a6a44));
        for (i, (x, z)) in if r.tall { [(-4.3, -2.2), (4.6, -2.6)] } else { [(-8.6, -2.0), (9.0, -2.2)] }.into_iter().enumerate() {
            b.body(|b| {
                let hay = cloth(0xe0b04c).like(FUR, 0xb8862c, 1.2, 0.9, 2.4);
                b.rod_turned(v(x, 0.85, z), turn(90.0, if i == 0 { 24.0 } else { -30.0 }, 0.0), 0.9, 0.9, 0.6, 0.1, hay);
            });
        }
    } else {
        ground(b, cloth(0xc8743f).like(EARTH, 0xe0a05c, 0.9, 0.8, 1.2).rough(0.95));
        hills(b, -11.4, [0xb8623a, 0xc07a58, 0xb58a86], 1.3);
        rock(b, v(r.pick(3.9, 7.6), 0.0, -7.0), 1.9, 0xb0583a, 3);
        rock(b, v(r.pick(-4.6, -9.6), 0.0, -3.2), 0.8, 0xa85638, 6);
        cactus(b, v(r.pick(-3.5, -6.4), 0.0, -6.2), 1.25);
        cactus(b, v(r.pick(4.8, 10.2), 0.0, -4.6), 0.8);
        for (i, x) in [-8.0, -2.6, 3.4, 8.4].into_iter().enumerate() {
            bush(b, v(r.x(x), -0.15, -5.0 + (i % 2) as f32 * 1.8), 0.45, 0x9a8f4c);
        }
    }
    evening_help(b, &s);
}
/// At night somebody holds a lamp for the people in front.
fn evening_help(b: &mut Build, s: &Sky) {
    if s.dark {
        b.spot(v(-6.0, 7.0, 11.0), v(0.0, 1.8, 0.0), 1.8, 34.0, glowing(0xffd9ac, 330.0));
    }
}

fn park(b: &mut Build, r: &Room, args: &Args) {
    let s = outdoors(b, r, args);
    ground(b, cloth(0x7a9a48).like(EARTH, 0x98b05a, 1.1, 0.8, 1.0).rough(0.95));
    hills(b, -11.4, [0x6f924a, 0x86a868, 0x9fba94], 1.3);
    // a path of pale sand
    b.body(|b| {
        b.egg(v(0.5, 0.0, -2.0), v(r.pick(3.4, 5.6), 0.06, 1.6), cloth(0xd9bf8c).like(EARTH, 0xc4a570, 1.6, 0.6, 0.6));
    });
    tree(b, v(r.pick(-3.8, -7.4), 0.0, -5.8), 1.4, 0x6a8f3c, 2);
    tree(b, v(r.pick(4.2, 8.0), 0.0, -7.2), 1.6, 0x86993a, 5);
    if !r.tall {
        tree(b, v(1.6, 0.0, -9.6), 1.5, 0x5f8a44, 7);
    }
    // a bench
    let wood_ = wood(0x9a5a30, 0x5a3018);
    b.moved(v(r.pick(2.9, 5.0), 0.0, -4.4), |b| {
        b.body(|b| {
            for i in 0..3 {
                b.block(v(0.0, 1.2, -0.1 + i as f32 * 0.32), v(1.8, 0.06, 0.13), 0.04, wood_);
                b.block(v(0.0, 1.65 + i as f32 * 0.34, -0.42 - i as f32 * 0.05), v(1.8, 0.13, 0.06), 0.04, wood_);
            }
        });
        b.body(|b| {
            for m in [-1.0f32, 1.0] {
                b.block(v(m * 1.5, 0.6, 0.1), v(0.08, 0.6, 0.45), 0.04, metal(0x2b2d33).rough(0.5));
                b.block(v(m * 1.5, 1.7, -0.5), v(0.08, 0.8, 0.07), 0.04, metal(0x2b2d33).rough(0.5));
            }
        });
    });
    lantern(b, v(r.pick(-1.6, -3.2), 0.0, -4.8), 4.8, s.dark.then(|| glowing(0xffa850, 46.0)));
    for (i, x) in [-9.8, -5.0, 3.0, 9.6].into_iter().enumerate() {
        bush(b, v(r.x(x), 0.0, -4.4 - (i % 2) as f32 * 2.2), 0.8, [0x5f8a44, 0x7a9a3c][i % 2]);
    }
    evening_help(b, &s);
}

fn road(b: &mut Build, r: &Room, args: &Args) {
    let s = outdoors(b, r, args);
    ground(b, cloth(0x9aa05a).like(EARTH, 0xb8b070, 1.0, 0.8, 1.0).rough(0.95));
    hills(b, -11.4, [0x7f9a58, 0x93aa78, 0xa9b9a0], 1.6);
    b.body(|b| {
        b.block(v(0.0, -0.1, 0.6), v(40.0, 0.14, 3.4), 0.05, paint(0x55555c).like(EARTH, 0x6a6a70, 1.4, 0.6, 0.6).rough(0.8));
        b.block(v(0.0, 0.0, 0.9), v(0.95, 0.4, 0.1), 0.0, paint(0xf0e6cc)).paint(0.01).many(14, 3.2);
        for z in [-2.5, 3.7] {
            b.block(v(0.0, 0.0, z), v(40.0, 0.4, 0.07), 0.0, paint(0xf0e6cc)).paint(0.01);
        }
    });
    // posts for the wires
    for (i, x) in [-6.8, 6.2].into_iter().enumerate() {
        b.body(|b| {
            let p = wood(0x6a4a30, 0x3a2414);
            b.drop(v(r.x(x), 0.0, -6.0), v(r.x(x), r.pick(9.0, 7.6), -6.0), 0.16, 0.12, p);
            b.block(v(r.x(x), r.pick(8.3, 6.9), -6.0), v(1.0, 0.09, 0.09), 0.03, p);
        });
        let _ = i;
    }
    b.body(|b| {
        let y = r.pick(8.4, 7.0);
        for d in [-0.8, 0.8] {
            b.limb(v(r.x(-6.8) + d, y, -6.0), v(0.0, y - 1.5, -6.0), v(r.x(6.2) + d, y, -6.0), 0.025, 0.025, plastic(0x2a2024));
        }
    });
    tree(b, v(r.pick(4.4, 9.0), 0.0, -7.6), 1.3, 0x7a8f3f, 9);
    for (i, x) in [-9.0, -3.8, 2.4].into_iter().enumerate() {
        bush(b, v(r.x(x), 0.0, -4.6 - (i % 2) as f32), 0.6, 0x7a8f48);
    }
    evening_help(b, &s);
}

fn stadium(b: &mut Build, r: &Room, args: &Args) {
    let s = outdoors(b, r, args);
    let grass = args.contains_key("grass");
    ground(b, if grass { cloth(0x4f8a3c).like(EARTH, 0x6aa04c, 1.2, 0.7, 1.0) } else { cloth(0xb5553a).like(EARTH, 0xc87050, 1.2, 0.5, 0.6) });
    b.body(|b| {
        for i in 0..7 {
            let z = -3.0 + i as f32 * 2.4;
            b.block(v(0.0, 0.0, z), v(40.0, 0.5, 0.05), 0.0, paint(0xf6f0e2)).paint(0.01);
        }
        b.block(v(0.0, 0.0, 0.0), v(40.0, 0.01, 30.0), 0.0, Stuff::default()).cut();
    });
    // steps full of people: heads in every colour
    let rows = 5;
    for i in 0..rows {
        let (y, z) = (0.9 + i as f32 * 1.0, -6.0 - i as f32 * 1.25);
        b.body(|b| {
            b.block(v(0.0, y / 2.0, z - 0.6), v(24.0, y / 2.0, 0.75), 0.04, paint([0x3b5a86, 0x4a6c98][i % 2]).rough(0.8));
        });
        let n = r.pick(13.0, 26.0) as u32;
        b.body(|b| {
            let shift = (i % 2) as f32 * 0.55;
            b.egg(v(shift, y + 0.35, z - 0.4), v(0.42, 0.5, 0.3), plastic(0xc8553d).like(MANY, [0x3d7f86, 0xe9b44c, 0xf0e4cb, 0x7a9a4a, 0x8a4a86][i], 1.0 / 1.1, 1.0, 0.0)).many(n, 1.1);
        });
        b.body(|b| {
            let shift = (i % 2) as f32 * 0.55;
            b.ball(v(shift, y + 1.02, z - 0.35), 0.33, plastic(0xf0b48c).like(MANY, 0x7a4a34, 1.0 / 1.1, 0.9, 0.0)).many(n, 1.1);
        });
    }
    b.body(|b| {
        b.block(v(0.0, 0.5, -5.2), v(24.0, 0.55, 0.12), 0.04, paint(0xf3ead8));
        b.block(v(0.0, 0.5, -5.0), v(0.9, 0.34, 0.2), 0.0, paint(0xc8553d)).paint(0.004).many(9, 3.4);
    });
    for m in [-1.0f32, 1.0] {
        let x = m * r.pick(4.7, 9.4);
        b.body(|b| {
            b.drop(v(x, 0.0, -5.4), v(x, r.pick(10.5, 8.4), -5.4), 0.16, 0.12, metal(0xb8bcc0));
            b.block(v(x, r.pick(10.9, 8.8), -5.3), v(1.1, 0.7, 0.14), 0.05, metal(0x6a6f78));
        });
        b.body(|b| {
            for k in 0..2 {
                b.ball(v(x, r.pick(10.6, 8.5) + k as f32 * 0.62, -5.15), 0.24, glow(0xfff0cc, 7.0)).many(4, 0.52);
            }
        });
    }
    evening_help(b, &s);
}

fn sea(b: &mut Build, r: &Room, args: &Args, deck: bool, empty: bool, now: f32) {
    let storm = args.contains_key("storm");
    let mut own = args.clone();
    if storm {
        own.insert("rain".into(), "1".into());
    }
    let s = outdoors(b, r, &own);
    let water = plastic(if storm { 0x35596a } else { 0x2f7f94 }).rough(0.12).gloss(1.5).soft(0.5).like(EARTH, if storm { 0x7f9ba6 } else { 0x4fa3ae }, 0.5, 0.6, 1.4);
    // in a storm the waves are higher and faster
    let (high, fast) = if storm { (2.2, 2.1) } else { (1.0, 1.0) };
    if deck {
        floor(b, wood(0xb07a48, 0x5a3a1c).like(PLANKS, 0x5a3a1c, 1.3, 0.8, 0.8).rough(0.5));
        let rail = wood(0xe8dcc4, 0xb8a684);
        b.body(|b| {
            b.block(v(0.0, 2.0, -4.6), v(30.0, 0.12, 0.2), 0.06, wood(0x8a4f2a, 0x55290f));
            b.block(v(0.0, 0.3, -4.6), v(30.0, 0.3, 0.14), 0.04, rail);
            b.rod(v(0.0, 1.1, -4.6), 0.13, 0.1, 0.9, 0.04, rail).many(24, 1.1);
        });
        // mast, ropes, and a life belt
        let x = r.pick(-3.7, -6.6);
        b.body(|b| {
            b.drop(v(x, 0.0, -3.4), v(x, 18.0, -3.4), 0.36, 0.28, wood(0x8a5a34, 0x4a2a14));
            b.drop(v(x - 4.0, r.pick(11.0, 8.0), -3.3), v(x + 4.6, r.pick(11.0, 8.0), -3.3), 0.14, 0.14, wood(0x8a5a34, 0x4a2a14));
        });
        b.body(|b| {
            b.curtain(v(x + 0.4, r.pick(9.0, 6.4), -3.25), v(3.4, 1.5, 0.08), 1.0, 0.25, cloth(0xf0e4cb).like(WEAVE, 0xd8c4a0, 1.0, 0.5, 0.8));
        });
        b.body(|b| {
            b.ring(v(r.pick(3.6, 6.4), 1.25, -4.2), NONE, 0.62, 0.2, 0.0, plastic(0xf3ead8));
            for a in 0..4 {
                let k = a as f32 * std::f32::consts::FRAC_PI_2 + 0.78;
                b.ball(v(r.pick(3.6, 6.4) + k.cos() * 0.62, 1.25 + k.sin() * 0.62, -4.2), 0.3, plastic(0xc8402c)).paint(0.004);
            }
        });
        crate_box(b, v(r.pick(4.7, 9.6), 0.0, -2.8), 1.0, 7);
        b.body(|b| {
            b.hill(v(0.0, -0.1, -10.0), 0.5, 0.4, 5.0, now * 0.8, water);
        });
    } else if empty {
        // nobody has to stand here: ships need water
        floor(b, water);
        for i in 0..9 {
            let k = i as f32;
            b.body(|b| {
                b.hill(v(0.0, -0.12 + (k - 4.0).max(0.0) * 0.1, 11.0 - k * 2.6), 0.5 - k * 0.02, (0.2 + k * 0.02) * high, 1.7, now * (0.9 - k * 0.05) * fast + k * 2.3, water);
            });
        }
    } else {
        // a small beach in front, waves behind
        floor(b, cloth(0xe3c48c).like(EARTH, 0xd0aa6c, 1.2, 0.6, 0.7).rough(0.9));
        for i in 0..4 {
            let k = i as f32;
            b.body(|b| {
                b.hill(v(0.0, 0.05 + k * 0.16, -3.6 - k * 2.6), 0.55 - k * 0.05, 0.24 + k * 0.05, 1.5, now * (0.9 - k * 0.12) + k * 2.0, water);
            });
        }
        b.body(|b| {
            b.hill(v(0.0, 0.03, -2.15), 0.55, 0.07, 0.22, now * 0.9, plastic(0xffffff).soft(1.0));
        });
        let x = r.pick(-3.9, -7.6);
        // an umbrella and a small sail far out
        b.body(|b| {
            b.drop(v(x, 0.0, -1.6), v(x + 0.35, 4.2, -1.6), 0.07, 0.06, wood(0xe8dcc4, 0xb8a684));
        });
        b.body(|b| {
            b.dome(v(x + 0.35, 3.5, -1.6), turn(0.0, 0.0, -6.0), v(2.1, 1.0, 2.1), 0.1, 0.04, cloth(0xc8402c).like(MANY, 0xf6ecd4, 1.2, 1.0, 0.0));
        });
        let bx = r.pick(2.8, 6.0);
        let up = (now * 1.1).sin() * 0.12;
        b.moved(v(bx, 0.6 + up, -9.4), |b| {
            b.body(|b| {
                b.egg(v(0.0, 0.2, 0.0), v(1.5, 0.5, 0.6), wood(0x9a3a2c, 0x5a1c14));
                b.block(v(0.0, 0.85, 0.0), v(2.0, 0.4, 1.0), 0.0, wood(0x9a3a2c, 0x5a1c14)).cut();
                b.drop(v(0.0, 0.3, 0.0), v(0.0, 3.6, 0.0), 0.07, 0.05, wood(0x6a4a30, 0x3a2414));
            });
            b.body(|b| {
                b.roof(v(0.75, 0.75, 0.0), NONE, v(0.95, 2.6, 0.07), cloth(0xf6ecd4));
                b.block(v(-0.85, 2.0, 0.0), v(0.8, 3.0, 1.0), 0.0, Stuff::default()).cut();
            });
        });
    }
    evening_help(b, &s);
}

/// A lighthouse on its rock; in a storm the waves are high and the lamp is on.
fn shore(b: &mut Build, r: &Room, args: &Args, now: f32) {
    let storm = args.contains_key("storm");
    let mut own = args.clone();
    if storm {
        own.insert("rain".into(), "1".into());
    }
    let s = outdoors(b, r, &own);
    let lit = storm || s.dark || args.contains_key("fog");
    let water = plastic(if storm { 0x35596a } else { 0x2f7f94 }).rough(0.12).gloss(1.5).soft(0.5).like(EARTH, if storm { 0x7f9ba6 } else { 0x4fa3ae }, 0.5, 0.6, 1.4);
    floor(b, cloth(0x8f9a62).like(EARTH, 0xb8b07c, 1.0, 0.8, 1.2).rough(0.95));
    let (high, fast) = if storm { (0.55, 2.2) } else { (0.22, 0.9) };
    for i in 0..4 {
        let k = i as f32;
        b.body(|b| {
            b.hill(v(0.0, 0.0 + k * 0.16, -4.0 - k * 2.6), 0.55 - k * 0.05, high + k * 0.05, 1.5, now * (fast - k * 0.12) + k * 2.0, water);
        });
    }
    let (x, z) = (r.pick(2.7, 6.2), -7.2);
    b.body(|b| {
        let stone = paint(0x6f6a72).like(EARTH, 0x4f4a54, 0.9, 0.9, 1.6).rough(0.9);
        b.egg(v(x, 0.3, z), v(2.7, 1.4, 1.7), stone);
        b.egg(v(x + 1.7, 0.2, z + 0.7), v(1.5, 0.9, 1.0), stone).melt(0.2);
        b.egg(v(x - 1.8, 0.1, z + 0.5), v(1.3, 0.8, 1.0), stone).melt(0.2);
    });
    let (foot, top) = (1.3, r.pick(8.2, 6.0));
    let (mid, half) = ((foot + top) / 2.0, (top - foot) / 2.0);
    b.body(|b| {
        let wall = paint(0xf3ead8).rough(0.6);
        b.rod(v(x, mid, z), 1.05, 0.72, half, 0.04, wall);
        for k in [0.17f32, 0.57, 0.97] {
            b.block(v(x, foot + (top - foot) * k, z), v(2.0, (top - foot) * 0.1, 2.0), 0.0, paint(0xc8402c)).paint(0.004);
        }
        for k in [0.36f32, 0.76] {
            b.block(v(x, foot + (top - foot) * k, z + 1.0), v(0.17, 0.27, 0.5), 0.05, if lit { glow(0xffc870, 2.6) } else { plastic(0x3f5f74) }).paint(0.004);
        }
        b.block(v(x, foot + 0.55, z + 1.0), v(0.3, 0.6, 0.5), 0.1, wood(0x6b4a3a, 0x3a2418)).paint(0.004);
    });
    // balcony, lamp and roof
    b.body(|b| {
        b.rod(v(x, top + 0.08, z), 1.05, 1.05, 0.1, 0.04, metal(0x3a3a44).rough(0.5));
        b.ring(v(x, top + 0.55, z), turn(90.0, 0.0, 0.0), 1.0, 0.04, 0.0, metal(0x3a3a44).rough(0.5));
    });
    b.body(|b| {
        b.rod(v(x, top + 0.65, z), 0.5, 0.5, 0.5, 0.05, if lit { glow(0xffdc8c, 7.0) } else { plastic(0xbfe3ea).rough(0.1).gloss(1.6) });
    });
    b.body(|b| {
        b.rod(v(x, top + 1.45, z), 0.78, 0.08, 0.34, 0.04, paint(0xc8402c).rough(0.5));
        b.ball(v(x, top + 1.9, z), 0.12, metal(0xc8a050));
    });
    if lit {
        b.lamp(v(x, top + 0.7, z + 0.9), 0.5, glowing(0xffd890, 60.0), 0.0);
    }
    rock(b, v(r.pick(-4.4, -9.4), 0.0, -2.9), 0.75, 0x6f6a72, 4);
    for (i, k) in [-9.0, -5.6, 3.6, 9.4].into_iter().enumerate() {
        bush(b, v(r.x(k), -0.1, -3.0 - (i % 2) as f32 * 0.5), 0.36, [0x8a9a52, 0xa8a860][i % 2]);
    }
    evening_help(b, &s);
}

/// A swamp: people stand in the water, up to their ankles.
fn marsh(b: &mut Build, r: &Room, args: &Args, now: f32) {
    let s = outdoors(b, r, args);
    ground(b, cloth(0x4a5238).like(EARTH, 0x5f6a44, 1.0, 0.8, 1.2).rough(0.95));
    hills(b, -11.6, [0x5f7f58, 0x7a9a78, 0x9ab4a0], 1.2);
    b.body(|b| {
        let water = plastic(0x4f8a80).rough(0.1).gloss(1.6).soft(0.5).like(EARTH, 0x79ab98, 0.35, 0.6, 0.9);
        // up to the camera, also in a tall picture
        b.hill(v(0.0, 0.2, 7.0), 0.4, 0.05, 18.0, now * 0.5, water);
    });
    pine(b, v(r.pick(-4.4, -8.8), 0.0, -8.4), 1.3, 0x4f6f48);
    tree(b, v(r.pick(4.3, 8.4), 0.0, -7.6), 1.3, 0x6f8a48, 11);
    // reeds with brown heads, all bent by the same wind
    let n = r.pick(7.0, 13.0) as u32;
    for i in 0..n {
        let x = (i as f32 + rnd(811, i)) / n as f32 * 2.0 - 1.0;
        let (x, z) = (x * r.pick(5.4, 11.0), -4.4 - rnd(812, i) * 1.8);
        let (h, lean) = (2.0 + rnd(813, i) * 1.3, 0.16 * (now * 0.9 + x * 0.6).sin());
        b.body(|b| {
            let green = plastic(0x7a9048).rough(0.7);
            for (k, d) in [(0u32, -0.22f32), (1, 0.05), (2, 0.3)] {
                let high = h * (0.72 + 0.28 * rnd(814 + k, i));
                b.drop(v(x + d, 0.0, z), v(x + d * 1.7 + lean, high, z), 0.05, 0.025, green);
            }
            b.drop(v(x + 0.09 + lean, h * 0.86, z), v(x + 0.1 + lean, h * 0.86 + 0.5, z), 0.1, 0.1, cloth(0x6b4428).rough(0.9));
        });
    }
    // leaves on the water, some with a flower
    for i in 0..r.pick(5.0, 8.0) as u32 {
        let x = (rnd(821, i) * 2.0 - 1.0) * r.pick(4.6, 9.6);
        let at = v(x, 0.28 + (now * 0.8 + i as f32).sin() * 0.02, 1.6 + rnd(822, i) * 4.6);
        b.body(|b| {
            b.egg(at, v(0.56, 0.05, 0.46), plastic(0x5b9a55).rough(0.4));
        });
        if i % 3 == 0 {
            b.body(|b| {
                for a in 0..5 {
                    let k = a as f32 * std::f32::consts::TAU / 5.0;
                    b.egg(at + v(k.cos() * 0.12, 0.14, k.sin() * 0.12), v(0.11, 0.14, 0.11), plastic(0xf3a6b8).soft(0.8)).melt(0.02);
                }
                b.ball(at + v(0.0, 0.2, 0.0), 0.07, plastic(0xffd36b));
            });
        }
    }
    evening_help(b, &s);
}

fn reef(b: &mut Build, r: &Room, now: f32) {
    let args = Args::new();
    outdoors(b, r, &args);
    let w = &mut b.scene.view;
    let of = |c: u32, k: f32, a: f32| {
        let [x, y, z] = glowing(c, k);
        [x, y, z, a]
    };
    (w.sky_up, w.sky_low, w.fill) = (of(0x2f9ab8, 1.0, 0.0), of(0x0f4a68, 1.0, 0.0), of(0x2f7f9c, 0.8, 1.0));
    w.high[3] = 3.2;
    b.scene.lights.clear();
    b.sun(v(-0.3, 1.0, 0.5), 0.09, glowing(0xbfeef0, 2.4));
    b.spot(v(-6.0, 8.0, 11.0), v(0.0, 1.8, 0.0), 1.8, 36.0, glowing(0xffe8cc, 300.0));
    floor(b, cloth(0xd8c08c).like(EARTH, 0xb8a070, 1.0, 0.7, 1.0).rough(0.9));
    hills(b, -9.0, [0x3a6f78, 0x2f6474, 0x2a5a6c], 1.6);
    for i in 0..9 {
        let k = |j: u32| rnd(91, i * 5 + j);
        let at = v(r.x((k(0) * 2.0 - 1.0) * 11.0), 0.0, -3.0 - k(1) * 4.5);
        let c = [0xe5637c, 0xf28c38, 0x8a5fb8, 0xf0c04a][i as usize % 4];
        b.body(|b| {
            let s = plastic(c).like(SPOTS, pale(c, 0.4), 3.0, 0.7, 0.6);
            for j in 0..4 {
                let a = (j as f32 - 1.5) * 0.45 + (now * 0.9 + i as f32).sin() * 0.06;
                let h = 1.0 + k(2) * 1.4;
                b.limb(at, at + v(a * 0.4, h * 0.6, 0.0), at + v(a * h, h + rnd(92, i * 4 + j) * 0.5, 0.0), 0.2, 0.15, s).melt(0.14);
            }
        });
    }
    for i in 0..5 {
        let k = |j: u32| rnd(95, i * 3 + j);
        let at = v(r.x((k(0) * 2.0 - 1.0) * 10.0), 0.0, -5.0 - k(1) * 2.0);
        b.body(|b| {
            let bend = (now * 0.8 + i as f32).sin() * 0.5;
            b.limb(at, at + v(bend * 0.4, 2.5, 0.0), at + v(bend, 4.5 + k(2) * 2.0, 0.0), 0.15, 0.07, plastic(0x4f8f4a));
        });
    }
    for i in 0..10 {
        let k = |j: u32| rnd(97, i * 4 + j);
        let y = (k(0) * 9.0 + now * (0.8 + k(1))) % r.pick(12.0, 8.5);
        b.body(|b| {
            b.ball(v(r.x((k(2) * 2.0 - 1.0) * 9.0) + (now * 2.0 + i as f32).sin() * 0.1, y, -3.0 + k(3) * 2.0), 0.08 + 0.1 * k(1), bead(0xcdf2f4));
        });
    }
}

/// Under the ground: a round vault of stone with a torch.
fn vault(b: &mut Build, r: &Room, bg: &str) {
    let (c, other, brick) = match bg {
        "cave" => (0x7a6a5c, 0x4a3f38, STONE),
        "sewer" => (0x6f7a5c, 0x434a38, BRICK),
        _ => (0x9a7a5a, 0x5f4632, BRICK),
    };
    let wall = paint(c).like(brick, other, if brick == STONE { 0.6 } else { 1.0 }, 0.9, 1.6).rough(0.85);
    floor(b, paint(deep(c, 0.12)).like(if bg == "cave" { STONE } else { TILES }, other, 0.7, 0.8, 1.4).rough(if bg == "sewer" { 0.2 } else { 0.55 }));
    let w = r.half - 0.6;
    let up = r.high - w * 0.62;
    b.body(|b| {
        b.block(v(0.0, r.high / 2.0, 0.0), v(r.half + 1.0, r.high / 2.0 + 1.0, 9.0), 0.0, wall);
        b.at(v(0.0, up, 0.0), turn(90.0, 0.0, 0.0), v(1.0, 1.0, 0.62), |b| {
            b.rod(v(0.0, 3.0, 0.0), w, w, 8.4, 0.0, wall).cut();
        });
        b.block(v(0.0, up / 2.0 - 0.5, 3.0), v(w, up / 2.0 + 0.5, 8.4), 0.0, wall).cut();
    });
    // arches carry the vault
    for z in [-3.4, 0.4] {
        b.body(|b| {
            b.at(v(0.0, up, z), NONE, v(1.0, 0.62, 1.0), |b| {
                b.ring(Vec3::ZERO, turn(0.0, 0.0, 180.0), w, 0.42, 90.0, paint(pale(c, 0.1)).like(STONE, other, 0.9, 0.7, 1.2).rough(0.8));
            });
            for m in [-1.0f32, 1.0] {
                b.block(v(m * w, up / 2.0, z), v(0.45, up / 2.0, 0.42), 0.06, paint(pale(c, 0.1)).like(STONE, other, 0.9, 0.7, 1.2).rough(0.8));
            }
        });
    }
    match bg {
        "cave" => {
            for i in 0..9 {
                let k = |j: u32| rnd(33, i * 4 + j);
                let x = r.x((k(0) * 2.0 - 1.0) * 9.0);
                let z = -4.6 + k(1) * 2.4;
                b.body(|b| {
                    b.drop(v(x, r.high * 0.98, z), v(x, r.high * 0.98 - 1.6 - k(2) * 2.4, z), 0.7, 0.06, wall);
                });
                if i < 5 {
                    b.body(|b| {
                        b.drop(v(x * 1.08, 0.0, z - 0.4), v(x * 1.08, 0.8 + k(3) * 1.2, z - 0.4), 0.55, 0.08, wall);
                    });
                }
            }
        }
        "sewer" => b.body(|b| {
            b.block(v(0.0, 0.06, -3.4), v(r.half, 0.06, 1.5), 0.0, bead(0x6f8f3c).rough(0.08));
            b.rod_turned(v(r.pick(2.6, 5.0), 2.6, r.back + 0.3), turn(90.0, 0.0, 0.0), 1.2, 1.2, 0.5, 0.1, metal(0x5a5f58).rough(0.5));
            b.rod_turned(v(r.pick(2.6, 5.0), 2.6, r.back + 0.6), turn(90.0, 0.0, 0.0), 0.92, 0.92, 0.6, 0.0, paint(0x1a1c18)).cut();
        }),
        _ => {
            for (i, x) in [-8.4, -5.6, 6.4, 9.0].into_iter().enumerate() {
                barrel(b, v(r.x(x), 0.0, -4.0 - (i % 2) as f32 * 0.7), 1.0);
            }
        }
    }
    for m in [-1.0f32, 1.0] {
        torch(b, v(m * (w - 0.8), r.pick(5.4, 4.6), -2.8));
    }
    key(b, r, 0xffe0b8, 520.0);
    indoors(b, r, 0x5a6478, 0.2, 1.0);
}
pub fn barrel(b: &mut Build, at: Vec3, s: f32) {
    b.at(at, NONE, Vec3::splat(s), |b| {
        b.body(|b| {
            let w = wood(0x9a6236, 0x5a3418).like(PLANKS, 0x5a3418, 3.0, 0.7, 0.8);
            b.rod(v(0.0, 0.62, 0.0), 0.78, 0.98, 0.64, 0.05, w);
            b.rod(v(0.0, 1.88, 0.0), 0.98, 0.78, 0.64, 0.05, w).melt(0.1);
            for (y, r) in [(0.35, 0.87), (2.15, 0.87), (0.95, 0.96), (1.55, 0.96)] {
                b.rod(v(0.0, y, 0.0), r + 0.02, r + 0.02, 0.07, 0.03, metal(0x55585e).rough(0.5));
            }
        });
    });
}
fn torch(b: &mut Build, at: Vec3) {
    b.moved(at, |b| {
        b.body(|b| {
            b.drop(v(0.0, -0.8, 0.0), v(0.0, 0.0, 0.2), 0.1, 0.16, wood(0x6a4326, 0x3a2010));
        });
        b.body(|b| {
            b.drop(v(0.0, 0.2, 0.2), v(0.0, 0.85, 0.2), 0.24, 0.04, glow(0xff9a3c, 9.0));
        });
        b.lamp(v(0.0, 0.5, 0.4), 0.5, glowing(0xff9440, 60.0), 0.4);
    });
}

/// A dark theatre: boards, a red curtain and one cone of light.
fn stage(b: &mut Build, r: &Room, args: &Args) {
    let c = color(args, "c", 0x9a2430);
    floor(b, wood(0x7a4a2a, 0x35190c).like(PLANKS, 0x35190c, 1.0, 0.8, 0.6).rough(0.26).gloss(1.3));
    let red = cloth(c).like(WEAVE, deep(c, 0.4), 1.0, 0.5, 0.8).fuzzy(1.8);
    b.body(|b| {
        b.curtain(v(0.0, r.high / 2.0, r.back + 0.4), v(r.half + 1.5, r.high / 2.0 + 0.6, 0.15), 5.2, 0.3, red);
    });
    for m in [-1.0f32, 1.0] {
        b.body(|b| {
            b.curtain(v(m * (r.half - r.pick(0.5, 1.0)), r.high / 2.0, -1.6), v(r.pick(1.3, 2.2), r.high / 2.0 + 0.6, 0.16), 5.0, 0.32, red);
        });
        b.body(|b| {
            b.limb(v(m * (r.half - r.pick(1.6, 3.0)), 3.4, -1.1), v(m * (r.half - 0.6), 2.6, -0.8), v(m * (r.half + 0.6), 3.6, -1.1), 0.14, 0.14, metal(0xe0ab46));
        });
    }
    // the short curtain on top, with a golden fringe
    b.body(|b| {
        let y = r.high - 0.9;
        b.curtain(v(0.0, y, -0.9), v(r.half + 1.0, 1.1, 0.14), 6.4, 0.24, red);
        b.curtain(v(0.0, y - 1.12, -0.9), v(r.half + 1.0, 0.13, 0.16), 6.4, 0.24, metal(0xe0ab46));
    });
    b.spot(v(-2.2, r.pick(15.0, 13.0), 8.0), v(0.0, 1.4, 0.0), 0.7, 19.0, glowing(0xffe6c2, 900.0));
    b.spot(v(5.0, 9.0, r.pick(20.0, 11.0)), v(0.0, 2.0, 0.0), 1.6, 60.0, glowing(0xffc890, r.pick(420.0, 170.0)));
    b.lamp(v(0.0, 1.2, -3.6), 1.0, glowing(0xff9a50, 14.0), 0.0);
    indoors(b, r, 0x4a4468, 0.2, 1.0);
    b.scene.view.high[3] = 1.6;
}

/// A sheet of coloured paper that runs from the floor up the wall: for things that need no place.
fn paper(b: &mut Build, r: &Room, bg: &str, args: &Args) {
    let c = match bg {
        "rays" => 0xe9a94c,
        "blueprint" => 0x2f5f8f,
        "tech" => 0x1f5a50,
        "dots" => 0xe8a08c,
        "map" => 0x6fa3b0,
        "paper" => 0xe6cfa8,
        _ => 0x8fae9c,
    };
    let c = color(args, "c", c);
    let s = match bg {
        "dots" => cloth(c).like(SPOTS, pale(c, 0.35), 0.8, 0.8, 0.3),
        "blueprint" | "tech" => paint(c).like(TILES, pale(c, 0.3), 0.7, 0.5, 0.2).rough(0.7),
        _ => paint(c).like(PLASTER, mix(c, 0xffffff, 0.12), 0.7, 0.5, 0.3).rough(0.8),
    };
    // the bend between floor and wall is wide, so nobody sees where it is
    let (z, k) = (r.back - 0.4, 3.4);
    b.body(|b| {
        b.block(v(0.0, -1.0, 6.0), v(60.0, 1.0, 40.0), 0.0, s);
        b.block(v(0.0, 20.0, z - 1.0), v(60.0, 40.0, 1.0), 0.0, s).melt(k);
    });
    if bg == "rays" {
        for i in 0..9 {
            let a = (i as f32 - 4.0) * 21.0;
            b.body(|b| {
                b.turned(v(0.0, r.pick(4.0, 3.0), z + 0.1), turn(0.0, 0.0, a), |b| {
                    b.roof(v(0.0, 22.0, 0.0), turn(0.0, 0.0, 180.0), v(2.2, 20.0, 0.1), paint(pale(c, 0.3)));
                });
            });
        }
    }
    // some round toys at the side give the light something to do
    let set = [(-9.2, -3.4, 1.0), (9.4, -3.0, 0.9)];
    for (i, (x, zz, q)) in set.into_iter().enumerate() {
        let x = r.x(x);
        let c2 = [mix(c, 0xc8553d, 0.62), mix(c, 0x2f6d78, 0.62)][i];
        b.body(|b| {
            b.rod(v(x, 0.7 * q, zz), 1.1 * q, 1.1 * q, 0.7 * q, 0.1, plastic(c2));
        });
        b.body(|b| {
            if i == 0 { b.ball(v(x + 0.1, 2.1 * q, zz), 0.72 * q, plastic(mix(c, 0xe9c46a, 0.7))) } else { b.rod(v(x, 2.3 * q, zz), 0.72 * q, 0.06, 0.9 * q, 0.06, plastic(mix(c, 0xe9c46a, 0.7))) };
        });
    }
    key(b, r, 0xffe8cc, 900.0);
    b.lamp(v(r.pick(4.6, 8.6), r.pick(7.0, 6.0), 1.0), 1.2, glowing(0xffb878, 40.0), 0.0);
    indoors(b, r, mix(c, 0x9aa0b4, 0.5), 0.36, 1.0);
    // the sheet is larger than any picture of it
    let (half, high) = r.pick2((9.0, 18.5), (16.5, 14.0));
    let w = &mut b.scene.view;
    (w.low[0], w.high[0], w.high[1]) = (-half, half, high);
}

fn clouds(b: &mut Build, r: &Room, args: &Args) {
    let s = outdoors(b, r, args);
    b.scene.view.high[3] = 1.4;
    b.body(|b| {
        b.block(v(0.0, -1.02, 4.0), v(60.0, 1.0, 40.0), 0.0, cloth(0xf4efe8).rough(1.0).soft(1.0));
        for i in 0..11 {
            let k = |j: u32| rnd(55, i * 4 + j);
            b.egg(v(r.x((k(0) * 2.0 - 1.0) * 13.0), -0.75, -8.0 + k(1) * 9.0), v(1.6 + k(2) * 1.6, 0.8, 1.2 + k(3)), cloth(0xf8f4ee).rough(1.0).soft(1.0).fuzzy(1.4)).melt(0.6);
        }
    });
    for (i, (x, y, z, k)) in [(-8.6, 0.0, -6.4, 1.7), (8.2, 0.2, -7.4, 2.0), (-3.4, 6.6, -11.0, 1.0), (6.2, 8.0, -11.0, 1.2), (0.6, -0.2, -9.4, 1.5)].into_iter().enumerate() {
        cloud(b, v(r.x(x), y * r.pick(1.3, 1.0), z), k * r.pick(0.8, 1.0), 0xf8f3ec, 20 + i as u32);
    }
    evening_help(b, &s);
}

/// On the Moon, with the Earth in the sky.
fn space(b: &mut Build, r: &Room) {
    outdoors(b, r, &Args::from([("night".to_string(), "1".to_string())]));
    let w = &mut b.scene.view;
    w.sky_up = [0.0012, 0.0016, 0.005, 1.6];
    w.sky_low = [0.004, 0.005, 0.016, 0.0];
    w.fill = [0.022, 0.028, 0.05, 1.0];
    w.moon = [0.0; 4];
    w.high[3] = 0.15;
    b.scene.lights.clear();
    b.sun(v(-0.9, 0.6, 0.62), 0.02, glowing(0xfff0dc, 3.6));
    let grey = paint(0xa39c94).like(STONE, 0x6f6a68, 0.5, 0.7, 1.6).rough(0.95);
    b.body(|b| {
        b.block(v(0.0, -1.0, 6.0), v(80.0, 1.0, 60.0), 0.0, grey);
        for (x, z, s) in [(-7.4, -3.6, 1.6), (6.6, -5.0, 2.0), (3.0, 3.6, 1.1), (-3.0, 7.0, 1.4), (-1.0, -7.4, 1.5)] {
            // a crater: a ring that melts into the ground, and a hole
            b.at(v(r.x(x), 0.02, z), turn(90.0, 0.0, 0.0), Vec3::ONE, |b| {
                b.ring(Vec3::ZERO, NONE, s, 0.2, 0.0, grey).melt(0.5);
            });
            b.egg(v(r.x(x), 0.1, z), v(s * 0.92, 0.36, s * 0.92), grey).melt(0.2).cut();
        }
    });
    hills(b, -11.6, [0x8a8480, 0x6f6a6c, 0x5a565c], 1.2);
    // the Earth, half in the light
    b.body(|b| {
        b.ball(v(r.pick(2.6, 7.0), r.pick(11.4, 8.4), -12.0), r.pick(1.7, 1.9), plastic(0x2f6fae).like(MARBLE, 0xe8f0e8, 0.55, 1.0, 0.0).rough(0.4));
    });
    rock(b, v(r.pick(-4.6, -9.8), 0.0, -2.6), 0.8, 0x8f8882, 6);
    b.spot(v(6.0, 7.0, 11.0), v(0.0, 1.8, 0.0), 1.8, 34.0, glowing(0x9fb8ff, 80.0));
}

/// Two half rooms side by side, like a doll's house, with a wall between them.
fn split(b: &mut Build, r: &Room, args: &Args) {
    let mut walls = [0x3d8f88, 0xd98a4c];
    for (i, k) in ["left", "right"].into_iter().enumerate() {
        let (bg, own) = studio_domain::catalog::place(args.get(k).map(String::as_str).unwrap_or("paper"));
        walls[i] = match kind(&bg, &own) {
            Kind::Home => 0xc98a5a,
            Kind::Office => 0x4f6f68,
            Kind::Lab => 0xa9c4be,
            Kind::Palace => 0x9c2f3a,
            Kind::Street | Kind::Road => 0x7a6a8a,
            Kind::Country => 0xd08a4a,
            Kind::Park | Kind::Stadium => 0x7a9a58,
            Kind::Sea | Kind::Reef | Kind::Clouds => 0x5f9ab0,
            Kind::Vault => 0x7a6a5c,
            Kind::Stage | Kind::Space => 0x3a3a5a,
            _ => walls[i],
        };
    }
    if let (Some(a), Some(c)) = (args.get("ca").and_then(|c| hex(c)), args.get("cb").and_then(|c| hex(c))) {
        walls = [a, c];
    }
    for (i, m) in [-1.0f32, 1.0].into_iter().enumerate() {
        let c = walls[i];
        let wall = paint(c).like(PLASTER, deep(c, 0.2), 1.0, 0.5, 0.6).rough(0.8);
        b.body(|b| {
            b.block(v(m * 30.0, -1.0, 6.0), v(30.0, 1.0, 40.0), 0.0, wood(mix(c, 0x8a5a38, 0.7), mix(c, 0x3a1c0c, 0.8)).like(PLANKS, mix(c, 0x3a1c0c, 0.8), 1.0, 0.7, 0.6).rough(0.36));
        });
        b.body(|b| {
            b.block(v(m * 30.0, r.high / 2.0, r.back - 1.0), v(30.0, r.high, 1.0), 0.0, wall);
            b.block(v(m * (r.half + 0.5), r.high / 2.0, 0.0), v(0.5, r.high / 2.0 + 1.0, 9.0), 0.0, wall);
        });
        let (a, z) = if m < 0.0 { (-r.half, -0.3) } else { (0.3, r.half) };
        panels(b, a, z, 2.4, r.back + 0.1, wood(deep(c, 0.45), deep(c, 0.7)));
        let x = m * r.half * 0.5;
        hanging_lamp(b, v(x, r.pick(9.0, 7.0), -1.8), r.high, deep(walls[1 - i], 0.2), glowing(0xffc888, 40.0));
        rug(b, v(x, 0.0, 0.4), r.pick(2.2, 3.4), mix(c, 0xc8553d, 0.4), 0xe9cfa0);
        picture_frame(b, v(x + m * r.pick(0.9, 2.4), r.pick(5.6, 5.0), r.back + 0.08), 0.7, 0.9, metal(BRASS), paint(walls[1 - i]).like(MARBLE, 0xf0e0c0, 1.0, 0.9, 0.0));
    }
    // the wall between them ends in front of the people
    b.body(|b| {
        b.block(v(0.0, r.high / 2.0, -2.2), v(0.16, r.high / 2.0 + 1.0, 4.6), 0.03, paint(0xf0e4cb));
        b.block(v(0.0, r.high / 2.0, 2.4), v(0.22, r.high / 2.0 + 1.0, 0.1), 0.05, wood(0x7a4a2c, 0x3c2012));
    });
    b.body(|b| {
        b.block(v(0.0, r.high + 0.5, -2.0), v(r.half + 1.0, 0.5, 7.0), 0.0, paint(0xf0e4cb));
    });
    b.spot(v(0.0, 9.0, 13.0), v(0.0, 1.8, 0.0), 2.2, 44.0, glowing(0xffe8cf, 760.0));
    indoors(b, r, 0x8a8a9c, 0.24, 1.0);
}

/// An evening at home: shelves in a lit niche, a window, a lamp, a plaid chair in front.
fn living(b: &mut Build, r: &Room, args: &Args) {
    let c = color(args, "wall", 0xdcc09a);
    let wall = paint(c).like(PLASTER, deep(c, 0.22), 1.0, 0.5, 0.7).rough(0.8);
    let panel = wood(0x24443e, 0x16302c).rough(0.42);
    shell(b, r, wood(0x9a5f34, 0x4a2814).like(PARQUET, 0x4a2814, 1.35, 0.8, 0.6).rough(0.34).gloss(1.0), wall, paint(0xe8d6b4));
    let z = r.back;
    let nx = r.x(3.9);
    let (nw, nh) = if r.tall { (1.75, 6.6) } else { (2.3, 5.4) };
    let (wx, wy, ww, wh) = if r.tall { (-3.2, 7.4, 1.45, 2.2) } else { (-6.2, 5.1, 1.7, 1.7) };
    b.body(|b| {
        b.block(v(0.0, r.high / 2.0, z - 1.0), v(r.half + 1.0, r.high / 2.0 + 1.0, 1.0), 0.0, wall);
        // the niche ends in a round arch
        let deep_ = wood(0x8a5c3c, 0x5a3420);
        b.block(v(nx, nh / 2.0 - 0.5, z), v(nw, nh / 2.0 + 0.5, 1.4), 0.0, deep_).cut();
        b.rod_turned(v(nx, nh, z), turn(90.0, 0.0, 0.0), nw, nw, 1.4, 0.0, deep_).cut();
        b.block(v(wx, wy, z), v(ww, wh, 0.62), 0.0, paint(0x24443e)).cut();
    });
    // around the niche a frame of dark wood
    b.body(|b| {
        b.ring(v(nx, nh, z + 0.06), turn(0.0, 0.0, 180.0), nw + 0.12, 0.2, 90.0, panel);
        for m in [-1.0f32, 1.0] {
            b.block(v(nx + m * (nw + 0.12), nh / 2.0, z + 0.08), v(0.2, nh / 2.0, 0.22), 0.06, panel);
        }
    });
    let shelf = wood(0x8a4f2a, 0x55290f);
    for (i, y) in [1.5, 3.05, 4.6].into_iter().enumerate() {
        b.body(|b| {
            b.block(v(nx, y, z - 0.75), v(nw, 0.07, 0.6), 0.03, shelf);
        });
        if i < 2 || r.tall {
            books(b, v(nx - nw + 0.12, y + 0.07, z - 0.85), if i == 1 { nw * 1.05 } else { nw * 1.9 }, 1.2, 40 + i as u32);
        }
    }
    table_lamp(b, v(nx + nw * 0.5, 3.12, z - 0.72), 0xc8553d, 0xffc472, glowing(0xffa850, 16.0));
    b.lamp(v(nx, nh + 0.7, z - 0.3), 0.4, glowing(0xffb060, 10.0), 0.0);
    panels(b, -r.half, nx - nw - 0.3, 3.0, z + 0.1, panel);
    if nx + nw + 0.8 < r.half {
        panels(b, nx + nw + 0.3, r.half, 3.0, z + 0.1, panel);
    }
    let night = glow(0x2c4a86, 0.75).like(PLASTER, 0x6f8fd0, 0.5, 0.7, 0.0);
    window(b, v(wx, wy, z - 0.1), ww, wh, paint(0xf0e2c6), night);
    curtains(b, v(wx, wy, z + 0.1), ww, wh, cloth(0xb8472f).like(WEAVE, 0x8a2f22, 1.0, 0.5, 0.8));
    // the night comes in a little
    b.lamp(v(wx, wy, z + 0.9), 1.3, glowing(0x6f9cff, 30.0), 0.0);
    radiator(b, v(wx, 0.0, z + 0.75), if r.tall { 8 } else { 10 }, 2.0, metal(0xc9b28a).rough(0.4));
    if !r.tall {
        picture_frame(b, v(-2.2, 5.4, z + 0.08), 0.75, 0.95, wood(0x3a2216, 0x1e100a), paint(0x4a7c94).like(MARBLE, 0xe9c46a, 1.2, 0.9, 0.0));
        picture_frame(b, v(-0.35, 5.0, z + 0.08), 0.6, 0.6, metal(BRASS), paint(0xc8553d).like(MARBLE, 0xf0e0c0, 1.0, 0.9, 0.0));
    } else {
        picture_frame(b, v(-0.3, 5.0, z + 0.08), 0.62, 0.8, wood(0x3a2216, 0x1e100a), paint(0x4a7c94).like(MARBLE, 0xe9c46a, 1.2, 0.9, 0.0));
        hanging_lamp(b, v(-0.4, 9.6, -1.5), r.high, 0x24443e, glowing(0xffc888, 26.0));
    }
    floor_lamp(b, v(r.x(8.4), 0.0, z + 2.6), 5.0, 0xffcf8a, glowing(0xffb068, 44.0));
    plant(b, v(r.x(-9.6), 0.0, z + 1.5), 1.25, 0xcf7a4a, 0x4f7a4a, 3);
    rug(b, v(0.0, 0.0, 0.6), if r.tall { 3.7 } else { 4.6 }, 0xb8472f, 0xe9cfa0);
    let plaid = cloth(0x7d4a2f).like(PLAID, 0xe3b878, 1.1, 0.9, 1.0);
    if r.tall {
        chair(b, v(r.near(-4.4), 0.0, 9.6), turn(0.0, 128.0, 0.0), plaid, wood(0x5a3018, 0x2a140a));
        table(b, v(r.near(3.6), 0.0, 7.4), 0.95, 1.9, wood(0x7a4524, 0x3a1c0c));
        cup(b, v(r.near(3.4), 1.92, 7.5), 0xe8d6b4);
    } else {
        chair(b, v(r.near(-6.6), 0.0, 7.2), turn(0.0, 128.0, 0.0), plaid, wood(0x5a3018, 0x2a140a));
        table(b, v(r.near(6.3), 0.0, 5.6), 1.0, 2.0, wood(0x7a4524, 0x3a1c0c));
        cup(b, v(r.near(6.1), 2.02, 5.7), 0xe8d6b4);
    }
    key(b, r, 0xffe8cf, 760.0);
    indoors(b, r, 0x8a84a0, 0.2, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_domain::catalog::PLACES;
    use studio_domain::sky;

    fn args(k: &str, v: &str) -> Args {
        Args::from([(k.to_string(), v.to_string())])
    }

    #[test]
    fn places_are_played_by_the_right_room() {
        assert_eq!(kind("room", &args("style", "office")), Kind::Office);
        assert_eq!(kind("room", &args("style", "bedroom")), Kind::Home);
        assert_eq!(kind("city", &args("era", "roman")), Kind::Street);
        assert_eq!(kind("sky", &Args::new()), Kind::Clouds);
        assert_eq!((kind("shore", &args("storm", "1")), kind("marsh", &Args::new())), (Kind::Shore, Kind::Marsh));
        // every place that the studio offers has a room, or is a drawing
        for (entry, _) in PLACES {
            let (bg, a) = studio_domain::catalog::place(entry);
            assert!(kind(&bg, &a) != Kind::Paper || ["paper", "dots", "rays", "desk", "map", "blueprint", "tech", "chat"].contains(&bg.as_str()) || studio_domain::sky::is_drawing(&bg), "{entry} is only paper");
        }
        assert_eq!(kind("something new", &Args::new()), Kind::Paper);
    }

    #[test]
    fn furniture_in_front_makes_place_for_people() {
        use crate::camera;
        use studio_domain::storyboard::Aspect;
        let mut bad = std::collections::BTreeSet::new();
        for (entry, _) in PLACES {
            let (bg, args) = studio_domain::catalog::place(entry);
            for (aspect, x) in [(Aspect::Tall, 2.9), (Aspect::Wide, 4.7)] {
                let mut b = Build::new();
                build(&mut b, &bg, &args, aspect == Aspect::Tall, 1.0, (x, x));
                camera::aim(&mut b.scene.view, aspect, &camera::home(aspect), 0.0);
                let at = |x: f32, y: f32, z: f32| camera::seen_at(&b.scene.view, aspect, v(x, y, z));
                // floors and walls are larger than that; feet of tables may stand near feet of people
                for s in b.scene.shapes.iter().filter(|s| s.s[3] < 3.0 && s.s[2] > 1.2 && s.s[1] > 0.5) {
                    let (m_, h) = crate::build::around(s);
                    let ([sx, sy, sz], [wide, high, _]) = (m_.to_array(), h.to_array());
                    let (left, right, top) = (at(sx - wide, sy, sz).0, at(sx + wide, sy, sz).0, at(sx, sy + high, sz).1);
                    for m in [-1.0, 1.0] {
                        let (a, z) = (at(m * x - 1.1, 0.0, 0.0).0, at(m * x + 1.1, 0.0, 0.0).0);
                        if !(right < a || left > z || top > at(0.0, 1.2, 0.0).1) {
                            bad.insert(format!("{entry} {aspect:?}: something at {sx:.1} {sy:.1} {sz:.1}, {wide:.1} x {high:.1}"));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "in front of a person: {bad:#?}");
    }

    #[test]
    fn every_place_can_be_built_and_stays_small() {
        for (entry, _) in PLACES {
            let (bg, args) = studio_domain::catalog::place(entry);
            if sky::is_drawing(&bg) {
                continue;
            }
            for tall in [true, false] {
                let mut b = Build::new();
                build(&mut b, &bg, &args, tall, 1.0, (0.0, 0.0));
                let s = &b.scene;
                assert!(s.shapes.len() > 3 && s.shapes.len() < 520, "{entry}: {} shapes", s.shapes.len());
                assert!(!s.lights.is_empty() && s.lights.len() <= 8, "{entry}: {} lights", s.lights.len());
                assert!(s.stuffs.len() < 200, "{entry}: {} stuffs", s.stuffs.len());
                assert!(s.shapes.iter().flat_map(|s| s.m.iter().flatten().chain(&s.a).chain(&s.s)).all(|v| v.is_finite()), "{entry}: a shape without a size");
            }
        }
    }
}
