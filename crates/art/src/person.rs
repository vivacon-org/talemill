//! The people of the paper theatre: one rig, many costumes.
use crate::gfx::*;
use crate::stage::State;

type P = (f32, f32);

#[derive(Clone, Copy)]
pub(crate) struct Pose {
    pub hl: P,
    pub hr: P,
    pub fl: P,
    pub fr: P,
    /// Elbows: 1 = out/down, -1 = the other way.
    pub el: f32,
    pub er: f32,
    pub lean: f32,
    pub tilt: f32,
    pub dy: f32,
    pub rot: f32,
}

const REST: Pose = Pose { hl: (-88.0, -138.0), hr: (88.0, -138.0), fl: (-34.0, 0.0), fr: (34.0, 0.0), el: 1.0, er: -1.0, lean: 0.0, tilt: 0.0, dy: 0.0, rot: 0.0 };

pub(crate) fn pose(name: &str, t: f32, seed: u32) -> Pose {
    let s = |f: f32| (t * f * std::f32::consts::TAU).sin();
    let r = REST;
    let breathe = s(0.45) * 2.5;
    let mut p = match name {
        "hips" => Pose { hl: (-64.0, -162.0), hr: (64.0, -162.0), ..r },
        "point" => Pose { hr: (188.0, -285.0 + s(0.9) * 5.0), tilt: 3.0, ..r },
        "pointup" => Pose { hr: (112.0, -396.0 + s(1.2) * 6.0), ..r },
        "up" | "cheer" => Pose { hl: (-112.0, -392.0 + s(2.2) * 10.0), hr: (112.0, -392.0 - s(2.2) * 10.0), dy: -s(2.2).abs() * 26.0, el: -1.0, er: 1.0, ..r },
        "panic" => Pose { hl: (-104.0 + s(5.0) * 14.0, -396.0), hr: (104.0 + s(5.3) * 14.0, -396.0), el: -1.0, er: 1.0, tilt: s(4.0) * 5.0, ..r },
        "shrug" => Pose { hl: (-142.0, -236.0), hr: (142.0, -236.0), tilt: 7.0, dy: 0.0, ..r },
        "salute" => Pose { hr: (80.0, -398.0), er: 1.0, ..r },
        "think" => Pose { hr: (36.0, -318.0), hl: (38.0, -205.0), tilt: -6.0, er: -1.0, ..r },
        "facepalm" => Pose { hr: (16.0, -384.0), tilt: 9.0, er: -1.0, lean: 4.0, ..r },
        "cross" => Pose { hl: (42.0, -212.0), hr: (-42.0, -200.0), ..r },
        "hold" => Pose { hr: (112.0, -218.0 + s(0.6) * 3.0), hl: (-84.0, -140.0), ..r },
        "carry" => Pose { hr: (74.0, -198.0), hl: (-22.0, -190.0), ..r },
        "present" => Pose { hr: (176.0, -322.0), hl: (-176.0, -322.0), ..r },
        "give" => Pose { hr: (158.0, -232.0), lean: 5.0, ..r },
        "drink" => Pose { hr: (52.0, -344.0), tilt: -14.0, ..r },
        "reach" => Pose { hr: (178.0, -300.0), hl: (128.0, -270.0), lean: 10.0, fr: (58.0, 0.0), ..r },
        "tap" => Pose { hr: (128.0, -352.0 + s(2.4).max(-0.2) * 14.0), ..r },
        "wave" => Pose { hr: (112.0 + s(2.0) * 18.0, -392.0), ..r },
        "write" => Pose { hr: (74.0 + s(3.0) * 9.0, -188.0), hl: (-10.0, -180.0), tilt: 7.0, lean: 4.0, ..r },
        "bow" => Pose { lean: 38.0, tilt: 10.0, hl: (-30.0, -190.0), hr: (60.0, -170.0), ..r },
        "sneak" => Pose { lean: 14.0, hl: (30.0, -262.0), hr: (86.0, -272.0), fl: (-52.0 + s(0.8) * 14.0, 0.0), fr: (48.0 - s(0.8) * 14.0, 0.0), dy: 14.0, ..r },
        "sit" => Pose { dy: 62.0, fl: (-58.0, 0.0), fr: (58.0, 0.0), hl: (-60.0, -150.0), hr: (60.0, -150.0), ..r },
        "kneel" => Pose { dy: 58.0, fl: (-70.0, 0.0), fr: (30.0, 0.0), hl: (-40.0, -90.0), hr: (74.0, -96.0), lean: 12.0, ..r },
        "lie" => Pose { rot: -88.0, dy: -64.0, hl: (-96.0, -150.0), hr: (96.0, -150.0), ..r },
        "slump" => Pose { lean: 16.0, tilt: 16.0, dy: 18.0, hl: (-60.0, -116.0), hr: (92.0, -110.0), ..r },
        "strut" => Pose { hl: (-64.0, -162.0), hr: (64.0, -162.0), dy: -s(1.0).abs() * 8.0, tilt: s(1.0) * 5.0, ..r },
        "walk" | "run" | "limp" => {
            let run = name == "run";
            let f = if run { 2.3 } else if name == "limp" { 1.0 } else { 1.35 };
            let a = t * f * std::f32::consts::TAU + (seed % 7) as f32;
            let st = if run { 78.0 } else { 46.0 };
            let lift = if run { 46.0 } else { 20.0 };
            Pose {
                fl: (a.sin() * st, -(a.cos().max(0.0)) * lift),
                fr: (-a.sin() * st, -((-a.cos()).max(0.0)) * lift),
                hl: if run { (-46.0 - a.sin() * 62.0, -205.0 - a.sin() * 28.0) } else { (-78.0 - a.sin() * 30.0, -142.0) },
                hr: if run { (46.0 + a.sin() * 62.0, -205.0 + a.sin() * 28.0) } else { (78.0 + a.sin() * 30.0, -142.0) },
                lean: if run { 11.0 } else if name == "limp" { 14.0 + a.sin() * 6.0 } else { 3.0 },
                tilt: if name == "limp" { a.sin() * 12.0 } else { 0.0 },
                dy: -(a.cos().abs()) * if run { 16.0 } else { 7.0 },
                ..r
            }
        }
        _ => r,
    };
    if !matches!(name, "walk" | "run" | "lie") {
        p.hl.1 += breathe;
        p.hr.1 += breathe;
        p.tilt += wander(seed, t * 0.5) * 2.0;
    }
    p
}

