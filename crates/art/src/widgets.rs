//! Text, signs, meters, vehicles and effects. Each draws around the origin.
use crate::gfx::*;
use crate::stage::State;
use skia_safe::Rect;
use std::f32::consts::TAU;

pub const TEXTY: &[&str] = &["text", "year", "label", "sign", "bubble", "count", "meter", "bar", "clock", "list", "chart", "newspaper", "note", "folder", "scoreboard", "tag", "quiz"];
pub const THINGS: &[&str] = &["truck", "oldcar", "taxi", "gun", "cannon"];
pub const EFFECTS: &[&str] = &["dust", "smoke", "fire", "confetti", "money", "bang", "stars", "flies", "stink", "speed", "hearts", "sparks", "arrow", "ring", "cross", "check", "question", "steam", "notes", "dim", "point"];

fn face_of(style: &str) -> Face {
    match style {
        "comic" | "impact" => Face::Comic,
        "type" => Face::Type,
        "hand" => Face::Hand,
        "news" => Face::News,
        "tech" => Face::Tech,
        "west" => Face::West,
        "roman" => Face::Roman,
        "pirate" => Face::Pirate,
        "gothic" => Face::Gothic,
        "body" => Face::Body,
        _ => Face::Title,
    }
}

/// The box a widget fills, to place and check it: (half width, up, down).
pub fn extent(g: &Pen, kind: &str, s: &State, max: f32) -> (f32, f32, f32) {
    match kind {
        "text" => {
            let (lines, size, f) = layout(g, s, max);
            let w = lines.iter().map(|l| g.text_width(l, f, size)).fold(0.0, f32::max) / 2.0 + 30.0;
            let h = lines.len() as f32 * size * 0.55 * if lines.len() > 1 { g.look.leading() } else { 1.0 } + 16.0;
            (w, h, h)
        }
        "year" => (190.0, 110.0, 110.0),
        "label" | "tag" => (g.text_width(s.s("text", ""), Face::Title, s.f("size", if s.tall { 82.0 } else { 66.0 })) / 2.0 + 34.0, 58.0, 58.0),
        "sign" => (200.0, 400.0, 0.0),
        "bubble" => (bubble_size(g, s).0 / 2.0 + 10.0, bubble_size(g, s).1 + 60.0, 0.0),
        "count" => {
            let n = format!("{}{}{}", s.s("pre", ""), number(g, exact(s) as i64), s.s("suf", ""));
            let w = g.text_width(&n, Face::Title, s.f("size", 150.0)).max(g.text_width(s.s("text", ""), Face::Title, 60.0)).min(max);
            (w / 2.0 + 30.0, 105.0, 110.0)
        }
        "meter" => (300.0, 120.0, 90.0),
        "bar" => (290.0, 70.0, 50.0),
        "clock" => (130.0, 130.0, 130.0),
        "list" => (s.f("w", 330.0), 260.0, 260.0),
        "chart" => (340.0, 345.0, 100.0),
        "newspaper" => (330.0, 300.0, 220.0),
        "note" => (270.0, 230.0, 230.0),
        "folder" => (330.0, 260.0, 230.0),
        "scoreboard" => (340.0, 130.0, 130.0),
        "quiz" => {
            let (w, h) = crate::board::extent(g, s);
            (w, h, h)
        }
        _ => (120.0, 120.0, 120.0),
    }
}

fn layout(g: &Pen, s: &State, max: f32) -> (Vec<String>, f32, Face) {
    let f = if s.has("stamp") { Face::Type } else { face_of(s.s("style", "title")) };
    let txt = s.s("text", "");
    let mut size = s.f("size", if s.tall { 104.0 } else { 112.0 });
    let max = max.min(s.f("w", 2000.0));
    loop {
        let lines = g.wrap(txt, f, size, max);
        let widest = lines.iter().map(|l| g.text_width(l, f, size)).fold(0.0, f32::max);
        if (widest <= max && lines.len() <= 4) || size < 30.0 {
            return (lines, size, f);
        }
        size *= 0.92;
    }
}

