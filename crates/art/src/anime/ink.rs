//! Brushes: lines that swell, shapes in two flat tones, soft light.
use crate::gfx::{curve, mix};
use skia_safe::{BlendMode, BlurStyle, Canvas, Color, MaskFilter, Paint, PaintStyle, Path, Point, TileMode};

pub type P = (f32, f32);

pub fn col(c: u32, a: f32) -> Color {
    Color::from_argb((a.clamp(0.0, 1.0) * 255.0) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8)
}
pub fn fill(c: u32, a: f32) -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true).set_color(col(c, a));
    p
}
pub fn soft(c: u32, a: f32, sigma: f32) -> Paint {
    let mut p = fill(c, a);
    p.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, sigma, None));
    p
}
pub fn glow(c: u32, a: f32, sigma: f32) -> Paint {
    let mut p = soft(c, a, sigma);
    p.set_blend_mode(BlendMode::Screen);
    p
}
pub fn line(c: u32, a: f32, w: f32) -> Paint {
    let mut p = fill(c, a);
    p.set_style(PaintStyle::Stroke).set_stroke_width(w).set_stroke_join(skia_safe::PaintJoin::Round).set_stroke_cap(skia_safe::PaintCap::Round);
    p
}
fn shades(stops: &[(f32, u32, f32)]) -> (Vec<Color>, Vec<f32>) {
    (stops.iter().map(|s| col(s.1, s.2)).collect(), stops.iter().map(|s| s.0).collect())
}
/// Colour that changes from one point to another: (place 0-1, colour, how solid).
#[allow(deprecated)]
pub fn between(a: P, b: P, stops: &[(f32, u32, f32)]) -> Paint {
    let (colors, at) = shades(stops);
    let mut p = fill(0xffffff, 1.0);
    p.set_shader(skia_safe::gradient_shader::linear((Point::new(a.0, a.1), Point::new(b.0, b.1)), colors.as_slice(), Some(at.as_slice()), TileMode::Clamp, None, None));
    p
}
pub fn down(y0: f32, y1: f32, stops: &[(f32, u32, f32)]) -> Paint {
    between((0.0, y0), (0.0, y1), stops)
}
#[allow(deprecated)]
pub fn round(at: P, r: f32, stops: &[(f32, u32, f32)]) -> Paint {
    let (colors, pos) = shades(stops);
    let mut p = fill(0xffffff, 1.0);
    p.set_shader(skia_safe::gradient_shader::radial((at.0, at.1), r, colors.as_slice(), Some(pos.as_slice()), TileMode::Clamp, None, None));
    p
}
pub fn poly(pts: &[P]) -> Path {
    crate::gfx::poly(pts)
}
/// Points on a smooth line through all given points.
pub fn smooth(pts: &[P], n: usize) -> Vec<P> {
    let last = pts.len() - 1;
    let g = |i: isize| pts[i.clamp(0, last as isize) as usize];
    let mut out = Vec::with_capacity(last * n + 1);
    for i in 0..last as isize {
        let (a, b, c, d) = (g(i - 1), g(i), g(i + 1), g(i + 2));
        for k in 0..n {
            let t = k as f32 / n as f32;
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            out.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
        }
    }
    out.push(pts[last]);
    out
}
/// A shape around a line; the width is a function of the way along it, 0 to 1.
pub fn ribbon(pts: &[P], width: impl Fn(f32) -> f32) -> Path {
    let n = pts.len();
    let (mut l, mut r) = (Vec::with_capacity(n * 2), Vec::with_capacity(n));
    for i in 0..n {
        let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(n - 1)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let k = (dx * dx + dy * dy).sqrt().max(0.001);
        let w = width(i as f32 / (n - 1) as f32) * 0.5;
        l.push((pts[i].0 - dy / k * w, pts[i].1 + dx / k * w));
        r.push((pts[i].0 + dy / k * w, pts[i].1 - dx / k * w));
    }
    r.reverse();
    l.extend(r);
    poly(&l)
}
/// A line of a pen: thin at both ends.
pub fn ink(c: &Canvas, pts: &[P], w: f32, color: u32) {
    ink_as(c, pts, |t| w * (0.12 + 0.88 * (t * std::f32::consts::PI).sin().max(0.0).powf(0.6)), color, 1.0);
}
pub fn ink_as(c: &Canvas, pts: &[P], w: impl Fn(f32) -> f32, color: u32, a: f32) {
    c.draw_path(&ribbon(&smooth(pts, 10), w), &fill(color, a));
}
pub fn inside(c: &Canvas, clip: &Path, f: impl FnOnce(&Canvas)) {
    c.save();
    c.clip_path(clip, None, Some(true));
    f(c);
    c.restore();
}
pub fn at(c: &Canvas, x: f32, y: f32, rot: f32, sx: f32, sy: f32, f: impl FnOnce(&Canvas)) {
    c.save();
    c.translate((x, y));
    if rot != 0.0 {
        c.rotate(rot, None);
    }
    c.scale((sx, sy));
    f(c);
    c.restore();
}

