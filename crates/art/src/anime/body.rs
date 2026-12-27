//! A whole person, five and a half heads high, feet at the origin, about 500 tall.
//! Poses and clothes have the names of the paper theatre (person.rs), so every script works.
use super::head;
use super::ink::*;
use crate::gfx::{INK, Pen, clamp01, curve, hex, lerp, oval, out_back, rnd, rrect, smooth as ease, svg};
use crate::person::{Pose, SKINS, blend, joint, pose};
use crate::stage::State;
use skia_safe::Canvas;

/// The joints of the hips and shoulders, over the ground.
const HIP: f32 = -236.0;
const SHOULDER: f32 = -364.0;
const NECK: f32 = -392.0;
const LEG: f32 = 113.0;
/// How thick outlines are.
const W: f32 = 3.4;

/// Who it is: worked out from what the script says about clothes and hair.
pub struct Who {
    pub woman: bool,
    pub old: bool,
    pub skin: Tone,
    pub fat: f32,
}
impl Who {
    pub fn new(s: &State) -> Self {
        let raw = match s.s("skin", "") {
            "" => SKINS[(s.seed % 2) as usize],
            n if n.len() == 1 => SKINS[n.parse::<usize>().unwrap_or(1).clamp(0, 5)],
            h => hex(h).unwrap_or(SKINS[0]),
        };
        // paper skins are a little yellow; painted ones have blood in them
        let raw = crate::gfx::mix(raw, 0xffe2d6, if crate::look::lum(raw) > 0.7 { 0.45 } else { 0.10 });
        let raw = if s.s("face", "") == "sick" { crate::gfx::mix(raw, 0xa8cc84, 0.45) } else { raw };
        let bearded = !matches!(s.s("beard", ""), "" | "0");
        let hair = s.color("hair", 0x5a3a28);
        let grey = crate::look::lum(hair) > 0.62 && {
            let [r, g, b] = [16, 8, 0].map(|k| (hair >> k & 255) as i32);
            (r - b).abs() < 46 && (r - g).abs() < 40
        };
        Self {
            woman: !bearded && (matches!(s.s("style", ""), "long" | "bun" | "wavy") || matches!(s.s("wear", ""), "dress" | "gown") || s.s("hat", "") == "bonnet"),
            old: grey || s.s("style", "") == "thin",
            skin: Tone::skin(raw),
            fat: s.f("fat", 1.0),
        }
    }
}

/// Where a hand of the paper rig is on this body. Near the face the way is shorter: the head is small.
fn reach(old: P, side: f32) -> P {
    let (dx, dy) = (old.0 - 50.0 * side, old.1 + 268.0);
    let near = 1.0 - ease(clamp01((old.0.abs() - 50.0) / 60.0));
    (40.0 * side + dx * 1.05, SHOULDER + dy * if dy < 0.0 { lerp(1.08, 0.62, near) } else { 1.08 })
}
/// Feet: people stand close and take long steps.
fn step(x: f32, moving: bool) -> f32 {
    if moving { x * 1.55 } else if x.abs() <= 34.0 { x * 0.60 } else { x.signum() * (20.0 + (x.abs() - 34.0) * 2.2) }
}

pub fn draw(g: &Pen, s: &State) {
    if g.look.shadow() { against_light(g, || person(g, s)) } else { person(g, s) }
}

/// Somebody in front of the light: one dark shape, never a face or a skin that was made dark,
/// and an edge of light.
pub fn against_light(g: &Pen, draw: impl Fn()) {
    for (color, off) in [(0xffe6bc, (0.0f32, 0.0f32)), (g.look.ink, (-2.6, 2.2))] {
        let mut m = [0.0f32; 20];
        for (r, b) in [16, 8, 0].into_iter().enumerate() {
            m[r * 5 + 4] = (color >> b & 255) as f32 / 255.0;
        }
        m[18] = 1.0;
        let mut p = skia_safe::Paint::default();
        p.set_color_filter(skia_safe::color_filters::matrix_row_major(&m, None));
        g.c.save_layer(&skia_safe::canvas::SaveLayerRec::default().paint(&p));
        g.c.translate(off);
        draw();
        g.c.restore();
    }
}