pub fn draw(g: &Pen, kind: &str, s: &State, max: f32) -> bool {
    let t = s.t;
    match kind {
        "text" => text(g, s, max),
        "year" => {
            let y = s.s("text", "1900");
            g.at(0.0, 0.0, -3.0, 1.0, 1.0, |g| {
                g.shape(&cut_rect(-178.0, -88.0, 356.0, 176.0, s.seed, 6.0), s.color("box", RED));
                g.shape(&cut_rect(-162.0, -46.0, 324.0, 120.0, s.seed + 1, 4.0), CREAM);
                for x in [-104.0, 104.0] {
                    g.shape(&oval(x, -84.0, 11.0, 11.0), CREAM);
                    g.limb(&poly(&[(x, -106.0), (x, -84.0)]), 0x8d8a92, 7.0);
                }
                // digits roll in
                let n = y.chars().count() as f32;
                for (i, c) in y.chars().enumerate() {
                    let k = out_back((t - i as f32 * 0.05) / 0.3);
                    let x = (i as f32 - (n - 1.0) / 2.0) * (300.0 / n.max(4.0));
                    g.at(x, 52.0, 0.0, 1.0, k.max(0.01), |g| g.text(&c.to_string(), 0.0, 0.0, Face::Title, 118.0, INK, Align::Center));
                }
            });
        }
        "label" | "tag" => {
            let size = s.f("size", if s.tall { 82.0 } else { 66.0 });
            let f = face_of(s.s("style", "title"));
            let w = g.text_width(s.s("text", ""), f, size) + 44.0;
            if let Some((a, b)) = s.args.get("arrow").and_then(|a| a.split_once(',')) {
                let (a, b): (f32, f32) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(80.0));
                let k = out_cubic(t / 0.35);
                let (x, y) = (a * k, -b * k);
                let mid = (x * 0.5 + b * 0.14, y * 0.5 + a * 0.14);
                let p = curve(&[(0.0, 0.0), mid, (x, y)], false);
                g.line(&p, CREAM, 17.0);
                g.line(&p, INK, 8.0);
                let q = (y - mid.1).atan2(x - mid.0);
                for d in [-0.5f32, 0.5] {
                    let e = (x - (q + d).cos() * 30.0, y - (q + d).sin() * 30.0);
                    g.seg((x, y), e, INK, 8.0);
                }
            }
            g.at(0.0, 0.0, s.f("rot", -2.0), 1.0, 1.0, |g| {
                g.shape(&cut_rect(-w / 2.0, -size * 0.72, w, size * 1.44, s.seed, 5.0), s.color("box", YELLOW));
                g.text(s.s("text", ""), 0.0, size * 0.34, f, size, s.color("color", INK), Align::Center);
            });
        }
        "sign" => {
            let lines = g.wrap(s.s("text", ""), Face::Title, 50.0, 330.0);
            let h = lines.len() as f32 * 54.0 + 46.0;
            g.shape(&cut_rect(-13.0, -300.0, 26.0, 306.0, 2, 4.0), 0x8a5a3b);
            g.at(0.0, -300.0, s.f("rot", -2.0) + (t * 2.0).sin(), 1.0, 1.0, |g| {
                g.shape(&cut_rect(-190.0, -h + 40.0, 380.0, h, s.seed, 8.0), s.color("box", 0xd9a86c));
                for (i, l) in lines.iter().enumerate() {
                    g.text(l, 0.0, -h + 100.0 + i as f32 * 54.0, Face::Title, 50.0, INK, Align::Center);
                }
            });
        }
        "bubble" => {
            let (w, h, lines, size) = bubble_size(g, s);
            let think = s.has("think");
            let tail = if s.s("tail", "") == "r" { 1.0 } else { -1.0 };
            let y0 = -h - 46.0;
            if think {
                for (i, r) in [(0, 13.0), (1, 20.0)] {
                    g.shape(&oval(tail * (44.0 - i as f32 * 16.0), -8.0 - i as f32 * 26.0, r, r * 0.8), 0xffffff);
                }
            }
            let b = rrect(-w / 2.0, y0, w, h, 38.0);
            let tl = poly(&[(tail * 14.0, y0 + h - 8.0), (tail * 74.0, y0 + h - 8.0), (tail * 66.0, 0.0)]);
            if !think {
                g.shape(&tl, 0xffffff);
            }
            g.shape(&b, 0xffffff);
            if !think {
                g.inside(&rect(-w, y0 + h - 14.0, w * 2.0, 60.0), |g| g.fill(&poly(&[(tail * 17.0, y0 + h - 14.0), (tail * 71.0, y0 + h - 14.0), (tail * 66.0, -8.0)]), 0xffffff));
            }
            for (i, l) in lines.iter().enumerate() {
                g.text(l, 0.0, y0 + 30.0 + size * 0.74 + i as f32 * size * 1.06, Face::Title, size, s.color("color", INK), Align::Center);
            }
        }
        "count" => {
            let (a, b) = (s.f("from", 0.0), s.f("n", 100.0));
            let k = out_cubic(t / s.f("dur", 0.9));
            let v = if k >= 1.0 { exact(s).round() as i64 } else { lerp(a, b, k).round() as i64 };
            let txt = format!("{}{}{}", s.s("pre", ""), number(g, v), s.s("suf", ""));
            let size = s.f("size", 150.0);
            let pop = 1.0 + 0.10 * (1.0 - clamp01((t - s.f("dur", 0.9)) / 0.2)).min(1.0) * if k >= 1.0 { 1.0 } else { 0.0 };
            let sub = s.s("text", "");
            g.at(0.0, 0.0, 0.0, pop, pop, |g| {
                let fit = (max / (g.text_width(&txt, Face::Title, size) + 40.0)).min(1.0);
                g.outlined(&txt, 0.0, if sub.is_empty() { size * 0.34 } else { 20.0 }, Face::Title, size * fit, s.color("color", YELLOW), INK, 24.0);
                if !sub.is_empty() {
                    let fit = (max / (g.text_width(sub, Face::Title, 60.0) + 30.0)).min(1.0);
                    g.outlined(sub, 0.0, 88.0, Face::Title, 60.0 * fit, CREAM, INK, 16.0);
                }
            });
        }
        "meter" => {
            let v = s.glide("v", 0.0, 0.7);
            let v = if s.track.changes.is_empty() { v * out_cubic(t / 0.7) } else { v };
            let jit = if v > 85.0 { (s.now * 40.0).sin() * 3.0 } else { 0.0 };
            g.shape(&cut_rect(-290.0, -108.0, 580.0, 186.0, 3, 6.0), CREAM);
            g.text(s.s("text", "BAD DECISION METER"), 0.0, -62.0, Face::Title, 42.0, INK, Align::Center);
            let bar = rrect(-256.0, -40.0, 512.0, 52.0, 26.0);
            g.fill(&bar, 0xd9cfbb);
            g.inside(&bar, |g| {
                for i in 0..16 {
                    let k = i as f32 / 15.0;
                    let c = if k < 0.5 { mix(0x6da34d, YELLOW, k * 2.0) } else { mix(YELLOW, RED, k * 2.0 - 1.0) };
                    g.fill(&rect(-256.0 + i as f32 * 32.0, -40.0, 33.0, 52.0), if k * 100.0 <= v { c } else { mix(c, 0xd9cfbb, 0.78) });
                }
            });
            g.line(&bar, INK, 6.0);
            let x = -256.0 + 512.0 * (v / 100.0).clamp(0.0, 1.06) + jit;
            g.shape(&poly(&[(x, 14.0), (x - 22.0, 54.0), (x + 22.0, 54.0)]), INK);
            for (x, l) in [(-222.0, "fine"), (222.0, "oh no")] {
                g.text(l, x, 58.0, Face::Hand, 34.0, INK, Align::Center);
            }
        }
        "bar" => {
            let v = s.glide("v", 100.0, 0.6).clamp(0.0, 100.0);
            let c = if s.args.contains_key("color") { s.color("color", TEAL) } else if v > 60.0 { 0x6da34d } else if v > 28.0 { YELLOW } else { RED };
            let hurt = { let (_, k) = s.step("v", 0.4); if k < 1.0 { (s.now * 60.0).sin() * 6.0 * (1.0 - k) } else { 0.0 } };
            g.at(hurt, 0.0, 0.0, 1.0, 1.0, |g| {
                g.shape(&cut_rect(-280.0, -66.0, 560.0, 112.0, 5, 5.0), CREAM);
                g.text(s.s("text", "SURVIVAL"), -250.0, -24.0, Face::Title, 36.0, INK, Align::Left);
                g.text(&format!("{}%", v.round()), 250.0, -24.0, Face::Title, 36.0, INK, Align::Right);
                let b = rrect(-252.0, -10.0, 504.0, 38.0, 12.0);
                g.fill(&b, 0xcfc4ad);
                g.inside(&b, |g| {
                    g.fill(&rect(-252.0, -10.0, 504.0 * v / 100.0, 38.0), c);
                    g.filla(&rect(-252.0, -10.0, 504.0 * v / 100.0, 12.0), 0xffffff, 0.3);
                });
                g.line(&b, INK, 5.0);
            });
        }
        "clock" => {
            let h = s.glide("h", 12.0, s.f("dur", 0.8));
            g.shape(&oval(0.0, 0.0, 112.0, 112.0), s.color("box", 0xc98f3f));
            g.shape(&oval(0.0, 0.0, 92.0, 92.0), CREAM);
            for i in 0..12 {
                let a = i as f32 / 12.0 * TAU;
                g.seg((a.cos() * 74.0, a.sin() * 74.0), (a.cos() * 84.0, a.sin() * 84.0), INK, 6.0);
            }
            let hand = |a: f32, l: f32, w: f32| g.seg((0.0, 0.0), ((a - TAU / 4.0).cos() * l, (a - TAU / 4.0).sin() * l), INK, w);
            hand(h / 12.0 * TAU, 46.0, 12.0);
            hand(h.fract() * TAU, 70.0, 8.0);
            g.fill(&oval(0.0, 0.0, 9.0, 9.0), RED);
        }
        "list" => list(g, s),
        "chart" => chart(g, s),
        "newspaper" => {
            g.at(0.0, 0.0, -3.0, 1.0, 1.0, |g| {
                g.shape(&cut_rect(-310.0, -280.0, 620.0, 490.0, 8, 6.0), 0xf2e8d0);
                g.text(s.s("paper", "THE DAILY REGRET"), 0.0, -222.0, Face::Gothic, 52.0, INK, Align::Center);
                g.seg((-280.0, -202.0), (280.0, -202.0), INK, 5.0);
                let mut size = 92.0;
                let mut l = g.wrap(s.s("text", ""), Face::News, size, 560.0);
                while (l.len() > 3 || l.iter().any(|x| g.text_width(x, Face::News, size) > 566.0)) && size > 40.0 {
                    size *= 0.92;
                    l = g.wrap(s.s("text", ""), Face::News, size, 560.0);
                }
                for (i, x) in l.iter().enumerate() {
                    g.text(x, 0.0, -202.0 + size * (0.95 + i as f32 * 1.0), Face::News, size, INK, Align::Center);
                }
                let y = -202.0 + size * (l.len() as f32 + 0.25);
                g.inside(&rect(-300.0, -280.0, 600.0, 474.0), |g| {
                    for c in 0..3 {
                        let x = -280.0 + c as f32 * 192.0;
                        for r in 0..14 {
                            let w = if (r + c) % 5 == 4 { 100.0 } else { 176.0 };
                            if c != 1 || r > 5 {
                                g.seg((x, y + r as f32 * 19.0), (x + w, y + r as f32 * 19.0), 0x9d9484, 6.0);
                            }
                        }
                    }
                    g.fill(&rect(-88.0, y - 6.0, 176.0, 100.0), 0x8d8a92);
                    g.fill(&oval(0.0, y + 38.0, 30.0, 34.0), 0x5b5560);
                    g.fill(&oval(0.0, y + 110.0, 66.0, 50.0), 0x5b5560);
                });
            });
        }
        "note" => {
            let size = s.f("size", 54.0);
            let lines = g.wrap(s.s("text", ""), Face::Hand, size, 460.0);
            let h = (lines.len() as f32 * size * 1.1 + 90.0).max(200.0);
            g.at(0.0, 0.0, s.f("rot", 2.0), 1.0, 1.0, |g| {
                g.shape(&cut_rect(-260.0, -h / 2.0, 520.0, h, 6, 6.0), s.color("box", 0xfaf0d2));
                let all: usize = lines.iter().map(|l| l.chars().count()).sum();
                let mut left = if s.has("write") { (t * 26.0) as usize } else { all };
                for (i, l) in lines.iter().enumerate() {
                    let y = -h / 2.0 + 40.0 + size * (0.8 + i as f32 * 1.1);
                    g.seg((-230.0, y + 12.0), (230.0, y + 12.0), 0xcfe0e6, 3.0);
                    let n = l.chars().count().min(left);
                    left -= n;
                    g.text(&l.chars().take(n).collect::<String>(), -228.0, y, Face::Hand, size, 0x2c3e63, Align::Left);
                }
            });
        }
        "folder" => {
            g.at(0.0, 0.0, -2.0, 1.0, 1.0, |g| {
                g.shape(&curve(&[(-310.0, -196.0), (-300.0, -240.0), (-120.0, -240.0), (-90.0, -196.0)], true), 0xc99f5f);
                g.shape(&cut_rect(-318.0, -200.0, 636.0, 410.0, 5, 5.0), 0xdcb676);
                g.shape(&cut_rect(-286.0, -172.0, 572.0, 350.0, 6, 5.0), CREAM);
                let lines = g.wrap(s.s("text", ""), Face::Type, 62.0, 520.0);
                for (i, l) in lines.iter().enumerate() {
                    g.text(l, 0.0, -100.0 + i as f32 * 70.0, Face::Type, 62.0, INK, Align::Center);
                }
                for i in 0..4 {
                    let y = -100.0 + lines.len() as f32 * 70.0 + i as f32 * 36.0 - 20.0;
                    if y < 150.0 {
                        g.fill(&rect(-240.0, y, 480.0 - rnd(3, i) * 150.0, 20.0), INK);
                    }
                }
                let k = clamp01((t - 0.35) / 0.12);
                if k > 0.0 && !s.has("nostamp") {
                    let z = lerp(2.4, 1.0, k);
                    g.at(120.0, 110.0, -13.0, z, z, |g| g.with_alpha(k * 0.92, |g| rubber(g, s.s("stamp", "TOP SECRET"), 66.0, RED)));
                }
            });
        }
        "quiz" => crate::board::draw(g, s),
        "scoreboard" => {
            g.shape(&cut_rect(-330.0, -120.0, 660.0, 240.0, 7, 5.0), 0x2f4a3d);
            let (a, b) = (s.s("a", "A:0").to_string(), s.s("b", "B:0").to_string());
            for (i, x) in [a, b].iter().enumerate() {
                let (n, v) = x.split_once(':').unwrap_or((x, "0"));
                let cx = if i == 0 { -165.0 } else { 165.0 };
                g.text(n, cx, -58.0, Face::Title, 46.0, CREAM, Align::Center);
                g.shape(&rrect(cx - 105.0, -36.0, 210.0, 126.0, 10.0), 0x1d2f28);
                let fit = (180.0 / g.text_width(v, Face::Title, 104.0)).min(1.0);
                g.text(v, cx, 62.0, Face::Title, 104.0 * fit, YELLOW, Align::Center);
            }
            g.text("VS", 0.0, 40.0, Face::Comic, 50.0, RED, Align::Center);
        }
        _ => return things(g, kind, s) || effects(g, kind, s),
    }
    true
}