pub(crate) fn blend(a: Pose, b: Pose, k: f32) -> Pose {
    let l = |x: P, y: P| (lerp(x.0, y.0, k), lerp(x.1, y.1, k));
    Pose {
        hl: l(a.hl, b.hl),
        hr: l(a.hr, b.hr),
        fl: l(a.fl, b.fl),
        fr: l(a.fr, b.fr),
        el: if k < 0.5 { a.el } else { b.el },
        er: if k < 0.5 { a.er } else { b.er },
        lean: lerp(a.lean, b.lean, k),
        tilt: lerp(a.tilt, b.tilt, k),
        dy: lerp(a.dy, b.dy, k),
        rot: lerp(a.rot, b.rot, k),
    }
}

/// Two-bone reach: where the elbow (or knee) goes.
pub(crate) fn joint(a: P, b: P, l1: f32, l2: f32, side: f32) -> (P, P) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = (dx * dx + dy * dy).sqrt().max(1.0);
    let r = d.min(l1 + l2 - 1.0);
    let end = (a.0 + dx / d * r, a.1 + dy / d * r);
    let m = (l1 * l1 - l2 * l2 + r * r) / (2.0 * r);
    let h = (l1 * l1 - m * m).max(0.0).sqrt() * side;
    ((a.0 + dx / d * m - dy / d * h, a.1 + dy / d * m + dx / d * h), end)
}

struct Look {
    open: f32,
    pupil: f32,
    brow: f32,
    ang: f32,
    mouth: &'static str,
}

fn look(name: &str) -> Look {
    let l = |open, pupil, brow, ang, mouth| Look { open, pupil, brow, ang, mouth };
    match name {
        "happy" => l(1.0, 1.0, -5.0, -4.0, "smile"),
        "grin" => l(0.8, 1.0, -7.0, 2.0, "teeth"),
        "smug" => l(0.52, 1.0, -3.0, 6.0, "smirk"),
        "angry" => l(0.72, 0.8, 9.0, 20.0, "frown"),
        "yell" => l(0.95, 0.7, 7.0, 20.0, "open"),
        "shock" => l(1.35, 0.5, -20.0, -6.0, "o"),
        "sad" => l(0.8, 1.05, -4.0, -20.0, "frown"),
        "worried" => l(1.1, 0.8, -9.0, -18.0, "wavy"),
        "sick" => l(0.5, 0.8, -2.0, -16.0, "wavy"),
        "tired" => l(0.34, 0.9, 3.0, -7.0, "flat"),
        "sus" => l(0.42, 1.0, 5.0, 8.0, "flat"),
        "dead" => l(-1.0, 0.0, -2.0, -8.0, "tongue"),
        "sleep" => l(0.0, 0.0, 0.0, -4.0, "tiny"),
        "crazy" => l(1.35, 0.42, -14.0, 14.0, "teeth"),
        "proud" => l(0.0, 0.0, -10.0, -6.0, "smile"),
        _ => l(0.95, 1.0, 0.0, 0.0, "line"),
    }
}

pub const SKINS: [u32; 6] = [0xf6cfa8, 0xe9b58a, 0xc98d62, 0x9a633f, 0x6f452c, 0xf3d9c0];