fn person(g: &Pen, s: &State) {
    let c = g.c;
    let moving = s.speed.abs() > 40.0;
    let cur = s.s("pose", if moving { if s.speed.abs() > 420.0 { "run" } else { "walk" } } else { "stand" }).to_string();
    let (prev, k) = s.step("pose", 0.26);
    let mut p: Pose = pose(&cur, s.t, s.seed);
    if k < 1.0 {
        p = blend(pose(prev.unwrap_or("stand"), s.t, s.seed), p, out_back(k));
    }
    let who = Who::new(s);
    let steps = matches!(cur.as_str(), "walk" | "run" | "limp");
    let lying = p.rot != 0.0;
    let dy = if lying { p.dy * 0.7 } else if p.dy > 0.0 { p.dy * 1.9 } else { p.dy * 1.2 };
    let outfit = s.s("wear", "plain").to_string();
    let bare = matches!(outfit.as_str(), "toga" | "gown" | "tunic" | "dress" | "none") || s.has("shorts");
    let skirt = matches!(outfit.as_str(), "toga" | "dress" | "robe" | "gown" | "lab" | "tunic" | "monk");
    let cloth = Tone::of(s.color("top", 0x4a7c94));
    let legs = Tone::of(s.color("legs", 0x4b4453));
    at(c, p.rot / -88.0 * 250.0, dy, p.rot, 1.0, 1.0, |c| {
        // a cape hangs behind everything, the legs too
        if s.has("cape") {
            at(c, 0.0, HIP, p.lean, 1.0, 1.0, |c| {
                let (w, y) = ((s.now * 2.0).sin() * 9.0, |v: f32| v - HIP);
                let t = Tone::of(s.color("cape", crate::gfx::RED));
                cel(c, &blob(&[(-34.0, y(-380.0)), (34.0, y(-380.0)), (70.0 + w * 0.5, y(-200.0)), (92.0 + w, y(-40.0)), (10.0 + w, y(-26.0)), (-84.0 + w, y(-38.0)), (-62.0, y(-200.0))]), &t, W, 14.0);
            });
        }
        // ---- legs ----
        let mut knees = vec![];
        for (side, f) in [(-1.0f32, p.fl), (1.0, p.fr)] {
            let foot = if lying { (f.0 * 0.5, -6.0) } else { (step(f.0, steps), f.1 * 1.7 - dy - 13.0) };
            let hip = (15.0 * side * who.fat.sqrt(), HIP);
            let (knee, end) = joint(hip, foot, LEG, LEG, -1.0);
            knees.push((knee, end));
            let far = side < 0.0;
            let w = if who.woman { [38.0, 26.0, 21.0, 15.0] } else { [42.0, 30.0, 25.0, 18.0] }.map(|v| v * who.fat.sqrt());
            let shade = |t: &Tone| if far { Tone { base: t.dark, dark: times(t.dark, 0.78), ..*t } } else { *t };
            let calf = ((knee.0 * 0.45 + end.0 * 0.55) - 3.0, knee.1 * 0.45 + end.1 * 0.55);
            let way = [hip, knee, calf, end];
            if bare {
                limb(c, &way, &[w[0] * 0.94, w[1] * 0.86, w[2] * 0.98, w[3] * 0.80], &shade(&who.skin), W);
                if s.has("shorts") {
                    limb(c, &[hip, ((hip.0 + knee.0) / 2.0, (hip.1 + knee.1) / 2.0), knee], &[w[0] * 1.12, w[0], w[0] * 1.02], &shade(&legs), W);
                }
            } else {
                limb(c, &way, &[w[0] * 1.06, w[1] * 1.08, w[2] * 1.06, w[3] * 1.18], &shade(&legs), W);
                // folds behind the knee
                ink(c, &[(knee.0 - w[1] * 0.42, knee.1 - 5.0), (knee.0 - 2.0, knee.1 + 1.0), (knee.0 + w[1] * 0.22, knee.1 - 3.0)], 1.8, legs.ink);
                ink(c, &[(end.0 - 7.0, end.1 - 16.0), (end.0, end.1 - 12.0), (end.0 + 6.0, end.1 - 15.0)], 1.6, legs.ink);
            }
            let turn = if lying { 62.0 } else if f.1 < -2.0 { 24.0 } else { 0.0 };
            at(c, end.0, end.1, turn, 1.0, 1.0, |c| {
                if s.has("barefoot") {
                    cel(c, &svg("M-9 -4 C-14 6 -13 13 -8 13 L26 13 C34 13 34 6 26 3 C16 -1 11 -5 9 -8 Z"), &shade(&who.skin), W, 4.0);
                    for i in 0..3 {
                        ink(c, &[(27.0 - i as f32 * 5.0, 4.0 - i as f32), (28.0 - i as f32 * 5.0, 9.0)], 1.4, who.skin.ink);
                    }
                } else {
                    let shoe = Tone::of(s.color("shoes", if bare && outfit != "gown" { 0x8a5a3b } else { 0x3a2c34 }));
                    cel(c, &svg("M-10 -7 C-15 4 -15 13 -11 13 L29 13 C35 13 35 5 27 2 C18 -1 13 -4 10 -10 Z"), &shade(&shoe), W, 5.0);
                    c.draw_line((-11.0, 11.5), (30.0, 11.5), &line(shoe.ink, 1.0, 2.6));
                }
            });
        }
        at(c, 0.0, HIP, p.lean, 1.0, 1.0, |c| {
            let y0 = -HIP;
            let y = |v: f32| v + y0;
            let sh = |side: f32| (if who.woman { 31.0 } else { 36.0 } * side * (0.75 + 0.25 * who.fat), y(SHOULDER) + 3.0);
            let sleeve = {
                let d = if matches!(outfit.as_str(), "tank" | "toga" | "none") { who.skin.base } else if matches!(outfit.as_str(), "apron" | "vest") { 0xf4f0ea } else { cloth.base };
                let v = s.color("sleeve", d);
                if v == who.skin.base { who.skin } else { Tone::of(v) }
            };
            let short = matches!(outfit.as_str(), "peasant" | "apron" | "vest" | "tunic" | "stripes");
            let arm = |c: &Canvas, side: f32, hand: P, el: f32, far: bool| -> (P, f32) {
                let shoulder = sh(side);
                let to = reach(hand, side);
                let to = (to.0, to.1 + y0);
                let (mut e, mut end) = joint(shoulder, to, 78.0, 74.0, el);
                // an elbow hangs down, it does not stand over the shoulder
                if e.1 < shoulder.1 - 4.0 && e.1 < end.1 - 4.0 {
                    (e, end) = joint(shoulder, to, 78.0, 74.0, -el);
                }
                let w = if who.woman { [24.0, 18.0, 13.0] } else { [30.0, 22.0, 16.0] };
                let shade = |t: &Tone| if far { Tone { base: t.dark, dark: times(t.dark, 0.78), ..*t } } else { *t };
                let covered = sleeve.base != who.skin.base;
                bone(c, shoulder, e, end, w, &shade(&if covered && !short { sleeve } else { who.skin }));
                if covered && short {
                    let m = (lerp(e.0, end.0, 0.22), lerp(e.1, end.1, 0.22));
                    bone(c, shoulder, e, m, [w[0] * 1.14, w[1] * 1.22, w[1] * 1.26], &shade(&sleeve));
                }
                if !far && sleeve.base == cloth.base {
                    // the sleeve is sewn to the body: no line across the shoulder
                    c.draw_circle((shoulder.0 - side * 7.0, shoulder.1 + 5.0), w[0] * 0.56, &fill(sleeve.base, 1.0));
                }
                if covered && !short {
                    ink(c, &[(e.0 - w[1] * 0.4, e.1 - 3.0), (e.0, e.1 + 2.0), (e.0 + w[1] * 0.35, e.1 - 4.0)], 1.8, sleeve.ink);
                }
                ((end.0, end.1), (end.1 - e.1).atan2(end.0 - e.0).to_degrees())
            };
            let hand = |c: &Canvas, (e, a): (P, f32), closed: bool, far: bool| {
                let t = if far { Tone { base: who.skin.dark, ..who.skin } } else { who.skin };
                let k = if who.woman { 0.88 } else { 1.0 };
                at(c, e.0, e.1, a, k, if a.abs() > 90.0 { -k } else { k }, |c| {
                    if closed {
                        cel(c, &svg("M-5 -9 C4 -13 17 -11 18 -2 C19 8 12 12 2 11 C-4 10 -6 6 -5 -9 Z"), &t, W, 3.0);
                        for q in [-5.0f32, -0.5, 4.0] {
                            ink(c, &[(10.0, q), (17.0, q + 0.5)], 1.5, t.ink);
                        }
                    } else {
                        // four fingers together and a thumb
                        cel(c, &svg("M-5 -8 C4 -10 12 -9 20 -7 C27 -6 32 -3 31 0 C31 4 26 6 19 7 C10 10 0 10 -5 8 Z"), &t, W, 3.0);
                        cel(c, &svg("M1 -7 C6 -14 13 -17 16 -14 C18 -11 13 -6 9 -3 Z"), &t, W * 0.8, 2.0);
                        for q in [-2.4f32, 1.4] {
                            ink(c, &[(17.0, q), (28.0, q + 0.6)], 1.3, t.ink);
                        }
                    }
                });
            };
            let hold = s.s("hold", "").to_string();
            let holds = !hold.is_empty() && hold != "0";
            let item = |g: &Pen, e: P| {
                if holds {
                    let k = s.f("holds", 0.5);
                    g.at(e.0, e.1, s.f("holdrot", 0.0), k, k, |g| g.pack.held(g, &hold, s));
                }
            };
            let fist = matches!(cur.as_str(), "run" | "hips" | "cross" | "angry") || s.s("face", "") == "yell";
            let left_in_front = matches!(cur.as_str(), "cross" | "carry" | "write" | "think" | "reach");
            let over_face = matches!(cur.as_str(), "facepalm" | "drink" | "think" | "salute");
            let head_at = (3.0, y(NECK) + 2.0);
            // ---- behind the body ----
            at(c, head_at.0, head_at.1, p.tilt, 1.0, 1.0, |c| head::behind(c, s, &who));
            if !left_in_front {
                let e = arm(c, -1.0, p.hl, p.el, true);
                if s.has("holdl") {
                    let hold2 = s.s("holdl", "").to_string();
                    g.at(e.0.0, e.0.1, 0.0, 0.5, 0.5, |g| g.pack.held(g, &hold2, s));
                }
                hand(c, e, fist || s.has("holdl"), true);
            }
            // ---- neck and body ----
            let nw = if who.woman { 9.5 } else { 13.0 };
            let neck = blob(&[(-nw, y(-408.0)), (nw + 3.0, y(-408.0)), (nw + 3.0, y(-386.0)), (nw + 16.0, y(-370.0)), (-nw - 14.0, y(-370.0)), (-nw, y(-386.0))]);
            c.draw_path(&neck, &line(who.skin.ink, 1.0, W));
            c.draw_path(&neck, &fill(who.skin.base, 1.0));
            inside(c, &neck, |c| {
                c.draw_path(&svg("M-30 -30 L34 -30 L34 -2 C22 8 6 10 -6 6 C-16 2 -22 -8 -30 -12 Z").with_offset((0.0, y(-388.0))), &fill(who.skin.dark, 1.0));
            });
            torso(g, c, s, &who, &outfit, &cloth, y0, skirt.then_some(&knees));
            // ---- the arm in front, the head, and hands over the face ----
            if left_in_front {
                let e = arm(c, -1.0, p.hl, p.el, false);
                hand(c, e, cur != "reach", false);
            }
            if !over_face {
                let e = arm(c, 1.0, p.hr, p.er, false);
                item(g, e.0);
                hand(c, e, fist || holds, false);
            }
            at(c, head_at.0, head_at.1, p.tilt, 1.0, 1.0, |c| head::draw(&Pen { c, ..*g }, s, &who));
            if over_face {
                let e = arm(c, 1.0, p.hr, p.er, false);
                item(g, e.0);
                hand(c, e, holds || cur == "think", false);
            }
        });
    });
}