/// The number of a "count" with all its digits: 13,800,000,000 is too long for an f32.
fn exact(s: &State) -> f64 {
    s.s("n", "").parse().unwrap_or(100.0)
}

/// A number as the language of the video writes it.
fn number(g: &Pen, v: i64) -> String {
    let n = commas(v);
    if g.look.points { n.replace(',', ".") } else { n }
}

pub fn commas(v: i64) -> String {
    let s = v.abs().to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    if v < 0 { format!("-{o}") } else { o }
}

fn rubber(g: &Pen, txt: &str, size: f32, c: u32) {
    let w = g.text_width(txt, Face::Type, size) + 40.0;
    g.line(&rrect(-w / 2.0, -size * 0.8, w, size * 1.35, 10.0), c, 9.0);
    g.text(txt, 0.0, size * 0.22, Face::Type, size, c, Align::Center);
}

fn text(g: &Pen, s: &State, max: f32) {
    let (lines, size, f) = layout(g, s, max);
    let lh = size * 1.04 * g.look.leading();
    let top = -(lines.len() as f32 - 1.0) * lh / 2.0 + size * 0.34;
    let rot = s.f("rot", if s.has("stamp") { -7.0 } else { 0.0 });
    if s.has("stamp") {
        let k = clamp01(s.t / 0.12);
        let z = lerp(2.6, 1.0, k * k);
        g.at(0.0, 0.0, rot, z, z, |g| {
            g.with_alpha(k, |g| {
                let w = lines.iter().map(|l| g.text_width(l, Face::Type, size)).fold(0.0, f32::max) + 60.0;
                let h = lines.len() as f32 * lh + 34.0;
                let c = s.color("color", RED);
                g.filla(&rrect(-w / 2.0, -h / 2.0, w, h, 14.0), CREAM, 0.94);
                g.line(&rrect(-w / 2.0, -h / 2.0, w, h, 14.0), c, 11.0);
                for (i, l) in lines.iter().enumerate() {
                    g.text(l, 0.0, top + i as f32 * lh, Face::Type, size, c, Align::Center);
                }
            })
        });
        return;
    }
    g.at(0.0, 0.0, rot, 1.0, 1.0, |g| {
        if let Some(b) = s.args.get("box").and_then(|b| hex(b)) {
            let w = lines.iter().map(|l| g.text_width(l, f, size)).fold(0.0, f32::max) + 56.0;
            let h = lines.len() as f32 * lh + 30.0;
            g.shape(&cut_rect(-w / 2.0, -h / 2.0, w, h, s.seed, 7.0), b);
        }
        let boxed = s.args.contains_key("box");
        let total: usize = lines.iter().map(|l| l.chars().count()).sum();
        let mut left = if s.has("typed") { (s.t * 22.0) as usize } else { total };
        let mut n = 0;
        for (i, l) in lines.iter().enumerate() {
            let y = top + i as f32 * lh;
            let shown: String = l.chars().take(left).collect();
            left = left.saturating_sub(l.chars().count());
            let c = s.color("color", if boxed { INK } else if i % 2 == 1 && s.has("duo") { YELLOW } else { CREAM });
            if s.has("typed") {
                let x = -g.text_width(l, f, size) / 2.0;
                if !boxed {
                    let font = g.font(f, size);
                    g.c.draw_str(&shown, (x, y), &font, &g.stroke_paint(if g.look.drawn() { CREAM } else { INK }, size * 0.17));
                }
                g.text(&shown, x, y, f, size, c, Align::Left);
                continue;
            }
            // words land one after another
            let words: Vec<&str> = l.split(' ').collect();
            let mut x = -g.text_width(l, f, size) / 2.0;
            let sp = g.text_width(" ", f, size);
            for w in words {
                let ww = g.text_width(w, f, size);
                let k = out_back((s.t - n as f32 * 0.055) / 0.22);
                if k > 0.01 {
                    g.at(x + ww / 2.0, y - size * 0.34, 0.0, k, k, |g| {
                        if boxed {
                            g.text(w, 0.0, size * 0.34, f, size, c, Align::Center);
                        } else {
                            g.outlined(w, 0.0, size * 0.34, f, size, c, s.color("edge", INK), size * 0.19);
                        }
                    });
                }
                x += ww + sp;
                n += 1;
            }
        }
    });
}

