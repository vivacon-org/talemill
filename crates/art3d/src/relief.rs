//! A flat drawing becomes a thick piece of plastic: how far every point is from the edge of
//! the drawing gives it its round side, and lines inside the drawing become small grooves.
use anyhow::{Context, Result};
use studio_art::gfx::hash;

const PRINT: usize = 512;
const HEIGHT: usize = 256;

pub struct Relief {
    pub key: u64,
    /// Width divided by height of the drawing.
    pub shape: f32,
    /// The colours in five sizes, 512 to 32 wide.
    pub prints: Vec<Vec<u8>>,
    /// (distance to the edge, height of the surface) as half numbers, 256 x 256.
    pub heights: Vec<[u16; 2]>,
    /// How much of the box is filled: (left, top, right, bottom), 0 to 1.
    pub filled: [f32; 4],
}

impl Relief {
    pub fn from_png(name: &str, png: &[u8]) -> Result<Self> {
        let mut d = png::Decoder::new(std::io::Cursor::new(png));
        d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut r = d.read_info().context("the drawing is not readable")?;
        let mut px = vec![0; r.output_buffer_size().context("the drawing is too large")?];
        let i = r.next_frame(&mut px)?;
        Ok(Self::from_rgba(name, &px, i.width as usize, i.height as usize))
    }

    /// From colours with alpha. The drawing fills the box: x and y are stretched to a square.
    pub fn from_rgba(name: &str, px: &[u8], w: usize, h: usize) -> Self {
        let big = resized(px, w, h, PRINT);
        let small = resized(px, w, h, HEIGHT);
        let inside: Vec<bool> = small.iter().map(|p| p[3] > 0.5).collect();
        let shape = w as f32 / h as f32;
        let edge = distances(&inside, HEIGHT, shape);
        let tone: Vec<f32> = small.iter().map(|p| p[0] * 0.3 + p[1] * 0.55 + p[2] * 0.15).collect();
        let heights = (0..HEIGHT * HEIGHT).map(|i| [half(edge[i]), half(groove(&tone, &inside, i))]).collect();
        Self { key: key(name, px), shape, prints: prints(big), heights, filled: filled(&inside) }
    }
}

fn key(name: &str, px: &[u8]) -> u64 {
    let all = px.chunks(4096).fold(0u32, |h, c| h.rotate_left(5) ^ c.iter().step_by(7).fold(h, |h, b| (h ^ *b as u32).wrapping_mul(16777619)));
    (hash(name) as u64) << 32 | all as u64
}

/// To a square of this side, colours weighted by how solid they are.
fn resized(px: &[u8], w: usize, h: usize, side: usize) -> Vec<[f32; 4]> {
    let one = |v: usize, n: usize| (v as f32 * n as f32 / side as f32, (v + 1) as f32 * n as f32 / side as f32);
    let mut out = Vec::with_capacity(side * side);
    for y in 0..side {
        let (y0, y1) = one(y, h);
        for x in 0..side {
            let (x0, x1) = one(x, w);
            let (mut c, mut n) = ([0.0f32; 4], 0.0);
            for sy in y0 as usize..(y1.ceil() as usize).max(y0 as usize + 1).min(h) {
                for sx in x0 as usize..(x1.ceil() as usize).max(x0 as usize + 1).min(w) {
                    let p = &px[(sy * w + sx) * 4..][..4];
                    let a = p[3] as f32 / 255.0;
                    for k in 0..3 {
                        c[k] += p[k] as f32 / 255.0 * a;
                    }
                    c[3] += a;
                    n += 1.0;
                }
            }
            let a = c[3].max(1e-4);
            out.push([c[0] / a, c[1] / a, c[2] / a, c[3] / f32::max(n, 1.0)]);
        }
    }
    out
}

/// Colours in five sizes. Empty places take the colour of their neighbours, so the round side has a colour.
fn prints(mut now: Vec<[f32; 4]>) -> Vec<Vec<u8>> {
    let mut side = PRINT;
    let mut levels = vec![now.clone()];
    while side > 2 {
        let s = side / 2;
        now = (0..s * s)
            .map(|i| {
                let (x, y) = (i % s * 2, i / s * 2);
                let mut c = [0.0f32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = now[(y + dy) * side + x + dx];
                    (0..3).for_each(|k| c[k] += p[k] * p[3]);
                    c[3] += p[3];
                }
                let a = c[3].max(1e-5);
                [c[0] / a, c[1] / a, c[2] / a, c[3] / 4.0]
            })
            .collect();
        levels.push(now.clone());
        side = s;
    }
    // from the smallest up: where nothing is, the smaller picture knows
    for l in (0..levels.len() - 1).rev() {
        let (a, b) = levels.split_at_mut(l + 1);
        let side = PRINT >> l;
        for (i, p) in a[l].iter_mut().enumerate() {
            let q = b[0][i / side / 2 * (side / 2) + i % side / 2];
            (0..3).for_each(|k| p[k] = p[k] * p[3] + q[k] * (1.0 - p[3]));
        }
    }
    levels.into_iter().take(5).map(|l| l.iter().flat_map(|p| [p[0], p[1], p[2], 1.0].map(|v| (v * 255.0).round() as u8)).collect()).collect()
}

