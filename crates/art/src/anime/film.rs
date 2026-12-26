//! What a film camera does to a painted place: less colour, a warm or cold tone, light that leaks
//! into the picture, black bars in wide video.
use super::ink::*;
use crate::gfx::{Pen, rnd};
use skia_safe::{BlendMode, Canvas, Rect};

/// The tone of the style over everything in the picture.
pub fn grade(g: &Pen, full: Rect) {
    let l = &g.look.s;
    if l.saturation < 0.995 {
        let mut p = fill(0x808080, 1.0 - l.saturation);
        p.set_blend_mode(BlendMode::Saturation);
        g.c.draw_rect(full, &p);
    }
    if l.tint_strength > 0.0 {
        let c = crate::gfx::hex(&l.tint).unwrap_or(0xc8a06a);
        let mut p = fill(c, l.tint_strength);
        p.set_blend_mode(BlendMode::SoftLight);
        g.c.draw_rect(full, &p);
    }
}

/// Bars, a leak of light now and then, and darker edges.
pub fn frame(c: &Canvas, w: f32, h: f32, t: f32) {
    let n = (t / 5.0) as u32;
    let k = (t % 5.0) / 5.0;
    let a = (k * std::f32::consts::PI).sin() * (rnd(n, 3) - 0.45).max(0.0) * 0.8;
    if a > 0.01 {
        let left = rnd(n, 4) > 0.5;
        let x = if left { -w * 0.1 + k * w * 0.12 } else { w * 1.1 - k * w * 0.12 };
        let r = h * 0.62;
        let mut p = round((x, h * (0.2 + 0.6 * rnd(n, 5))), r, &[(0.0, 0xffb060, a), (0.5, 0xff6a3a, a * 0.35), (1.0, 0xff6a3a, 0.0)]);
        p.set_blend_mode(BlendMode::Screen);
        c.draw_rect(Rect::from_wh(w, h), &p);
    }
    if w > h {
        let bar = h * 0.055;
        c.draw_rect(Rect::from_wh(w, bar), &fill(0x000000, 1.0));
        c.draw_rect(Rect::from_xywh(0.0, h - bar, w, bar), &fill(0x000000, 1.0));
    }
}