fn bubble_size(g: &Pen, s: &State) -> (f32, f32, Vec<String>, f32) {
    let size = s.f("size", 52.0);
    let lines = g.wrap(s.s("text", ""), Face::Title, size, s.f("w", 360.0));
    let w = lines.iter().map(|l| g.text_width(l, Face::Title, size)).fold(0.0, f32::max) + 64.0;
    (w.max(120.0), lines.len() as f32 * size * 1.06 + 50.0, lines, size)
}

fn list(g: &Pen, s: &State) {
    let items: Vec<&str> = s.s("items", "").split('|').collect();
    let w = s.f("w", 330.0);
    let size = 52.0;
    let rowh = 76.0;
    let h = items.len() as f32 * rowh + 120.0;
    let shown = s.f("show", items.len() as f32) as usize;
    g.at(0.0, 0.0, -1.5, 1.0, 1.0, |g| {
        g.shape(&cut_rect(-w, -h / 2.0, w * 2.0, h, 4, 6.0), s.color("box", CREAM));
        g.text(s.s("text", ""), 0.0, -h / 2.0 + 68.0, Face::Title, 56.0, s.color("color", RED), Align::Center);
        g.seg((-w + 30.0, -h / 2.0 + 88.0), (w - 30.0, -h / 2.0 + 88.0), INK, 5.0);
        for (i, it) in items.iter().enumerate().take(shown) {
            let y = -h / 2.0 + 146.0 + i as f32 * rowh;
            let (mark, label) = match it.trim().split_at_checked(1) {
                Some(("+", r)) => ("+", r),
                Some(("-", r)) => ("-", r),
                _ => ("", it.trim()),
            };
            let x = if mark.is_empty() { -w + 40.0 } else { -w + 100.0 };
            match mark {
                "+" => g.line(&curve(&[(-w + 40.0, y - 18.0), (-w + 54.0, y - 2.0), (-w + 80.0, y - 38.0)], false), 0x5a9e4b, 11.0),
                "-" => {
                    g.seg((-w + 42.0, y - 36.0), (-w + 76.0, y - 2.0), RED, 11.0);
                    g.seg((-w + 76.0, y - 36.0), (-w + 42.0, y - 2.0), RED, 11.0);
                }
                _ => {}
            }
            let fit = ((w * 2.0 - (x + w) - 30.0) / g.text_width(label, Face::Hand, size)).min(1.0);
            g.text(label, x, y, Face::Hand, size * fit, INK, Align::Left);
        }
    });
}