/// How far every point is from the edge, less than 0 inside. 1 = half the width of the drawing.
fn distances(inside: &[bool], n: usize, shape: f32) -> Vec<f32> {
    let step = (2.0 / n as f32, 2.0 / n as f32 / shape);
    let out = nearest(inside, n, step, true);
    let into = nearest(inside, n, step, false);
    let raw: Vec<f32> = out.iter().zip(&into).map(|(o, i)| if *o > 0.0 { o - step.0 * 0.5 } else { step.0 * 0.5 - i }).collect();
    smoothed(&smoothed(&raw, n), n)
}
fn smoothed(v: &[f32], n: usize) -> Vec<f32> {
    let at = |x: i32, y: i32| v[y.clamp(0, n as i32 - 1) as usize * n + x.clamp(0, n as i32 - 1) as usize];
    (0..n * n)
        .map(|i| {
            let (x, y) = ((i % n) as i32, (i / n) as i32);
            (at(x, y) * 4.0 + (at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1)) * 2.0 + at(x - 1, y - 1) + at(x + 1, y - 1) + at(x - 1, y + 1) + at(x + 1, y + 1)) / 16.0
        })
        .collect()
}
/// Distance to the nearest point that is (or is not) inside; exact, first along the rows, then the columns.
fn nearest(inside: &[bool], n: usize, step: (f32, f32), want: bool) -> Vec<f32> {
    const FAR: f32 = 1e6;
    let mut d: Vec<f32> = inside.iter().map(|i| if *i == want { 0.0 } else { FAR }).collect();
    let mut line = vec![0.0; n];
    for y in 0..n {
        line.copy_from_slice(&d[y * n..][..n]);
        d[y * n..][..n].copy_from_slice(&lowest(&line, step.0));
    }
    for x in 0..n {
        (0..n).for_each(|y| line[y] = d[y * n + x]);
        lowest(&line, step.1).iter().enumerate().for_each(|(y, v)| d[y * n + x] = *v);
    }
    d.iter().map(|v| v.sqrt()).collect()
}
/// Lower envelope of parabolas (Felzenszwalb and Huttenlocher).
fn lowest(f: &[f32], step: f32) -> Vec<f32> {
    let n = f.len();
    let s2 = step * step;
    let (mut v, mut z) = (vec![0usize; n], vec![0.0f32; n + 1]);
    let mut k = 0;
    (z[0], z[1]) = (f32::MIN, f32::MAX);
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] / s2 + (q * q) as f32) - (f[p] / s2 + (p * p) as f32)) / (2.0 * (q - p) as f32);
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            k += 1;
            (v[k], z[k], z[k + 1]) = (q, s, f32::MAX);
            break;
        }
    }
    k = 0;
    (0..n)
        .map(|q| {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            let d = q as f32 - v[k] as f32;
            d * d * s2 + f[v[k]]
        })
        .collect()
}

/// 0 on a flat colour, down to -1 where two colours meet.
fn groove(tone: &[f32], inside: &[bool], i: usize) -> f32 {
    let n = HEIGHT as i32;
    let (x, y) = (i as i32 % n, i as i32 / n);
    let (mut sum, mut all) = (0.0, 0.0);
    for dy in -2..=2i32 {
        for dx in -2..=2i32 {
            let at = |x: i32, y: i32| (y.clamp(0, n - 1) * n + x.clamp(0, n - 1)) as usize;
            let (a, b, c) = (at(x + dx, y + dy), at(x + dx + 1, y + dy), at(x + dx, y + dy + 1));
            let w = 1.0 / (1.0 + (dx * dx + dy * dy) as f32);
            all += w;
            if inside[a] && inside[b] && inside[c] {
                sum += w * ((tone[a] - tone[b]).abs() + (tone[a] - tone[c]).abs()).min(0.5) * 2.0;
            }
        }
    }
    -(sum / all).min(1.0)
}

fn filled(inside: &[bool]) -> [f32; 4] {
    let n = HEIGHT;
    let mut b = [1.0f32, 1.0, 0.0, 0.0];
    for (i, _) in inside.iter().enumerate().filter(|(_, i)| **i) {
        let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    if b[2] <= b[0] { [0.0, 0.0, 1.0, 1.0] } else { b }
}

/// A number in 16 bits, as the graphics chip wants it. Small numbers become 0.
pub fn half(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = (b >> 16 & 0x8000) as u16;
    let e = (b >> 23 & 255) as i32 - 112;
    if e <= 0 {
        return sign;
    }
    if e >= 31 {
        return sign | 0x7bff;
    }
    sign | ((e as u32) << 10 | (b >> 13 & 0x3ff)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_16_bits() {
        assert_eq!((half(0.0), half(1.0), half(-2.0), half(0.5)), (0, 0x3c00, 0xc000, 0x3800));
        assert_eq!(half(1e9), 0x7bff);
    }

    #[test]
    fn the_distance_to_the_edge_of_a_square() {
        // a full square in the middle, half as wide as the picture
        let (w, h) = (64, 64);
        let px: Vec<u8> = (0..w * h).flat_map(|i| if (16..48).contains(&(i % w)) && (16..48).contains(&(i / w)) { [200, 30, 30, 255] } else { [0; 4] }).collect();
        let r = Relief::from_rgba("square", &px, w, h);
        let small = resized(&px, w, h, HEIGHT);
        let d = distances(&small.iter().map(|p| p[3] > 0.5).collect::<Vec<_>>(), HEIGHT, 1.0);
        let at = |x: usize, y: usize| d[y * HEIGHT + x];
        assert!((at(128, 128) + 0.5).abs() < 0.02, "middle {}", at(128, 128));
        assert!((at(10, 128) - 0.42).abs() < 0.02, "outside {}", at(10, 128));
        assert_eq!(r.filled.map(|v| (v * 4.0).round()), [1.0, 1.0, 3.0, 3.0]);
        // the empty part has the colour of the square, so its round side is red too
        assert_eq!(&r.prints[0][..3], &[200, 30, 30]);
        assert_eq!(r.prints.iter().map(|p| p.len()).collect::<Vec<_>>(), [512, 256, 128, 64, 32].map(|s| s * s * 4));
    }
}
