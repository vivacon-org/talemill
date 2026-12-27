//! The sky and its light: what time it is, what the weather does, and clouds in three flat tones
//! that are calculated once for a scene and then drift.
use super::ink::*;
use crate::backgrounds::Set;
use crate::gfx::{clamp01, lerp, mix, rnd};
use skia_safe::{AlphaType, BlendMode, Canvas, ColorType, Data, Image, ImageInfo, Rect, SamplingOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;

#[derive(Clone, Copy)]
pub struct Air {
    pub top: u32,
    pub mid: u32,
    pub low: u32,
    /// Clouds: shade, half light, light.
    pub cloud: [u32; 3],
    /// The colour of light on everything that stands on the ground.
    pub light: u32,
    pub sun: Option<u32>,
    pub night: bool,
    /// 0 a few clouds at the horizon, 1 no blue left.
    pub cover: f32,
    pub snow: bool,
    pub rain: bool,
    pub storm: bool,
}

pub fn of(s: &Set) -> Air {
    let has = |k: &str| s.has(k);
    let (storm, rain, snow, fog) = (has("storm"), has("rain"), has("snow"), has("fog"));
    let day = Air { top: 0x1f6fd0, mid: 0x5fb2ec, low: 0xd4f0f6, cloud: [0x8fb2e4, 0xd6e6fa, 0xffffff], light: 0xffffff, sun: Some(0xfff6d8), night: false, cover: 0.42, snow, rain, storm };
    let a = if has("night") {
        Air { top: 0x0a1238, mid: 0x1c3474, low: 0x5a7cc0, cloud: [0x142354, 0x2c4888, 0x7f9cdc], light: 0x7088c8, sun: Some(0xf4f2ff), night: true, cover: 0.34, ..day }
    } else if has("dusk") {
        Air { top: 0x35479c, mid: 0xb0689c, low: 0xffc48a, cloud: [0x7a5298, 0xe87f80, 0xffd2a0], light: 0xffc4a4, sun: Some(0xffe0a8), cover: 0.50, ..day }
    } else if has("dawn") {
        Air { top: 0x5a7cc8, mid: 0xc0a4d4, low: 0xffdcc0, cloud: [0x9c8cc4, 0xf0b8c0, 0xfff0dc], light: 0xf8dce0, sun: Some(0xfff0d0), cover: 0.44, ..day }
    } else {
        day
    };
    if storm || rain {
        let k = if a.night { 0.55 } else { 1.0 };
        Air { top: times(0x2a3654, k), mid: times(0x56688c, k), low: times(0x9aa8bc, k), cloud: [times(0x36425f, k), times(0x65769a, k), times(0xa4b2c8, k)], light: if a.night { 0x5a6c9c } else { 0xa4b2cc }, sun: None, cover: 1.0, ..a }
    } else if fog {
        Air { top: mix(a.top, 0xb4b8c0, 0.75), mid: mix(a.mid, 0xc8c8c8, 0.75), low: mix(a.low, 0xdcd8cc, 0.7), light: mix(a.light, 0xc8c8cc, 0.6), sun: None, cover: 0.9, ..a }
    } else if snow {
        Air { top: mix(a.top, 0x7f94b8, 0.62), mid: mix(a.mid, 0xb4c4dc, 0.66), low: mix(a.low, 0xe8eef6, 0.6), cloud: [mix(a.cloud[0], 0x93a4c4, 0.6), mix(a.cloud[1], 0xc4d0e4, 0.6), mix(a.cloud[2], 0xeef3fa, 0.6)], light: mix(a.light, 0xd8e2f6, 0.6), sun: None, cover: 0.86, ..a }
    } else {
        a
    }
}

// ---- noise ----
fn h(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    n ^= n >> 15;
    n = n.wrapping_mul(0xC2B2_AE3D);
    n ^= n >> 13;
    (n & 0xffff) as f32 / 65535.0
}
/// Soft hills of chance, 0 to 1.
pub fn vn(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let e = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (fx, fy, ix, iy) = (e(fx), e(fy), ix as i32, iy as i32);
    lerp(lerp(h(ix, iy), h(ix + 1, iy), fx), lerp(h(ix, iy + 1), h(ix + 1, iy + 1), fx), fy)
}
pub fn fbm(mut x: f32, mut y: f32, n: usize) -> f32 {
    let (mut s, mut a) = (0.0, 0.5);
    for _ in 0..n {
        s += a * vn(x, y);
        (x, y) = (1.6 * x + 1.2 * y + 3.7, -1.2 * x + 1.6 * y + 3.7);
        a *= 0.5;
    }
    s
}
/// 1 in the middle of the nearest ball, less towards its edge. The balls lie where chance put them.
fn ball(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let mut near = 2.0f32;
    for i in -1..=1 {
        for j in -1..=1 {
            let (cx, cy) = (ix + i, iy + j);
            let (dx, dy) = (cx as f32 + h(cx, cy) - x, cy as f32 + h(cx + 71, cy - 113) - y);
            near = near.min(dx * dx + dy * dy);
        }
    }
    1.0 - near
}
/// Round heaps on round heaps, as clouds are built.
fn puff(mut x: f32, mut y: f32) -> f32 {
    let (mut s, mut a) = (0.0, 0.50);
    for _ in 0..4 {
        s += a * ball(x, y);
        (x, y) = (1.6 * x + 1.2 * y + 1.9, -1.2 * x + 1.6 * y + 1.9);
        a *= 0.46;
    }
    s - 0.10
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

/// How far the picture of the clouds goes beyond the stage, and points of it for one of the stage.
const EXTRA: (f32, f32) = (260.0, 620.0);
const FINE: f32 = 0.5;

fn paint(a: &Air, tall: bool, seed: u32) -> Option<Image> {
    let (w, high) = if tall { (1080.0, 1330.0) } else { (1920.0, 940.0) };
    let (pw, ph) = (((w + EXTRA.0 + EXTRA.1) * FINE) as usize, (high * FINE) as usize);
    let mut px = vec![0u8; pw * ph * 4];
    let ch = |c: u32| [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32];
    let (tones, haze) = (a.cloud.map(ch), ch(a.low));
    let off = (seed % 512) as f32 * 3.17;
    let den = |x: f32, y: f32, big: f32| {
        let (wx, wy) = (fbm(x * 1.1, y * 1.1, 3) - 0.45, fbm(x * 1.1 + 5.2, y * 1.1 + 5.2, 3) - 0.45);
        puff(x * big + wx * 0.4, y * big + wy * 0.4)
    };
    for row in 0..ph {
        // the height over the horizon, in thousands of points
        let up = (high - row as f32 / FINE) / 1000.0;
        for col in 0..pw {
            let x = col as f32 / FINE / 1000.0 + off;
            let (mut c, mut al) = ([0.0f32; 3], 0.0f32);
            // thin clouds, high up
            let thin = step(0.52, 0.80, fbm(x * 1.3, up * 7.0 + x * 0.8, 4) + 0.10 * a.cover) * 0.34 * step(0.35, 0.8, up);
            if thin > 0.0 {
                c = tones[2];
                al = thin;
            }
            for k in 0..2 {
                let kf = k as f32;
                let (qx, qy) = (x + kf * 3.1, up * 1.45 + kf * 7.7);
                let tower = 0.10 + (0.30 + 0.55 * kf + 0.8 * a.cover) * vn(x * (1.7 - 0.6 * kf) + kf * 9.0, 0.5).powf(1.4) * (0.5 + a.cover);
                let edge = if a.cover > 0.8 { 0.34 + 0.16 * step(0.2, 1.3, up) } else { 0.32 + 0.62 * step(0.0, 1.0, up / tower.max(0.05)) };
                let big = 3.6 - 1.5 * kf;
                let d = den(qx, qy, big);
                let cover = step(edge, edge + 0.035, d);
                if cover <= 0.0 {
                    continue;
                }
                // light comes from the upper right
                let lit = (d - den(qx + 0.030, qy + 0.048, big)) * 3.0 + 0.46 + 0.22 * step(0.0, tower.max(0.1), up);
                let tone = step(0.30, 0.38, lit) * 0.5 + step(0.62, 0.70, lit) * 0.5;
                let far = (-up * (7.0 - 3.0 * kf)).exp() * 0.75;
                for i in 0..3 {
                    let v = if tone < 0.5 { lerp(tones[0][i], tones[1][i], tone * 2.0) } else { lerp(tones[1][i], tones[2][i], tone * 2.0 - 1.0) };
                    let v = lerp(v, haze[i], far);
                    c[i] = if al > 0.0 { lerp(c[i], v, cover) } else { v };
                }
                al = al + (1.0 - al) * cover * (0.80 + 0.18 * kf);
            }
            let i = (row * pw + col) * 4;
            for q in 0..3 {
                px[i + q] = (c[q] * al).clamp(0.0, 255.0) as u8;
            }
            px[i + 3] = (al * 255.0) as u8;
        }
    }
    let info = ImageInfo::new((pw as i32, ph as i32), ColorType::RGBA8888, AlphaType::Premul, None);
    skia_safe::images::raster_from_data(&info, Data::new_copy(&px), pw * 4)
}

/// Skies that were painted lately. The lock is held while one is painted: the others would paint the same.
static SKIES: Mutex<Vec<(u64, Image)>> = Mutex::new(vec![]);

pub fn forget() {
    SKIES.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

fn clouds(a: &Air, s: &Set) -> Option<Image> {
    let mut k = DefaultHasher::new();
    s.args.iter().filter(|x| !matches!(x.0.as_str(), "scroll" | "cheer")).for_each(|x| x.hash(&mut k));
    let seed = k.finish() as u32;
    (a.top, a.cloud, s.tall, seed).hash(&mut k);
    let key = k.finish();
    let mut all = SKIES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = all.iter().position(|x| x.0 == key) {
        let hit = all.remove(i);
        all.push(hit);
    } else {
        let img = paint(a, s.tall, seed)?;
        if all.len() > 11 {
            all.remove(0);
        }
        all.push((key, img));
    }
    all.last().map(|x| x.1.clone())
}

/// The sky from the top of the picture down to the horizon.
pub fn sky(c: &Canvas, s: &Set, a: &Air, hz: f32) {
    let v = s.v;
    let high = if s.tall { 1330.0 } else { 940.0 };
    let top = hz - high;
    c.draw_rect(Rect::from_ltrb(v.left - 10.0, v.top - 10.0, v.right + 10.0, v.bottom + 10.0), &down(top, hz, &[(0.0, a.top, 1.0), (0.55, a.mid, 1.0), (1.0, a.low, 1.0)]));
    let sun = (s.f("sunx", if s.tall { 300.0 } else { 560.0 }) + s.cam * 0.9, v.top.max(top) + if s.tall { 330.0 } else { 190.0 });
    let sun = if s.has("dusk") || s.has("dawn") { (sun.0 * 0.6, hz - 130.0) } else { sun };
    if a.night {
        for i in 0..150 {
            let k = rnd(51, i);
            let tw = 0.55 + 0.45 * (s.t * (1.5 + k * 2.0) + i as f32).sin();
            let r = 0.8 + rnd(52, i).powi(5) * 3.4;
            c.draw_circle((v.left + rnd(50, i) * v.width(), top + k * k * high * 0.92), r, &fill(0xffffff, (0.30 + 0.7 * tw) * (1.0 - k * 0.6)));
        }
    }
    if let Some(l) = a.sun {
        c.draw_circle(sun, 420.0, &round(sun, 420.0, &[(0.0, l, 0.55), (0.35, l, 0.18), (1.0, l, 0.0)]));
        if a.night {
            c.draw_circle(sun, 64.0, &fill(0xfff8e4, 1.0));
            for (x, y, r) in [(-18.0, -14.0, 13.0), (20.0, 16.0, 9.0), (2.0, 30.0, 6.0), (24.0, -22.0, 6.0)] {
                c.draw_circle((sun.0 + x, sun.1 + y), r, &fill(0xe4dcc8, 0.8));
            }
        } else {
            c.draw_circle(sun, 58.0, &glow(l, 0.9, 16.0));
            c.draw_circle(sun, 46.0, &fill(0xffffff, 1.0));
        }
    }
    if let Some(img) = clouds(a, s) {
        let w = if s.tall { 1080.0 } else { 1920.0 };
        let x = -w / 2.0 - EXTRA.0 - (s.t * 5.0 + s.f("scroll", 0.0) * s.t * 0.05).min(EXTRA.1 - 40.0) + s.cam * 0.85;
        let to = Rect::from_xywh(x, top, img.width() as f32 / FINE, img.height() as f32 / FINE);
        c.draw_image_rect_with_sampling_options(&img, None, to, SamplingOptions::from(skia_safe::CubicResampler::mitchell()), &skia_safe::Paint::default());
    }
    // thicker air low down
    c.draw_rect(Rect::from_ltrb(v.left - 10.0, hz - 240.0, v.right + 10.0, hz + 4.0), &down(hz - 240.0, hz, &[(0.0, a.low, 0.0), (1.0, a.low, 0.62)]));
}

/// Rain, snow and the light of the sun over everything that is painted.
pub fn weather(c: &Canvas, s: &Set, a: &Air) {
    let v = s.v;
    if a.snow {
        for i in 0..130 {
            let deep = rnd(76, i);
            let k = (rnd(77, i) + s.t * (0.08 + 0.17 * deep)) % 1.0;
            let x = v.left + rnd(78, i) * v.width() + (s.t * (0.8 + deep) + i as f32).sin() * 26.0 - if a.storm { k * 260.0 } else { 0.0 };
            let r = 1.8 + deep * deep * 9.0;
            let at = (x, v.top + k * v.height());
            if r > 7.0 { c.draw_circle(at, r, &soft(0xffffff, 0.7, r * 0.35)) } else { c.draw_circle(at, r, &fill(0xffffff, 0.92)) };
        }
    }
    if a.rain {
        for i in 0..150 {
            let deep = rnd(32, i);
            let k = (rnd(31, i) + s.t * (1.6 + 1.3 * deep)) % 1.0;
            let (x, y) = (v.left - 60.0 + rnd(33, i) * (v.width() + 260.0) - k * 120.0, v.top + k * v.height());
            let l = 40.0 + 80.0 * deep;
            c.draw_line((x, y), (x - l * 0.13, y + l), &line(0xdcecff, 0.16 + 0.34 * deep, 1.4 + 1.8 * deep));
        }
    }
    if a.sun.is_some() && !a.night {
        let x = if s.tall { 300.0 } else { 560.0 };
        let mut p = round((x, v.top + 200.0), v.width() * 0.95, &[(0.0, 0xfff0c8, 0.26), (0.5, 0xfff0c8, 0.07), (1.0, 0xfff0c8, 0.0)]);
        p.set_blend_mode(BlendMode::Screen);
        c.draw_rect(v, &p);
    }
}
