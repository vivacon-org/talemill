//! Sets that explain: the turning Earth, day and night on the clock, orbits, the
//! moon, a river from the mountain to the sea. All angles and times come from
//! domain/sky.rs; only sizes and distances are not to scale, and the picture says so.
use crate::backgrounds::{Set, lands};
use crate::gfx::*;
use crate::look::lum;
use std::f32::consts::{PI, TAU};
use studio_domain::sky::{self, City};

type V3 = [f32; 3];
const MARKS: [u32; 4] = [0xffc93c, 0xff7d5c, 0x7be0a5, 0xd59bff];
const NIGHT: u32 = 0x101836;

pub fn draw(g: &Pen, name: &str, s: &Set) {
    match name {
        "globe" => globe(g, s),
        "daylight" => daylight(g, s),
        "orbit" => match s.s("show") {
            "cannon" => cannon(g, s),
            "seasons" => seasons(g, s),
            "earth" => earth_and_moon(g, s),
            _ => planets(g, s),
        },
        "moon" => moon(g, s),
        _ => river(g, s),
    }
}

fn cities(s: &Set) -> Vec<&'static City> {
    s.s("mark").split('|').filter_map(sky::city).take(4).collect()
}

pub(crate) fn space(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, NIGHT, 0x2a3566);
    for i in 0..130 {
        let (x, y) = (v.left + rnd(71, i) * v.width(), v.top + rnd(72, i) * v.height());
        let r = 1.4 + rnd(73, i) * 3.2;
        g.filla(&oval(x, y, r, r), 0xffffff, 0.35 + 0.4 * (s.t * (0.6 + rnd(74, i) * 1.5) + i as f32).sin().abs());
    }
}

pub(crate) fn sun(g: &Pen, x: f32, y: f32, r: f32, t: f32) {
    g.glow(x, y, r * 3.1, 0xffd35c, 0.75);
    for i in 0..14 {
        let a = i as f32 / 14.0 * TAU + t * 0.12;
        let (r0, r1) = (r * 1.13, r * (1.3 + 0.07 * (t * 2.0 + i as f32).sin()));
        g.linea(&curve(&[(x + a.cos() * r0, y + a.sin() * r0), (x + a.cos() * r1, y + a.sin() * r1)], false), YELLOW, r * 0.07, 0.9);
    }
    g.shape(&oval(x, y, r, r), YELLOW);
    g.filla(&oval(x - r * 0.2, y - r * 0.22, r * 0.55, r * 0.5), 0xffffff, 0.25);
}

/// A word on a small card, its middle at (x, y).
pub(crate) fn tag(g: &Pen, s: &str, x: f32, y: f32, size: f32, c: u32) {
    let w = g.text_width(s, Face::Title, size) + size * 0.8;
    g.shape(&rrect(x - w / 2.0, y - size * 0.72, w, size * 1.42, size * 0.36), c);
    // a style may turn light and dark round: take the letters that can be read
    let far = |ink: u32| (lum(g.look.mark(ink)) - lum(g.look.fill(c))).abs();
    let ink = if far(INK) > 0.25 || far(INK) >= far(0xffffff) { INK } else { 0xffffff };
    g.text(s, x, y + size * 0.34, Face::Title, size, ink, Align::Center);
}

/// Where the small print stands: at the top, away from the captions.
pub(crate) fn note(s: &Set) -> f32 {
    if s.tall { -1112.0 } else { -790.0 }
}

pub(crate) fn small(g: &Pen, s: &str, x: f32, y: f32) {
    g.with_alpha(0.85, |g| g.outlined(s, x, y, Face::Modern, 30.0, 0xffffff, NIGHT, 7.0));
}

pub(crate) fn arrow(g: &Pen, a: (f32, f32), b: (f32, f32), c: u32, w: f32) {
    let q = (b.1 - a.1).atan2(b.0 - a.0);
    let h = w * 3.0;
    let p = |d: f32| (b.0 - (q + d).cos() * h, b.1 - (q + d).sin() * h);
    g.seg(a, (b.0 - q.cos() * h * 0.6, b.1 - q.sin() * h * 0.6), c, w);
    g.fill(&poly(&[b, p(0.5), p(-0.5)]), c);
}

// ---- the globe ----

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// The Earth as it hangs in front of us: x right, y up, z towards us.
struct Earth {
    x: f32,
    y: f32,
    r: f32,
    axis: V3,
    front: V3,
    east: V3,
    /// The longitude that looks at us.
    lon: f32,
}

