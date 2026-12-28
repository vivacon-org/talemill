//! Life: where everybody is at one moment, how they come and go, who looks at whom, and the camera.
//! The rules are those of the flat engine (art/theatre.rs), so writing and effects drawn by it fit on top.
use crate::camera::{Shot, home, screen};
use std::f32::consts::PI;
use studio_art::gfx::*;
use studio_art::stage::{Stage, State};
use studio_art::{diagrams, widgets};
use studio_domain::catalog::ANIMALS;
use studio_domain::script::Args;
use studio_domain::storyboard::{ActorTrack, CameraKey, Scene};

/// One actor at one moment. Lengths are points of the stage, as in the script; y goes down.
pub struct Placed<'a> {
    pub track: &'a ActorTrack,
    pub state: State<'a>,
    pub x: f32,
    pub y: f32,
    /// Towards the camera, in lengths of the room.
    pub z: f32,
    /// To the side (less than 0: looks to the left) and up.
    pub scale: (f32, f32),
    pub turned: f32,
}

pub fn alive(kind: &str) -> bool {
    kind == "person" || animal(kind)
}
fn animal(kind: &str) -> bool {
    ANIMALS.iter().any(|a| a.0 == kind)
}
/// Writing, effects and diagrams are drawn by the flat engine.
pub fn flat(kind: &str) -> bool {
    widgets::TEXTY.contains(&kind) || widgets::EFFECTS.contains(&kind) || diagrams::NAMES.contains(&kind)
}

fn num(m: &Args, k: &str) -> Option<f32> {
    m.get(k).and_then(|v| v.parse().ok())
}

pub fn exit_time(a: &ActorTrack) -> f32 {
    let has = |k: &str| a.exit_args.contains_key(k);
    if has("cut") {
        0.0
    } else if has("walk") {
        1.3
    } else if ["run", "left", "right", "fly", "drop"].into_iter().any(has) {
        0.55
    } else {
        0.2
    }
}

/// Position and speed to the side.
pub fn place(st: &Stage, a: &ActorTrack, t: f32) -> (f32, f32, f32) {
    let alive = alive(&a.kind) || a.kind == "crowd";
    let own = st.slot(a.args.get("at").map_or("c", String::as_str));
    let edge = st.w / 2.0 + 260.0;
    let (mut p, mut speed) = (own, 0.0);
    if let Some(m @ ("walk" | "run")) = a.args.get("in").map(String::as_str).filter(|_| !a.preset) {
        let from = if a.args.contains_key("fromr") || own.0 > 0.0 && !a.args.contains_key("froml") { edge } else { -edge };
        let d = num(&a.args, "dur").unwrap_or(if m == "run" { 0.65 } else { 1.2 });
        let k = clamp01((t - a.enter) / d);
        p.0 = lerp(from, own.0, k);
        speed = if k < 1.0 { (own.0 - from) / d } else { 0.0 };
    }
    let mut cur = own;
    for c in a.changes.iter().filter(|c| c.at <= t) {
        let Some(to) = c.args.get("to") else { continue };
        let to = match to.as_str() {
            "offl" => (-edge, cur.1),
            "offr" => (edge, cur.1),
            s => st.slot(s),
        };
        let far = (to.0 - cur.0).hypot(to.1 - cur.1);
        let d = num(&c.args, "dur").unwrap_or(if alive { (far / 620.0).clamp(0.3, 1.6) } else { 0.45 });
        let raw = clamp01((t - c.at) / d);
        let k = if alive { raw } else { out_back(raw) };
        p = (lerp(cur.0, to.0, k), lerp(cur.1, to.1, k));
        if c.args.contains_key("arc") {
            p.1 -= (raw * PI).sin() * 320.0;
        }
        speed = if raw < 1.0 { (to.0 - cur.0) / d } else { 0.0 };
        cur = to;
    }
    (p.0 + num(&a.args, "dx").unwrap_or(0.0), p.1 + num(&a.args, "dy").unwrap_or(0.0), speed)
}