/// A colour in the light, in the shade, and its outline. Shades are not greyer but colder.
#[derive(Clone, Copy)]
pub struct Tone {
    pub base: u32,
    pub dark: u32,
    pub lit: u32,
    pub ink: u32,
}
impl Tone {
    pub fn of(c: u32) -> Self {
        let l = crate::look::lum(c);
        Self { base: c, dark: mix(times(c, 0.70), 0x4a3a80, if l > 0.75 { 0.34 } else { 0.24 }), lit: mix(c, 0xfff6e4, 0.42), ink: mix(times(c, 0.26), 0x24162a, 0.55) }
    }
    pub fn skin(c: u32) -> Self {
        // warm shades: light goes through skin
        Self { base: c, dark: mix(times(c, 0.84), 0xb0567c, 0.26), lit: mix(c, 0xffffff, 0.4), ink: mix(times(c, 0.34), 0x3a1a2c, 0.5) }
    }
}
/// A colour made darker or lighter by a number.
pub fn times(c: u32, k: f32) -> u32 {
    let ch = |s: u32| ((((c >> s) & 255) as f32 * k).clamp(0.0, 255.0) as u32) << s;
    ch(16) | ch(8) | ch(0)
}
/// A colour in the light of another colour (0xffffff changes nothing).
pub fn under(c: u32, light: u32) -> u32 {
    let ch = |s: u32| ((c >> s & 255) * (light >> s & 255) / 255) << s;
    ch(16) | ch(8) | ch(0)
}

/// A shape in two tones: the light comes from the upper right, so the shade is what is left of
/// the shape when it is moved there. "off" is how wide the shade is.
pub fn cel(c: &Canvas, p: &Path, t: &Tone, w: f32, off: f32) {
    if w > 0.0 {
        c.draw_path(p, &line(t.ink, 1.0, w));
    }
    c.draw_path(p, &fill(t.dark, 1.0));
    inside(c, p, |c| {
        c.draw_path(&p.with_offset((off, -off * 0.7)), &fill(t.base, 1.0));
    });
}
/// The same for an arm, a leg, a sleeve: thick at the start, thin at the end.
pub fn limb(c: &Canvas, pts: &[P], widths: &[f32], t: &Tone, w: f32) {
    let line_ = smooth(pts, 9);
    let wide = |k: f32| {
        let q = k * (widths.len() - 1) as f32;
        let i = (q as usize).min(widths.len() - 2);
        crate::gfx::lerp(widths[i], widths[i + 1], q - i as f32)
    };
    let p = ribbon(&line_, wide);
    cel(c, &p, t, w, widths[0] * 0.24);
}
/// A closed smooth shape.
pub fn blob(pts: &[P]) -> Path {
    curve(pts, true)
}