impl Earth {
    /// The sun stands far away on the left.
    fn new(x: f32, y: f32, r: f32, decl: f32, lon: f32) -> Self {
        let (d, e) = (decl.to_radians(), sky::TILT.to_radians());
        let (ax, ay) = (-d.sin(), e.cos());
        Self::with([ax, ay, (1.0 - ax * ax - ay * ay).max(0.0).sqrt()], x, y, r, lon)
    }
    fn with(axis: V3, x: f32, y: f32, r: f32, lon: f32) -> Self {
        let f = [-axis[2] * axis[0], -axis[2] * axis[1], 1.0 - axis[2] * axis[2]];
        let n = dot(f, f).sqrt().max(1e-4);
        let front = f.map(|v| v / n);
        Self { x, y, r, axis, front, east: cross(axis, front), lon }
    }
    fn at(&self, lat: f32, lon: f32) -> V3 {
        let (p, q) = (lat.to_radians(), (lon - self.lon).to_radians());
        let (a, b, c) = (p.cos() * q.cos(), p.cos() * q.sin(), p.sin());
        std::array::from_fn(|i| a * self.front[i] + b * self.east[i] + c * self.axis[i])
    }
    fn flat(&self, p: V3) -> (f32, f32) {
        (self.x + self.r * p[0], self.y - self.r * p[1])
    }
    fn draw(&self, g: &Pen) {
        let disc = oval(self.x, self.y, self.r, self.r);
        g.glow(self.x, self.y, self.r * 1.32, 0x7cc3ff, 0.55);
        g.fill(&disc, 0x3b8fc9);
        g.inside(&disc, |g| {
            for ring in lands() {
                let pts: Vec<V3> = ring.iter().map(|p| self.at(p[1], p[0])).collect();
                if !pts.iter().any(|p| p[2] > 0.0) {
                    continue;
                }
                // what is behind the edge is pushed onto the edge
                let flat: Vec<_> = pts.iter().map(|p| self.flat(if p[2] >= 0.0 { *p } else { let n = p[0].hypot(p[1]).max(1e-4); [p[0] / n * 1.02, p[1] / n * 1.02, 0.0] })).collect();
                let p = poly(&flat);
                g.fill(&p, 0x7fb865);
                g.linea(&p, 0x7fb865, 1.5, 1.0);
            }
            // ice at the poles
            for south in [false, true] {
                let ice: Vec<_> = (0..36).map(|i| self.at(if south { -76.0 } else { 80.0 }, i as f32 * 10.0)).collect();
                if ice.iter().any(|p| p[2] > 0.0) {
                    g.filla(&poly(&ice.iter().map(|p| self.flat(if p[2] >= 0.0 { *p } else { let n = p[0].hypot(p[1]).max(1e-4); [p[0] / n, p[1] / n, 0.0] })).collect::<Vec<_>>()), 0xffffff, 0.9);
                }
            }
        });
    }
    /// Night on the side away from the sun; the edge of it is soft.
    fn night(&self, g: &Pen, a: f32) {
        g.inside(&oval(self.x, self.y, self.r, self.r), |g| {
            for i in 0..6 {
                let x = self.x + (i as f32 - 2.5) * self.r * 0.028;
                g.filla(&rect(x, self.y - self.r, self.r * 1.2, self.r * 2.0), 0x070d26, a / 4.0);
            }
        });
    }
    fn axis(&self, g: &Pen, long: f32) {
        for k in [1.0, -1.0] {
            let a = self.axis.map(|v| v * k);
            // the end that leans away from us starts at the edge of the disc
            let n = if a[2] >= 0.0 { 1.0 } else { 1.0 / a[0].hypot(a[1]).max(0.2) };
            let (p, q) = (self.flat(a.map(|v| v * n)), self.flat(a.map(|v| v * long)));
            g.seg(p, q, 0xffffff, self.r * 0.022 + 3.0);
        }
    }
}

fn globe(g: &Pen, s: &Set) {
    space(g, s);
    let day = s.f("day", 172.0) as u32;
    let decl = sky::sun(day).0;
    let (x, y, r) = if s.tall { (92.0, -610.0, 384.0) } else { (40.0, -405.0, 300.0) };
    let sx = if s.tall { s.v.left - 40.0 } else { s.v.left + 40.0 };
    // light comes in straight lines
    for i in 0..7 {
        let yy = y + (i as f32 - 3.0) * r * 0.3;
        let edge = x - (r * r - (yy - y) * (yy - y)).max(0.0).sqrt() - 14.0;
        let from = sx + r * 0.42;
        let shift = (s.t * 130.0) % 64.0;
        let mut a = from - 64.0 + shift;
        while a < edge {
            let (p, q) = (a.max(from), (a + 36.0).min(edge));
            if q > p {
                g.linea(&curve(&[(p, yy), (q, yy)], false), YELLOW, 7.0, 0.85);
            }
            a += 64.0;
        }
    }
    sun(g, sx, y, r * 0.36, s.t);
    let marks = cities(s);
    let start = s.f("lon", marks.first().map_or(20.0, |c| c.lon + 62.0));
    let e = Earth::new(x, y, r, decl, start - s.t * s.f("spin", 16.0));
    e.axis(g, 1.2);
    e.draw(g);
    e.night(g, 0.72);
    for (i, c) in marks.iter().enumerate() {
        // the whole way of the city in one day: how much of it lies in the light?
        let way: Vec<V3> = (0..=120).map(|k| e.at(c.lat, k as f32 * 3.0)).collect();
        let seen = smooth((s.t - 0.4 - i as f32 * 0.5) / 0.8);
        for w in way.windows(2).take((120.0 * seen) as usize) {
            let lit = w[0][0] < 0.0;
            let a = if w[0][2] < 0.0 { 0.28 } else { 1.0 };
            g.linea(&curve(&[e.flat(w[0]), e.flat(w[1])], false), if lit { MARKS[i] } else { mix(MARKS[i], NIGHT, 0.55) }, if lit { 11.0 } else { 7.0 }, a);
        }
    }
    let mut taken: Vec<f32> = vec![];
    for (i, c) in marks.iter().enumerate() {
        let p = e.at(c.lat, c.lon);
        if p[2] > 0.05 && s.t > 0.5 {
            let (px, py) = e.flat(p);
            g.shape(&oval(px, py, 17.0, 17.0), MARKS[i]);
            let mut ty = py - 54.0;
            while taken.iter().any(|t| (t - ty).abs() < 62.0) {
                ty += 62.0;
            }
            taken.push(ty);
            g.with_alpha(clamp01(p[2] * 5.0), |g| tag(g, c.name, px, ty, 42.0, MARKS[i]));
        }
    }
    if s.has("tilt") {
        let up = e.flat(e.axis.map(|v| v * 1.2));
        g.linea(&curve(&[(x, y - r * 1.02), (x, y - r * 1.24)], false), 0xffffff, 5.0, 0.6);
        tag(g, "23.4\u{b0}", (up.0 + x) / 2.0, up.1 - 52.0, 44.0, CREAM);
    }
    // the hours of sun, worked out for this day
    if !marks.is_empty() && !s.has("bare") {
        let n = marks.len() as f32;
        for (i, c) in marks.iter().enumerate() {
            let k = out_back((s.t - 1.0 - i as f32 * 0.5) / 0.35);
            if k <= 0.01 {
                continue;
            }
            let h = sky::hours(c.lat, day);
            let text = if h >= 24.0 { format!("{}: sun all day", c.name) } else if h <= 0.0 { format!("{}: no sun", c.name) } else { let m = (h * 60.0).round() as u32; format!("{}: {} h {:02} of sun", c.name, m / 60, m % 60) };
            let (tx, ty) = if s.tall { (0.0, -150.0 + (i as f32 - (n - 1.0) / 2.0) * 82.0 + 30.0) } else { (650.0, y + (i as f32 - (n - 1.0) / 2.0) * 96.0) };
            g.at(tx, ty, 0.0, k, k, |g| tag(g, &text, 0.0, 0.0, if s.tall { 46.0 } else { 42.0 }, MARKS[i]));
        }
        let d = sky::date(day);
        if s.tall { tag(g, &d, s.v.right - 190.0, y - r - 96.0, 42.0, CREAM) } else { tag(g, &d, 650.0, y - (n / 2.0) * 96.0 - 60.0, 42.0, CREAM) }
    }
}