/// On a phone people should fill the picture. So much larger can they be here without leaving it,
/// running into each other or covering what hangs above them; the same during the whole scene.
/// (half, high) = from the middle to the hand, and from the floor to the hair, at the normal size.
fn room_to_grow(st: &Stage, sc: &Scene, (half, high): (f32, f32), most: f32) -> f32 {
    let own = |a: &ActorTrack| num(&a.args, "s").unwrap_or(1.0).max(0.1);
    let here = |a: &&ActorTrack| a.args.get("only").is_none_or(|o| o == "tall");
    let slot = |a: &ActorTrack| st.slot(a.args.get("at").map_or("c", String::as_str));
    if !st.tall() || sc.actors.iter().any(|a| matches!(a.kind.as_str(), "quiz" | "crowd")) {
        return 1.0;
    }
    let people: Vec<&ActorTrack> = sc.actors.iter().filter(here).filter(|a| alive(&a.kind)).collect();
    let mut k: f32 = most;
    for (i, a) in people.iter().enumerate() {
        let (x, y) = slot(a);
        let later = a.changes.iter().filter_map(|c| c.args.get("to")).filter(|s| !matches!(s.as_str(), "offl" | "offr")).map(|s| st.slot(s).0);
        for x in later.chain([x]) {
            k = k.min((st.w / 2.0 - 14.0 - x.abs()) / (half * own(a)));
        }
        if y < 0.0 {
            return 1.0;
        }
        for o in &people[..i] {
            k = k.min((slot(o).0 - x).abs() / (half * 0.92 * (own(a) + own(o))));
        }
        let hat = if a.args.get("hat").is_some_and(|h| h != "none") { 1.13 } else { 1.0 };
        for o in sc.actors.iter().filter(here).filter(|o| !alive(&o.kind) && !o.args.contains_key("on")) {
            let (ox, oy) = slot(o);
            if oy < -600.0 && (ox - x).abs() < 330.0 {
                k = k.min((-oy - 20.0) / (high * hat * own(a)));
            }
        }
    }
    k.max(1.0)
}
/// The scene with its people as large as they can be.
pub fn nearer(st: &Stage, sc: &Scene) -> Scene {
    grown(sc, room_to_grow(st, sc, (194.0, 580.0), 1.22))
}
/// The same for the slim people of the drawn look, and the camera comes as near as everything on stage
/// allows: a phone should show faces, not floor. Moves of the script begin from there.
/// `close` (0..1) is how much of that way the style wants.
pub fn framed(st: &Stage, sc: &Scene, size_of: Measure, close: f32) -> Scene {
    let (half, high) = (148.0, 575.0);
    // signs hang free over the hair
    let mut sc = grown(sc, room_to_grow(st, sc, (half, high * 1.2), 1.42));
    let free = room_to_come(st, &sc, (half, high), size_of);
    let near = lerp(1.0, free.min(if st.tall() { 1.42 } else { 1.28 }), clamp01(close));
    // marks and bubbles know the lower heads of the other styles
    let heads: Vec<(String, f32)> = sc.actors.iter().filter(|a| a.kind == "person").map(|a| (a.id.clone(), num(&a.args, "s").unwrap_or(1.0) * large(st, "person"))).collect();
    for a in &mut sc.actors {
        let Some((_, k)) = a.args.get("on").and_then(|on| heads.iter().find(|h| h.0 == *on)) else { continue };
        let up = match a.kind.as_str() {
            "ring" | "cross" | "point" | "dim" => continue,
            "bubble" => 40.0,
            "bang" => 120.0,
            _ => 70.0,
        } * k;
        a.args.insert("dy".into(), format!("{:.1}", num(&a.args, "dy").unwrap_or(0.0) - up));
    }
    // a close-up of somebody keeps the marks over the head in the picture
    let (_, _, _, (_, cy)) = screen(st.aspect);
    let marked: Vec<(String, f32, f32, f32)> = sc.actors.iter().filter(|a| marks(a) || a.kind == "bubble").filter_map(|a| {
        let (id, k) = heads.iter().find(|h| a.args.get("on") == Some(&h.0))?;
        Some((id.clone(), ((cy - 12.0) / (MARK * k + 170.0 - 330.0 * k / large(st, "person"))).max(1.0), a.enter, a.exit.unwrap_or(sc.end)))
    }).collect();
    // how long the camera stays there
    let mut until = sc.end;
    let stays: Vec<f32> = sc.camera.iter().rev().map(|k| if k.args.contains_key("zoom") || k.args.contains_key("reset") { std::mem::replace(&mut until, k.at) } else { until }).collect();
    // when the script goes near to somebody who stands, the face fills the picture: (who, zoom, height of the middle)
    let faces: Vec<(String, f32, f32)> = sc.actors.iter().filter(|a| a.kind == "person" && a.args.get("wear").is_none_or(|w| w != "creature") && !a.args.contains_key("bust"))
        .filter(|a| {
            let lies = |x: &studio_domain::script::Args| x.get("pose").is_some_and(|p| matches!(p.as_str(), "sit" | "kneel" | "lie" | "bow" | "sneak" | "walk" | "run"));
            !lies(&a.args) && !a.changes.iter().any(|c| lies(&c.args) || c.args.contains_key("s"))
        })
        .map(|a| {
            let s = num(&a.args, "s").unwrap_or(1.0);
            let k = s * large(st, "person");
            let hair = if a.args.get("hat").is_some_and(|h| h != "none") { 660.0 } else { 605.0 };
            let (edge, fill) = if st.tall() { (120.0, 0.58) } else { (36.0, 0.8) };
            let zoom = (st.h * fill / ((hair - 290.0) * k)).min((st.w - 40.0) / (250.0 * k)).clamp(1.3, 2.6);
            (a.id.clone(), zoom, (hair * k - (cy - edge) / zoom) / s)
        }).collect();
    if near > 1.0 || !marked.is_empty() || !faces.is_empty() {
        for (k, until) in sc.camera.iter_mut().zip(stays.into_iter().rev()) {
            let most: f32 = if st.tall() { 1.95 } else { 1.8 };
            let most = marked.iter().filter(|m| k.args.get("on") == Some(&m.0) && m.2 < until && m.3 > k.at).fold(most, |z, m| z.min(m.1));
            let face = faces.iter().find(|f| k.args.get("on") == Some(&f.0) && most >= 1.8 && !k.args.contains_key("auto") && num(&k.args, "zoom").is_some_and(|z| z >= 1.3));
            if let Some((_, zoom, up)) = face {
                let plain = (num(&k.args, "zoom").unwrap_or(1.0) * near).min(most);
                k.args.extend([("zoom", lerp(plain, *zoom, clamp01(close))), ("up", lerp(330.0, *up, clamp01(close)))].map(|(n, v)| (n.to_string(), format!("{v:.4}"))));
                continue;
            }
            if let Some(z) = num(&k.args, "zoom").filter(|_| most < 1.8) {
                k.args.insert("zoom".into(), format!("{:.4}", (z * near).min(most)));
            } else if let Some(z) = num(&k.args, "zoom") {
                // a move nobody asked for goes only as far as there is room
                let most = if k.args.contains_key("auto") { free.max(near * 1.02).min(most) } else { most };
                k.args.insert("zoom".into(), format!("{:.4}", (z * near).min(most.max(z))));
            } else if k.args.remove("reset").is_some() {
                k.args.extend([("zoom".to_string(), format!("{near:.4}")), ("dur".to_string(), "0.4".to_string())]);
            }
        }
        let args = [("zoom", format!("{near:.4}")), ("dur", "0.01".into())].map(|(k, v)| (k.to_string(), v)).into_iter().collect();
        sc.camera.insert(0, CameraKey { at: sc.start - 1.0, args });
    }
    sc
}
/// Where a mark over somebody's head begins, at the normal size.
const MARK: f32 = 550.0;
fn marks(a: &ActorTrack) -> bool {
    widgets::EFFECTS.contains(&a.kind.as_str()) && a.args.contains_key("on") && !matches!(a.kind.as_str(), "ring" | "cross" | "point" | "dim")
}
/// How near the camera can be without cutting anything off, its slow way forward included.
fn room_to_come(st: &Stage, sc: &Scene, (half, high): (f32, f32), size_of: Measure) -> f32 {
    let here = |a: &&ActorTrack| a.args.get("only").is_none_or(|o| (o == "tall") == st.tall());
    let slot = |a: &ActorTrack| st.slot(a.args.get("at").map_or("c", String::as_str));
    let size = |a: &ActorTrack| num(&a.args, "s").unwrap_or(1.0).max(0.1) * large(st, &a.kind);
    let all: Vec<&ActorTrack> = sc.actors.iter().filter(here).filter(|a| marks(a) || !widgets::EFFECTS.contains(&a.kind.as_str())).collect();
    let explains = |a: &&ActorTrack| a.kind == "quiz" || a.kind == "crowd" || diagrams::NAMES.contains(&a.kind.as_str());
    if !all.iter().any(|a| alive(&a.kind)) || all.iter().any(explains) {
        return 1.0;
    }
    let (_, _, ground, (_, cy)) = screen(st.aspect);
    let middle = cy - ground;
    let top = |a: &ActorTrack| -> (f32, f32) {
        let k = size(a);
        match a.kind.as_str() {
            // an elbow may leave the picture, a hat not
            "person" => {
                let hat = a.args.get("hat").is_some_and(|h| h != "none");
                (half * if hat { 0.86 } else { 0.76 } * k, high * k * if hat { 1.13 } else { 1.0 })
            }
            _ if marks(a) => (120.0, 170.0),
            t if flat(t) => (330.0, 120.0),
            t => size_of(t).map_or((150.0 * k, 300.0 * k), |s| (s.0 * k, s.1 * k)),
        }
    };
    let mut near: f32 = 2.0;
    for a in &all {
        let (wide, up) = top(a);
        // what belongs to somebody hangs over their head
        let host = a.args.get("on").and_then(|id| all.iter().find(|h| h.id == *id));
        let (x, y) = host.map_or(slot(a), |h| (slot(h).0, slot(h).1 - if marks(a) { MARK * size(h) } else { top(h).1 + 90.0 }));
        let later = a.changes.iter().filter_map(|c| c.args.get("to")).filter(|s| !matches!(s.as_str(), "offl" | "offr")).map(|s| st.slot(s));
        for (x, y) in later.chain([(x, y)]) {
            near = near.min((st.w / 2.0 - 12.0) / (x.abs() + if host.is_some() { 0.0 } else { wide }).max(1.0));
            near = near.min((cy - 40.0) / (middle - (y - up)).max(1.0));
        }
    }
    (near / 1.035).max(1.0)
}
fn grown(sc: &Scene, k: f32) -> Scene {
    let mut sc = sc.clone();
    if k > 1.0 {
        for a in sc.actors.iter_mut().filter(|a| alive(&a.kind)) {
            let s = num(&a.args, "s").unwrap_or(1.0);
            a.args.insert("s".into(), format!("{:.4}", s * k));
            for c in &mut a.changes {
                if let Some(s) = num(&c.args, "s") {
                    c.args.insert("s".into(), format!("{:.4}", s * k));
                }
            }
        }
    }
    sc
}