fn chart(g: &Pen, s: &State) {
    let items: Vec<(&str, f32)> = s.s("items", "").split(['|', ',']).filter_map(|i| i.split_once(':')).map(|(a, b)| (a.trim(), b.trim().parse().unwrap_or(0.0))).collect();
    let maxv = items.iter().map(|i| i.1).fold(1.0, f32::max);
    g.shape(&cut_rect(-330.0, -330.0, 660.0, 420.0, 5, 6.0), CREAM);
    g.text(s.s("text", ""), 0.0, -270.0, Face::Title, 46.0, INK, Align::Center);
    let n = items.len() as f32;
    let bw = (560.0 / n).min(150.0);
    for (i, (l, v)) in items.iter().enumerate() {
        let x = (i as f32 - (n - 1.0) / 2.0) * (580.0 / n);
        let k = out_back((s.t - 0.15 - i as f32 * 0.14) / 0.45).max(0.0);
        let h = 220.0 * v / maxv * k;
        g.shape(&rect(x - bw * 0.36, 28.0 - h, bw * 0.72, h), [TEAL, RED, YELLOW, BLUE][i % 4]);
        g.text(l, x, 70.0, Face::Hand, 38.0, INK, Align::Center);
        if k > 0.9 && !s.has("nonum") {
            g.text(&format!("{}{}", number(g, *v as i64), s.s("suf", "")), x, 14.0 - h, Face::Title, 38.0, INK, Align::Center);
        }
    }
    g.seg((-300.0, 28.0), (300.0, 28.0), INK, 6.0);
}

fn wheel(g: &Pen, x: f32, y: f32, r: f32, a: f32, spoke: bool) {
    g.shape(&oval(x, y, r, r), 0x3a3338);
    g.shape(&oval(x, y, r * 0.58, r * 0.58), if spoke { 0xd9b27c } else { 0xc9ccd4 });
    for i in 0..if spoke { 4 } else { 2 } {
        let q = a + i as f32 * TAU / if spoke { 8.0 } else { 4.0 };
        g.seg((x + q.cos() * r * 0.54, y + q.sin() * r * 0.54), (x - q.cos() * r * 0.54, y - q.sin() * r * 0.54), INK, 5.0);
    }
}