// ---- one day on the clock ----

fn daylight(g: &Pen, s: &Set) {
    let v = s.v;
    g.vgrad(v, 0x1b2550, 0x3c4a86);
    let day = s.f("day", 172.0) as u32;
    let marks = cities(s);
    let n = marks.len().max(1) as f32;
    let (w, row, mid) = if s.tall { (940.0, 290.0, -580.0) } else { (1360.0, 190.0, -370.0) };
    let top = mid - row * n / 2.0;
    let x = |h: f32| -w / 2.0 + w * h / 24.0;
    tag(g, &sky::date(day), 0.0, top - 78.0, 54.0, CREAM);
    // the time of day runs once through all rows
    let now = 24.0 * clamp01((s.t - 0.6) / s.f("over", 5.0));
    for (i, c) in marks.iter().enumerate() {
        let y = top + row * i as f32 + 70.0;
        let (a, b) = sky::daylight(c, day);
        let h = 88.0;
        g.text(c.name, -w / 2.0, y - 14.0, Face::Title, 58.0, 0xffffff, Align::Left);
        let track = rrect(-w / 2.0, y, w, h, 20.0);
        g.shape(&track, 0x0f1738);
        g.inside(&track, |g| {
            // a sunset after midnight goes on at the left end
            for shift in [0.0, -24.0, 24.0] {
                let (p, q) = ((a + shift).max(0.0), (b + shift).min(24.0).min(now));
                if q > p {
                    g.fill(&rect(x(p), y, x(q) - x(p), h), MARKS[i]);
                    g.filla(&rect(x(p), y, x(q) - x(p), h * 0.3), 0xffffff, 0.28);
                }
            }
        });
        if now < 24.0 {
            let lit = [0.0, -24.0, 24.0].iter().any(|d| now >= a + d && now <= b + d);
            g.shape(&oval(x(now), y + h / 2.0, 37.0, 37.0), if lit { YELLOW } else { 0xcfd6ea });
        }
        for (at, word) in [(a, "up"), (b, "down")] {
            if b - a < 23.9 && now >= at.min(23.9) {
                let left = word == "up";
                g.text(&sky::clock(at), x(at.min(24.0)) + if left { 14.0 } else { -14.0 }, y + 61.0, Face::Title, 48.0, INK, if left { Align::Left } else { Align::Right });
            }
        }
    }
    let y = top + row * n + 20.0;
    for (h, t) in [(0.0, "midnight"), (6.0, "6 AM"), (12.0, "noon"), (18.0, "6 PM"), (24.0, "midnight")] {
        g.linea(&curve(&[(x(h), top + 50.0), (x(h), y - 34.0)], false), 0xffffff, 3.0, 0.22);
        let al = if h == 0.0 { Align::Left } else if h == 24.0 { Align::Right } else { Align::Center };
        g.text(t, x(h), y, Face::Modern, 32.0, 0xcfd6ea, al);
    }
}

// ---- orbits ----

/// Name, days for one round, colour, size in the picture.
const PLANETS: [(&str, f32, u32, f32); 8] = [
    ("Mercury", 87.97, 0xb9a99a, 11.0), ("Venus", 224.7, 0xe8c27a, 18.0), ("Earth", 365.25, 0x4aa3df, 20.0), ("Mars", 686.98, 0xd9663f, 15.0),
    ("Jupiter", 4332.6, 0xd9a06b, 48.0), ("Saturn", 10759.0, 0xe6cf92, 40.0), ("Uranus", 30687.0, 0x8fd3d6, 29.0), ("Neptune", 60190.0, 0x4f6fe0, 28.0),
];