/// How far people stand to the left and to the right during the whole scene, in lengths of the room: furniture in front of them makes place, and does not move later. Nobody there: less than 0.
pub fn width(st: &Stage, sc: &Scene) -> (f32, f32) {
    let mut far = (-1.0f32, -1.0f32);
    for a in sc.actors.iter().filter(|a| (alive(&a.kind) || a.kind == "crowd") && a.args.get("only").is_none_or(|o| (o == "tall") == st.tall())) {
        let first = a.args.get("at").map_or("c", String::as_str);
        let later = a.changes.iter().filter_map(|c| c.args.get("to")).map(String::as_str).filter(|s| !matches!(*s, "offl" | "offr"));
        for s in std::iter::once(first).chain(later) {
            let x = (st.slot(s).0 + num(&a.args, "dx").unwrap_or(0.0)) / 100.0;
            far = (far.0.max(-x), far.1.max(x));
        }
    }
    far
}

pub fn camera(st: &Stage, sc: &Scene, t: f32) -> Shot {
    let h = home(st.aspect);
    let drift = 1.0 + 0.035 * clamp01((t - sc.start) / (sc.end - sc.start).max(1.0));
    let mut s = Shot { zoom: 1.0, ..h };
    let mut bump = 1.0;
    for k in sc.camera.iter().filter(|k| k.at <= t) {
        let e = t - k.at;
        let auto = k.args.contains_key("auto");
        if let Some(z) = num(&k.args, "zoom") {
            let d = num(&k.args, "dur").unwrap_or(if auto { 1.7 } else { 0.42 });
            let p = if auto { smooth(e / d) } else { out_cubic(e / d) };
            // an automatic move never undoes one the script asked for
            let moved = (s.x - h.x).abs() + (s.y - h.y).abs() > 1.0;
            s.zoom = lerp(s.zoom, if auto && moved { s.zoom * lerp(1.0, z, 0.4) } else { z }, p);
            if !auto {
                let on = k.args.get("on").and_then(|id| sc.actors.iter().rev().find(|a| &a.id == id && a.enter <= k.at + 0.05));
                let to = on.map_or((h.x, h.y), |a| {
                    let q = place(st, a, t);
                    let sunk = if a.args.contains_key("bust") { 105.0 } else { 0.0 };
                    (q.0, q.1 - if alive(&a.kind) { (num(&k.args, "up").unwrap_or(330.0) - sunk) * num(&a.args, "s").unwrap_or(1.0) } else if q.1 == 0.0 { 130.0 } else { 0.0 })
                });
                (s.x, s.y) = (lerp(s.x, to.0, p), lerp(s.y, to.1, p));
            }
        }
        if k.args.contains_key("reset") {
            let p = out_cubic(e / 0.4);
            (s.zoom, s.x, s.y) = (lerp(s.zoom, 1.0, p), lerp(s.x, h.x, p), lerp(s.y, h.y, p));
        }
        if k.args.contains_key("punch") && e < 0.35 {
            bump *= 1.0 + 0.09 * (1.0 - out_cubic(e / 0.35));
        }
        if k.args.contains_key("shake") {
            let p = (1.0 - e / (0.55 * num(&k.args, "shake").filter(|v| *v > 1.0).unwrap_or(1.0))).max(0.0);
            s.dx += (t * 83.0).sin() * 22.0 * p;
            s.dy += (t * 97.0).cos() * 18.0 * p;
            s.rot += (t * 71.0).sin() * 1.1 * p;
        }
    }
    s.zoom *= drift * bump;
    if st.tall() && sc.actors.iter().any(|a| a.kind == "quiz") {
        // the card needs its place, and people time to read it
        (s.x, s.y, s.zoom) = (h.x, h.y, s.zoom.min(1.02));
    }
    s
}

