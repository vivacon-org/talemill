//! Pixel loops for the paper look. Plain integer code that the compiler turns
//! into SIMD on both Apple and Oracle ARM chips.

/// Three box blurs are close to a Gaussian.
fn blur(m: &mut Vec<u8>, w: usize, h: usize, sigma: f32) {
    let r = ((sigma * 0.94 + 0.2).round() as usize).max(1);
    let n = (2 * r + 1) as u32;
    let k = (65536 / n) + 1;
    let mut out = vec![0u8; m.len()];
    for _ in 0..3 {
        for (src, dst) in m.chunks_exact(w).zip(out.chunks_exact_mut(w)) {
            let mut s: u32 = src[..=r.min(w - 1)].iter().map(|v| *v as u32).sum();
            for x in 0..w {
                dst[x] = ((s * k) >> 16) as u8;
                if x + r + 1 < w {
                    s += src[x + r + 1] as u32;
                }
                if x >= r {
                    s -= src[x - r] as u32;
                }
            }
        }
        let mut acc = vec![0u32; w];
        for y in 0..=r.min(h - 1) {
            for (a, v) in acc.iter_mut().zip(&out[y * w..(y + 1) * w]) {
                *a += *v as u32;
            }
        }
        for y in 0..h {
            for (d, a) in m[y * w..(y + 1) * w].iter_mut().zip(&acc) {
                *d = ((a * k) >> 16) as u8;
            }
            if y + r + 1 < h {
                for (a, v) in acc.iter_mut().zip(&out[(y + r + 1) * w..(y + r + 2) * w]) {
                    *a += *v as u32;
                }
            }
            if y >= r {
                for (a, v) in acc.iter_mut().zip(&out[(y - r) * w..(y - r + 1) * w]) {
                    *a -= *v as u32;
                }
            }
        }
    }
}

pub struct Paper {
    /// Width of the cut-out edge around the drawing, 1 = normal, 0 = none; and its colour.
    pub edge: f32,
    pub color: u32,
    /// Shadow: x, y, softness in world units; strength 0-1.
    pub shadow: (f32, f32, f32, f32),
}

const SHADE: [u32; 3] = [0x1d, 0x14, 0x30];

/// Puts the paper edge and the shadow under a drawing (premultiplied RGBA).
pub fn cut_out(px: &mut [u8], w: usize, h: usize, scale: f32, p: &Paper) {
    let edge = [p.color >> 16 & 255, p.color >> 8 & 255, p.color & 255];
    let rimmed = p.edge > 0.0;
    // the soft parts are worked out at half size
    let (hw, hh) = (w / 2 + 2, h / 2 + 2);
    let mut a = vec![0u8; hw * hh];
    for y in 0..h / 2 {
        let (r0, r1) = (&px[y * 2 * w * 4..(y * 2 + 1) * w * 4], &px[(y * 2 + 1) * w * 4..(y * 2 + 2) * w * 4]);
        for x in 0..w / 2 {
            let i = x * 8 + 3;
            a[y * hw + x] = ((r0[i] as u32 + r0[i + 4] as u32 + r1[i] as u32 + r1[i + 4] as u32) / 4) as u8;
        }
    }
    let s = scale * 0.5;
    let grow = |b: u32| (b * 9).saturating_sub(140).min(255);
    let mut rim = vec![];
    let mut body = a;
    if rimmed {
        rim = body.clone();
        blur(&mut rim, hw, hh, 5.2 * s * p.edge);
        for (b, r) in body.iter_mut().zip(&rim) {
            *b = (*b).max(grow(*r as u32) as u8);
        }
    }
    blur(&mut body, hw, hh, p.shadow.2 * s);
    let (ox, oy) = ((p.shadow.0 * s).round() as i32, (p.shadow.1 * s).round() as i32);
    let dark = (p.shadow.3 * 256.0) as u32;
    // a row of a half-size mask, stretched to full width
    let row = |m: &[u8], y: usize, ox: i32, oy: i32, out: &mut [u16]| {
        let hy = (y as i32 - 1).div_euclid(2) - oy;
        let fy = if y % 2 == 1 { 1 } else { 3 };
        let at = |yy: i32| (yy >= 0 && (yy as usize) < hh).then(|| &m[yy as usize * hw..(yy as usize + 1) * hw]);
        let (r0, r1) = (at(hy), at(hy + 1));
        let get = |r: Option<&[u8]>, x: i32| r.map_or(0, |r| if x >= 0 && (x as usize) < hw { r[x as usize] as u16 } else { 0 });
        let col = |x: i32| get(r0, x) * (4 - fy) + get(r1, x) * fy;
        let mut x0 = -1 - ox;
        let (mut c0, mut c1) = (col(x0), col(x0 + 1));
        for (x, o) in out.iter_mut().enumerate() {
            let want = (x as i32 - 1).div_euclid(2) - ox;
            if want != x0 {
                x0 = want;
                c0 = c1;
                c1 = col(x0 + 1);
            }
            let fx = if x % 2 == 1 { 1 } else { 3 };
            *o = (c0 * (4 - fx) + c1 * fx) >> 4;
        }
    };
    let (mut e, mut d) = (vec![0u16; w], vec![0u16; w]);
    for y in 0..h {
        if rimmed {
            row(&rim, y, 0, 0, &mut e);
        }
        row(&body, y, ox, oy, &mut d);
        for ((q, e), d) in px[y * w * 4..(y + 1) * w * 4].chunks_exact_mut(4).zip(&e).zip(&d) {
            let left = 255 - q[3] as u32;
            if left == 0 || (*e | *d) == 0 {
                continue;
            }
            let ea = if rimmed { grow(*e as u32) } else { 0 } * left / 255;
            let sa = (*d as u32 * dark >> 8) * (left - ea) / 255;
            for c in 0..3 {
                q[c] = (q[c] as u32 + (edge[c] * ea + SHADE[c] * sa) / 255).min(255) as u8;
            }
            q[3] = (q[3] as u32 + ea + sa).min(255) as u8;
        }
    }
}

