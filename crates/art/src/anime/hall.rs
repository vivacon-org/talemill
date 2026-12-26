//! Rooms with a depth: a back wall, two side walls, a floor that runs away from us, and light that
//! falls through the windows on the left. Every kind of room has its own furniture.
use super::air::Air;
use super::ink::*;
use crate::backgrounds::Set;
use crate::gfx::{lerp, mix, oval, rect, rnd, rrect, svg};
use skia_safe::{BlendMode, Canvas, Rect};

const NEAR: f32 = 2400.0;
/// Where the back wall stands, behind the people.
const BACK: f32 = 3900.0;
const HZ: f32 = -236.0;

#[derive(Clone, Copy, PartialEq)]
enum Floor {
    Boards,
    Tiles,
    Marble,
}

pub fn draw(c: &Canvas, s: &Set, a: &Air) {
    let kind = s.s("style");
    let v = s.v;
    let (wall, low, floor, how) = match kind {
        "lab" => (0xd8e6e8, 0x9cb8c0, 0xb4c0c8, Floor::Tiles),
        "office" => (0xe4d8b8, 0x9a7858, 0xa87c58, Floor::Boards),
        "palace" => (0xb84a54, 0xe8d8bc, 0xe4d4bc, Floor::Marble),
        "attic" => (0xd8b48c, 0xb08660, 0xa87850, Floor::Boards),
        "bedroom" => (0x9cb4cc, 0xe8e0d4, 0xb08860, Floor::Boards),
        "kitchen" => (0xf4e4bc, 0xf0ece0, 0xd49a78, Floor::Tiles),
        "shop" => (0x88b0a0, 0x9a7450, 0xa87c54, Floor::Boards),
        "living" => (0xf0c49c, 0xf4e8d8, 0xb08058, Floor::Boards),
        "bath" => (0xc4e4e8, 0xf0f4f4, 0xdce4e4, Floor::Tiles),
        "cafe" => (0xb8685c, 0x7a4c3c, 0x8a5c44, Floor::Boards),
        "class" => (0xf0e8c8, 0xb88c60, 0xb8885c, Floor::Boards),
        "hotel" => (0x4a7a70, 0x7a4a34, 0xe8dcc8, Floor::Marble),
        _ => (0xf0dcb4, 0xd0a878, 0xb08860, Floor::Boards),
    };
    let (wall, floor) = (s.c("wall", wall), s.c("floor", floor));
    // indoors the evening is lamp light, not blue
    let light = if a.night { 0x9a94c8 } else if a.storm || a.rain { 0xc4c8dc } else { mix(a.light, 0xffffff, 0.45) };
    let on = |k: u32| under(k, light);
    let wide = if s.tall { 1080.0 } else { 1900.0 };
    let high = if s.tall { 3300.0 } else { 3000.0 };
    let z = |d: f32| 1.0 + d / NEAR;
    let pr = |x: f32, y: f32, d: f32| -> P { (x / z(d) + s.cam * (1.0 - 1.0 / z(d)), HZ + (-HZ - y) / z(d)) };
    let quad = |x0: f32, y0: f32, d0: f32, x1: f32, y1: f32, d1: f32| poly(&[pr(x0, y0, d0), pr(x0, y1, d0), pr(x1, y1, d1), pr(x1, y0, d1)]);
    let front = -NEAR * if s.tall { 0.81 } else { 0.62 };
    // ---- floor ----
    let near_y = v.bottom.max(200.0);
    let far_y = pr(0.0, 0.0, BACK).1;
    c.draw_rect(Rect::from_ltrb(v.left - 10.0, far_y - 4.0, v.right + 10.0, v.bottom + 10.0), &down(far_y, near_y, &[(0.0, mix(on(floor), 0xffffff, 0.16), 1.0), (1.0, times(on(floor), 0.80), 1.0)]));
    let seam = times(on(floor), 0.68);
    match how {
        Floor::Boards => {
            for i in -16..=16 {
                let x = (i as f32 + 0.5) * 230.0;
                c.draw_path(&poly(&[pr(x - 5.0, 0.0, front), pr(x + 5.0, 0.0, front), pr(x + 5.0, 0.0, BACK), pr(x - 5.0, 0.0, BACK)]), &fill(seam, 0.75));
                for q in 0..4 {
                    let d = lerp(front, BACK, (q as f32 + rnd(801, (i + 40) as u32 * 4 + q)) / 4.0);
                    c.draw_line(pr(x, 0.0, d), pr(x + 230.0, 0.0, d), &line(seam, 0.7, 3.4 / z(d)));
                }
                if rnd(802, (i + 40) as u32) > 0.6 {
                    c.draw_path(&poly(&[pr(x, 0.0, front), pr(x + 230.0, 0.0, front), pr(x + 230.0, 0.0, BACK), pr(x, 0.0, BACK)]), &fill(seam, 0.16));
                }
            }
        }
        Floor::Tiles | Floor::Marble => {
            let size = if how == Floor::Marble { 620.0 } else { 420.0 };
            let mut d = front;
            let mut r = 0;
            while d < BACK {
                for i in -8..8 {
                    if (i + r) % 2 == 0 {
                        let x = (i as f32 + 0.5) * size;
                        c.draw_path(&poly(&[pr(x, 0.0, d), pr(x + size, 0.0, d), pr(x + size, 0.0, (d + size).min(BACK)), pr(x, 0.0, (d + size).min(BACK))]), &fill(seam, if how == Floor::Marble { 0.42 } else { 0.24 }));
                    }
                }
                d += size;
                r += 1;
            }
        }
    }
    // ---- walls ----
    let back = quad(-wide, 0.0, BACK, wide, high, BACK);
    c.draw_path(&back, &between(pr(-wide, high, BACK), pr(wide, 0.0, BACK), &[(0.0, mix(on(wall), 0xfff4d8, if a.night { 0.05 } else { 0.34 }), 1.0), (0.55, on(wall), 1.0), (1.0, mix(times(on(wall), 0.80), 0x6a5a9c, 0.16), 1.0)]));
    let dark_wall = mix(times(on(wall), 0.70), 0x54488c, 0.26);
    let lit_wall = mix(times(on(wall), 0.84), 0x6a5a9c, 0.16);
    c.draw_path(&quad(-wide, 0.0, front, -wide, high, BACK), &fill(dark_wall, 1.0));
    c.draw_path(&quad(wide, 0.0, front, wide, high, BACK), &fill(lit_wall, 1.0));
    c.draw_path(&poly(&[pr(-wide, high, front), pr(wide, high, front), pr(wide, high, BACK), pr(-wide, high, BACK)]), &fill(mix(times(on(0xf0e8dc), 0.78), 0x6a5a9c, 0.2), 1.0));
    // wood or tiles on the lower part
    let skirt = if matches!(kind, "bath" | "kitchen" | "lab") { 1250.0 } else { 800.0 };
    let l = on(low);
    c.draw_path(&quad(-wide, 0.0, BACK, wide, skirt, BACK), &between(pr(-wide, 0.0, BACK), pr(wide, 0.0, BACK), &[(0.0, mix(l, 0xffffff, 0.12), 1.0), (1.0, mix(times(l, 0.84), 0x6a5a9c, 0.12), 1.0)]));
    c.draw_path(&quad(-wide, 0.0, front, -wide, skirt, BACK), &fill(mix(times(l, 0.66), 0x54488c, 0.26), 1.0));
    c.draw_path(&quad(wide, 0.0, front, wide, skirt, BACK), &fill(mix(times(l, 0.80), 0x6a5a9c, 0.16), 1.0));
    let ink_ = mix(times(l, 0.40), 0x2a2048, 0.4);
    if skirt > 1000.0 {
        for i in 0..=22 {
            let x = lerp(-wide, wide, i as f32 / 22.0);
            c.draw_line(pr(x, 0.0, BACK), pr(x, skirt, BACK), &line(ink_, 0.28, 1.6));
        }
        for i in 1..7 {
            let y = skirt * i as f32 / 7.0;
            c.draw_line(pr(-wide, y, BACK), pr(wide, y, BACK), &line(ink_, 0.28, 1.6));
            for m in [-1.0f32, 1.0] {
                c.draw_line(pr(m * wide, y, front), pr(m * wide, y, BACK), &line(ink_, 0.28, 1.6));
            }
        }
    } else {
        let n = if s.tall { 6 } else { 10 };
        for i in 0..n {
            let (x0, x1) = (lerp(-wide, wide, (i as f32 + 0.14) / n as f32), lerp(-wide, wide, (i as f32 + 0.86) / n as f32));
            c.draw_path(&quad(x0, 170.0, BACK, x1, skirt - 130.0, BACK), &line(ink_, 0.45, 2.0));
        }
        for m in [-1.0f32, 1.0] {
            for i in 0..6 {
                let (d0, d1) = (lerp(front, BACK, (i as f32 + 0.12) / 6.0), lerp(front, BACK, (i as f32 + 0.88) / 6.0));
                c.draw_path(&quad(m * wide, 170.0, d0, m * wide, skirt - 130.0, d1), &line(ink_, 0.45, 2.4));
            }
        }
    }
    let rail = |y: f32, h: f32, k: u32| {
        for (x0, d0, x1, d1, t) in [(-wide, front, -wide, BACK, 0.72f32), (wide, front, wide, BACK, 0.86), (-wide, BACK, wide, BACK, 1.0)] {
            let p = quad(x0, y, d0, x1, y + h, d1);
            c.draw_path(&p, &fill(times(k, t), 1.0));
            c.draw_path(&p, &line(ink_, 0.7, 1.6));
        }
    };
    rail(skirt, 60.0, mix(l, 0xffffff, 0.18));
    rail(0.0, 90.0, times(l, 0.80));
    rail(high - 110.0, 110.0, mix(on(wall), 0xffffff, 0.35));
    // ---- windows on the left, and what the light makes of them ----
    let day = !(a.night || a.storm || a.rain);
    let holes: &[(f32, f32)] = if s.has("nowindow") { &[] } else if kind == "attic" { &[(1500.0, 2500.0)] } else { &[(350.0, 1500.0), (2050.0, 3200.0)] };
    let (y0, y1) = (980.0, if s.tall { 2700.0 } else { 2560.0 });
    let frame = on(if matches!(kind, "office" | "attic" | "class" | "shop" | "cafe" | "hotel") { 0x8a6044 } else { 0xf4ecdc });
    let sky = if a.night { 0x24386c } else { mix(a.mid, a.low, 0.4) };
    for (d0, d1) in holes {
        c.draw_path(&quad(-wide, y0 - 90.0, d0 - 90.0, -wide, y1 + 90.0, d1 + 90.0), &fill(times(frame, 0.78), 1.0));
        let pane = quad(-wide, y0, *d0, -wide, y1, *d1);
        c.draw_path(&pane, &down(pr(-wide, y1, *d0).1, pr(-wide, y0, *d0).1, &[(0.0, sky, 1.0), (1.0, mix(a.low, 0xffffff, if a.night { 0.0 } else { 0.5 }), 1.0)]));
        inside(c, &pane, |c| {
            for i in 0..5 {
                let q = pr(-wide, y0 + 120.0 + 500.0 * rnd(811, i), lerp(*d0, *d1, rnd(812, i)));
                c.draw_circle(q, 34.0 + 30.0 * rnd(813, i), &fill(if a.night { 0x1c2c50 } else { mix(0x74b06c, a.low, 0.3) }, 1.0));
            }
        });
        let w = 60.0 / z((d0 + d1) / 2.0);
        let m = (d0 + d1) / 2.0;
        c.draw_line(pr(-wide, y0, m), pr(-wide, y1, m), &line(times(frame, 0.78), 1.0, w));
        for f in [0.36f32, 0.68] {
            c.draw_line(pr(-wide, lerp(y0, y1, f), *d0), pr(-wide, lerp(y0, y1, f), *d1), &line(times(frame, 0.78), 1.0, w * 0.8));
        }
        c.draw_path(&pane, &line(ink_, 0.9, 2.4));
        if matches!(kind, "living" | "bedroom" | "palace" | "" | "hotel" | "cafe") {
            let cloth = Tone::of(on(s.c("curtain", match kind { "palace" => 0xd8a84c, "bedroom" => 0x6a88b4, "hotel" => 0x9a2c38, _ => 0xd86a58 })));
            for (e0, e1) in [(d0 - 330.0, d0 + 130.0), (d1 - 130.0, d1 + 250.0)] {
                c.draw_path(&quad(-wide + 40.0, y0 - 420.0, e0, -wide + 40.0, y1 + 150.0, e1), &fill(cloth.dark, 1.0));
                for i in 0..3 {
                    let e = lerp(e0, e1, 0.2 + 0.3 * i as f32);
                    c.draw_line(pr(-wide + 40.0, y0 - 420.0, e), pr(-wide + 40.0, y1 + 140.0, e), &line(cloth.base, 1.0, 30.0 / z(e)));
                }
            }
        }
    }
    // ---- what belongs to this room ----
    let k = 1.0 / z(BACK);
    let foot = pr(0.0, 0.0, BACK);
    let to = |x: f32| if s.tall { x * 0.60 } else { x };
    let old = s.s("furnished") == "old";
    at(c, foot.0, foot.1, 0.0, k, k, |c| furnish(&Room { c, s, light, a, old }, kind, &to));
    // ---- light ----
    let (col, strong) = if a.night { (0x9ab8ff, 0.40) } else if day { (0xfff0c4, 1.0) } else { (0xdce4ff, 0.35) };
    for (i, (d0, d1)) in holes.iter().enumerate() {
        let run = if s.tall { 1150.0 } else { 1900.0 };
        // the window as a shape of light on the floor
        for (u0, u1) in [(0.03f32, 0.47f32), (0.53, 0.97)] {
            for (w0, w1) in [(0.0f32, 0.33f32), (0.39, 0.66), (0.72, 1.0)] {
                let q = |u: f32, w: f32| pr(-wide + run * (0.42 + 0.62 * w), 0.0, lerp(*d0, *d1, u) - 700.0 * w - 300.0);
                let mut p = fill(col, 0.50 * strong);
                p.set_blend_mode(BlendMode::Screen).set_mask_filter(skia_safe::MaskFilter::blur(skia_safe::BlurStyle::Normal, 2.0, None));
                c.draw_path(&poly(&[q(u0, w0), q(u1, w0), q(u1, w1), q(u0, w1)]), &p);
            }
        }
        let (a0, a1, b0, b1) = (pr(-wide, y1, *d0), pr(-wide, y1, *d1), pr(-wide + run * 1.04, 0.0, d0 - 1000.0), pr(-wide + run * 1.04, 0.0, d1 - 1000.0));
        let (e0, e1) = (pr(-wide, y0, *d0), pr(-wide + run * 0.42, 0.0, d0 - 300.0));
        let mut p = between(a1, b0, &[(0.0, col, 0.34 * strong), (0.7, col, 0.13 * strong), (1.0, col, 0.02)]);
        p.set_blend_mode(BlendMode::Screen).set_mask_filter(skia_safe::MaskFilter::blur(skia_safe::BlurStyle::Normal, 12.0, None));
        c.draw_path(&poly(&[a0, a1, b1, b0, e1, e0]), &p);
        for q in 0..12 {
            let j = i as u32 * 40 + q;
            let f = (rnd(821, j) + s.t * 0.02) % 1.0;
            let at_ = (lerp(a0.0, b0.0, rnd(822, j)) + (s.t * 0.5 + j as f32).sin() * 12.0, lerp(a1.1, b0.1, f));
            c.draw_circle(at_, 1.5 + 2.0 * rnd(823, j), &fill(col, 0.5 * strong));
        }
    }
    let mut p = down(-60.0, near_y, &[(0.0, 0x2a2458, 0.0), (1.0, 0x2a2458, 0.50)]);
    p.set_blend_mode(BlendMode::Multiply);
    c.draw_rect(Rect::from_ltrb(v.left, -60.0, v.right, v.bottom), &p);
}

