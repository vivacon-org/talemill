//! The quiz card: a question, up to three answers, a clock, and the solution.
use crate::gfx::*;
use crate::stage::State;

const W: f32 = 940.0;
const ROW: f32 = 112.0;
const GAP: f32 = 18.0;
const SIZE: f32 = 60.0;

fn question(g: &Pen, s: &State) -> Vec<String> {
    g.wrap(s.s("q", ""), Face::Title, SIZE, W - 130.0)
}

fn answers<'a>(s: &'a State) -> Vec<&'a str> {
    ["a", "b", "c"].iter().map(|k| s.s(k, "")).filter(|t| !t.is_empty()).collect()
}

/// Half the width and half the height.
pub fn extent(g: &Pen, s: &State) -> (f32, f32) {
    let h = question(g, s).len() as f32 * SIZE * 1.12 + 86.0 + answers(s).len() as f32 * (ROW + GAP) + 58.0;
    (W / 2.0, h / 2.0)
}

pub fn draw(g: &Pen, s: &State) {
    let (hw, hh) = extent(g, s);
    let lines = question(g, s);
    let top = -hh;
    let pop = out_back(s.t / 0.3);
    let qh = lines.len() as f32 * SIZE * 1.12 + 60.0;
    g.at(0.0, top + qh / 2.0, 0.0, pop.max(0.02), pop.max(0.02), |g| {
        g.shape(&rrect(-hw, -qh / 2.0, W, qh, 34.0), 0xfffaf0);
        for (i, l) in lines.iter().enumerate() {
            g.text(l, 0.0, -qh / 2.0 + 30.0 + SIZE * 0.86 + i as f32 * SIZE * 1.12, Face::Title, SIZE, INK, Align::Center);
        }
        let n = s.s("n", "");
        if !n.is_empty() {
            g.shape(&oval(-hw + 14.0, -qh / 2.0 + 10.0, 44.0, 44.0), RED);
            g.outlined(n, -hw + 14.0, -qh / 2.0 + 28.0, Face::Title, 54.0, 0xffffff, INK, 8.0);
        }
    });
    let shown = s.f("opt", 0.0) as usize;
    let right = s.f("show", 0.0) as usize;
    let since = s.now - s.since("show");
    for (i, a) in answers(s).iter().enumerate() {
        let y = top + qh + 26.0 + i as f32 * (ROW + GAP);
        let c = [TEAL, 0xf28c38, 0x7d5ba6][i % 3];
        let open = i < shown;
        let here = clamp01((s.t - 0.1 - i as f32 * 0.07) / 0.2);
        let won = right == i + 1;
        let lost = right > 0 && !won;
        let pulse = if won { 1.0 + 0.05 * (since * 9.0).sin().abs() * (1.0 - since / 1.6).max(0.0) } else { 1.0 };
        let fade = if lost { 1.0 - 0.62 * clamp01(since / 0.25) } else { here };
        g.with_alpha(fade, |g| {
            g.at(0.0, y + ROW / 2.0, 0.0, pulse, pulse, |g| {
                g.shape(&rrect(-hw + 34.0, -ROW / 2.0, W - 68.0, ROW, 30.0), if won { 0x7cc36a } else { 0xfffaf0 });
                g.shape(&oval(-hw + 98.0, 0.0, 40.0, 40.0), c);
                g.outlined(["A", "B", "C"][i], -hw + 98.0, 18.0, Face::Title, 52.0, 0xffffff, INK, 8.0);
                if open {
                    let max = W - 290.0;
                    let k = (max / g.text_width(a, Face::Title, 54.0)).min(1.0);
                    g.text(a, -hw + 164.0, 19.0 * k.max(0.7), Face::Title, 54.0 * k, INK, Align::Left);
                }
                if won {
                    let k = out_back(since / 0.3);
                    g.at(hw - 104.0, 0.0, 0.0, k, k, |g| g.line(&curve(&[(-32.0, 2.0), (-10.0, 26.0), (36.0, -32.0)], false), INK, 15.0));
                }
            });
        });
    }
    // the clock runs while people think
    let secs = s.f("go", 0.0);
    if secs > 0.0 && right == 0 {
        let left = (1.0 - (s.now - s.since("go")) / secs).clamp(0.0, 1.0);
        let y = hh - 34.0;
        g.shape(&rrect(-hw + 34.0, y - 15.0, W - 68.0, 30.0, 15.0), 0xfffaf0);
        if left > 0.02 {
            g.fill(&rrect(-hw + 40.0, y - 9.0, (W - 80.0) * left, 18.0, 9.0), if left > 0.4 { 0x5a9e4b } else { RED });
        }
    }
}