/// How wide (to each side) and how high something is, without its size on stage.
pub type Measure<'a> = &'a dyn Fn(&str) -> Option<(f32, f32)>;

/// Everybody and everything on stage, the writing left out.
pub fn on_stage<'a>(st: &Stage, sc: &'a Scene, t: f32, size_of: Measure) -> Vec<Placed<'a>> {
    let here = |a: &ActorTrack| t >= a.enter && a.exit.is_none_or(|e| t < e + exit_time(a)) && a.args.get("only").is_none_or(|o| (o == "tall") == st.tall());
    let depth = depths(st, sc, size_of);
    sc.actors.iter().enumerate().filter(|(_, a)| here(a) && !flat(&a.kind)).filter_map(|(i, a)| one(st, sc, a, t, depth[i], size_of)).collect()
}

/// Things that stand at the same place would run into each other, so they stand behind each other,
/// in the order of the script. It depends on where they begin: nobody jumps forward while walking.
fn depths(st: &Stage, sc: &Scene, size_of: Measure) -> Vec<f32> {
    let spot = |a: &ActorTrack| {
        let (x, y) = st.slot(a.args.get("at").map_or("c", String::as_str));
        let half = if alive(&a.kind) { 120.0 } else { size_of(&a.kind).map_or(120.0, |s| s.0 * num(&a.args, "s").unwrap_or(1.0)) };
        (x, y, half)
    };
    let mut all = vec![0.0f32; sc.actors.len()];
    let mut people = 0;
    for (i, a) in sc.actors.iter().enumerate().filter(|(_, a)| !flat(&a.kind)) {
        let order = num(&a.args, "z").unwrap_or(0.0);
        let (x, _, half) = spot(a);
        all[i] = if alive(&a.kind) {
            people += 1;
            // two people who pass each other
            order.signum() * order.abs().min(1.0) * 1.2 + (people - 1) as f32 % 3.0 * 0.25
        } else if a.kind == "crowd" {
            if order > 0.0 { 1.6 } else { -1.6 }
        } else {
            let near = sc.actors.iter().enumerate().find(|(_, o)| alive(&o.kind) && (spot(o).0 - x).abs() < half + 90.0);
            match near {
                _ if order != 0.0 => order.signum() * 1.5 + order * 0.1,
                Some((j, _)) => if j > i { -1.5 } else { 1.45 },
                None => i as f32 % 4.0 * 0.12 - 0.3,
            }
        };
    }
    all
}