/// Darkening towards the corners, 0-87 per pixel.
pub fn vignette(w: usize, h: usize) -> Vec<u8> {
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let r = cx.hypot(cy);
    let mut v = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let d = (x as f32 - cx).hypot(y as f32 - cy) / r;
            v.push((((d - 0.58) / 0.42).clamp(0.0, 1.0) * 87.0) as u8);
        }
    }
    v
}

/// Paper fibre (soft light) and vignette in one pass. `fibre` is a tile of n x n strengths.
#[allow(clippy::too_many_arguments)]
pub fn finish(px: &mut [u8], w: usize, fibre: &[i16], n: usize, off: (usize, usize), vig: &[u8], grain: f32, corners: f32, dark: u32) {
    let dark = [(dark >> 16 & 255) as i16, (dark >> 8 & 255) as i16, (dark & 255) as i16];
    let (grain, corners) = ((grain * 64.0) as i32, (corners * 64.0) as i32);
    if grain == 0 && corners == 0 {
        return;
    }
    let mut line = vec![0i16; w];
    for (y, (row, vig)) in px.chunks_exact_mut(w * 4).zip(vig.chunks_exact(w)).enumerate() {
        let f = &fibre[((y + off.1) % n) * n..((y + off.1) % n + 1) * n];
        for (x, l) in line.iter_mut().enumerate() {
            *l = (f[(x + off.0) & (n - 1)] as i32 * grain >> 6) as i16;
        }
        for ((q, k), v) in row.chunks_exact_mut(4).zip(&line).zip(vig) {
            let v = (*v as i32 * corners >> 6) as i16;
            for (c, to) in dark.iter().enumerate() {
                let d = q[c] as i16;
                let d = d + ((((d * (255 - d)) >> 6) * k + 512) >> 10);
                q[c] = (d + (((to - d) * v + 128) >> 8)) as u8;
            }
        }
    }
}