/// Draws a person with the feet at the origin, about 500 tall.
pub fn draw(g: &Pen, s: &State) {
    if s.s("wear", "") == "creature" {
        return crate::creature::draw(g, s);
    }
    if g.look.anime {
        return crate::anime::body::draw(g, s);
    }
    let moving = s.speed.abs() > 40.0;
    let cur = s.s("pose", if moving { if s.speed.abs() > 420.0 { "run" } else { "walk" } } else { "stand" }).to_string();
    let (prev, k) = s.step("pose", 0.26);
    let mut p = pose(&cur, s.t, s.seed);
    if k < 1.0 {
        p = blend(pose(prev.unwrap_or("stand"), s.t, s.seed), p, out_back(k));
    }
    let skin = match s.s("skin", "") {
        "" => SKINS[(s.seed % 2) as usize],
        n if n.len() == 1 => SKINS[n.parse::<usize>().unwrap_or(1).clamp(0, 5)],
        h => hex(h).unwrap_or(SKINS[0]),
    };
    let face = s.s("face", "neutral").to_string();
    let skin = if face == "sick" { mix(skin, 0x9cc46a, 0.55) } else { skin };
    let top = s.color("top", 0x4a7c94);
    let legs = s.color("legs", 0x4b4453);
    let outfit = s.s("wear", "plain").to_string();
    let fat = s.f("fat", 1.0);
    let sleeve = s.color("sleeve", if matches!(outfit.as_str(), "tank" | "toga" | "vest" | "apron" | "none") { if outfit == "apron" || outfit == "vest" { CREAM } else { skin } } else { top });
    let long_skirt = matches!(outfit.as_str(), "toga" | "dress" | "robe" | "gown" | "lab" | "tunic" | "monk");

    // lying down turns around the feet: keep the body over its place
    let (body, big) = if g.look.chibi { (0.80, 1.62) } else { (1.0, 1.0) };
    g.at(p.rot / -88.0 * 235.0, p.dy, p.rot, body, body, |g| {
        let hip = -122.0;
        // a cape hangs behind everything, the legs too
        if s.has("cape") {
            g.at(0.0, hip, p.lean, 1.0, 1.0, |g| {
                let w = (s.now * 2.0).sin() * 8.0;
                g.shape(&curve(&[(-46.0, -300.0 - hip), (46.0, -300.0 - hip), (96.0 + w, -40.0 - hip), (0.0, -28.0 - hip), (-96.0 + w, -40.0 - hip)], true), s.color("cape", RED));
            });
        }
        // ---- legs ----
        let foot_y = -p.dy;
        let bare = outfit == "toga" || outfit == "gown" || outfit == "tunic" || s.has("shorts");
        for (hx, f, side) in [(-26.0, p.fl, -1.0), (26.0, p.fr, -1.0)] {
            let foot = (f.0, f.1 + foot_y.max(if p.rot != 0.0 { 0.0 } else { foot_y }) - 12.0);
            let (kn, end) = joint((hx * fat, hip), foot, 62.0, 62.0, side * if hx < 0.0 { 1.0 } else { 1.0 });
            if g.look.stick {
                g.line(&curve(&[(hx * 0.35, hip), kn, end], false), INK, 9.5);
                g.line(&curve(&[(end.0 - 2.0, end.1 + 8.0), (end.0 + 24.0, end.1 + 9.0)], false), INK, 9.5);
                continue;
            }
            let path = curve(&[(hx * fat, hip), kn, end], false);
            g.limb(&path, if bare { skin } else { legs }, 30.0);
            if s.has("shorts") {
                g.limb(&curve(&[(hx * fat, hip), kn], false), legs, 36.0);
            }
            let shoe = s.color("shoes", if bare && outfit != "gown" { 0x8a5a3b } else { 0x35272c });
            if s.has("barefoot") {
                g.shape(&oval(end.0 + 9.0, end.1 + 4.0, 23.0, 12.0), skin);
            } else {
                g.shape(&svg_at("M-17 12 C-20 -10 6 -18 12 -4 C28 -4 34 4 33 12 Z", end), shoe);
            }
        }
        g.at(0.0, hip, p.lean, 1.0, 1.0, |g| {
            let y0 = -hip;
            let stick = g.look.stick;
            let sh = |x: f32| (if stick { x * 0.12 } else { x * (0.8 + 0.2 * fat) }, -268.0 + y0);
            let arm = |g: &Pen, shoulder: P, hand: P, side: f32, front: bool| {
                let h = (hand.0, hand.1 + y0);
                let (e, end) = joint(shoulder, h, 76.0, 74.0, side);
                let path = curve(&[shoulder, e, end], false);
                if stick {
                    g.line(&path, INK, 9.5);
                    return end;
                }
                g.limb(&path, sleeve, 27.0);
                if sleeve != skin && matches!(outfit.as_str(), "peasant" | "apron" | "vest" | "tunic") {
                    let m = ((e.0 + end.0) / 2.0, (e.1 + end.1) / 2.0);
                    g.limb(&curve(&[m, end], false), skin, 22.0);
                }
                let _ = front;
                end
            };
            let hand = if stick { 11.0 } else { 18.0 };
            let hold = s.s("hold", "").to_string();
            let item = |g: &Pen, at: P| {
                if hold.is_empty() || hold == "0" {
                    return;
                }
                let r = s.f("holdrot", 0.0);
                let k = s.f("holds", 0.5);
                g.at(at.0, at.1, r, k, k, |g| g.pack.held(g, &hold, s));
            };
            // the arm on the far side, behind the body
            let hl_front = matches!(cur.as_str(), "cross" | "carry" | "write" | "think" | "reach");
            let hr_front = true;
            if !hl_front {
                let e = arm(g, sh(-50.0), p.hl, p.el, false);
                g.shape(&oval(e.0, e.1, hand, hand), skin);
                if s.has("holdl") {
                    let hold2 = s.s("holdl", "").to_string();
                    g.at(e.0, e.1, 0.0, 0.5, 0.5, |g| g.pack.held(g, &hold2, s));
                }
            }
            if g.look.chibi { g.at(0.0, (-305.0 + y0) * (1.0 - big), 0.0, big, big, |g| hair_back(g, s, y0, p.tilt)) } else { hair_back(g, s, y0, p.tilt) }
            if stick { stick_body(g, s, &outfit, top, fat, y0, long_skirt) } else { torso(g, s, &outfit, top, skin, fat, y0, long_skirt) }
            if hold == "gun" || hr_front {
                let hands_in_front = arm(g, sh(50.0), p.hr, p.er, true);
                item(g, hands_in_front);
                g.shape(&oval(hands_in_front.0, hands_in_front.1, hand, hand), skin);
            }
            if hl_front {
                let e = arm(g, sh(-50.0), p.hl, p.el, true);
                g.shape(&oval(e.0, e.1, hand, hand), skin);
            }
            // ---- head ----
            g.at(0.0, -305.0 + y0, p.tilt, big, big, |g| head(g, s, &face, skin));
            // hands that must be over the face
            if matches!(cur.as_str(), "facepalm" | "drink" | "think" | "salute") {
                let e = arm(g, sh(50.0), p.hr, p.er, true);
                item(g, e);
                g.shape(&oval(e.0, e.1, hand, hand), skin);
            }
        });
    });
}

fn svg_at(d: &str, at: P) -> skia_safe::Path {
    svg(d).with_offset(at)
}

/// One line for a body, with a hint of the clothes so that people stay different.
fn stick_body(g: &Pen, s: &State, wear: &str, top: u32, fat: f32, y0: f32, skirt: bool) {
    let y = |v: f32| v + y0;
    if skirt {
        let hem = y(if matches!(wear, "lab" | "tunic") { -86.0 } else { -40.0 });
        let sway = (s.t * 3.0).sin() * 3.0;
        g.shape(&poly(&[(-10.0, y(-292.0)), (10.0, y(-292.0)), (54.0 * fat + sway, hem), (-54.0 * fat + sway, hem)]), top);
    } else if fat > 1.1 {
        g.shape(&oval(0.0, y(-190.0), 52.0 * fat, 76.0), top);
    } else {
        g.shape(&rrect(-21.0, y(-292.0), 42.0, 172.0, 18.0), top);
    }
    if matches!(wear, "suit" | "lab") {
        g.shape(&poly(&[(-7.0, y(-284.0)), (7.0, y(-284.0)), (10.0, y(-226.0)), (0.0, y(-210.0)), (-10.0, y(-226.0))]), s.color("tie", RED));
    }
    if s.has("medals") {
        g.shape(&oval(10.0, y(-236.0), 8.0, 8.0), 0xe9b44c);
    }
    if let Some(n) = s.args.get("num") {
        g.text(n, 0.0, y(-190.0), Face::Title, 30.0, INK, Align::Center);
    }
}