fn things(g: &Pen, kind: &str, s: &State) -> bool {
    let go = s.speed.abs() > 20.0 || s.has("drive");
    let a = if go { s.t * 13.0 } else { 0.0 };
    let b = if go { (s.t * 26.0).sin() * 4.0 } else { 0.0 };
    match kind {
        "truck" => {
            g.at(0.0, b - 38.0, if go { (s.t * 9.0).sin() * 2.2 } else { 0.0 }, 1.0, 1.0, |g| {
                let c = s.color("color", 0x7a8450);
                g.shape(&rect(-250.0, -96.0, 270.0, 84.0), dark(c, 0.12));
                for i in 0..4 {
                    g.seg((-240.0 + i as f32 * 66.0, -94.0), (-240.0 + i as f32 * 66.0, -14.0), dark(c, 0.4), 5.0);
                }
                g.shape(&svg("M20 -12 L20 -196 L120 -196 L148 -110 L236 -100 C252 -96 254 -40 246 -12 Z"), c);
                g.shape(&svg("M44 -176 L108 -176 L128 -112 L44 -112 Z"), 0xcfeaf0);
                g.shape(&oval(238.0, -70.0, 15.0, 19.0), 0xffe49a);
                g.shape(&rect(-262.0, -20.0, 520.0, 18.0), 0x4b4453);
            });
            wheel(g, -160.0, -42.0, 45.0, a, false);
            wheel(g, 170.0, -42.0, 45.0, a, false);
        }
        "oldcar" => {
            g.at(0.0, b - 40.0, if go { (s.t * 8.0).sin() * 1.8 } else { s.f("tilt", 0.0) }, 1.0, 1.0, |g| {
                let c = s.color("color", 0xa23b52);
                g.shape(&svg("M-210 -20 L-214 -92 C-150 -104 -90 -100 -60 -92 L-44 -20 Z"), c);
                g.shape(&svg("M-60 -20 L-52 -84 L60 -84 L74 -110 L206 -104 C220 -92 220 -40 214 -20 Z"), c);
                g.shape(&svg("M-206 -92 C-216 -150 -196 -172 -176 -170 L-164 -96 Z"), 0x5b3a35);
                g.shape(&rect(-222.0, -26.0, 446.0, 16.0), 0x3a3338);
                g.limb(&poly(&[(66.0, -100.0), (34.0, -150.0)]), 0x3a3338, 7.0);
                g.limb(&poly(&[(12.0, -160.0), (56.0, -142.0)]), 0x3a3338, 7.0);
                g.shape(&oval(214.0, -88.0, 18.0, 20.0), 0xffe49a);
            });
            wheel(g, -146.0, -48.0, 50.0, a, true);
            wheel(g, 146.0, -48.0, 50.0, a, true);
        }
        "taxi" => {
            g.at(0.0, b - 34.0, 0.0, 1.0, 1.0, |g| {
                let c = s.color("color", 0xf4b62f);
                g.shape(&svg("M-150 -92 C-130 -176 -100 -186 0 -186 C80 -186 104 -164 130 -92 Z"), c);
                g.shape(&svg("M-122 -98 C-108 -156 -92 -164 -20 -164 L-20 -98 Z M-2 -98 L-2 -164 C66 -164 82 -150 102 -98 Z"), 0xcfeaf0);
                g.shape(&svg("M-250 -14 C-262 -88 -226 -98 -150 -98 L140 -98 C226 -94 252 -80 250 -14 Z"), c);
                let mut x = -226.0;
                let mut i = 0;
                while x < 220.0 {
                    g.fill(&rect(x, if i % 2 == 0 { -66.0 } else { -54.0 }, 18.0, 12.0), INK);
                    x += 18.0;
                    i += 1;
                }
                g.shape(&rrect(-50.0, -218.0, 92.0, 36.0, 8.0), CREAM);
                g.text("TAXI", -4.0, -190.0, Face::Title, 30.0, INK, Align::Center);
                g.shape(&oval(240.0, -66.0, 13.0, 16.0), 0xfff3c0);
            });
            wheel(g, -150.0, -36.0, 42.0, a, false);
            wheel(g, 152.0, -36.0, 42.0, a, false);
        }
        "gun" => {
            let fire = s.has("fire") && !s.has("jam");
            let kick = if fire { (s.t * 70.0).sin() * 5.0 } else { 0.0 };
            for m in [-1.0, 1.0] {
                g.limb(&poly(&[(40.0, -96.0), (40.0 + m * 48.0, -4.0)]), 0x4b4453, 9.0);
            }
            g.at(-kick, -100.0, -4.0, 1.0, 1.0, |g| {
                g.shape(&svg("M-150 -6 L-100 -16 L-96 14 L-146 36 Z"), 0x8a5a3b);
                g.shape(&rrect(-104.0, -20.0, 96.0, 34.0, 6.0), 0x5d6068);
                g.shape(&rrect(-10.0, -26.0, 160.0, 44.0, 20.0), 0x70747e);
                g.shape(&rect(148.0, -12.0, 34.0, 16.0), 0x3a3338);
                g.shape(&oval(-50.0, -34.0, 52.0, 15.0), 0x4b4d56);
                g.shape(&svg("M-84 14 L-66 14 L-72 50 L-92 48 Z"), 0x8a5a3b);
                if fire {
                    let k = 0.6 + rnd(1, (s.now * 24.0) as u32) * 0.8;
                    let pts: Vec<_> = (0..14).map(|i| { let q = i as f32 / 14.0 * TAU; let r = if i % 2 == 0 { 66.0 } else { 26.0 } * k; (218.0 + q.cos() * r * 1.4, -4.0 + q.sin() * r) }).collect();
                    g.shape(&poly(&pts), YELLOW);
                    g.fill(&oval(212.0, -4.0, 26.0 * k, 15.0 * k), 0xffffff);
                    for i in 0..5 {
                        let q = (s.now * 3.0 + i as f32 / 5.0) % 1.0;
                        g.at(-60.0 - q * 120.0, -50.0 - (q * std::f32::consts::PI).sin() * 130.0 + q * q * 190.0, q * 700.0, 1.0, 1.0, |g| g.shape(&rrect(-9.0, -4.0, 18.0, 8.0, 3.0), 0xf0bd42));
                    }
                }
                if s.has("jam") {
                    for i in 0..3 {
                        let q = (s.now * 0.7 + i as f32 / 3.0) % 1.0;
                        g.filla(&oval(20.0 + q * 24.0, -50.0 - q * 130.0, 20.0 + q * 40.0, 16.0 + q * 32.0), 0x8d8a92, 0.6 * (1.0 - q));
                    }
                }
            });
        }
        "cannon" => {
            g.at(0.0, -70.0, -14.0, 1.0, 1.0, |g| g.shape(&svg("M-90 -34 C-116 -30 -116 30 -90 34 L120 24 L120 -24 Z"), 0x4b4d56));
            wheel(g, 0.0, -44.0, 46.0, 0.0, true);
        }
        _ => return false,
    }
    true
}

