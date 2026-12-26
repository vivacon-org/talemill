//! A round soft creature: all head, with short legs and long arms. "wear=creature top=<coat> trim=<ears>".
//! It has the poses, faces and hats of people, so it can be the same friend in every video of a channel.
use crate::gfx::*;
use crate::person::{blend, head, joint, pose};
use crate::stage::State;

type P = (f32, f32);

/// The head of a person at this size is the whole body.
const BIG: f32 = 1.72;

/// Draws it with the feet at the origin, about 370 tall.
pub fn draw(g: &Pen, s: &State) {
    let moving = s.speed.abs() > 40.0;
    let own = if moving { if s.speed.abs() > 420.0 { "run" } else { "walk" } } else { "stand" };
    let cur = s.s("pose", own).to_string();
    let (prev, k) = s.step("pose", 0.26);
    let mut p = pose(&cur, s.t, s.seed);
    if k < 1.0 {
        p = blend(pose(prev.unwrap_or("stand"), s.t, s.seed), p, out_back(k));
    }
    let face = s.s("face", "neutral").to_string();
    let coat = s.color("top", 0x3fa7a0);
    let coat = if face == "sick" { mix(coat, 0x9cc46a, 0.55) } else { coat };
    let (paw, ear) = (dark(coat, 0.35), s.color("trim", CREAM));
    let low = p.dy.min(26.0);
    g.at(p.rot / -88.0 * 185.0, low, p.rot, 1.0, 1.0, |g| {
        for (m, f) in [(-1.0f32, p.fl), (1.0, p.fr)] {
            let foot = (f.0 * 1.3 + m * 16.0, f.1 - low - 13.0);
            g.limb(&curve(&[(m * 48.0, -86.0), (m * 54.0, -46.0), foot], false), coat, 38.0);
            g.shape(&oval(foot.0 + 8.0, foot.1 + 2.0, 32.0, 15.0), paw);
        }
        g.at(0.0, -60.0, p.lean * 0.7, 1.0, 1.0, |g| {
            // hands of people reach from a narrow chest: this one is wide and low
            let to = |h: P, m: f32| (h.0 + m * 78.0, h.1 + 118.0);
            let arm = |g: &Pen, m: f32, h: P, side: f32| {
                let (e, end) = joint((m * 128.0, -92.0), to(h, m), 74.0, 72.0, side);
                g.limb(&curve(&[(m * 128.0, -92.0), e, end], false), coat, 30.0);
                end
            };
            let hand = |g: &Pen, at: P| g.shape(&oval(at.0, at.1, 21.0, 21.0), paw);
            let near = matches!(cur.as_str(), "cross" | "carry" | "write" | "think" | "reach");
            if !near {
                let at = arm(g, -1.0, p.hl, p.el);
                hand(g, at);
            }
            for m in [-1.0f32, 1.0] {
                g.at(m * 96.0, -268.0, m * 24.0 + p.tilt, 1.0, 1.0, |g| {
                    g.shape(&oval(0.0, 0.0, 33.0, 42.0), coat);
                    g.fill(&oval(0.0, 4.0, 17.0, 25.0), ear);
                });
            }
            g.at(0.0, -8.0, p.tilt * 0.8, BIG, BIG, |g| head(g, s, &face, coat));
            if s.s("hat", "0") == "0" {
                let w = (s.now * 1.7 * std::f32::consts::TAU * 0.3).sin() * 5.0;
                for (x, h) in [(-20.0f32, 34.0f32), (4.0, 50.0), (26.0, 32.0)] {
                    g.limb(&curve(&[(x * 0.4, -302.0), (x * 0.8, -312.0 - h * 0.4), (x * 1.5 + w, -308.0 - h)], false), coat, 12.0);
                }
            }
            if near {
                let at = arm(g, -1.0, p.hl, p.el);
                hand(g, at);
            }
            let at = arm(g, 1.0, p.hr, p.er);
            let hold = s.s("hold", "").to_string();
            if !hold.is_empty() && hold != "0" {
                let k = s.f("holds", 0.5);
                g.at(at.0, at.1, s.f("holdrot", 0.0), k, k, |g| g.pack.held(g, &hold, s));
            }
            hand(g, at);
        });
    });
}