#[allow(clippy::too_many_arguments)]
fn torso(g: &Pen, s: &State, wear: &str, top: u32, skin: u32, fat: f32, y0: f32, skirt: bool) {
    let w = 1.0 * fat;
    let body = if skirt {
        let hem = if wear == "lab" || wear == "tunic" { -66.0 } else { -22.0 } + y0;
        let sway = (s.t * 3.0).sin() * 3.0;
        curve(&[(-44.0 * w, -302.0 + y0), (44.0 * w, -302.0 + y0), (66.0 * w, -210.0 + y0), (84.0 * w + sway, hem), (0.0, hem + 9.0), (-84.0 * w + sway, hem), (-66.0 * w, -210.0 + y0)], true)
    } else {
        curve(&[(-46.0 * w, -302.0 + y0), (46.0 * w, -302.0 + y0), (64.0 * w, -240.0 + y0), (70.0 * w, -160.0 + y0), (52.0 * w, -104.0 + y0), (-52.0 * w, -104.0 + y0), (-70.0 * w, -160.0 + y0), (-64.0 * w, -240.0 + y0)], true)
    };
    let shade = rect(18.0 * w, -320.0 + y0, 120.0, 340.0);
    g.shaded(&body, if wear == "none" { skin } else { top }, &shade);
    let c2 = s.color("trim", CREAM);
    let y = |v: f32| v + y0;
    g.inside(&body, |g| match wear {
        "suit" | "lab" => {
            g.fill(&poly(&[(-24.0, y(-310.0)), (24.0, y(-310.0)), (0.0, y(-205.0))]), CREAM);
            g.fill(&poly(&[(-7.0, y(-300.0)), (7.0, y(-300.0)), (10.0, y(-228.0)), (0.0, y(-212.0)), (-10.0, y(-228.0))]), s.color("tie", RED));
            for m in [-1.0, 1.0] {
                g.shape(&poly(&[(24.0 * m, y(-312.0)), (46.0 * m, y(-290.0)), (30.0 * m, y(-262.0)), (0.0, y(-200.0))]), dark(top, 0.18));
            }
            g.seg((0.0, y(-200.0)), (0.0, y(-60.0)), INK, 4.0);
            for i in 0..2 {
                g.fill(&oval(11.0, y(-180.0 + i as f32 * 32.0), 4.5, 4.5), INK);
            }
        }
        "military" => {
            g.seg((0.0, y(-300.0)), (0.0, y(-100.0)), INK, 3.5);
            for m in [-1.0, 1.0] {
                g.shape(&rrect(m * 34.0 - 17.0, y(-262.0), 34.0, 30.0, 5.0), dark(top, 0.10));
            }
            g.shape(&rect(-90.0 * w, y(-160.0), 180.0 * w, 22.0), 0x6b4a2f);
            g.shape(&rrect(-13.0, y(-164.0), 26.0, 30.0, 4.0), 0xe9b44c);
            if s.has("medals") {
                for i in 0..3 {
                    let x = 18.0 + i as f32 * 15.0;
                    g.fill(&rect(x, y(-292.0), 11.0, 14.0), [RED, BLUE, YELLOW][i]);
                    g.fill(&oval(x + 5.5, y(-274.0), 6.5, 6.5), 0xe9b44c);
                }
            }
        }
        "toga" => {
            let sash = curve(&[(-60.0, y(-300.0)), (-18.0, y(-312.0)), (60.0, y(-190.0)), (90.0, y(-60.0)), (52.0, y(-30.0)), (10.0, y(-170.0))], true);
            g.shape(&sash, s.color("trim", 0xa23b52));
            for i in 0..3 {
                g.line(&curve(&[(-40.0 + i as f32 * 22.0, y(-190.0)), (-46.0 + i as f32 * 24.0, y(-20.0))], false), dark(top, 0.2), 4.0);
            }
        }
        "robe" => {
            g.fill(&rect(-20.0, y(-310.0), 40.0, 320.0), c2);
            for i in 0..9 {
                g.fill(&oval(if i % 2 == 0 { -8.0 } else { 8.0 }, y(-280.0 + i as f32 * 30.0), 4.0, 7.0), INK);
            }
            g.line(&rect(-20.0, y(-320.0), 40.0, 330.0), INK, 4.0);
        }
        "tudor" => {
            for i in 0..4 {
                let x = -45.0 + i as f32 * 30.0;
                g.shape(&rrect(x - 7.0, y(-270.0), 14.0, 92.0, 7.0), s.color("trim", 0xe9b44c));
            }
            g.shape(&rect(-90.0 * w, y(-158.0), 180.0 * w, 16.0), 0x3a2a2e);
        }
        "tank" => {
            g.fill(&rect(-90.0, y(-320.0), 38.0, 70.0), skin);
            g.fill(&rect(52.0, y(-320.0), 38.0, 70.0), skin);
            g.shape(&rrect(-34.0, y(-252.0), 68.0, 58.0, 6.0), CREAM);
            g.text(s.s("num", "7"), 0.0, y(-207.0), Face::Title, 44.0, INK, Align::Center);
        }
        "stripes" => {
            for i in 0..8 {
                g.fill(&rect(-100.0, y(-292.0 + i as f32 * 28.0), 200.0, 13.0), c2);
            }
        }
        "apron" | "dress" => {
            g.shape(&curve(&[(-30.0, y(-262.0)), (30.0, y(-262.0)), (50.0, y(-150.0)), (54.0, y(-30.0)), (-54.0, y(-30.0)), (-50.0, y(-150.0))], true), c2);
            g.seg((-80.0, y(-176.0)), (80.0, y(-176.0)), INK, 5.0);
        }
        "peasant" | "tunic" | "monk" => {
            g.line(&curve(&[(-14.0, y(-306.0)), (0.0, y(-262.0)), (14.0, y(-306.0))], false), INK, 4.0);
            g.line(&curve(&[(-90.0, y(-166.0)), (0.0, y(-156.0)), (90.0, y(-166.0))], false), 0xc9a26b, 11.0);
            g.line(&curve(&[(16.0, y(-158.0)), (22.0, y(-118.0))], false), 0xc9a26b, 8.0);
        }
        "vest" => {
            g.fill(&poly(&[(-18.0, y(-310.0)), (18.0, y(-310.0)), (26.0, y(-100.0)), (-26.0, y(-100.0))]), CREAM);
            g.seg((-18.0, y(-310.0)), (-26.0, y(-100.0)), INK, 4.0);
            g.seg((18.0, y(-310.0)), (26.0, y(-100.0)), INK, 4.0);
        }
        "hoodie" => {
            g.line(&curve(&[(-30.0, y(-300.0)), (0.0, y(-268.0)), (30.0, y(-300.0))], false), dark(top, 0.3), 9.0);
            g.shape(&rrect(-40.0, y(-186.0), 80.0, 46.0, 14.0), dark(top, 0.12));
            g.seg((-10.0, y(-276.0)), (-12.0, y(-236.0)), CREAM, 4.0);
            g.seg((10.0, y(-276.0)), (12.0, y(-236.0)), CREAM, 4.0);
        }
        _ => {}
    });
    g.line(&body, INK, g.w);
}