/// Big picture points and few colours, like an old game.
pub fn pixelate(px: &mut [u8], w: usize, h: usize, size: usize) {
    const BAYER: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let size = size.max(2);
    for by in 0..h.div_ceil(size) {
        for bx in 0..w.div_ceil(size) {
            let (x0, y0) = (bx * size, by * size);
            let (x1, y1) = ((x0 + size).min(w), (y0 + size).min(h));
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                for q in px[(y * w + x0) * 4..(y * w + x1) * 4].chunks_exact(4) {
                    for c in 0..3 {
                        sum[c] += q[c] as u32;
                    }
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as u32;
            let d = BAYER[(by % 4) * 4 + bx % 4] - 8;
            // 10 levels per colour, the dither hides the steps
            let v = sum.map(|s| (((s / n) as i32 + d).clamp(0, 255) * 9 + 127) / 255 * 255 / 9);
            for y in y0..y1 {
                for q in px[(y * w + x0) * 4..(y * w + x1) * 4].chunks_exact_mut(4) {
                    for c in 0..3 {
                        q[c] = v[c] as u8;
                    }
                }
            }
        }
    }
}

/// Print dots: the darker the place, the bigger the dot.
pub fn dots(px: &mut [u8], w: usize, cell: usize, strength: f32) {
    let n = cell.max(4);
    let tau = std::f32::consts::TAU / n as f32;
    // a screen turned by 45 degrees
    let screen: Vec<u32> = (0..n * n).map(|i| ((((i % n) as f32 * tau).cos() * ((i / n) as f32 * tau).cos() + 1.0) * 127.5) as u32).collect();
    let ink = (strength * 90.0) as u32;
    for (y, row) in px.chunks_exact_mut(w * 4).enumerate() {
        let s = &screen[y % n * n..][..n];
        for (x, q) in row.chunks_exact_mut(4).enumerate() {
            let light = (q[0] as u32 * 77 + q[1] as u32 * 150 + q[2] as u32 * 29) >> 8;
            if s[x % n] * 200 / 256 + 40 > light + 26 {
                let k = 256 - ink;
                q[0] = (q[0] as u32 * k >> 8) as u8;
                q[1] = (q[1] as u32 * k >> 8) as u8;
                q[2] = (q[2] as u32 * k >> 8) as u8;
            }
        }
    }
}

/// The picture made of many small things: for every pixel the block whose colour
/// it takes (OWN = its own), and how much light falls on it (256 = as it is).
pub struct Cells {
    size: usize,
    across: usize,
    block: Vec<u32>,
    light: Vec<u16>,
}
const OWN: u32 = u32::MAX;

fn chaos(x: i32, y: i32, k: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ k.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// The nearest and the second nearest of points that are strewn over a grid.
fn nearest(x: f32, y: f32, jitter: f32) -> ((i32, i32), f32) {
    let (gx, gy) = (x.floor() as i32, y.floor() as i32);
    let (mut a, mut b, mut who) = (f32::MAX, f32::MAX, (gx, gy));
    for cy in gy - 1..=gy + 1 {
        for cx in gx - 1..=gx + 1 {
            let (px, py) = (cx as f32 + 0.5 + (chaos(cx, cy, 1) - 0.5) * jitter, cy as f32 + 0.5 + (chaos(cx, cy, 2) - 0.5) * jitter);
            let d = (px - x).hypot(py - y);
            if d < a {
                (b, a, who) = (a, d, (cx, cy));
            } else if d < b {
                b = d;
            }
        }
    }
    (who, b - a)
}

impl Cells {
    /// "lamp", "brick", "knit", "mosaic" or "glass"; size of one in pixels.
    pub fn new(kind: &str, w: usize, h: usize, size: usize) -> Self {
        let size = size.max(3);
        let (across, down) = (w.div_ceil(size), h.div_ceil(size));
        let s = size as f32;
        let (mut block, mut light) = (Vec::with_capacity(w * h), Vec::with_capacity(w * h));
        let at = |x: i32, y: i32| (y.clamp(0, down as i32 - 1) as usize * across + x.clamp(0, across as i32 - 1) as usize) as u32;
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
                let (bx, by) = (fx.floor() as i32, fy.floor() as i32);
                // -1 to 1 inside the block
                let (u, v) = ((fx.fract() - 0.5) * 2.0, (fy.fract() - 0.5) * 2.0);
                let d = u.hypot(v);
                let (b, l) = match kind {
                    "lamp" => (at(bx, by), if d < 0.9 { 1.22 - 0.2 * d * d } else { 0.5 }),
                    "brick" => {
                        let mut l = 1.0;
                        if u > 0.86 || v > 0.86 { l = 0.74 } else if u < -0.86 || v < -0.86 { l = 1.12 }
                        let sun = -(u + v) / 1.414;
                        if d < 0.5 { l = 1.1 } else if d < 0.7 { l = 1.04 + 0.34 * sun / d.max(0.1) } else if d < 0.9 && sun < -0.3 { l *= 0.82 }
                        (at(bx, by), l)
                    }
                    "knit" => {
                        // two threads lean against each other like a V
                        let a = u.abs();
                        let row = fy + a * 0.62;
                        let q = (row.fract() - 0.5).abs() * 2.0;
                        let edge = (a.min(1.0 - a) * 7.0).min(1.0);
                        let twist = ((row.fract() * 2.0 + a * 1.5) * std::f32::consts::TAU).sin();
                        (at(bx, row.floor() as i32), (1.14 - 0.42 * q.powf(2.6)) * (0.82 + 0.18 * edge) * (1.0 + 0.045 * twist))
                    }
                    "mosaic" => {
                        let (c, gap) = nearest(fx, fy, 0.62);
                        (at(c.0, c.1), if gap < 0.11 { 0.6 } else { 0.9 + 0.24 * chaos(c.0, c.1, 3) })
                    }
                    _ => {
                        let (c, gap) = nearest(fx, fy, 0.95);
                        // lead between the panes, and glass that is thicker in some places
                        let wave = ((fx * 5.0 + chaos(c.0, c.1, 4) * 9.0).sin() * (fy * 4.0).cos()) * 0.06;
                        (OWN, if gap < 0.045 { 0.08 } else if gap < 0.075 { 0.6 } else { 0.9 + 0.36 * chaos(c.0, c.1, 3) + wave })
                    }
                };
                block.push(b);
                light.push((l * 256.0) as u16);
            }
        }
        Self { size, across, block, light }
    }

    pub fn lay(&self, px: &mut [u8], w: usize) {
        let rows = px.len() / (w * 4);
        let mut color = vec![[0u32; 4]; self.across * rows.div_ceil(self.size)];
        if self.block.first() != Some(&OWN) {
            for (y, row) in px.chunks_exact(w * 4).enumerate() {
                let line = &mut color[y / self.size * self.across..][..self.across];
                for (q, c) in row.chunks(self.size * 4).zip(line) {
                    for p in q.chunks_exact(4) {
                        for i in 0..3 {
                            c[i] += p[i] as u32;
                        }
                    }
                    c[3] += q.len() as u32 / 4;
                }
            }
            for c in &mut color {
                let n = c[3].max(1);
                *c = [c[0] / n, c[1] / n, c[2] / n, 0];
            }
        }
        for ((p, b), l) in px.chunks_exact_mut(4).zip(&self.block).zip(&self.light) {
            let l = *l as u32;
            let own = [p[0] as u32, p[1] as u32, p[2] as u32, 0];
            let c = if *b == OWN { &own } else { &color[*b as usize] };
            for i in 0..3 {
                p[i] = (c[i] * l >> 8).min(255) as u8;
            }
        }
    }
}