fn planets(g: &Pen, s: &Set) {
    space(g, s);
    let (cy, rx, ry) = if s.tall { (-560.0, 500.0, 0.98) } else { (-375.0, 880.0, 0.41) };
    let year = s.f("year", 7.0);
    let mark = s.s("mark").to_lowercase();
    sun(g, 0.0, cy, if s.tall { 56.0 } else { 62.0 }, s.t);
    let reach = [0.23, 0.34, 0.45, 0.555, 0.68, 0.795, 0.9, 1.0];
    let at = |i: usize| {
        // seen from the north they all go against the clock
        let q = i as f32 * 2.4 + 0.6 + s.t / year * TAU * 365.25 / PLANETS[i].1;
        (q.cos() * rx * reach[i], cy - q.sin() * rx * reach[i] * ry)
    };
    for (i, p) in PLANETS.iter().enumerate() {
        let on = p.0.to_lowercase() == mark;
        g.linea(&oval(0.0, cy, rx * reach[i], rx * reach[i] * ry), if on { YELLOW } else { 0xffffff }, if on { 6.0 } else { 2.6 }, if on { 0.95 } else { 0.3 });
    }
    for (i, p) in PLANETS.iter().enumerate() {
        let (x, y) = at(i);
        let r = p.3 * if s.tall { 1.05 } else { 1.15 };
        if p.0 == "Saturn" {
            g.line(&oval(x, y, r * 1.75, r * 0.5), 0xc9ad74, 7.0);
        }
        g.shape(&oval(x, y, r, r), p.2);
        // the side towards the sun is bright
        let q = (cy - y).atan2(-x);
        g.inside(&oval(x, y, r, r), |g| g.filla(&oval(x - q.cos() * r * 0.75, y - q.sin() * r * 0.75, r * 1.05, r * 1.05), 0x0a1030, 0.42));
        if p.0 == "Saturn" {
            g.inside(&rect(x - r * 2.0, y, r * 4.0, r * 2.0), |g| g.line(&oval(x, y, r * 1.75, r * 0.5), 0xe6cf92, 7.0));
        }
        if s.has("names") || p.0.to_lowercase() == mark {
            g.outlined(p.0, x, if i % 2 == 0 { y - r - 14.0 } else { y + r + 36.0 }, Face::Title, 36.0, 0xffffff, NIGHT, 8.0);
        }
    }
    small(g, "Order and speed are right, sizes and distances are not to scale", 0.0, note(s));
}

fn moon_ball(g: &Pen, x: f32, y: f32, r: f32) {
    let ball = oval(x, y, r, r);
    g.shape(&ball, 0xd9d6cf);
    g.inside(&ball, |g| {
        for (a, b, c) in [(-0.35, -0.3, 0.27), (0.12, -0.42, 0.17), (-0.1, 0.08, 0.2), (0.4, 0.25, 0.15), (-0.42, 0.38, 0.13), (0.1, 0.58, 0.12), (0.5, -0.2, 0.1)] {
            g.filla(&oval(x + a * r, y + b * r, c * r, c * r * 0.94), 0x9d9a95, 0.62);
        }
    });
}

fn earth_and_moon(g: &Pen, s: &Set) {
    space(g, s);
    let (cy, rx, ry, er) = if s.tall { (-560.0, 350.0, 1.12, 84.0) } else { (-385.0, 640.0, 0.46, 80.0) };
    let year = s.f("year", 24.0);
    sun(g, 0.0, cy, if s.tall { 92.0 } else { 96.0 }, s.t);
    g.linea(&oval(0.0, cy, rx, rx * ry), 0xffffff, 4.0, 0.4);
    // "off": from this moment the sun does not pull, and the Earth flies on in a straight line.
    // "stop": now it has no speed instead, and drops
    let cut = s.f("off", 1e9);
    let drop = (s.t - s.f("stop", 1e9)).max(0.0);
    let q0 = s.f("from", 200.0f32).to_radians();
    let q = q0 + s.t.min(cut) / year * TAU;
    let speed = (-q.sin(), -q.cos() * ry);
    let far = if drop > 0.0 { 0.0 } else { (s.t - cut).max(0.0) / year * TAU * rx * 1.5 };
    let (ex, ey) = (q.cos() * rx + speed.0 * far, cy - q.sin() * rx * ry + speed.1 * far);
    let fall = 1.0 - clamp01(drop / 2.6).powi(2);
    let (ex, ey) = (ex * fall, cy + (ey - cy) * fall);
    let er = er * smooth(fall * 3.0);
    if (s.has("forces") || s.has("off")) && fall > 0.42 {
        // the word at the end of the arrow must not reach the captions
        let l = if speed.1 > 0.0 { ((50.0 - ey) / speed.1 / 1.2).clamp(120.0, 250.0) } else { 250.0 };
        if drop <= 0.0 {
            arrow(g, (ex, ey), (ex + speed.0 * l, ey + speed.1 * l), 0x7be0a5, 13.0);
            tag(g, "speed", ex + speed.0 * l * 1.2, ey + speed.1 * l * 1.2, 40.0, 0x7be0a5);
        }
        if s.t < cut || drop > 0.0 {
            let d = ex.hypot(ey - cy).max(1.0);
            let l = 250.0;
            arrow(g, (ex, ey), (ex - ex / d * l * 0.86, ey - (ey - cy) / d * l * 0.86), 0xff7d5c, 13.0);
            // beside the arrow, on the side where the Earth comes from
            let m = (ex - ex / d * l * 0.62 - speed.0 * 110.0, ey - (ey - cy) / d * l * 0.62 - speed.1 * 84.0);
            tag(g, "gravity", m.0, m.1, 40.0, 0xff7d5c);
        }
    }
    let e = Earth::with([sky::TILT.to_radians().sin(), sky::TILT.to_radians().cos(), 0.0], ex, ey, er, -s.t * 90.0);
    if er > 1.0 {
        e.draw(g);
    }
    if !s.has("off") {
        // 13.37 rounds a year, always with the same side to us
        let mr = er * 2.05;
        let k = q0 + s.t / year * TAU * 13.37;
        g.linea(&oval(ex, ey, mr, mr * ry.max(0.7)), 0xffffff, 3.0, 0.4);
        moon_ball(g, ex + k.cos() * mr, ey - k.sin() * mr * ry.max(0.7), er * 0.3);
    }
    small(g, "Not to scale", 0.0, note(s));
}