fn hair_back(g: &Pen, s: &State, y0: f32, tilt: f32) {
    let c = s.color("hair", 0x5a3a28);
    if matches!(s.s("style", "short"), "long" | "wavy") {
        let sw = tilt * 0.8;
        g.shape(&curve(&[(-84.0, -420.0 + y0), (0.0, -478.0 + y0), (84.0, -420.0 + y0), (96.0 - sw, -290.0 + y0), (60.0 - sw, -232.0 + y0), (-60.0 - sw, -232.0 + y0), (-96.0 - sw, -290.0 + y0)], true), c);
    }
}

/// The head, with the neck joint at the origin.
pub(crate) fn head(g: &Pen, s: &State, face: &str, skin: u32) {
    let l = look(face);
    let mut hair = s.color("hair", 0x5a3a28);
    let neon = g.look.medium == crate::look::Medium::Neon;
    if neon && crate::look::lum(hair) < 0.2 {
        hair = 0x4a55c8; // black light does not shine
    }
    let cy = -84.0;
    // looking: -1 left .. 1 right (mirrored when flipped), plus small drift
    let lx = match s.s("look", "") {
        "l" => -1.0,
        "r" => 1.0,
        "c" => 0.0,
        v => v.parse().unwrap_or(0.35),
    } + wander(s.seed + 3, s.t * 0.7) * 0.15;
    let ly = s.f("looky", 0.0);
    let tx = lx * 13.0;
    let style = s.s("style", "short").to_string();
    g.shape(&oval(-86.0 + tx * 0.2, cy + 12.0, 15.0, 20.0), skin);
    g.shape(&oval(86.0 + tx * 0.2, cy + 12.0, 15.0, 20.0), skin);
    let skull = curve(&[(0.0, cy - 92.0), (66.0, cy - 66.0), (88.0, cy), (70.0, cy + 58.0), (0.0, cy + 84.0), (-70.0, cy + 58.0), (-88.0, cy), (-66.0, cy - 66.0)], true);
    g.shaded(&skull, skin, &oval(74.0, cy + 34.0, 52.0, 112.0));
    g.inside(&skull, |g| {
        if matches!(s.s("beard", ""), "stubble") && !neon {
            g.filla(&oval(tx, cy + 62.0, 74.0, 44.0), hair, 0.35);
        }
        if matches!(face, "happy" | "grin" | "proud" | "smug") || s.has("blush") {
            for m in [-1.0, 1.0] {
                g.filla(&oval(tx + m * 52.0, cy + 26.0, 15.0, 10.0), 0xe8604c, 0.35);
            }
        }
        // hair that sits on the skull
        let front = match style.as_str() {
            "short" => "M-110 -30 C-92 -58 -40 -52 -10 -66 C30 -50 74 -58 110 -28 L110 -140 L-110 -140 Z",
            "side" | "slick" => "M-110 -16 C-78 -34 -58 -62 -34 -70 C20 -48 70 -52 110 -20 L110 -140 L-110 -140 Z",
            "bowl" => "M-110 -14 C-60 -26 60 -26 110 -14 L110 -140 L-110 -140 Z",
            "bun" | "long" | "wavy" => "M-110 24 C-84 -14 -52 -44 -4 -72 C48 -44 84 -14 110 24 L110 -140 L-110 -140 Z",
            "thin" => "M-110 6 C-92 -10 -84 -30 -78 -46 L-120 -60 Z M110 6 C92 -10 84 -30 78 -46 L120 -60 Z",
            _ => "",
        };
        if !front.is_empty() {
            let f = svg_at(front, (0.0, cy + 10.0));
            g.fill(&f, hair);
            g.rim(&f, hair, g.w);
        }
    });
    g.rim(&skull, skin, g.w);
    if style == "bun" {
        g.shape(&oval(0.0, cy - 100.0, 34.0, 28.0), hair);
    }
    if style == "curly" || style == "wild" {
        let n = 9;
        for i in 0..n {
            let a = std::f32::consts::PI * (1.04 + 0.92 * i as f32 / (n - 1) as f32) + 0.03;
            let r = if style == "wild" { 104.0 + rnd(s.seed, i) * 26.0 } else { 88.0 };
            g.shape(&oval(a.cos() * r, cy + a.sin() * r * 0.96, 30.0, 28.0), hair);
        }
        g.inside(&skull, |g| g.fill(&svg_at("M-110 -26 C-60 -46 60 -46 110 -26 L110 -140 L-110 -140 Z", (0.0, cy + 6.0)), hair));
    }
    // ---- beard under the mouth ----
    let mouth_y = cy + 44.0;
    match s.s("beard", "") {
        "full" => {
            g.inside(&skull.with_offset((0.0, 0.0)), |g| {
                let b = svg_at("M-100 -6 C-70 10 -58 -4 -34 -8 C-10 -16 10 -16 34 -8 C58 -4 70 10 100 -6 L100 80 L-100 80 Z", (tx * 0.6, cy + 24.0));
                g.fill(&b, hair);
                g.rim(&b, hair, 4.0);
            });
            g.shape(&curve(&[(-64.0, cy + 58.0), (64.0, cy + 58.0), (44.0, cy + 100.0), (0.0, cy + 118.0), (-44.0, cy + 100.0)], true), hair);
            g.fill(&oval(0.0, cy + 58.0, 60.0, 18.0), hair);
        }
        "goatee" => g.shape(&curve(&[(tx - 20.0, cy + 66.0), (tx + 20.0, cy + 66.0), (tx, cy + 106.0)], true), hair),
        _ => {}
    }
    // ---- eyes ----
    let blink = {
        let c = (s.now + rnd(s.seed, 1) * 3.0) % 3.4;
        if c < 0.13 { 0.08 } else { 1.0 }
    };
    let (_, fk) = s.step("face", 0.14);
    let pop = if fk < 1.0 { 1.0 + 0.18 * (fk * std::f32::consts::PI).sin() } else { 1.0 };
    for m in [-1.0f32, 1.0] {
        let (ex, ey) = (tx + m * 33.0, cy - 2.0 + ly * 3.0);
        if l.open < 0.0 {
            for q in [-1.0, 1.0] {
                g.seg((ex - 13.0, ey - 13.0 * q), (ex + 13.0, ey + 13.0 * q), INK, 7.0);
            }
            continue;
        }
        let o = l.open * blink * pop;
        if g.look.shadow() {
            // a shadow has no face: two small holes that let the light through
            if o >= 0.15 {
                g.fill(&oval(ex + lx * 6.0, ey, 5.5, 5.5 * o.clamp(0.5, 1.3)), 0xffffff);
            }
            continue;
        }
        if o < 0.15 {
            let up = if face == "proud" { 9.0 } else { -7.0 };
            g.line(&curve(&[(ex - 18.0, ey + up * 0.4), (ex, ey - up), (ex + 18.0, ey + up * 0.4)], false), INK, 6.0);
        } else {
            let (rx, ry) = (24.0 * pop, 29.0 * o.min(1.4).max(0.3));
            let eye = oval(ex, ey, rx, ry.max(8.0));
            g.fill(&eye, 0xffffff);
            g.inside(&eye, |g| {
                let pr = 11.0 * l.pupil * if face == "crazy" && m > 0.0 { 1.9 } else { 1.0 };
                let (px, py) = (ex + lx * 9.0, ey + ly * 11.0 + if o < 0.6 { 2.0 } else { 0.0 });
                g.fill(&oval(px, py, pr, pr * 1.12), INK);
                g.fill(&oval(px + pr * 0.35, py - pr * 0.4, pr * 0.32, pr * 0.32), 0xffffff);
                if o < 0.7 {
                    // heavy lid
                    g.fill(&rect(ex - 40.0, ey - 60.0, 80.0, 60.0 - ry * 0.45), dark(skin, 0.10));
                    g.seg((ex - 30.0, ey - ry * 0.45), (ex + 30.0, ey - ry * 0.45), INK, 5.0);
                }
            });
            g.rim(&eye, skin, 4.5);
        }
        // brows
        let by = ey - 42.0 + l.brow - (l.open - 1.0).max(0.0) * 20.0 - if face == "smug" && m > 0.0 { 9.0 } else { 0.0 };
        g.at(ex, by, l.ang * m, 1.0, 1.0, |g| {
            g.line(&curve(&[(-19.0, 2.0), (0.0, -4.0), (19.0, 2.0)], false), dark(hair, 0.35), 9.0);
        });
    }
    if s.has("glasses") {
        for m in [-1.0, 1.0] {
            g.line(&oval(tx + m * 33.0, cy - 2.0, 31.0, 31.0), INK, 6.0);
        }
        g.seg((tx - 4.0, cy - 4.0), (tx + 4.0, cy - 4.0), INK, 6.0);
    }
    if s.has("patch") {
        g.fill(&oval(tx + 33.0, cy - 2.0, 30.0, 30.0), INK);
        g.seg((-84.0, cy - 40.0), (tx + 33.0, cy - 10.0), INK, 7.0);
        g.seg((tx + 33.0, cy - 10.0), (86.0, cy - 16.0), INK, 7.0);
    }
    if g.look.shadow() {
        if s.s("hat", "") != "" && s.s("hat", "") != "0" {
            g.at(tx * 0.25, cy - 58.0, 0.0, 1.0, 1.0, |g| hat(g, s.s("hat", ""), s.color("hatc", 0), s.now));
        }
        if s.s("beard", "") != "" {
            g.fill(&curve(&[(-60.0, cy + 40.0), (60.0, cy + 40.0), (30.0, cy + 112.0), (-30.0, cy + 112.0)], true), hair);
        }
        return;
    }
    // ---- nose ----
    let nx = tx * 1.7;
    let nose = curve(&[(nx - 11.0, cy + 18.0), (nx + 2.0, cy + 5.0), (nx + 14.0, cy + 20.0), (nx + 2.0, cy + 28.0)], true);
    g.fill(&nose, mix(skin, 0xd9604a, 0.28));
    g.line(&curve(&[(nx + 6.0, cy + 7.0), (nx + 15.0, cy + 20.0), (nx + 2.0, cy + 28.0), (nx - 9.0, cy + 24.0)], false), INK, 4.0);
    // ---- mouth ----
    let mx = tx * 1.3;
    let talk = s.has("talk");
    let kind = if talk && (s.now * 9.0).sin() > -0.1 { "open" } else { l.mouth };
    g.at(mx, mouth_y, 0.0, 1.0, 1.0, |g| match kind {
        "smile" => g.line(&svg("M-26 0 C-16 20 16 20 26 0"), INK, 6.0),
        "smirk" => g.line(&svg("M-20 8 C-4 14 14 8 26 -6"), INK, 6.0),
        "frown" => g.line(&svg("M-24 14 C-14 -2 14 -2 24 14"), INK, 6.0),
        "flat" => g.line(&svg("M-20 8 L20 6"), INK, 6.0),
        "wavy" => g.line(&svg("M-26 8 C-18 -4 -12 16 -4 6 C4 -4 10 16 26 4"), INK, 6.0),
        "tiny" => g.shape(&oval(0.0, 8.0, 7.0, 8.0 + (s.now * 2.4).sin() * 2.0), 0x7c2d35),
        "o" => g.shape(&oval(0.0, 12.0, 15.0, 20.0), 0x7c2d35),
        "open" => {
            let m = svg("M-26 -2 C-10 4 10 4 26 -2 C26 32 -26 32 -26 -2 Z");
            g.fill(&m, 0x7c2d35);
            g.inside(&m, |g| {
                g.fill(&rect(-30.0, -6.0, 60.0, 13.0), 0xffffff);
                g.fill(&oval(0.0, 28.0, 16.0, 11.0), 0xe8705f);
            });
            g.line(&m, INK, 5.0);
        }
        "teeth" => {
            let m = svg("M-30 -4 C-10 4 10 4 30 -4 C28 24 -28 24 -30 -4 Z");
            g.fill(&m, 0xffffff);
            g.inside(&m, |g| {
                for i in -2..=2 {
                    g.seg((i as f32 * 12.0, -6.0), (i as f32 * 12.0, 24.0), INK, 2.5);
                }
                g.seg((-30.0, 8.0), (30.0, 8.0), INK, 2.5);
            });
            g.line(&m, INK, 5.0);
        }
        "tongue" => {
            g.shape(&svg("M4 6 C4 34 28 34 26 5 Z"), 0xe8705f);
            g.line(&svg("M-24 8 L26 5"), INK, 6.0);
        }
        _ => g.line(&svg("M-17 6 C-6 11 6 11 17 5"), INK, 6.0),
    });
    match s.s("beard", "") {
        "mustache" => g.shape(&svg_at("M0 0 C10 -14 42 -10 50 10 C32 6 14 16 0 8 C-14 16 -32 6 -50 10 C-42 -10 -10 -14 0 0 Z", (tx * 1.4, cy + 33.0)), hair),
        "handlebar" => g.shape(&svg_at("M0 0 C14 -12 40 2 58 -16 C60 14 22 18 0 8 C-22 18 -60 14 -58 -16 C-40 2 -14 -12 0 0 Z", (tx * 1.4, cy + 33.0)), hair),
        "full" => g.shape(&svg_at("M0 -2 C10 -14 40 -8 48 8 C30 8 14 12 0 8 C-14 12 -30 8 -48 8 C-40 -8 -10 -14 0 -2 Z", (tx * 1.4, cy + 33.0)), hair),
        _ => {}
    }
    // ---- extras ----
    if matches!(face, "worried" | "shock" | "sick") || s.has("sweat") {
        for i in 0..2 {
            let k = (s.now * 0.9 + i as f32 * 0.5) % 1.0;
            let x = if i == 0 { -72.0 } else { 78.0 };
            g.with_alpha(1.0 - k, |g| g.shape(&svg_at("M0 -14 C10 0 9 12 0 12 C-9 12 -10 0 0 -14 Z", (x, cy - 34.0 + k * 52.0)), 0x8fd3ea));
        }
    }
    if s.has("mask") {
        g.shape(&curve(&[(tx - 62.0, cy + 18.0), (tx, cy + 6.0), (tx + 62.0, cy + 18.0), (tx + 48.0, cy + 66.0), (tx, cy + 78.0), (tx - 48.0, cy + 66.0)], true), 0xdfeef0);
    }
    let h = s.s("hat", "").to_string();
    if !h.is_empty() && h != "0" {
        // hats land when they are put on mid-scene
        let (_, k) = s.step("hat", 0.35);
        let drop = (1.0 - out_bounce(k)) * -160.0;
        g.at(tx * 0.25, cy - 58.0 + drop, 0.0, 1.0, 1.0, |g| hat(g, &h, s.color("hatc", 0), s.now));
    }
    if face == "sleep" {
        for i in 0..3 {
            let k = (s.now * 0.45 + i as f32 / 3.0) % 1.0;
            g.with_alpha((1.0 - k) * (k * 6.0).min(1.0), |g| g.outlined("Z", 92.0 + k * 60.0, cy - 60.0 - k * 120.0, Face::Title, 34.0 + k * 34.0, CREAM, INK, 9.0));
        }
    }
}