fn effects(g: &Pen, kind: &str, s: &State) -> bool {
    let (t, w) = (s.t, s.f("w", 260.0));
    let puff = |n: u32, c: u32, rise: f32, r: f32, al: f32, sp: f32| {
        for i in 0..n {
            let k = (t * sp + i as f32 / n as f32) % 1.0;
            let x = (rnd(s.seed, i) - 0.5) * w + wander(i, t) * 20.0;
            if t * sp + 0.02 > i as f32 / n as f32 || s.track.preset {
                g.filla(&oval(x, -k * rise, r * (0.5 + k), r * 0.8 * (0.5 + k)), c, al * (1.0 - k));
            }
        }
    };
    let (half, high) = if s.tall { (290.0, -860.0) } else { (470.0, -590.0) };
    match kind {
        // the side of a split screen that has to wait
        "dim" => {
            let (prev, k) = s.step("side", 0.22);
            let now = s.s("side", "none");
            for (side, x) in [("l", -2600.0), ("r", 9.0)] {
                let on = |v: &str| if v == side || v == "both" { 1.0 } else { 0.0 };
                let a = lerp(on(prev.unwrap_or("none")), on(now), smooth(k));
                if a > 0.01 {
                    let mut p = Pen::plain(cola(if g.look.drawn() { g.look.paper } else { 0x15101c }, 0.50 * a));
                    p.set_anti_alias(false);
                    g.c.draw_rect(Rect::from_xywh(x, -2400.0, 2591.0, 4200.0), &p);
                }
            }
        }
        // a point for one side
        "point" => {
            let x = if s.s("side", "l") == "l" { -half } else { half };
            let k = out_back(t / 0.28) * (1.0 - in_cubic((t - 1.0) / 0.3));
            if k > 0.02 {
                g.at(x, high - out_cubic(t / 1.2) * 60.0, (t * 5.0).sin() * 6.0, k, k, |g| {
                    let star: Vec<_> = (0..20).map(|i| { let q = i as f32 / 20.0 * TAU; let r = if i % 2 == 0 { 128.0 } else { 92.0 }; (q.cos() * r, q.sin() * r) }).collect();
                    g.shape(&poly(&star), YELLOW);
                    g.outlined("+1", 0.0, 38.0, Face::Title, 110.0, CREAM, INK, 20.0);
                });
            }
        }
        "dust" => puff(14, 0xe9d2a5, 150.0, 84.0, 0.75, 0.9),
        "smoke" => puff(12, 0x6d6a72, 420.0, 90.0, 0.6, 0.45),
        "steam" => puff(9, 0xffffff, 230.0, 46.0, 0.6, 0.5),
        "stink" => {
            for i in 0..4 {
                let k = (t * 0.5 + i as f32 / 4.0) % 1.0;
                let x = (i as f32 - 1.5) * w / 4.0;
                let pts: Vec<_> = (0..7).map(|j| (x + ((j as f32 * 0.9 + t * 3.0).sin()) * 13.0, -k * 130.0 - j as f32 * 18.0)).collect();
                g.linea(&curve(&pts, false), 0x7d9a34, 10.0, (k * std::f32::consts::PI).sin());
            }
        }
        "fire" => {
            for (c, k, sd) in [(RED, 1.0, 0u32), (0xf28c38, 0.74, 9), (YELLOW, 0.46, 18)] {
                let n = 7;
                let mut pts = vec![(-w / 2.0 * k, 0.0)];
                for i in 0..n {
                    let x = (i as f32 / (n - 1) as f32 - 0.5) * w * k;
                    let h = (90.0 + rnd(sd, i) * 130.0 + (t * 9.0 + i as f32 * 1.7 + sd as f32).sin() * 26.0) * k * s.f("h", 1.0) * (1.0 - (x / (w * k)).abs() * 1.1).max(0.25);
                    pts.push((x - w * 0.05 * k, -h * 0.35));
                    pts.push((x + (t * 7.0 + i as f32).sin() * 7.0, -h * 1.5));
                }
                pts.push((w / 2.0 * k, 0.0));
                let p = curve(&pts, true);
                if k == 1.0 { g.shape(&p, c) } else { g.fill(&p, c) }
            }
        }
        "confetti" | "money" => {
            let v = if s.tall { (1080.0, 1900.0) } else { (1920.0, 1080.0) };
            for i in 0..if kind == "money" { 24 } else { 60 } {
                let sp = 0.32 + rnd(s.seed + 1, i) * 0.3;
                let k = t * sp - rnd(s.seed + 3, i) * 0.6;
                if !(0.0..1.15).contains(&k) && !s.has("loop") {
                    continue;
                }
                let k = if s.has("loop") { k.rem_euclid(1.15) } else { k };
                let x = (rnd(s.seed + 2, i) - 0.5) * v.0 + (t * 3.0 + i as f32).sin() * 26.0;
                g.at(x, -v.1 * 0.72 + k * v.1, t * 200.0 * (rnd(5, i) - 0.5), 1.0, (t * 7.0 + i as f32).cos().abs().max(0.2), |g| {
                    if kind == "money" {
                        g.shape(&rect(-44.0, -22.0, 88.0, 44.0), 0x8fbf72);
                        g.shape(&oval(0.0, 0.0, 14.0, 14.0), 0xd6eac2);
                    } else {
                        g.fill(&rect(-11.0, -8.0, 22.0, 16.0), [RED, YELLOW, TEAL, BLUE, 0xf29ca3][i as usize % 5]);
                    }
                });
            }
        }
        "bang" => {
            let k = out_back(t / 0.16) * if t > 0.45 && !s.has("stay") { (1.0 - (t - 0.45) / 0.15).max(0.0) } else { 1.0 };
            for (r, c) in [(1.0, RED), (0.72, 0xf28c38), (0.45, YELLOW)] {
                let pts: Vec<_> = (0..22).map(|i| { let q = i as f32 / 22.0 * TAU; let r = w * 0.75 * r * k * if i % 2 == 0 { 1.0 + rnd(3, i) * 0.3 } else { 0.62 }; (q.cos() * r, -w * 0.3 + q.sin() * r * 0.85) }).collect();
                if r == 1.0 { g.shape(&poly(&pts), c) } else { g.fill(&poly(&pts), c) }
            }
            let x = s.s("text", "");
            if !x.is_empty() {
                g.at(0.0, -w * 0.3, -6.0, k, k, |g| g.outlined(x, 0.0, 40.0, Face::Comic, s.f("size", 120.0), CREAM, INK, 22.0));
            }
        }
        "stars" => {
            for i in 0..5 {
                let q = t * 3.4 + i as f32 / 5.0 * TAU;
                let p: Vec<_> = (0..10).map(|j| { let a = j as f32 / 10.0 * TAU - TAU / 4.0; let r = if j % 2 == 0 { 20.0 } else { 9.0 }; (q.cos() * w * 0.45 + a.cos() * r, q.sin() * w * 0.14 + a.sin() * r) }).collect();
                g.shape(&poly(&p), YELLOW);
            }
        }
        "hearts" => {
            for i in 0..5 {
                let k = (t * 0.5 + i as f32 / 5.0) % 1.0;
                g.with_alpha(1.0 - k, |g| g.at((rnd(s.seed, i) - 0.5) * w, -k * 200.0, 0.0, 1.0, 1.0, |g| g.shape(&svg("M0 14 C-34 -10 -18 -34 0 -16 C18 -34 34 -10 0 14 Z"), RED)));
            }
        }
        "notes" => {
            for i in 0..4 {
                let k = (t * 0.45 + i as f32 / 4.0) % 1.0;
                g.with_alpha((1.0 - k) * (k * 5.0).min(1.0), |g| {
                    g.at((rnd(s.seed, i) - 0.5) * w + (t * 3.0 + i as f32).sin() * 12.0, -k * 190.0, (t * 3.0).sin() * 10.0, 1.0, 1.0, |g| {
                        g.shape(&oval(-10.0, 0.0, 13.0, 10.0), INK);
                        g.seg((1.0, 0.0), (1.0, -46.0), INK, 6.0);
                        g.seg((1.0, -46.0), (20.0, -34.0), INK, 8.0);
                    })
                });
            }
        }
        "flies" => {
            for i in 0..5 {
                let (x, y) = (wander(i * 7 + 1, t * 1.7) * w * 0.6, wander(i * 7 + 2, t * 1.9) * w * 0.4);
                let b = (t * 60.0 + i as f32).sin() * 5.0;
                g.fill(&oval(x - 6.0, y - 6.0 + b, 7.0, 4.0), 0xcfe6f2);
                g.fill(&oval(x + 6.0, y - 6.0 - b, 7.0, 4.0), 0xcfe6f2);
                g.fill(&oval(x, y, 6.0, 7.0), INK);
            }
        }
        "sparks" => {
            for i in 0..12 {
                let k = (t * 2.2 + rnd(s.seed, i)) % 1.0;
                let q = rnd(s.seed + 1, i) * TAU;
                let r = k * w * 0.6;
                g.linea(&poly(&[(q.cos() * r, q.sin() * r), (q.cos() * (r + 24.0), q.sin() * (r + 24.0))]), YELLOW, 7.0, 1.0 - k);
            }
        }
        "speed" => {
            for i in 0..9 {
                let k = (t * 3.0 + rnd(s.seed, i)) % 1.0;
                let y = -rnd(s.seed + 1, i) * 420.0;
                let x = w * (0.5 - k * 1.6);
                g.linea(&poly(&[(x, y), (x - 130.0, y)]), CREAM, 8.0, (k * std::f32::consts::PI).sin());
            }
        }
        "arrow" => {
            let k = out_back(t / 0.3);
            let b = (t * 5.0).sin() * 10.0;
            g.at(0.0, 0.0, s.f("rot", 90.0), k, k, |g| g.shape(&svg("M-90 -20 L20 -20 L20 -56 L92 0 L20 56 L20 20 L-90 20 Z").with_offset((b, 0.0)), s.color("color", RED)));
        }
        "ring" => {
            let k = out_cubic(t / 0.35);
            let n = (40.0 * k) as i32;
            let pts: Vec<_> = (0..=n.max(2)).map(|i| { let q = i as f32 / 40.0 * TAU * 1.05 - 1.2; (q.cos() * w * (0.5 + i as f32 * 0.0012), q.sin() * w * s.f("h", 0.4)) }).collect();
            g.line(&curve(&pts, false), CREAM, 21.0);
            g.line(&curve(&pts, false), s.color("color", RED), 12.0);
        }
        "cross" => {
            let (a, b) = (clamp01(t / 0.12), clamp01((t - 0.12) / 0.12));
            let r = w * 0.4;
            for (k, m) in [(a, 1.0), (b, -1.0)] {
                if k > 0.0 {
                    let p = poly(&[(-r * m, -r), (-r * m + 2.0 * r * m * k, -r + 2.0 * r * k)]);
                    g.line(&p, CREAM, 46.0);
                    g.line(&p, RED, 32.0);
                }
            }
        }
        "check" => {
            let k = out_cubic(t / 0.25);
            let r = w * 0.4;
            let p = poly(&[(-r, 0.0), (-r * 0.3, r * 0.7), (-r * 0.3 + r * 1.3 * k, r * 0.7 - r * 1.5 * k)]);
            let mut b = skia_safe::PathBuilder::new();
            b.move_to((-r, 0.0)).line_to((-r * 0.3, r * 0.7)).line_to((-r * 0.3 + r * 1.3 * k, r * 0.7 - r * 1.5 * k));
            let _ = p;
            let p = b.detach();
            g.line(&p, CREAM, 46.0);
            g.line(&p, 0x5a9e4b, 32.0);
        }
        "question" => {
            for i in 0..3 {
                let k = out_back((t - i as f32 * 0.12) / 0.25).max(0.0);
                let x = (i as f32 - 1.0) * 78.0;
                g.at(x, (t * 3.0 + i as f32).sin() * 8.0 - if i == 1 { 34.0 } else { 0.0 }, (i as f32 - 1.0) * 14.0, k, k, |g| g.outlined("?", 0.0, 36.0, Face::Title, 130.0, YELLOW, INK, 20.0));
            }
        }
        _ => return false,
    }
    let _ = Rect::new_empty();
    true
}