fn one<'a>(st: &Stage, sc: &'a Scene, a: &'a ActorTrack, t: f32, z: f32, size_of: Measure) -> Option<Placed<'a>> {
    let mut s = State::new(a, t, st.tall());
    let kind = a.kind.as_str();
    let body = alive(kind) || kind == "crowd";
    let (mut x, mut y, speed) = place(st, a, t);
    s.speed = speed;
    let mut z = z;
    // the host stands under the card
    let near = if body && st.tall() && sc.actors.iter().any(|a| a.kind == "quiz") { 0.74 } else { 1.0 };
    let on = a.args.get("on");
    if let Some(host) = on.and_then(|id| sc.actors.iter().rev().find(|h| h.id == *id && h.enter <= t)) {
        if host.exit.is_some_and(|e| t > e + 0.1) {
            return None;
        }
        let hs = State::new(host, t, st.tall());
        let (hx, hy, _) = place(st, host, t);
        let up = if host.kind == "person" { if hs.has("hat") { 560.0 } else { 490.0 } } else { size_of(&host.kind).map_or(330.0, |s| s.1 + 20.0) };
        (x, y) = (hx + s.f("dx", 0.0), hy - up * hs.f("s", 1.0) * large(st, &host.kind) + s.f("dy", 0.0));
        z = 0.0;
    }
    let size = s.glide("s", 1.0, 0.45) * large(st, kind) * near;
    if !body && speed == 0.0 && on.is_none() && x.abs() < st.w * 0.45 {
        // things stay inside the picture
        if let Some((half, up)) = size_of(kind).map(|s| (s.0 * size, s.1 * size)) {
            let v = st.view();
            if half * 2.0 < v.width() - 24.0 {
                x = x.clamp((v.left + 12.0 + half).min(0.0), (v.right - 12.0 - half).max(0.0));
            }
            if y < -1.0 {
                y = y.max((v.top + 18.0 + up).min(0.0));
            }
        }
    }
    let (mut sx, mut sy, mut rot) = (size, size, s.glide("rot", 0.0, 0.3));
    come(a, &s, body, (&mut x, &mut y), (&mut sx, &mut sy));
    if let Some(from) = a.exit.filter(|e| t >= *e) {
        s.speed = go(st, a, clamp01((t - from) / exit_time(a).max(0.01)), body, (&mut x, &mut y), (&mut sx, &mut sy), &mut rot).unwrap_or(s.speed);
    }
    idle(&s, body, (&mut x, &mut y), (&mut sx, &mut sy), &mut rot);
    // the picture of an animal looks to the left, but its body in space is built looking to the right
    let built = !body && y > -60.0 && on.is_none() && crate::beasts::name(kind).is_some();
    let dir = if s.speed.abs() > 40.0 {
        s.speed.signum()
    } else if built {
        if s.has("flip") { 1.0 } else { -1.0 }
    } else if s.has("flip") || body && x > 90.0 && !s.has("noflip") {
        -1.0
    } else {
        1.0
    };
    if body || built || s.has("flip") {
        sx *= dir;
        if dir < 0.0 {
            s.args.insert("mirrored".into(), "1".into());
        }
    }
    if alive(kind) && !s.args.contains_key("look") {
        if let Some(l) = look(st, sc, a, x, t) {
            s.args.insert("look".into(), format!("{:.3}", l * dir));
        }
    }
    // too small to see
    (sx.abs() > 0.02 && sy > 0.02).then_some(Placed { track: a, state: s, x, y, z, scale: (sx, sy), turned: rot })
}