struct Room<'a> {
    c: &'a Canvas,
    s: &'a Set<'a>,
    light: u32,
    a: &'a Air,
    old: bool,
}
impl Room<'_> {
    fn t(&self, c: u32) -> Tone {
        Tone::of(under(c, self.light))
    }
    /// A box by its left edge, its foot, its width and height.
    fn block(&self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        cel(self.c, &rrect(x, y - h, w, h, 14.0), &self.t(c), 9.0, 34.0);
    }
    fn shelf(&self, x: f32, w: f32, h: f32, rows: u32, seed: u32, bottles: bool, c: u32) {
        self.block(x - w / 2.0, 0.0, w, h, c);
        let step = (h - 120.0) / rows as f32;
        for r in 0..rows {
            let y = -60.0 - r as f32 * step;
            self.c.draw_path(&rect(x - w / 2.0 + 50.0, y - step + 40.0, w - 100.0, step - 40.0), &fill(self.t(times(c, 0.52)).base, 1.0));
            let mut bx = x - w / 2.0 + 64.0;
            let mut i = r * 40;
            while bx < x + w / 2.0 - 110.0 {
                let k = [0xc84c44, 0x3f7c8c, 0xe0b04c, 0x5c8c5c, 0x7a5a94, 0xe8dcc0, 0x3c4c74][(rnd(seed, i) * 7.0) as usize % 7];
                let (bw, bh) = if bottles { (70.0, (step - 110.0) * (0.55 + 0.4 * rnd(seed + 1, i))) } else { (34.0 + 40.0 * rnd(seed + 2, i), (step - 80.0) * (0.66 + 0.32 * rnd(seed + 1, i))) };
                let t = self.t(k);
                if bottles {
                    cel(self.c, &rrect(bx, y - bh, bw, bh, 18.0), &t, 5.0, 16.0);
                    self.c.draw_path(&rect(bx + 22.0, y - bh - 34.0, 26.0, 40.0), &fill(self.t(0xa88a68).base, 1.0));
                    self.c.draw_path(&rect(bx + 10.0, y - bh * 0.62, bw - 20.0, bh * 0.3), &fill(self.t(0xf8f0dc).base, 1.0));
                } else {
                    cel(self.c, &rect(bx, y - bh, bw, bh), &t, 4.0, 10.0);
                }
                bx += bw + if bottles { 34.0 } else if rnd(seed + 3, i) > 0.86 { 60.0 } else { 3.0 };
                i += 1;
            }
        }
    }
    fn picture(&self, x: f32, y: f32, w: f32, h: f32, seed: u32) {
        cel(self.c, &rect(x - w / 2.0 - 34.0, y - 34.0, w + 68.0, h + 68.0), &self.t(0xc89a50), 8.0, 16.0);
        let r = rect(x - w / 2.0, y, w, h);
        self.c.draw_path(&r, &down(y, y + h, &[(0.0, under(0x8cc0dc, self.light), 1.0), (1.0, under(0xf4e4c0, self.light), 1.0)]));
        inside(self.c, &r, |c| {
            for i in 0..3 {
                let q = y + h * (0.55 + 0.16 * i as f32);
                c.draw_path(&blob(&[(x - w, q + h), (x - w * 0.5, q), (x - w * 0.1 + 80.0 * rnd(seed, i), q - h * 0.14), (x + w * 0.5, q + 10.0), (x + w, q + h)]), &fill(under([0x7aa088, 0x5c8c64, 0x3f6c54][i as usize], self.light), 1.0));
            }
        });
    }
    fn plant(&self, x: f32, k: f32) {
        at(self.c, x, 0.0, 0.0, k, k, |c| {
            let g = self.t(0x4e8c54);
            for i in 0..11 {
                let a = (i as f32 - 5.0) * 0.27;
                let sway = (self.s.t * 0.8 + i as f32).sin() * 8.0;
                let r = 430.0 + 160.0 * rnd(831, i);
                let end = (a.sin() * r + sway, -330.0 - a.cos() * r);
                c.draw_path(&ribbon(&smooth(&[(0.0, -260.0), (end.0 * 0.45, -300.0 - r * 0.62), end], 8), |k| 96.0 * (k * 3.0).min(1.0) * (1.0 - k)), &fill(if i % 2 == 0 { g.base } else { g.dark }, 1.0));
                ink(c, &[(0.0, -260.0), (end.0 * 0.45, -300.0 - r * 0.62), end], 7.0, g.ink);
            }
            cel(c, &poly(&[(-130.0, -280.0), (130.0, -280.0), (96.0, 0.0), (-96.0, 0.0)]), &self.t(0xc4714c), 9.0, 30.0);
        });
    }
    fn lamp(&self, x: f32, y: f32, r: f32) {
        // light that hangs from the ceiling
        self.c.draw_line((x, y - 1800.0), (x, y - 60.0), &line(self.t(0x4a4048).ink, 1.0, 12.0));
        cel(self.c, &poly(&[(x - 60.0, y - 120.0), (x + 60.0, y - 120.0), (x + 230.0, y + 60.0), (x - 230.0, y + 60.0)]), &self.t(0x3f7c74), 9.0, 40.0);
        self.c.draw_circle((x, y + 74.0), 60.0, &fill(0xfff4cc, 1.0));
        self.c.draw_circle((x, y + 80.0), r, &round((x, y + 80.0), r, &[(0.0, 0xffe6a0, 0.62), (0.3, 0xffdc90, 0.24), (1.0, 0xffdc90, 0.0)]));
    }
    fn table(&self, x: f32, w: f32, h: f32, c: u32) {
        for m in [-0.42f32, 0.42] {
            self.block(x + m * w - 22.0, 0.0, 44.0, h, times(c, 0.8));
        }
        self.block(x - w / 2.0, -h + 50.0, w, 70.0, c);
    }
}