fn seasons(g: &Pen, s: &Set) {
    space(g, s);
    let (cy, rx, ry, er) = if s.tall { (-570.0, 372.0, 1.12, 82.0) } else { (-400.0, 640.0, 0.43, 76.0) };
    sun(g, 0.0, cy, 90.0, s.t);
    g.linea(&oval(0.0, cy, rx, rx * ry), 0xffffff, 4.0, 0.4);
    // the axis keeps its direction the whole year: that is the trick
    let axis = [sky::TILT.to_radians().sin(), sky::TILT.to_radians().cos(), 0.0];
    for (i, (name, q)) in [("June", PI), ("September", PI * 1.5), ("December", 0.0), ("March", PI * 0.5)].into_iter().enumerate() {
        let k = out_back((s.t - 0.3 - i as f32 * 0.55) / 0.4);
        if k <= 0.02 {
            continue;
        }
        let (x, y) = (q.cos() * rx, cy - q.sin() * rx * ry);
        let e = Earth::with(axis, x, y, er * k, -s.t * 50.0);
        e.axis(g, 1.42);
        e.draw(g);
        // night is on the side away from the sun
        let away = (y - cy).atan2(x);
        g.inside(&oval(x, y, er * k, er * k), |g| g.at(x, y, away.to_degrees(), 1.0, 1.0, |g| g.filla(&rect(0.0, -er, er * 1.1, er * 2.0), 0x070d26, 0.62)));
        tag(g, name, x, y + er + 44.0, 38.0, CREAM);
    }
}

/// Newton's thought: throw a ball fast enough, and it falls around the Earth.
fn cannon(g: &Pen, s: &Set) {
    space(g, s);
    let (x, y, r) = if s.tall { (0.0, -520.0, 350.0) } else { (0.0, -365.0, 262.0) };
    let e = Earth::with([0.0, 1.0, 0.0], x, y, r, 20.0 - s.t * 2.0);
    e.draw(g);
    let r0 = r * 1.2;
    g.shape(&poly(&[(x - 70.0, y - r + 8.0), (x - 20.0, y - r0 + 14.0), (x + 20.0, y - r0 + 14.0), (x + 70.0, y - r + 8.0)]), 0x8a7f73);
    let shots = [(0.62f32, 0xff7d5c), (0.87, 0xffc93c), (1.0, 0x7be0a5)];
    let each = s.f("each", 2.4);
    for (i, (k, c)) in shots.iter().enumerate() {
        let t = s.t - 0.5 - i as f32 * each;
        if t <= 0.0 {
            continue;
        }
        let ecc = 1.0 - k * k;
        let way = |a: f32| r0 * k * k / (1.0 - ecc * a.cos());
        // where it hits the ground
        let end = (1..=360).map(|d| (d as f32).to_radians()).find(|a| way(*a) <= r).unwrap_or(f32::MAX);
        let q = (t * 1.5).min(end);
        let pt = |a: f32| (x + a.sin() * way(a), y - a.cos() * way(a));
        let n = (q.min(TAU) / 0.05) as usize;
        let trail: Vec<_> = (0..=n).map(|j| pt(j as f32 * 0.05)).collect();
        if trail.len() > 1 {
            g.linea(&curve(&trail, false), *c, 8.0, 0.75);
        }
        let b = pt(q);
        if q >= end {
            g.shape(&oval(b.0, b.1, 22.0, 12.0), 0x8a7f73);
        }
        g.shape(&oval(b.0, b.1, 17.0, 17.0), 0x2b2126);
        g.line(&oval(b.0, b.1, 17.0, 17.0), *c, 5.0);
    }
    g.at(x - 4.0, y - r0 - 4.0, 0.0, 1.0, 1.0, |g| {
        g.shape(&rrect(-46.0, -26.0, 92.0, 34.0, 12.0), 0x3a3440);
        g.shape(&oval(-24.0, 12.0, 19.0, 19.0), 0x7a4a2b);
    });
}

// ---- the moon ----