fn large(st: &Stage, kind: &str) -> f32 {
    if !alive(kind) { 1.0 } else if st.tall() { 1.16 } else { 1.12 }
}

type Two<'a> = (&'a mut f32, &'a mut f32);

/// The entrance.
fn come(a: &ActorTrack, s: &State, body: bool, (x, y): Two, (sx, sy): Two) {
    let e = s.t;
    let mut both = |k: f32| {
        *sx *= k;
        *sy *= k;
    };
    match if a.preset { "none" } else { a.args.get("in").map_or("pop", String::as_str) } {
        "none" | "walk" | "run" => {}
        "drop" => {
            *y -= (1.0 - out_bounce(e / 0.5)) * 900.0;
            // it gives way when it lands
            let k = (-(e - 0.18).max(0.0) * 9.0).exp() * ((e - 0.18).max(0.0) * 22.0).sin() * 0.2;
            *sy *= 1.0 - k;
            *sx *= 1.0 + k * 0.6;
        }
        // nothing here can be seen through: it grows instead
        "fade" => both(smooth(e / 0.4)),
        "up" => *y += (1.0 - out_back(e / 0.32)) * 700.0,
        "left" => *x -= (1.0 - out_cubic(e / 0.35)) * 1100.0,
        "right" => *x += (1.0 - out_cubic(e / 0.35)) * 1100.0,
        "zoom" => both(lerp(2.2, 1.0, out_cubic(e / 0.25)) * clamp01(e / 0.06)),
        _ if body || *y == 0.0 => {
            // soft and springy out of the ground
            let k = 1.0 - (-e * 7.5).exp() * (e * 15.0).cos();
            *sy *= k.max(0.02);
            *sx *= 1.0 + (1.0 - k) * 0.5;
        }
        _ => both(out_back(e / 0.3).max(0.02)),
    }
}

/// The exit; k = how far it is. Answers the speed of somebody who leaves on foot.
fn go(st: &Stage, a: &ActorTrack, k: f32, body: bool, (x, y): Two, (sx, sy): Two, rot: &mut f32) -> Option<f32> {
    let how = a.exit_args.keys().map(String::as_str).find(|k| ["fade", "drop", "fly", "left", "right", "run", "walk", "spin"].contains(k));
    match how {
        Some("fade") => {
            *sx *= 1.0 - smooth(k);
            *sy *= 1.0 - smooth(k);
        }
        Some("drop") => *y += in_cubic(k) * 1500.0,
        Some("fly") => {
            *y -= in_cubic(k) * 1600.0;
            *rot += k * 200.0;
        }
        Some("spin") => {
            *rot += k * 540.0;
            *sx *= 1.0 - k;
            *sy *= 1.0 - k;
        }
        Some(d @ ("left" | "right" | "run" | "walk")) => {
            let dir = if d == "left" || d != "right" && *x < 0.0 { -1.0 } else { 1.0 };
            *x += dir * k * (st.w / 2.0 + 350.0 + x.abs());
            return Some(dir * if d == "walk" { 300.0 } else { 900.0 });
        }
        _ => {
            let q = (1.0 - in_cubic(k)).max(0.01);
            *sy *= q;
            if !(body || *y == 0.0) {
                *sx *= q;
            }
        }
    }
    None
}

/// What never stops: breathing, and the little moves a script can ask for.
fn idle(s: &State, body: bool, (x, y): Two, (sx, sy): Two, rot: &mut f32) {
    let t = s.now;
    if body {
        let talk = s.has("talk");
        let q = (t * if talk { 13.0 } else { 3.4 } + s.seed as f32 % 7.0).sin() * if talk { 0.018 } else { 0.01 };
        *sy *= 1.0 + q;
        *sx *= 1.0 - q;
    }
    if s.has("shake") {
        *x += (t * 71.0).sin() * 7.0;
        *rot += (t * 63.0).sin() * 1.6;
    }
    if s.has("spin") {
        *rot += t * s.f("spin", 1.0).max(1.0) * 90.0;
    }
    if s.has("float") {
        *y += (t * 2.1 + s.seed as f32).sin() * 16.0;
        *rot += (t * 1.4).sin() * 2.5;
    }
    if s.has("bob") {
        let lean = (t * 1.5).sin() * 2.2;
        *y += (t * 1.1).sin() * 12.0 + *x * lean.to_radians().sin();
        *rot += lean;
    }
    if s.has("pulse") {
        let k = 1.0 + (t * 6.0).sin() * 0.05;
        *sx *= k;
        *sy *= k;
    }
    if s.has("hop") {
        // flat when it lands, long on the way up
        let up = (t * 7.5 + s.seed as f32).sin().abs();
        *y -= up * 60.0;
        *sy *= 0.93 + 0.1 * up;
        *sx *= 1.05 - 0.07 * up;
    }
    if s.has("wob") {
        *rot += (t * 4.0).sin() * 7.0;
    }
}