fn furnish(r: &Room, kind: &str, to: &dyn Fn(f32) -> f32) {
    let (c, tall) = (r.c, r.s.tall);
    match kind {
        "living" | "" => {
            r.picture(to(-560.0), -2060.0, 620.0, 440.0, 3);
            r.picture(to(80.0), -1900.0, 360.0, 440.0, 5);
            r.shelf(to(1250.0), 880.0, 2150.0, 5, 841, false, 0x9a6a48);
            let sofa = 0x5c8c94;
            r.block(to(-250.0) - 850.0, -120.0, 1700.0, 720.0, sofa);
            for i in 0..3 {
                r.block(to(-250.0) - 750.0 + i as f32 * 505.0, -210.0, 490.0, 210.0, mix(sofa, 0xffffff, 0.14));
            }
            for m in [-1.0f32, 1.0] {
                r.block(to(-250.0) + m * 830.0 - 120.0, -60.0, 240.0, 480.0, sofa);
            }
            cel(c, &rrect(to(-250.0) - 620.0, -760.0, 330.0, 330.0, 70.0), &r.t(0xf0b45c), 8.0, 30.0);
        }
        "bedroom" => {
            r.picture(to(200.0), -2080.0, 560.0, 420.0, 7);
            let x = to(200.0);
            r.block(x - 780.0, 0.0, 1560.0, 1150.0, 0x9a6a48);
            r.block(x - 720.0, -60.0, 1440.0, 560.0, 0xf8f4ec);
            for m in [-1.0f32, 1.0] {
                cel(c, &rrect(x + m * 350.0 - 280.0, -860.0, 560.0, 280.0, 90.0), &r.t(0xffffff), 7.0, 26.0);
            }
            cel(c, &svg("M-740 -480 C-400 -540 300 -430 740 -500 V-40 H-740 Z").with_offset((x, 0.0)), &r.t(0x5c7cb0), 9.0, 40.0);
            r.block(to(1330.0) - 330.0, 0.0, 660.0, 2100.0, 0xa87850);
            c.draw_line((to(1330.0), -2060.0), (to(1330.0), -40.0), &line(r.t(0xa87850).ink, 1.0, 8.0));
        }
        "kitchen" => {
            let x = to(150.0);
            let w = if tall { 1700.0 } else { 2700.0 };
            r.block(x - w / 2.0, 0.0, w, 860.0, if r.old { 0xa87850 } else { 0x7ab0a4 });
            r.block(x - w / 2.0 - 30.0, -840.0, w + 60.0, 80.0, 0xf4ece0);
            let n = (w / 450.0) as i32;
            for i in 0..n {
                let q = x - w / 2.0 + 60.0 + i as f32 * (w - 60.0) / n as f32;
                c.draw_path(&rrect(q, -780.0, (w - 60.0) / n as f32 - 60.0, 680.0, 12.0), &line(r.t(0x7ab0a4).ink, 0.8, 7.0));
                c.draw_circle((q + 40.0, -440.0), 18.0, &fill(r.t(0xe0b04c).base, 1.0));
            }
            // pots on the stove, pans on the wall
            cel(c, &rrect(x + 260.0, -1190.0, 380.0, 280.0, 30.0), &r.t(0xc84c44), 9.0, 40.0);
            for i in 0..4 {
                let q = x - 900.0 + i as f32 * 250.0;
                if tall && i > 2 {
                    continue;
                }
                c.draw_line((q, -2050.0), (q, -1840.0), &line(r.t(0x4a4048).base, 1.0, 22.0));
                cel(c, &oval(q, -1730.0, 105.0, 118.0), &r.t([0xd88a50, 0x5c6478][i % 2]), 8.0, 26.0);
            }
            r.shelf(to(950.0), if tall { 560.0 } else { 900.0 }, 0.0, 0, 851, true, 0xa87850);
            for i in 0..3 {
                let f = (r.s.t * 0.35 + i as f32 / 3.0) % 1.0;
                c.draw_circle((x + 450.0 + (f * 5.0 + i as f32).sin() * 40.0, -1240.0 - f * 420.0), 50.0 + 90.0 * f, &soft(0xffffff, 0.30 * (1.0 - f), 26.0));
            }
        }
        "office" => {
            r.shelf(to(1180.0), 940.0, 2250.0, 5, 861, false, 0x7a5238);
            r.picture(to(-420.0), -2120.0, 900.0, 600.0, 11);
            let x = to(-250.0);
            r.block(x - 900.0, 0.0, 1800.0, 760.0, 0x8a5a3c);
            r.block(x - 960.0, -740.0, 1920.0, 90.0, 0x9a6a48);
            for i in 0..4 {
                r.block(x + 330.0 + 12.0 * i as f32, -830.0 - i as f32 * 46.0, 380.0, 42.0, [0xf4ecd8, 0xc84c44, 0xf8f4e8, 0x3f7c8c][i]);
            }
            c.draw_path(&ribbon(&smooth(&[(x - 560.0, -830.0), (x - 640.0, -1120.0), (x - 420.0, -1260.0)], 8), |_| 26.0), &fill(r.t(0xb8923c).base, 1.0));
            cel(c, &poly(&[(x - 480.0, -1330.0), (x - 330.0, -1240.0), (x - 260.0, -1130.0), (x - 520.0, -1150.0)]), &r.t(0x3f7c5c), 8.0, 20.0);
        }
        "class" => {
            let (w, h) = if tall { (1560.0, 900.0) } else { (2500.0, 980.0) };
            r.block(-w / 2.0 - 50.0, -1080.0 + 50.0, w + 100.0, h + 100.0, 0x9a6a48);
            c.draw_path(&rect(-w / 2.0, -1080.0 - h, w, h), &fill(r.t(0x2f5d4b).base, 1.0));
            let y = -1080.0 - h;
            for i in 0..7u32 {
                let (x, q) = (-w * 0.42 + (i % 2) as f32 * w * 0.45, y + 130.0 + (i / 2) as f32 * 220.0);
                c.draw_line((x, q), (x + w * (0.16 + 0.16 * rnd(871, i)), q), &line(0xf0f4e8, 0.8, 16.0));
            }
            ink_as(c, &[(w * 0.18, y + h * 0.8), (w * 0.26, y + h * 0.3), (w * 0.36, y + h * 0.7), (w * 0.44, y + h * 0.2)], |_| 16.0, 0xf2d06c, 0.9);
            for i in 0..if tall { 2 } else { 4 } {
                let x = if tall { -520.0 + i as f32 * 1040.0 } else { -1350.0 + i as f32 * 900.0 };
                r.table(x, 660.0, 560.0, 0xc49060);
            }
        }
        "shop" => {
            for (i, x) in if tall { vec![-520.0f32, 520.0] } else { vec![-1150.0, -200.0, 750.0, 1500.0] }.into_iter().enumerate() {
                r.shelf(x, 880.0, 2250.0, 5, 881 + i as u32 * 7, true, 0x9a6a48);
            }
            let w = if tall { 1300.0 } else { 1900.0 };
            r.block(-w / 2.0 + 100.0, 0.0, w, 780.0, 0x8a5a3c);
            r.block(-w / 2.0 + 60.0, -760.0, w + 80.0, 80.0, 0xb8845c);
            r.block(200.0, -840.0, 330.0, 260.0, 0xc89a50);
        }
        "cafe" => {
            let x = to(700.0);
            r.block(x - 420.0, -1250.0, 840.0, 1050.0, 0x9a6a48);
            c.draw_path(&rect(x - 370.0, -2250.0, 740.0, 950.0), &fill(r.t(0x2c3a3c).base, 1.0));
            for i in 0..6u32 {
                let q = -2130.0 + i as f32 * 140.0;
                c.draw_line((x - 290.0, q), (x - 20.0 + 130.0 * rnd(891, i), q), &line(0xf4ecd8, 0.85, 18.0));
                c.draw_line((x + 210.0, q), (x + 290.0, q), &line(0xf2c14e, 0.9, 18.0));
            }
            for (i, q) in if tall { vec![-480.0f32, 480.0] } else { vec![-1150.0, -250.0, 1150.0] }.into_iter().enumerate() {
                r.table(q, 700.0, 740.0, 0x8a5a3c);
                cel(c, &svg("M-400 -790 H400 L440 -560 L280 -640 L120 -550 L-40 -640 L-200 -550 L-440 -580 Z").with_offset((q, 0.0)), &r.t(0xf8f0e0), 8.0, 24.0);
                cel(c, &rrect(q + 60.0, -920.0, 110.0, 130.0, 24.0), &r.t([0xc84c44, 0x3f7c8c, 0xe0b04c][i % 3]), 7.0, 22.0);
                r.lamp(q, -1900.0 + (i % 2) as f32 * 120.0, 900.0);
            }
        }
        "lab" => {
            r.shelf(to(1100.0), 1000.0, 2250.0, 5, 901, true, 0xa8b8c0);
            let x = to(-300.0);
            let w = if tall { 1300.0 } else { 2000.0 };
            r.block(x - w / 2.0, 0.0, w, 800.0, 0x7c94a4);
            r.block(x - w / 2.0 - 40.0, -790.0, w + 80.0, 80.0, 0xe8eef0);
            for i in 0..if tall { 3u32 } else { 5 } {
                let q = x - w * 0.38 + i as f32 * 370.0;
                let k = [0x58c4a4, 0xe8684c, 0xb07ce0, 0xf0c04c, 0x58a4e0][i as usize];
                let glass = svg("M-40 -330 H40 V-190 L130 -10 H-130 L-40 -190 Z").with_offset((q, -870.0));
                c.draw_path(&glass, &fill(0xffffff, 0.35));
                inside(c, &glass, |c| {
                    c.draw_rect(Rect::from_ltrb(q - 140.0, -1000.0, q + 140.0, -870.0), &fill(k, 0.9));
                });
                c.draw_path(&glass, &line(r.t(0x506478).ink, 1.0, 8.0));
                for b in 0..3 {
                    let f = (r.s.t * 0.6 + rnd(902, i * 3 + b)).fract();
                    c.draw_circle((q + (rnd(903, i * 3 + b) - 0.5) * 90.0, -900.0 - f * 420.0), 12.0 + 10.0 * f, &fill(k, 0.7 * (1.0 - f)));
                }
                c.draw_circle((q, -930.0), 300.0, &round((q, -930.0), 300.0, &[(0.0, k, 0.30), (1.0, k, 0.0)]));
            }
        }
        "bath" => {
            let x = to(150.0);
            cel(c, &svg("M-820 -640 H820 C840 -640 850 -600 820 -580 C800 -260 700 -90 520 -80 H-520 C-700 -90 -800 -260 -820 -580 C-850 -600 -840 -640 -820 -640 Z").with_offset((x, 0.0)), &r.t(0xfafcfc), 10.0, 60.0);
            for i in 0..16 {
                let q = x - 640.0 + 1280.0 * rnd(911, i);
                cel(c, &oval(q, -660.0 - 60.0 * rnd(912, i), 90.0 + 60.0 * rnd(913, i), 80.0), &r.t(0xffffff), 4.0, 18.0);
            }
            r.block(to(1250.0) - 320.0, 0.0, 640.0, 900.0, 0xe8f0f0);
            cel(c, &rrect(to(1250.0) - 270.0, -2150.0, 540.0, 760.0, 60.0), &r.t(0xb4dce8), 10.0, 60.0);
        }
        "palace" => {
            for m in if tall { vec![-620.0f32, 620.0] } else { vec![-1500.0, -760.0, 760.0, 1500.0] } {
                r.block(m - 130.0, 0.0, 260.0, 3000.0, 0xf0e4d0);
                r.block(m - 190.0, 0.0, 380.0, 200.0, 0xe4d4bc);
                c.draw_line((m - 40.0, -200.0), (m - 40.0, -2900.0), &line(r.t(0xc8b498).base, 0.8, 16.0));
                c.draw_line((m + 40.0, -200.0), (m + 40.0, -2900.0), &line(r.t(0xc8b498).base, 0.8, 16.0));
            }
            cel(c, &svg("M-560 -2700 H560 C500 -1700 520 -900 560 -60 H-560 C-520 -900 -500 -1700 -560 -2700 Z"), &r.t(0x9a2438), 10.0, 70.0);
            for i in 0..6 {
                ink(c, &[(-440.0 + i as f32 * 176.0, -2600.0), (-420.0 + i as f32 * 170.0, -1400.0), (-440.0 + i as f32 * 176.0, -120.0)], 26.0, r.t(0x9a2438).dark);
            }
            r.block(-330.0, 0.0, 660.0, 1500.0, 0xe0b04c);
            r.block(-260.0, -480.0, 520.0, 920.0, 0xc03848);
            r.block(-330.0, -420.0, 660.0, 180.0, 0xc03848);
            c.draw_circle((0.0, -1560.0), 90.0, &fill(r.t(0xe0b04c).lit, 1.0));
        }
        "hotel" => {
            let brass = 0xd8a850;
            for m in if tall { vec![0.0f32] } else { vec![-700.0, 500.0] } {
                r.block(m - 520.0, 0.0, 1040.0, 2150.0, 0xe8dcc8);
                r.block(m - 420.0, 0.0, 415.0, 1980.0, brass);
                r.block(m + 5.0, 0.0, 415.0, 1980.0, brass);
                for q in 0..4 {
                    for o in [-1.0f32, 1.0] {
                        c.draw_line((m + o * 24.0, -500.0), (m + o * (90.0 + q as f32 * 105.0), -1800.0 + q as f32 * 110.0), &line(r.t(brass).dark, 1.0, 14.0));
                    }
                }
                cel(c, &svg("M-260 0 A260 260 0 0 1 260 0 Z").with_offset((m, -2200.0)), &r.t(brass), 10.0, 40.0);
                c.draw_line((m, -2220.0), (m + 130.0, -2390.0), &line(r.t(0x3a2430).base, 1.0, 20.0));
            }
            r.plant(to(1420.0), 1.5);
            r.lamp(to(-100.0), -2350.0, 1300.0);
        }
        "attic" => {
            for i in 0..if tall { 3 } else { 5 } {
                let x = if tall { -600.0 + i as f32 * 480.0 } else { -1300.0 + i as f32 * 620.0 };
                let h = 420.0 + 260.0 * rnd(921, i);
                r.block(x, 0.0, 520.0, h, [0xb88858, 0x9a6a48, 0xc89a68][i as usize % 3]);
                r.block(x + 230.0, 0.0, 60.0, h, 0xe8d8b0);
            }
            for m in [-1.0f32, 1.0] {
                cel(c, &poly(&[(m * 2600.0, -900.0), (m * 2600.0, -1160.0), (m * 60.0, -3100.0), (m * 60.0, -2860.0)]), &r.t(0x8a5a3c), 10.0, 40.0);
            }
        }
        _ => {}
    }
    if matches!(kind, "living" | "" | "office" | "bedroom") {
        r.plant(to(if kind == "living" || kind.is_empty() { 640.0 } else { -1420.0 }), 1.1);
    }
    let _ = r.a;
}