/// The moon as we see it, "age" in days after new moon (northern half of the Earth).
fn phase(g: &Pen, x: f32, y: f32, r: f32, age: f32) {
    let q = age / sky::MONTH * TAU;
    moon_ball(g, x, y, r);
    // the dark part: one half disc, and an oval that adds to it or takes from it
    let wax = q.sin() >= 0.0;
    let side = if wax { -1.0 } else { 1.0 };
    let mut pts: Vec<(f32, f32)> = (0..=40).map(|i| { let a = -PI / 2.0 + PI * i as f32 / 40.0; (x + side * a.cos() * r, y + a.sin() * r) }).collect();
    pts.extend((0..=40).rev().map(|i| { let a = -PI / 2.0 + PI * i as f32 / 40.0; (x - side * a.cos() * r * q.cos(), y + a.sin() * r) }));
    g.filla(&poly(&pts), 0x0b1230, 0.9);
    g.linea(&oval(x, y, r, r), 0xffffff, 3.0, 0.45);
}

fn moon(g: &Pen, s: &Set) {
    space(g, s);
    let (x, y, r) = if s.tall { (60.0, -370.0, 268.0) } else { (-190.0, -395.0, 280.0) };
    // one month in "over" seconds, or one moment
    let age = if s.has("run") { s.f("age", 0.0) + s.t / s.f("over", 12.0) * sky::MONTH } else { s.f("age", 0.0) };
    let sx = s.v.left - 20.0;
    for i in 0..5 {
        let yy = y + (i as f32 - 2.0) * r * 0.5;
        let shift = (s.t * 130.0) % 64.0;
        let mut a = sx + 90.0 + shift;
        while a < x - r - 70.0 {
            g.linea(&curve(&[(a, yy), (a + 34.0, yy)], false), YELLOW, 7.0, 0.8);
            a += 64.0;
        }
    }
    sun(g, sx, y, 120.0, s.t);
    g.linea(&oval(x, y, r, r), 0xffffff, 4.0, 0.4);
    // seen from above the north pole
    let half = |g: &Pen, x: f32, y: f32, r: f32| g.inside(&oval(x, y, r, r), |g| g.filla(&rect(x, y - r, r, r * 2.0), 0x0b1230, 0.82));
    let e = Earth::with([0.0, 0.25, 0.968], x, y, 84.0, s.t * 26.0);
    e.draw(g);
    half(g, x, y, 84.0);
    let q = PI + age / sky::MONTH * TAU;
    let (mx, my) = (x + q.cos() * r, y - q.sin() * r);
    moon_ball(g, mx, my, 46.0);
    half(g, mx, my, 46.0);
    // our eyes
    g.linea(&curve(&[(x + q.cos() * 96.0, y - q.sin() * 96.0), (x + q.cos() * (r - 56.0), y - q.sin() * (r - 56.0))], false), 0x7be0a5, 6.0, 0.8);
    let (px, py, pr) = if s.tall { (0.0, -900.0, 176.0) } else { (560.0, -440.0, 200.0) };
    phase(g, px, py, pr, age);
    tag(g, sky::moon_name(age), px, py + pr + 52.0, 46.0, CREAM);
    small(g, "what we see", px, py - pr - 24.0);
}

// ---- a river ----

/// Length of the land from the mountain to the sea.
const LEFT: f32 = -300.0;
const LAND: f32 = 4300.0;
const SHORE: f32 = 3560.0;

fn ground(x: f32) -> f32 {
    // steep at first, then flatter and flatter: so do all rivers run
    -(400.0 * (-(x - 380.0).max(-90.0) / 760.0).exp()) - 30.0 * clamp01((SHORE - x) / 900.0)
}

/// The middle of the river and its width.
fn bed(x: f32) -> (f32, f32) {
    let u = clamp01((x - 420.0) / (SHORE - 420.0));
    let bend = (x * 0.0085).sin() * 58.0 * u.powf(0.7) + (x * 0.019).sin() * 16.0 * u;
    (ground(x) + 60.0 + 150.0 * u + bend, 9.0 + 104.0 * u.powf(1.15))
}

fn ribbon(at: &dyn Fn(f32) -> (f32, f32), from: f32, to: f32) -> skia_safe::Path {
    let n = ((to - from) / 24.0).max(2.0) as usize;
    let pts: Vec<(f32, (f32, f32))> = (0..=n).map(|i| { let x = from + (to - from) * i as f32 / n as f32; (x, at(x)) }).collect();
    let mut p: Vec<(f32, f32)> = pts.iter().map(|(x, (y, w))| (*x, y - w / 2.0)).collect();
    p.extend(pts.iter().rev().map(|(x, (y, w))| (*x, y + w / 2.0)));
    poly(&p)
}

fn cloud(g: &Pen, x: f32, y: f32, k: f32, c: u32) {
    g.at(x, y, 0.0, k, k, |g| {
        for (a, b, r) in [(-90.0, 10.0, 52.0), (-24.0, -28.0, 70.0), (56.0, -8.0, 60.0), (110.0, 18.0, 40.0)] {
            g.fill(&oval(a, b, r * 1.12, r * 0.84), c);
        }
        g.fill(&rrect(-140.0, 8.0, 290.0, 50.0, 25.0), c);
    });
}