/// An arm: two straight bones, a round shoulder and an elbow that is a corner.
fn bone(c: &Canvas, a: P, e: P, b: P, w: [f32; 3], t: &Tone) {
    let m = |p: P, q: P, k: f32| (lerp(p.0, q.0, k), lerp(p.1, q.1, k));
    let line_ = smooth(&[a, m(a, e, 0.45), m(a, e, 0.86), m(m(a, b, 0.5), e, 0.93), m(e, b, 0.14), m(e, b, 0.55), b], 5);
    let arm = ribbon(&line_, |k| if k < 0.5 { lerp(w[0], w[1], k * 2.0) } else { lerp(w[1], w[2], k * 2.0 - 1.0) + (1.0 - (k - 0.72).abs() * 4.0).max(0.0) * w[1] * 0.10 });
    let arm = arm.op(&oval(a.0, a.1, w[0] * 0.5, w[0] * 0.5), skia_safe::PathOp::Union).unwrap_or(arm);
    cel(c, &arm, t, W, w[0] * 0.24);
}

/// The body from the neck to the hips or the hem, and what is on it.
#[allow(clippy::too_many_arguments)]
fn torso(g: &Pen, c: &Canvas, s: &State, who: &Who, wear: &str, t: &Tone, y0: f32, skirt: Option<&Vec<(P, P)>>) {
    let y = |v: f32| v + y0;
    let f = who.fat;
    let t = &if wear == "none" { who.skin } else { *t };
    // half widths: shoulders, chest, waist, hips
    let [sh, ch, wa, hi] = if who.woman { [37.0, 32.0, 24.0 * f, 34.0 * f] } else { [44.0, 40.0, 33.0 * f, 34.0 * f] };
    let (sh, ch) = (sh * (0.8 + 0.2 * f), ch * (0.7 + 0.3 * f));
    let belly = (f - 1.0).max(0.0) * 26.0;
    let mut pts = vec![(-15.0, y(-384.0)), (-sh, y(-368.0)), (-ch - 2.0, y(-332.0)), (-wa - belly * 0.4, y(-286.0))];
    let mut right = vec![(17.0, y(-384.0)), (sh, y(-368.0)), (ch + if who.woman { 7.0 } else { 3.0 }, y(-334.0)), (wa + belly, y(-284.0))];
    let sway = (s.t * 2.6).sin() * 4.0;
    let hem = match wear {
        "lab" | "tunic" => -128.0,
        "dress" => -58.0,
        _ => -26.0,
    };
    if let Some(knees) = skirt {
        // the cloth follows the legs
        let xs: Vec<f32> = knees.iter().flat_map(|(k, e)| [k.0, e.0 + 4.0]).collect();
        let (lo, up) = (xs.iter().copied().fold(-18.0, f32::min), xs.iter().copied().fold(18.0, f32::max));
        let low = knees.iter().map(|k| k.1.1).fold(-13.0f32, f32::min).max(-200.0);
        // sitting or jumping: the ground is somewhere else
        let hem = (hem + if low < -20.0 { 0.0 } else { low + 13.0 }).max(hem);
        let open = match wear {
            "dress" | "gown" => 58.0,
            "lab" | "tunic" => 18.0,
            _ => 34.0,
        } * f;
        let wide = |k: f32| hi + 8.0 + open * k;
        // whoever sits has the knees under the cloth
        let knee = |m: f32| {
            let k = knees.iter().map(|k| k.0).fold((0.0f32, 0.0f32), |a, k| if k.0 * m > a.0 * m { k } else { a });
            (k.0.abs() > 44.0).then_some((k.0 + m * 30.0, y(k.1 - 14.0)))
        };
        pts.extend([(-wide(0.10), y(-240.0)), knee(-1.0).unwrap_or((-wide(0.42) + lo * 0.4 + sway * 0.4, y(lerp(-240.0, hem, 0.5)))), (lo - open + sway, y(hem) - 9.0), (lo * 0.7 - open * 0.3 + sway, y(hem) + 5.0), (sway, y(hem) - 2.0), (up * 0.7 + open * 0.3 + sway, y(hem) + 6.0)]);
        right.extend([(wide(0.10), y(-240.0)), knee(1.0).unwrap_or((wide(0.42) + up * 0.4 + sway * 0.4, y(lerp(-240.0, hem, 0.5)))), (up + open + sway, y(hem) - 7.0)]);
    } else {
        pts.push((-hi, y(-226.0)));
        right.push((hi, y(-226.0)));
    }
    right.reverse();
    pts.extend(right);
    let body = blob(&pts);
    c.draw_path(&body, &line(t.ink, 1.0, W));
    c.draw_path(&body, &fill(t.base, 1.0));
    let trim = Tone::of(s.color("trim", 0xf4ead6));
    let white = Tone::of(0xf6f3f4);
    let gold = Tone::of(0xe2b04a);
    inside(c, &body, |c| {
        // the side away from the light, and under the chest
        c.draw_path(&blob(&[(-140.0, y(-392.0)), (-sh + 10.0, y(-372.0)), (-ch * 0.52, y(-330.0)), (-wa * 0.25, y(-288.0)), (-hi * 0.35, y(-220.0)), (-34.0, y(-90.0)), (-20.0, y(20.0)), (-190.0, y(20.0))]), &fill(t.dark, 1.0));
        if skirt.is_some() {
            for i in 0..4 {
                let x = -34.0 + i as f32 * 26.0;
                let d = ribbon(&smooth(&[(x * 0.45, y(-262.0)), (x * 0.9 + sway * 0.4, y(-170.0)), (x * 1.9 + sway, y(-10.0))], 10), |k| 1.0 + 15.0 * k);
                c.draw_path(&d, &fill(t.dark, 0.9));
            }
        } else {
            // cloth pulls from the armpit and at the belt
            ink(c, &[(ch - 2.0, y(-340.0)), (ch * 0.62, y(-332.0)), (ch * 0.30, y(-320.0))], 2.2, t.dark);
            ink(c, &[(-ch * 0.7, y(-262.0)), (-4.0, y(-256.0)), (wa * 0.8, y(-264.0))], 2.4, t.ink);
        }
        let shape = |p: skia_safe::Path, t: &Tone| cel(c, &p, t, 2.4, 3.0);
        let seg = |a: P, b: P, k: u32, w: f32| {
            c.draw_line(a, b, &line(k, 1.0, w));
        };
        match wear {
            "suit" | "lab" => {
                shape(poly(&[(-13.0, y(-392.0)), (18.0, y(-392.0)), (5.0, y(-306.0))]), &white);
                shape(poly(&[(-1.0, y(-384.0)), (8.0, y(-384.0)), (10.0, y(-322.0)), (4.5, y(-310.0)), (-1.0, y(-322.0))]), &Tone::of(s.color("tie", crate::gfx::RED)));
                let l = Tone { base: t.lit, ..*t };
                shape(poly(&[(-14.0, y(-392.0)), (-32.0, y(-374.0)), (-22.0, y(-350.0)), (4.0, y(-300.0))]), &Tone { base: t.dark, ..l });
                shape(poly(&[(19.0, y(-392.0)), (36.0, y(-374.0)), (27.0, y(-350.0)), (5.0, y(-300.0))]), &Tone { base: crate::gfx::mix(t.base, t.lit, 0.35), ..l });
                seg((5.0, y(-300.0)), (4.0, y(-60.0)), t.ink, 2.4);
                for i in 0..2 {
                    c.draw_circle((10.0, y(-288.0 + i as f32 * 20.0)), 2.8, &fill(t.ink, 1.0));
                }
                if wear == "suit" {
                    shape(poly(&[(20.0, y(-338.0)), (32.0, y(-341.0)), (31.0, y(-333.0)), (21.0, y(-331.0))]), &white);
                }
            }
            "military" => {
                shape(poly(&[(-18.0, y(-392.0)), (20.0, y(-392.0)), (22.0, y(-374.0)), (2.0, y(-366.0)), (-18.0, y(-374.0))]), &Tone::of(times(t.base, 0.78)));
                seg((3.0, y(-368.0)), (3.0, y(-200.0)), t.ink, 2.2);
                for i in 0..5 {
                    c.draw_circle((8.0, y(-356.0 + i as f32 * 22.0)), 3.2, &fill(gold.dark, 1.0));
                    c.draw_circle((8.6, y(-356.6 + i as f32 * 22.0)), 2.4, &fill(gold.lit, 1.0));
                }
                for x in [-24.0f32, 26.0] {
                    shape(rrect(x - 10.0, y(-342.0), 20.0, 18.0, 3.0), &Tone::of(times(t.base, 0.90)));
                }
                shape(crate::gfx::rect(-90.0, y(-262.0), 180.0, 14.0), &Tone::of(0x6b4a2f));
                shape(rrect(-4.0, y(-264.0), 16.0, 18.0, 3.0), &gold);
                for m in [-1.0f32, 1.0] {
                    shape(rrect(m * 38.0 - 12.0, y(-377.0), 24.0, 9.0, 4.0), &gold);
                }
                if s.has("medals") {
                    for i in 0..3 {
                        let x = 16.0 + i as f32 * 9.0;
                        c.draw_rect(skia_safe::Rect::from_xywh(x, y(-356.0), 7.0, 8.0), &fill([crate::gfx::RED, crate::gfx::BLUE, crate::gfx::YELLOW][i], 1.0));
                        c.draw_circle((x + 3.5, y(-344.0)), 4.2, &fill(gold.base, 1.0));
                    }
                }
            }
            "toga" => {
                shape(blob(&[(-46.0, y(-376.0)), (-12.0, y(-390.0)), (38.0, y(-300.0)), (62.0, y(-150.0)), (34.0, y(-60.0)), (4.0, y(-240.0))]), &Tone::of(s.color("trim", 0xa23b52)));
                for i in 0..4 {
                    ink(c, &[(-30.0 + i as f32 * 14.0, y(-330.0 + i as f32 * 22.0)), (0.0 + i as f32 * 12.0, y(-240.0)), (4.0 + i as f32 * 15.0, y(-60.0))], 2.4, t.dark);
                }
            }
            "robe" => {
                shape(crate::gfx::rect(-9.0, y(-396.0), 24.0, 420.0), &trim);
                for i in 0..11 {
                    c.draw_oval(skia_safe::Rect::from_xywh(if i % 2 == 0 { -5.0 } else { 5.0 }, y(-376.0 + i as f32 * 32.0), 4.0, 8.0), &fill(INK, 0.85));
                }
                shape(crate::gfx::rect(-90.0, y(-276.0), 180.0, 11.0), &gold);
            }
            "tudor" => {
                for i in 0..4 {
                    shape(rrect(-31.0 + i as f32 * 17.0, y(-350.0), 9.0, 74.0, 4.0), &Tone::of(s.color("trim", 0xe9b44c)));
                }
                shape(crate::gfx::rect(-90.0, y(-262.0), 180.0, 11.0), &Tone::of(0x3a2a2e));
                for i in 0..9 {
                    shape(oval(-24.0 + i as f32 * 6.4, y(-385.0), 5.0, 7.0), &white);
                }
            }
            "tank" => {
                for m in [-1.0f32, 1.0] {
                    c.draw_path(&blob(&[(m * 30.0 + 2.0, y(-396.0)), (m * 70.0, y(-396.0)), (m * 60.0, y(-330.0)), (m * 31.0 + 2.0, y(-346.0))]), &fill(who.skin.base, 1.0));
                }
                c.draw_path(&blob(&[(-14.0, y(-396.0)), (18.0, y(-396.0)), (12.0, y(-366.0)), (2.0, y(-360.0)), (-9.0, y(-366.0))]), &fill(who.skin.base, 1.0));
                shape(rrect(-17.0, y(-336.0), 40.0, 38.0, 3.0), &white);
                g.text(s.s("num", "7"), 3.0, y(-306.0), crate::gfx::Face::Title, 30.0, INK, crate::gfx::Align::Center);
            }
            "stripes" => {
                for i in 0..11 {
                    let q = y(-380.0 + i as f32 * 15.0);
                    c.draw_path(&ribbon(&smooth(&[(-90.0, q - 4.0), (0.0, q + 3.0), (90.0, q - 4.0)], 8), |_| 7.0), &fill(trim.base, 1.0));
                }
                c.draw_path(&blob(&[(-140.0, y(-392.0)), (-sh + 10.0, y(-372.0)), (-ch * 0.52, y(-330.0)), (-wa * 0.25, y(-288.0)), (-hi * 0.35, y(-220.0)), (-190.0, y(-200.0))]), &fill(0x4a3a80, 0.30));
            }
            "apron" | "dress" => {
                shape(blob(&[(-15.0, y(-360.0)), (20.0, y(-360.0)), (22.0, y(-280.0)), (56.0 + sway, y(-66.0)), (8.0 + sway, y(-58.0)), (-42.0 + sway, y(-66.0)), (-18.0, y(-280.0))]), &trim);
                for x in [-20.0f32, 6.0, 32.0] {
                    ink(c, &[(x * 0.4, y(-270.0)), (x * 0.8 + sway * 0.4, y(-170.0)), (x * 1.3 + sway, y(-76.0))], 2.6, trim.dark);
                }
                shape(crate::gfx::rect(-90.0, y(-286.0), 180.0, 9.0), &Tone::of(times(trim.base, 0.88)));
                shape(blob(&[(-13.0, y(-390.0)), (3.0, y(-372.0)), (-12.0, y(-364.0)), (-24.0, y(-380.0))]), &white);
                shape(blob(&[(19.0, y(-390.0)), (3.0, y(-372.0)), (18.0, y(-364.0)), (29.0, y(-380.0))]), &white);
            }
            "gown" => {
                c.draw_path(&blob(&[(-22.0, y(-396.0)), (25.0, y(-396.0)), (18.0, y(-360.0)), (2.0, y(-350.0)), (-14.0, y(-360.0))]), &fill(who.skin.base, 1.0));
                ink(c, &[(-20.0, y(-374.0)), (2.0, y(-350.0)), (24.0, y(-374.0))], 3.4, trim.base);
                shape(crate::gfx::rect(-90.0, y(-286.0), 180.0, 9.0), &trim);
            }
            "peasant" | "tunic" | "monk" => {
                c.draw_path(&poly(&[(-9.0, y(-394.0)), (14.0, y(-394.0)), (3.0, y(-352.0))]), &fill(who.skin.base, 1.0));
                ink(c, &[(-11.0, y(-390.0)), (3.0, y(-350.0)), (16.0, y(-390.0))], 2.6, t.ink);
                for i in 0..3 {
                    seg((-5.0 + i as f32 * 1.6, y(-378.0 + i as f32 * 9.0)), (10.0 - i as f32 * 1.6, y(-374.0 + i as f32 * 9.0)), 0xe6d3a8, 1.8);
                }
                shape(ribbon(&smooth(&[(-90.0, y(-272.0)), (0.0, y(-264.0)), (90.0, y(-272.0))], 8), |_| 9.0), &Tone::of(0xc9a26b));
                shape(ribbon(&smooth(&[(12.0, y(-266.0)), (16.0, y(-236.0)), (14.0, y(-214.0))], 8), |_| 5.0), &Tone::of(0xc9a26b));
            }
            "vest" => {
                shape(poly(&[(-12.0, y(-394.0)), (17.0, y(-394.0)), (14.0, y(-300.0)), (18.0, y(-210.0)), (-10.0, y(-210.0)), (-6.0, y(-300.0))]), &white);
                for i in 0..4 {
                    c.draw_circle((3.0, y(-366.0 + i as f32 * 24.0)), 2.2, &fill(white.ink, 1.0));
                }
            }
            "hoodie" => {
                shape(blob(&[(-26.0, y(-394.0)), (28.0, y(-394.0)), (24.0, y(-372.0)), (3.0, y(-354.0)), (-20.0, y(-372.0))]), &Tone::of(times(t.base, 0.80)));
                shape(rrect(-22.0, y(-284.0), 48.0, 30.0, 9.0), &Tone::of(times(t.base, 0.90)));
                seg((-5.0, y(-360.0)), (-7.0, y(-328.0)), 0xf4ead6, 2.6);
                seg((11.0, y(-360.0)), (13.0, y(-330.0)), 0xf4ead6, 2.6);
            }
            "none" => {
                ink(c, &[(-22.0, y(-336.0)), (0.0, y(-330.0)), (24.0, y(-336.0))], 2.0, who.skin.dark);
                ink(c, &[(2.0, y(-326.0)), (3.0, y(-290.0)), (2.0, y(-250.0))], 2.0, who.skin.dark);
            }
            _ => {
                // a collar and a belt
                shape(blob(&[(-16.0, y(-392.0)), (3.0, y(-368.0)), (-10.0, y(-358.0)), (-27.0, y(-376.0))]), &Tone::of(crate::gfx::mix(t.base, 0xffffff, 0.22)));
                shape(blob(&[(21.0, y(-392.0)), (3.0, y(-368.0)), (17.0, y(-358.0)), (32.0, y(-376.0))]), &Tone::of(crate::gfx::mix(t.base, 0xffffff, 0.30)));
                shape(crate::gfx::rect(-90.0, y(-244.0), 180.0, 10.0), &Tone::of(0x4a3530));
                if rnd(s.seed, 61) > 0.5 {
                    seg((3.0, y(-368.0)), (3.0, y(-246.0)), t.ink, 1.8);
                }
            }
        }
        // light from the side
        c.draw_path(&ribbon(&smooth(&[(sh - 1.0, y(-372.0)), (ch + 3.0, y(-334.0)), (wa + belly + 1.0, y(-284.0)), (hi + 2.0, y(-232.0))], 10), |k| 5.0 * (1.0 - k * 0.5)), &fill(t.lit, 0.65));
    });
    c.draw_path(&body, &line(t.ink, 1.0, 2.2));
    let _ = curve;
}