/// Everybody looks at the one who speaks, a moment after it began. -1 is far to the left, 1 to the right.
fn look(st: &Stage, sc: &Scene, a: &ActorTrack, x: f32, t: f32) -> Option<f32> {
    let towards = |who: &str| {
        let other = sc.actors.iter().rev().find(|o| o.id == who && o.enter <= t).filter(|o| o.id != a.id && alive(&o.kind))?;
        let d = place(st, other, t).0 - x;
        (d.abs() > 60.0).then(|| d.signum() * (0.45 + d.abs() / 1400.0).min(0.95))
    };
    let mut said = sc.said.iter().rev().filter(|s| !s.who.is_empty() && s.start + 0.12 <= t);
    let now = said.next()?;
    // the way they look without a reason, in the direction of the room
    let rest = if x > 90.0 { -0.3 } else { 0.3 };
    let new = if t > now.end + 1.2 { None } else { towards(&now.who) };
    let old = said.next().and_then(|s| towards(&s.who)).unwrap_or(rest);
    let k = smooth((t - now.start - 0.12) / 0.3);
    let back = smooth((t - now.end - 0.9) / 0.3);
    let at = lerp(old, towards(&now.who).unwrap_or(rest), k);
    Some(if new.is_none() { rest } else { lerp(at, rest, back) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_domain::storyboard::{Aspect, CameraKey, Change, Said};

    fn args(s: &str) -> Args {
        s.split_whitespace().map(|p| p.split_once('=').unwrap_or((p, "1"))).map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }
    fn actor(id: &str, kind: &str, a: &str) -> ActorTrack {
        ActorTrack { id: id.into(), kind: kind.into(), args: args(a), ..Default::default() }
    }
    fn at<'a>(all: &'a [Placed], id: &str) -> &'a Placed<'a> {
        all.iter().find(|p| p.track.id == id).expect("on stage")
    }
    const NO_SIZE: Measure = &|_| Some((100.0, 200.0));

    #[test]
    fn who_walks_in_moves_and_then_stands() {
        let st = Stage::new(Aspect::Wide);
        let sc = Scene { end: 9.0, actors: vec![actor("a", "person", "at=l in=walk")], ..Default::default() };
        let (early, late) = (on_stage(&st, &sc, 0.4, NO_SIZE), on_stage(&st, &sc, 3.0, NO_SIZE));
        assert!(at(&early, "a").x < at(&late, "a").x && at(&early, "a").state.speed > 40.0);
        assert_eq!((at(&late, "a").x, at(&late, "a").state.speed), (-470.0, 0.0));
    }

    #[test]
    fn who_leaves_is_gone() {
        let st = Stage::new(Aspect::Tall);
        for how in ["", "fade", "run", "walk", "drop", "fly", "spin", "left", "right"] {
            let mut a = actor("a", "person", "");
            (a.preset, a.exit, a.exit_args) = (true, Some(2.0), args(how));
            let sc = Scene { end: 9.0, actors: vec![a], ..Default::default() };
            assert_eq!(on_stage(&st, &sc, 1.9, NO_SIZE).len(), 1, "{how}");
            assert_eq!(on_stage(&st, &sc, 3.4, NO_SIZE).len(), 0, "{how}");
        }
    }

    #[test]
    fn they_look_at_the_one_who_speaks() {
        let st = Stage::new(Aspect::Wide);
        let mut sc = Scene { end: 9.0, actors: vec![actor("a", "person", "at=l"), actor("b", "person", "at=r"), actor("c", "cat", "at=c")], ..Default::default() };
        sc.actors.iter_mut().for_each(|a| a.preset = true);
        sc.said = vec![Said { who: "a".into(), text: "Hi".into(), start: 1.0, end: 3.0 }, Said { who: "b".into(), text: "Yes".into(), start: 3.0, end: 5.0 }];
        // the cat in the middle turns from the left to the right
        let look = |t: f32| at(&on_stage(&st, &sc, t, NO_SIZE), "c").state.f("look", 0.0);
        assert!(look(2.0) < -0.3 && look(4.5) > 0.3, "{} {}", look(2.0), look(4.5));
        // without a jump
        for i in 0..200 {
            let t = 0.5 + i as f32 * 0.03;
            assert!((look(t) - look(t + 0.03)).abs() < 0.4, "at {t}");
        }
    }

    #[test]
    fn on_a_phone_people_are_as_large_as_they_can_be() {
        let grow = |aspect, all: &[&str]| room_to_grow(&Stage::new(aspect), &Scene { actors: all.iter().enumerate().map(|(i, a)| actor(&i.to_string(), if a.contains("text") { "label" } else { "person" }, a)).collect(), ..Default::default() }, (194.0, 580.0), 1.22);
        assert_eq!(grow(Aspect::Wide, &["at=c"]), 1.0);
        assert_eq!(grow(Aspect::Tall, &["at=c"]), 1.22);
        assert!(grow(Aspect::Tall, &["at=l", "at=r"]) > 1.15);
        // no place at the edge, or between them
        assert_eq!(grow(Aspect::Tall, &["at=ll"]), 1.0);
        assert_eq!(grow(Aspect::Tall, &["at=l", "at=c", "at=r"]), 1.0);
        // a sign over a high hat
        let (bare, hat) = (grow(Aspect::Tall, &["at=c", "at=c.air text=Hi"]), grow(Aspect::Tall, &["at=c hat=tophat", "at=c.air text=Hi"]));
        assert!(hat < bare && bare < 1.22, "{hat} {bare}");
    }

    #[test]
    fn the_drawn_look_comes_near_and_cuts_nobody_off() {
        let key = |at: f32, a: &str| CameraKey { at, args: args(a) };
        for aspect in [Aspect::Tall, Aspect::Wide] {
            let st = Stage::new(aspect);
            let (_, _, ground, (_, cy)) = screen(aspect);
            for who in [vec!["at=c"], vec!["at=l", "at=r"], vec!["at=l", "at=c", "at=r"], vec!["at=ll", "at=rr hat=tophat"]] {
                let actors = who.iter().enumerate().map(|(i, a)| ActorTrack { preset: true, ..actor(&i.to_string(), "person", a) }).collect();
                let sc = framed(&st, &Scene { end: 9.0, actors, camera: vec![key(3.0, "zoom=1.3"), key(6.0, "reset")], ..Default::default() }, NO_SIZE, 1.0);
                // without the slow way every camera goes
                let shot = |t: f32| Shot { zoom: camera(&st, &sc, t).zoom / (1.0 + 0.035 * t / 9.0), ..camera(&st, &sc, t) };
                let (still, close, after) = (shot(1.0), shot(5.0), shot(8.5));
                assert!(still.zoom >= 1.0 && close.zoom >= still.zoom * 1.05 && close.zoom < 2.7, "{who:?}: {} {}", still.zoom, close.zoom);
                assert!((after.zoom - still.zoom).abs() < 0.002, "{who:?}: {} is not {}", after.zoom, still.zoom);
                for p in on_stage(&st, &sc, 1.0, NO_SIZE) {
                    let size = p.scale.1.abs();
                    let top = cy - (cy - ground + 575.0 * size) * still.zoom;
                    assert!(top > 0.0 && (p.x.abs() + 100.0 * size) * still.zoom < st.w / 2.0 + 20.0, "{who:?} {aspect:?}: {top} {}", p.x);
                }
            }
        }
        // a phone shows one person as large as it can
        let one = framed(&Stage::new(Aspect::Tall), &Scene { end: 9.0, actors: vec![actor("a", "person", "at=c")], ..Default::default() }, NO_SIZE, 1.0);
        assert!(camera(&Stage::new(Aspect::Tall), &one, 1.0).zoom > 1.15);
    }

    #[test]
    fn a_thing_before_a_person_stands_behind() {
        let st = Stage::new(Aspect::Wide);
        let sc = Scene { end: 9.0, actors: vec![actor("back", "desk", "at=c"), actor("a", "person", "at=c"), actor("front", "loaf", "at=c")], ..Default::default() };
        let all = on_stage(&st, &sc, 2.0, NO_SIZE);
        assert!(at(&all, "back").z < at(&all, "a").z && at(&all, "a").z < at(&all, "front").z);
    }

    #[test]
    fn a_zoom_goes_to_the_face_and_back() {
        let st = Stage::new(Aspect::Tall);
        let mut a = actor("a", "person", "at=l");
        a.preset = true;
        a.changes = vec![Change { at: 8.0, args: args("to=r") }];
        let key = |at: f32, a: &str| CameraKey { at, args: args(a) };
        let sc = Scene { end: 9.0, actors: vec![a], camera: vec![key(1.0, "zoom=1.4 on=a"), key(4.0, "reset")], ..Default::default() };
        let c = camera(&st, &sc, 3.0);
        assert!(c.zoom > 1.39 && (c.x + 290.0).abs() < 1.0 && (c.y + 330.0).abs() < 1.0);
        assert!((camera(&st, &sc, 6.0).x).abs() < 1.0);
    }
}