/// The colours are printed one after the other, and not exactly on one another.
pub fn misprint(px: &mut [u8], w: usize, by: usize) {
    let old = px.to_vec();
    let (row, down) = (w * 4, by * 2 / 3);
    let rows = px.len() / row;
    for y in 0..rows {
        let (red, blue) = (&old[y.saturating_sub(down) * row..][..row], &old[(y + down).min(rows - 1) * row..][..row]);
        let line = &mut px[y * row..][..row];
        for x in 0..w {
            line[x * 4] = red[x.saturating_sub(by) * 4];
            line[x * 4 + 2] = blue[(x + by).min(w - 1) * 4 + 2];
        }
    }
}

/// An old video tape: colours that run, lines, and a band of noise that wanders down.
pub fn tape(px: &mut [u8], w: usize, h: usize, t: f32, k: f32, scale: f32) {
    let mut old = vec![0u8; w * 4];
    let shift = (6.0 * k * scale).round() as i32;
    let band = (t * 0.13).fract() * 1.3 * h as f32;
    let thick = (3.0 * scale).max(1.0);
    let tick = (t * 24.0) as i32;
    for (y, line) in px.chunks_exact_mut(w * 4).enumerate() {
        old.copy_from_slice(line);
        let near = (1.0 - (y as f32 - band).abs() / (46.0 * scale)).max(0.0);
        let shake = (chaos(y as i32 / thick as i32, tick, 5) - 0.5) * 60.0 * near * k * scale;
        let off = (((y as f32 / h as f32 * 21.0 + t * 2.3).sin() * 1.3 * scale + shake) as i32).clamp(-(w as i32) / 4, w as i32 / 4);
        let dim = if (y as f32 / thick) as i32 % 2 == 0 { 256 } else { (256.0 - 44.0 * k) as u32 };
        let at = |x: i32| x.clamp(0, w as i32 - 1) as usize * 4;
        for x in 0..w {
            let i = x as i32 + off;
            let snow = if near > 0.0 && chaos(x as i32 / (5.0 * scale).max(1.0) as i32, y as i32 / thick as i32 + tick * 977, 6) > 1.0 - 0.2 * near * k { 90 } else { 0 };
            let c = [old[at(i - shift)], old[at(i) + 1], old[at(i + shift) + 2]];
            for (j, c) in c.into_iter().enumerate() {
                line[x * 4 + j] = ((c as u32 * dim >> 8) + snow).min(255) as u8;
            }
        }
    }
}