/// A hat with the brow line at the origin, for a head about 176 wide.
pub fn hat(g: &Pen, name: &str, c: u32, now: f32) {
    let or = |d: u32| if c == 0 { d } else { c };
    match name {
        "slouch" => {
            let c = or(0xa88f5c);
            g.shape(&svg("M-120 4 C-60 -14 60 -14 118 8 C130 14 124 26 104 22 C40 12 -40 12 -104 20 C-126 22 -132 8 -120 4 Z"), c);
            g.shape(&svg("M-66 2 C-70 -76 -30 -86 0 -74 C30 -86 70 -76 66 2 C30 -8 -30 -8 -66 2 Z"), c);
            g.shape(&svg("M-67 -2 C-30 -12 30 -12 67 -2 L66 -20 C30 -30 -30 -30 -67 -20 Z"), 0x5b4630);
            g.shape(&svg("M-120 4 C-118 -40 -88 -44 -66 -22 L-66 2 Z"), dark(c, 0.12));
        }
        "bowler" => {
            let c = or(0x3a3038);
            g.shape(&svg("M-74 4 C-78 -88 78 -88 74 4 Z"), c);
            g.fill(&rect(-73.0, -18.0, 146.0, 20.0), 0x6d5a5f);
            g.shape(&svg("M-112 0 C-70 22 70 22 112 0 C120 -12 104 -10 92 -4 C40 10 -40 10 -92 -4 C-104 -10 -120 -12 -112 0 Z"), c);
        }
        "tophat" => {
            let c = or(0x34303c);
            g.shape(&svg("M-62 2 L-70 -132 C-30 -146 30 -146 70 -132 L62 2 Z"), c);
            g.shape(&svg("M-63 -4 L-65 -34 C-30 -28 30 -28 65 -34 L63 -4 C30 4 -30 4 -63 -4 Z"), 0xa23b52);
            g.shape(&svg("M-112 2 C-60 20 60 20 112 2 C118 -10 104 -10 92 -4 C40 8 -40 8 -92 -4 C-104 -10 -118 -10 -112 2 Z"), c);
        }
        "crown" => {
            let c = or(0xf0bd42);
            g.shape(&svg("M-74 8 L-84 -66 L-42 -30 L0 -84 L42 -30 L84 -66 L74 8 C30 18 -30 18 -74 8 Z"), c);
            for (x, y, c) in [(-84.0, -68.0, RED), (0.0, -86.0, TEAL), (84.0, -68.0, RED)] {
                g.shape(&oval(x, y, 11.0, 11.0), c);
            }
            g.shape(&oval(0.0, -10.0, 13.0, 13.0), RED);
        }
        "laurel" => {
            for m in [-1.0f32, 1.0] {
                for i in 0..6 {
                    let a = i as f32 / 5.0;
                    g.at(m * (90.0 - a * 74.0), 14.0 - a * 34.0, m * (-62.0 + a * 52.0), 1.0, 1.0, |g| g.shape(&oval(0.0, 0.0, 11.0, 22.0), or(0x6da34d)));
                }
            }
        }
        "roman" => {
            g.shape(&curve(&[(-90.0, 20.0), (-88.0, -36.0), (0.0, -84.0), (88.0, -36.0), (90.0, 20.0), (60.0, -4.0), (-60.0, -4.0)], true), or(0xc9ccd4));
            g.shape(&svg("M-70 -60 C-60 -140 70 -140 84 -40 C60 -84 10 -96 -30 -72 Z"), RED);
        }
        "pirate" => {
            let c = or(0x2f2a36);
            g.shape(&svg("M-122 6 C-110 -40 -60 -96 0 -100 C60 -96 110 -40 122 6 C70 -14 40 -4 0 -2 C-40 -4 -70 -14 -122 6 Z"), c);
            g.line(&svg("M-116 0 C-104 -40 -58 -88 0 -92 C58 -88 104 -40 116 0"), 0xe9b44c, 5.0);
            g.fill(&oval(0.0, -48.0, 17.0, 16.0), CREAM);
            g.fill(&rect(-9.0, -38.0, 18.0, 14.0), CREAM);
            g.fill(&oval(-6.5, -48.0, 4.5, 5.0), c);
            g.fill(&oval(6.5, -48.0, 4.5, 5.0), c);
        }
        "bandana" => {
            let c = or(RED);
            g.shape(&svg("M-90 14 C-88 -60 88 -60 90 14 C40 -8 -40 -8 -90 14 Z"), c);
            g.shape(&svg("M82 4 C108 -8 120 10 112 26 C100 18 92 18 84 14 Z"), c);
            for (x, y) in [(-46.0, -12.0), (-12.0, -28.0), (24.0, -20.0), (56.0, -8.0)] {
                g.fill(&oval(x, y, 6.0, 6.0), CREAM);
            }
        }
        "cap" => {
            let c = or(0x6c5a4a);
            g.shape(&svg("M-88 8 C-96 -58 60 -84 92 4 Z"), c);
            g.shape(&svg("M20 4 C60 -6 110 -4 126 16 C100 22 50 20 20 14 Z"), dark(c, 0.2));
        }
        "nightcap" => {
            let c = or(0x7fa6c9);
            let w = (now * 2.0).sin() * 6.0;
            g.shape(&curve(&[(-88.0, 8.0), (-60.0, -54.0), (10.0, -92.0), (96.0, -80.0), (126.0 + w, -24.0), (100.0 + w, -30.0), (86.0, 8.0)], true), c);
            g.shape(&oval(124.0 + w, -14.0, 18.0, 18.0), CREAM);
            g.shape(&rrect(-96.0, -6.0, 190.0, 26.0, 13.0), CREAM);
        }
        "bonnet" => {
            g.shape(&curve(&[(-104.0, 40.0), (-96.0, -40.0), (0.0, -86.0), (96.0, -40.0), (104.0, 40.0), (74.0, 6.0), (0.0, -18.0), (-74.0, 6.0)], true), or(CREAM));
        }
        "pith" => {
            let c = or(0xe9dcbb);
            g.shape(&svg("M-76 4 C-80 -96 80 -96 76 4 Z"), c);
            g.shape(&svg("M-78 -4 L78 -4 L76 -24 L-76 -24 Z"), 0xb59a64);
            g.shape(&svg("M-124 18 C-90 -8 90 -8 124 18 C80 30 -80 30 -124 18 Z"), c);
        }
        "conical" => {
            let c = or(0xdcbf7a);
            g.shape(&svg("M-132 24 L0 -84 L132 24 C60 42 -60 42 -132 24 Z"), c);
            for x in [-84.0f32, -42.0, 0.0, 42.0, 84.0] {
                g.linea(&poly(&[(0.0, -80.0), (x, 30.0)]), 0x8a6a34, 3.0, 0.6);
            }
        }
        "tudorcap" => {
            let c = or(0x2f2a36);
            g.shape(&svg("M-104 6 C-120 -40 -60 -62 0 -60 C60 -62 120 -40 104 6 C40 -10 -40 -10 -104 6 Z"), c);
            g.shape(&svg("M40 -42 C60 -96 120 -92 134 -60 C108 -66 84 -50 60 -34 Z"), CREAM);
            for x in [-60.0, -20.0, 20.0] {
                g.shape(&oval(x, -16.0, 7.0, 7.0), 0xf0bd42);
            }
        }
        "helmet" => {
            g.shape(&svg("M-96 16 C-100 -86 100 -86 96 16 C60 4 -60 4 -96 16 Z"), or(0x6d7a4f));
            g.line(&svg("M-92 0 C-50 -12 50 -12 92 0"), dark(or(0x6d7a4f), 0.3), 5.0);
        }
        "fedora" => {
            let c = or(0x5a4a42);
            g.shape(&svg("M-62 2 C-72 -70 -36 -92 0 -72 C36 -92 72 -70 62 2 Z"), c);
            g.shape(&svg("M-63 -2 L-64 -22 C-30 -30 30 -30 64 -22 L63 -2 Z"), INK);
            g.shape(&svg("M-116 10 C-60 -10 60 -10 116 10 C70 22 -70 22 -116 10 Z"), c);
        }
        "party" => {
            g.shape(&svg("M-48 0 L0 -120 L48 0 C20 10 -20 10 -48 0 Z"), or(0xf28c38));
            g.shape(&oval(0.0, -122.0, 14.0, 14.0), YELLOW);
            for (x, y) in [(-16.0, -26.0), (14.0, -40.0), (0.0, -72.0), (24.0, -12.0)] {
                g.fill(&oval(x, y, 6.0, 6.0), CREAM);
            }
        }
        "officer" => {
            let c = or(0x4d5b3f);
            g.shape(&svg("M-104 -18 C-110 -66 -50 -82 0 -82 C50 -82 110 -66 104 -18 C60 -6 -60 -6 -104 -18 Z"), c);
            g.shape(&svg("M-80 -20 L80 -20 L78 6 L-78 6 Z"), dark(c, 0.25));
            g.shape(&svg("M-82 4 C-40 0 40 0 82 4 C70 34 -70 34 -82 4 Z"), INK);
            g.shape(&oval(0.0, -40.0, 14.0, 16.0), 0xf0bd42);
        }
        "headphones" => {
            g.line(&svg("M-92 60 C-104 -70 104 -70 92 60"), or(0x3a3a48), 18.0);
            g.shape(&rrect(-116.0, 34.0, 40.0, 72.0, 16.0), or(0x3a3a48));
            g.shape(&rrect(76.0, 34.0, 40.0, 72.0, 16.0), or(0x3a3a48));
        }
        "halo" => {
            g.line(&oval(0.0, -60.0 + (now * 2.0).sin() * 5.0, 60.0, 16.0), INK, 17.0);
            g.line(&oval(0.0, -60.0 + (now * 2.0).sin() * 5.0, 60.0, 16.0), YELLOW, 9.0);
        }
        _ => {}
    }
}
