//! What shapes are made of: soft clay, light tubes, water colour, engraving.
//! The pen asks here; "flat" never comes this way.
use crate::gfx::*;
use crate::look::{Medium, lum, vivid};
use skia_safe::{BlurStyle, MaskFilter, Paint, Path, PathBuilder, Point, Rect, TileMode, paint, path_utils::fill_path_with_paint};

fn soft(p: &mut Paint, sigma: f32) {
    p.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, sigma, None));
}

/// Light from the upper left on something round.
fn round_light(b: Rect, c: u32, k: f32) -> Option<skia_safe::Shader> {
    let r = b.width().max(b.height()) * 0.86 + 1.0;
    let at = (b.left + b.width() * 0.34, b.top + b.height() * 0.24);
    let colors = [col(light(c, 0.34 * k)), col(c), col(dark(c, 0.36 * k))];
    #[allow(deprecated)]
    skia_safe::gradient_shader::radial(at, r, colors.as_slice(), Some([0.0, 0.48, 1.0].as_slice()), TileMode::Clamp, None, None)
}

impl Pen<'_> {
    /// Fills a shape; false when the plain way is right.
    pub(crate) fn fill_medium(&self, path: &Path, c: u32) -> bool {
        let (l, k) = (self.look, self.look.s.strength);
        let b = *path.bounds();
        let thin = b.width().min(b.height());
        if thin < 9.0 || c == INK {
            return false;
        }
        let base = l.fill(c);
        match l.medium {
            Medium::Clay => {
                let mut p = Self::plain(col(base));
                p.set_shader(round_light(b, base, k));
                self.c.draw_path(path, &self.shaky(p));
            }
            Medium::Water => self.wash(path, base, b, k),
            Medium::Hatch => {
                self.c.draw_path(path, &self.shaky(Self::plain(col(base))));
                // the sky is engraved with long level lines, a coat with slanted ones
                let angle = if b.width() > 1000.0 { 0.0 } else { 42.0 };
                self.hatch(path, (1.0 - lum(l.tone(c))) * k, angle);
            }
            _ => return false,
        }
        true
    }

    /// Wet paint: uneven inside, darker where it dried at the rim.
    fn wash(&self, path: &Path, c: u32, b: Rect, k: f32) {
        let seed = (b.width() * 3.0) as u32 * 31 + (b.height() * 3.0) as u32;
        let a = rnd(seed, 1) * std::f32::consts::TAU;
        let (cx, cy) = (b.center_x(), b.center_y());
        let (dx, dy) = (a.cos() * b.width() * 0.5, a.sin() * b.height() * 0.5);
        let mut p = Self::plain(col(c));
        let colors = [col(light(c, 0.42 * k)), col(light(c, 0.10 * k)), col(dark(c, 0.07 * k))];
        #[allow(deprecated)]
        p.set_shader(skia_safe::gradient_shader::linear((Point::new(cx - dx, cy - dy), Point::new(cx + dx, cy + dy)), colors.as_slice(), None, TileMode::Clamp, None, None));
        self.c.draw_path(path, &self.shaky(p));
        if b.width().min(b.height()) < 16.0 {
            return;
        }
        self.c.save();
        self.c.clip_path(path, None, Some(true));
        if b.width().max(b.height()) > 90.0 {
            for i in 0..3 {
                let (x, y) = (b.left + rnd(seed, i + 5) * b.width(), b.top + rnd(seed, i + 9) * b.height());
                let r = b.width().min(b.height()) * (0.18 + 0.22 * rnd(seed, i + 13));
                let mut p = Self::plain(cola(if i == 0 { dark(c, 0.25) } else { light(c, 0.7) }, 0.20 * k));
                soft(&mut p, r * 0.35);
                self.c.draw_oval(Rect::from_xywh(x - r, y - r * 0.7, r * 2.0, r * 1.4), &p);
            }
        }
        let w = (b.width().min(b.height()) * 0.10).clamp(4.0, 13.0);
        let mut rim = Self::stroke_plain(cola(dark(c, 0.42), 0.42 * k), w);
        soft(&mut rim, w * 0.28);
        self.c.draw_path(path, &self.shaky(rim));
        self.c.restore();
    }

    /// Lines instead of a shade; "tone" 0 is paper, 1 is black.
    pub(crate) fn hatch(&self, clip: &Path, tone: f32, angle: f32) {
        if tone < 0.12 {
            return;
        }
        let tone = tone.min(1.0);
        self.c.save();
        self.c.clip_path(clip, None, Some(true));
        let b = *clip.bounds();
        // only the part that can be seen
        let seen = self.c.local_clip_bounds().and_then(|c| { let mut r = b; r.intersect(c).then_some(r) });
        if let Some(seen) = seen {
            self.lines(b, seen, lerp(13.0, 6.2, tone), lerp(0.13, 0.46, tone), angle);
            if tone > 0.52 {
                self.lines(b, seen, lerp(13.0, 7.0, tone), lerp(0.05, 0.36, (tone - 0.52) / 0.48), angle - 64.0);
            }
        }
        self.c.restore();
    }

    fn lines(&self, b: Rect, seen: Rect, step: f32, weight: f32, angle: f32) {
        let a = angle.to_radians();
        let (d, n) = ((a.cos(), a.sin()), (-a.sin(), a.cos()));
        let o = (b.center_x(), b.center_y());
        // how far the seen part reaches along and across the lines
        let corners = [(seen.left, seen.top), (seen.right, seen.top), (seen.left, seen.bottom), (seen.right, seen.bottom)];
        let reach = |v: (f32, f32)| corners.iter().map(|c| (c.0 - o.0) * v.0 + (c.1 - o.1) * v.1).fold((f32::MAX, f32::MIN), |m, x| (m.0.min(x), m.1.max(x)));
        let ((u0, u1), (v0, v1)) = (reach(d), reach(n));
        let mut p = PathBuilder::new();
        let mut i = (v0 / step).floor();
        while i * step <= v1 {
            let v = i * step;
            // a hand that cuts copper is steady, but it is a hand
            let mut u = (u0 / 46.0).floor() * 46.0;
            let at = |u: f32| {
                let w = v + (u * 0.021 + i * 0.55).sin() * step * 0.16;
                (o.0 + d.0 * u + n.0 * w, o.1 + d.1 * u + n.1 * w)
            };
            p.move_to(at(u));
            while u < u1 {
                u += 46.0;
                p.line_to(at(u));
            }
            i += 1.0;
        }
        let ink = self.look.fill(INK);
        self.c.draw_path(&p.detach(), &Self::stroke_plain(col(ink), step * weight));
    }

    /// A tube of light: a wide glow and a nearly white core.
    pub(crate) fn tube(&self, path: &Path, c: u32, w: f32, a: f32) {
        let k = self.look.s.strength;
        let b = path.bounds();
        if b.width().max(b.height()) > 12.0 {
            let mut g = Self::stroke_plain(cola(c, 0.55 * a * k), w * 2.2 + 5.0);
            soft(&mut g, 7.0 + w * 0.6);
            self.c.draw_path(path, &self.shaky(g));
        }
        self.c.draw_path(path, &self.shaky(Self::stroke_plain(cola(c, a), w)));
        self.c.draw_path(path, &self.shaky(Self::stroke_plain(cola(light(c, 0.72), a), w * 0.42)));
    }

    /// An arm or a leg; false when the plain way is right.
    pub(crate) fn limb_medium(&self, path: &Path, c: u32, w: f32) -> bool {
        let (l, k) = (self.look, self.look.s.strength);
        let base = l.fill(c);
        let part = |dx: f32, dy: f32, c: u32, a: f32, w: f32, blur: f32| {
            let mut p = Self::stroke_plain(cola(c, a), w);
            if blur > 0.0 {
                soft(&mut p, blur);
            }
            self.c.save();
            self.c.translate((dx, dy));
            self.c.draw_path(path, &p);
            self.c.restore();
        };
        let rim = self.w * l.s.outline;
        match l.medium {
            Medium::Clay => {
                part(0.0, 0.0, dark(base, 0.20 * k), 1.0, w, 0.0);
                part(-w * 0.05, -w * 0.06, base, 1.0, w * 0.74, w * 0.08);
                part(-w * 0.15, -w * 0.15, light(base, 0.42 * k), 0.8, w * 0.22, w * 0.10);
            }
            Medium::Water => {
                if rim > 0.0 {
                    part(0.0, 0.0, l.outline(c), 1.0, w + rim * 2.0, 0.0);
                }
                part(0.0, 0.0, dark(base, 0.20 * k), 1.0, w, 0.0);
                part(-w * 0.03, -w * 0.03, light(base, 0.12 * k), 1.0, w * 0.72, w * 0.07);
            }
            Medium::Neon => {
                self.tube(path, l.outline(c), w + rim * 2.0, 1.0);
                part(0.0, 0.0, base, 1.0, w, 0.0);
            }
            Medium::Hatch => {
                part(0.0, 0.0, l.outline(c), 1.0, w + rim * 2.0, 0.0);
                part(0.0, 0.0, base, 1.0, w, 0.0);
                let mut out = PathBuilder::new();
                let mut p = Self::stroke_plain(col(base), w);
                p.set_style(paint::Style::Stroke);
                if fill_path_with_paint(path, &p, &mut out, None, None) {
                    self.hatch(&out.detach(), (1.0 - lum(l.tone(c))) * k, 42.0);
                }
            }
            Medium::Flat => return false,
        }
        true
    }

    /// A hand with a marker whose tip is at (x, y).
    pub fn drawing_hand(&self, x: f32, y: f32) {
        self.at(x, y, 0.0, 1.25, 1.25, |g| {
            // the arm comes from below
            g.shape(&poly(&[(118.0, 176.0), (196.0, 132.0), (520.0, 760.0), (380.0, 830.0)]), 0x3d5a80);
            g.shape(&poly(&[(108.0, 168.0), (196.0, 118.0), (222.0, 166.0), (134.0, 216.0)]), CREAM);
            g.shape(&poly(&[(0.0, 0.0), (22.0, 10.0), (12.0, 24.0)]), 0x222222);
            g.shape(&poly(&[(14.0, 26.0), (26.0, 10.0), (150.0, 104.0), (128.0, 134.0)]), 0xe4483b);
            let skin = 0xe9b58a;
            g.shape(&curve(&[(54.0, 82.0), (104.0, 56.0), (164.0, 78.0), (200.0, 128.0), (176.0, 176.0), (118.0, 178.0), (74.0, 138.0)], true), skin);
            for i in 0..3 {
                let o = i as f32 * 25.0;
                g.shape(&curve(&[(46.0 + o * 0.7, 74.0 + o), (76.0 + o * 0.7, 62.0 + o), (108.0 + o * 0.6, 88.0 + o), (92.0 + o * 0.6, 108.0 + o), (60.0 + o * 0.7, 100.0 + o)], true), skin);
            }
            g.shape(&curve(&[(52.0, 34.0), (74.0, 28.0), (140.0, 62.0), (138.0, 88.0), (112.0, 88.0), (58.0, 58.0)], true), skin);
        });
    }

    /// Big words that shine.
    pub(crate) fn shine(&self, s: &str, x: f32, y: f32, font: &skia_safe::Font, c: u32) {
        let mut p = Self::stroke_plain(cola(vivid(c), 0.6 * self.look.s.strength), font.size() * 0.10);
        soft(&mut p, font.size() * 0.13);
        self.c.draw_str(s, (x, y), font, &p);
    }
}