fn river(g: &Pen, s: &Set) {
    let v = s.v;
    let show = s.s("show");
    let whole = matches!(show, "all" | "cycle");
    let view = if s.tall { 1080.0 } else { 1920.0 };
    // the whole way fits into the picture, or the camera stands at one part of it
    let k = if whole { view / (LAND - LEFT) } else if s.tall { 1.0 } else { 0.76 };
    let (tall_up, base) = (if whole && s.tall { 2.4 } else { 1.0 }, if whole { if s.tall { -330.0 } else { -130.0 } } else if s.tall { -230.0 } else { -70.0 });
    let pan = s.f("at", 0.0) + (s.f("go", s.f("at", 0.0)) - s.f("at", 0.0)) * smooth(s.t / s.f("over", 7.0));
    let left = if whole { LEFT } else { LEFT + pan * (LAND - LEFT - view / k) };
    g.vgrad(v, 0x86c8e8, 0xe9f4ee);
    let grow = if s.has("grow") { smooth((s.t - 0.3) / s.f("grow", 4.0)) } else { 1.0 };
    g.at(-view / 2.0 - left * k, base, 0.0, k, k * tall_up, |g| {
        let (l, r) = (left - 80.0 + (v.left + view / 2.0).min(0.0) / k, left + view / k + 80.0);
        let deep = (v.bottom - base) / k + 60.0;
        // far mountains
        for (i, x) in [(-60.0, 720.0), (640.0, 560.0), (1180.0, 330.0), (1700.0, 200.0)].iter().enumerate() {
            g.fill(&poly(&[(x.0 - 520.0, 40.0), (x.0, -x.1 - 330.0), (x.0 + 560.0, 40.0)]), mix(0x9fb9c9, 0xc5d6d8, i as f32 / 4.0));
        }
        // the mountain and its snow
        let peak = [(-560.0, 200.0), (-330.0, -420.0), (-190.0, -610.0), (-60.0, -560.0), (130.0, -900.0), (250.0, -760.0), (330.0, -790.0), (520.0, -430.0), (900.0, 200.0)];
        g.shape(&poly(&peak), 0x8b8f9c);
        g.fill(&poly(&[(130.0, -900.0), (250.0, -760.0), (330.0, -790.0), (520.0, -430.0), (900.0, 200.0), (300.0, 200.0), (210.0, -520.0)]), 0x757a89);
        g.shape(&poly(&[(-24.0, -624.0), (130.0, -900.0), (250.0, -760.0), (330.0, -790.0), (432.0, -596.0), (404.0, -540.0), (360.0, -620.0), (326.0, -480.0), (270.0, -610.0), (206.0, -520.0), (150.0, -640.0), (96.0, -560.0), (50.0, -640.0), (12.0, -580.0)]), 0xffffff);
        // the land
        let mut land: Vec<(f32, f32)> = vec![(l, deep), (l, ground(l))];
        let mut x = l;
        while x < (SHORE + 120.0).min(r) {
            land.push((x, ground(x)));
            x += 30.0;
        }
        // the coast runs towards us in a soft curve
        let coast: Vec<(f32, f32)> = (0..=24).map(|i| { let y = ground(SHORE) + (deep + 40.0) * i as f32 / 24.0; (SHORE + 20.0 + (y * 0.012).sin() * 46.0 - y * 0.1, y) }).collect();
        if x >= SHORE {
            land.retain(|p| p.0 < SHORE);
            land.extend(&coast);
        } else {
            land.push((x, deep));
        }
        if r > SHORE - 100.0 {
            g.fill(&rect(SHORE - 160.0, -6.0, r - SHORE + 160.0, deep), 0x3a9bdc);
            for i in 0..5 {
                let y = 34.0 + i as f32 * 62.0;
                let pts: Vec<_> = (0..=30).map(|j| (SHORE - 60.0 + j as f32 * 34.0, y + (j as f32 * 0.9 + s.t * 1.7 + i as f32).sin() * 7.0)).collect();
                g.linea(&curve(&pts, false), 0xffffff, 4.0, 0.35);
            }
        }
        g.shape(&poly(&land), 0x8fbf6a);
        g.inside(&poly(&land), |g| {
            // rock and grass become fields
            g.filla(&poly(&[(-700.0, -900.0), (560.0, -420.0), (900.0, -60.0), (760.0, deep), (-700.0, deep)]), 0x9a937f, 0.75);
            // layers of the ground
            for i in 1..6 {
                let d = 150.0 * i as f32 + 26.0 * (i as f32 * 2.1).sin();
                let mut band: Vec<_> = (0..=40).map(|j| { let x = l + (r - l) * j as f32 / 40.0; (x, ground(x) + d + (x * 0.006 + i as f32).sin() * 22.0) }).collect();
                band.extend([(r, deep), (l, deep)]);
                g.filla(&poly(&band), 0x3d3a2c, 0.1);
            }
            for i in 0..14 {
                let x = 1900.0 + i as f32 * 122.0;
                g.filla(&poly(&[(x, ground(x) + 300.0), (x + 100.0, ground(x) + 300.0), (x + 150.0, ground(x) + 460.0), (x + 16.0, ground(x) + 460.0)]), [0xd9c46a, 0xa7cf73, 0x7db05e][i % 3], 0.75);
            }
        });
        if r > SHORE - 100.0 {
            g.linea(&curve(&coast, false), 0xf0dca0, 30.0, 1.0);
        }
        // brooks from the hills join it
        let water = 0x3a9bdc;
        for (i, (from, to, up)) in [(820.0, 1130.0, 150.0), (1330.0, 1700.0, 140.0), (2010.0, 2380.0, 120.0)].into_iter().enumerate() {
            let on = clamp01((grow * (SHORE - 420.0) + 420.0 - to + 200.0) / 200.0);
            if on > 0.0 {
                let end = bed(to).0;
                let start = ground(from) - up * 0.1;
                let brook = move |x: f32| { let q = (x - from) / (to - from); (start + (end - start) * q.powf(1.4) + (q * 9.0).sin() * 9.0, 6.0 + 24.0 * q + i as f32 * 5.0 * q) };
                g.fill(&ribbon(&brook, from, from + (to - from) * on), water);
            }
        }
        // the river
        let to = 420.0 + (SHORE + 70.0 - 420.0) * grow;
        let main = ribbon(&bed, 420.0, to);
        g.fill(&main, water);
        if grow > 0.97 {
            // the delta
            for (dy, w) in [(-112.0, 30.0), (150.0, 38.0), (260.0, 22.0)] {
                let arm = |x: f32| { let q = (x - (SHORE - 420.0)) / 460.0; let b = bed(x); (b.0 + dy * q, w) };
                g.fill(&ribbon(&arm, SHORE - 420.0, SHORE + 70.0), water);
            }
        }
        g.inside(&main, |g| {
            let mut x = 440.0 + (s.t * 170.0) % 120.0;
            while x < to {
                if x > l && x < r {
                    let w = bed(x).1;
                    for q in [-0.24, 0.2] {
                        let xx = x + q * 160.0;
                        let yy = bed(xx).0 + w * q;
                        g.linea(&curve(&[(xx, yy), (xx + 22.0, bed(xx + 22.0).0 + w * q), (xx + 46.0, bed(xx + 46.0).0 + w * q)], false), 0xffffff, 2.0 + w * 0.035, 0.6);
                    }
                }
                x += 120.0;
            }
        });
        // drops of melted snow, and the spring
        for i in 0..7 {
            let q = (s.t * 0.55 + i as f32 / 7.0) % 1.0;
            let (x, y) = (330.0 + 96.0 * q + (i as f32 * 2.0).sin() * 10.0, -500.0 + (bed(424.0).0 + 500.0) * q * q);
            g.fill(&oval(x, y, 6.0, 10.0), water);
        }
        // trees and a town
        for i in 0..26 {
            let x = 1020.0 + i as f32 * 92.0 + rnd(5, i) * 40.0;
            if (2560.0..3060.0).contains(&x) || x > SHORE - 180.0 {
                continue;
            }
            let (y, h) = (ground(x) + 8.0, 62.0 + rnd(6, i) * 46.0);
            g.seg((x, y), (x, y - h * 0.4), 0x7a5a3c, 9.0);
            if x < 1700.0 { g.shape(&poly(&[(x - h * 0.34, y - h * 0.3), (x, y - h * 1.5), (x + h * 0.34, y - h * 0.3)]), 0x3f7d4e) } else { g.shape(&oval(x, y - h * 0.75, h * 0.42, h * 0.46), 0x5b9a52) }
        }
        for i in 0..9 {
            let x = 2580.0 + i as f32 * 52.0;
            let h = 70.0 + rnd(9, i) * 130.0;
            g.shape(&rect(x, ground(x) - h + 14.0, 44.0, h), [0xe9d8b4, 0xd98e6a, 0xc9d3da][i as usize % 3]);
            for j in 0..(h / 34.0) as i32 {
                g.fill(&rect(x + 9.0, ground(x) - h + 26.0 + j as f32 * 32.0, 10.0, 14.0), 0x5a6b85);
                g.fill(&rect(x + 25.0, ground(x) - h + 26.0 + j as f32 * 32.0, 10.0, 14.0), 0x5a6b85);
            }
        }
        // snow falls on the mountain
        let sway = (s.t * 0.4).sin() * 22.0;
        cloud(g, 10.0 + sway, -960.0, 1.35, 0xf3f6f8);
        cloud(g, 330.0 - sway, -930.0, 1.1, 0xe3eaef);
        for i in 0..34 {
            let q = (s.t * 0.3 + rnd(21, i)) % 1.0;
            g.filla(&oval(-150.0 + rnd(22, i) * 600.0 + (s.t + i as f32).sin() * 14.0, -900.0 + q * 330.0, 7.0, 7.0), 0xffffff, 0.95);
        }
        if show == "cycle" {
            // the sun lifts water out of the sea, the wind carries it back
            for i in 0..4 {
                let x = SHORE + 110.0 + i as f32 * 170.0;
                let q = (s.t * 0.45 + i as f32 * 0.25) % 1.0;
                g.with_alpha((q * PI).sin(), |g| arrow(g, (x, -60.0 - q * 300.0), (x, -250.0 - q * 300.0), 0xffffff, 44.0));
            }
            for i in 0..4 {
                let q = (s.t * 0.075 + i as f32 * 0.25) % 1.0;
                g.with_alpha(clamp01(q * 6.0) * clamp01((1.0 - q) * 6.0), |g| cloud(g, SHORE + 380.0 - q * 3400.0, -640.0 - q * 260.0, 1.5 + q * 0.9, 0xffffff));
            }
        }
        for (name, x, y) in s.s("names").split('|').zip([(130.0, -330.0), (1960.0, 330.0), (SHORE + 330.0, 240.0)]).map(|(n, p)| (n, p.0, p.1)).filter(|n| !n.0.trim().is_empty()) {
            let half = (g.text_width(name.trim(), Face::Title, 44.0) / 2.0 + 30.0) / k;
            g.at(x.clamp(left + half, left + view / k - half), y, 0.0, 1.0 / k, 1.0 / k / tall_up, |g| tag(g, name.trim(), 0.0, 0.0, 44.0, CREAM));
        }
    });
    if show == "cycle" {
        sun(g, v.right - 150.0, if s.tall { -1010.0 } else { -780.0 }, 66.0, s.t);
    }
}
