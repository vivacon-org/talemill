//! RGB -> the colours of a video file (BT.709, 4:2:0, "tv" range).
//!
//! FFmpeg can do this too, but on one core, and the picture goes to it through a pipe: 8 MB as
//! RGBA, 3 MB like this. Here every core converts the picture that it has just drawn. That
//! leaves FFmpeg with nothing to calculate.

/// 65536 = 1. Brightness has its own numbers, the two colours are differences to it.
const Y: [i32; 3] = [11966, 40254, 4064];
const CB: [i32; 3] = [-6596, -22188, 28784];
const CR: [i32; 3] = [28784, -26145, -2639];
const HALF: i32 = 1 << 15;

/// Pixels that are worked on together: the processor calculates many equal things at once when
/// red, green and blue lie apart.
const LANES: usize = 16;

/// Width and height are even. First the brightness of every pixel, then one blue and one red
/// number for every four pixels.
pub fn yuv420(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 3 / 2];
    let (bright, colour) = out.split_at_mut(w * h);
    let light = |r: u8, g: u8, b: u8| (((Y[0] * r as i32 + Y[1] * g as i32 + Y[2] * b as i32 + HALF) >> 16) + 16) as u8;
    let mut pixels = rgba.chunks_exact(4 * LANES);
    let mut to = bright.chunks_exact_mut(LANES);
    for (p, y) in (&mut pixels).zip(&mut to) {
        let (mut r, mut g, mut b) = ([0u8; LANES], [0u8; LANES], [0u8; LANES]);
        for i in 0..LANES {
            (r[i], g[i], b[i]) = (p[4 * i], p[4 * i + 1], p[4 * i + 2]);
        }
        for i in 0..LANES {
            y[i] = light(r[i], g[i], b[i]);
        }
    }
    for (p, y) in pixels.remainder().chunks_exact(4).zip(to.into_remainder()) {
        *y = light(p[0], p[1], p[2]);
    }

    let (blue, red) = colour.split_at_mut(w * h / 4);
    // the sum of four pixels: two bits more to shift away
    let one = |k: [i32; 3], r: i32, g: i32, b: i32| (((k[0] * r + k[1] * g + k[2] * b + 4 * HALF) >> 18) + 128).clamp(0, 255) as u8;
    let half = w / 2;
    let mut sums = vec![[0i32; 3]; half];
    for (two, (blue, red)) in rgba.chunks_exact(w * 8).zip(blue.chunks_exact_mut(half).zip(red.chunks_exact_mut(half))) {
        let (a, b) = two.split_at(w * 4);
        for ((s, a), b) in sums.iter_mut().zip(a.chunks_exact(8)).zip(b.chunks_exact(8)) {
            for c in 0..3 {
                s[c] = a[c] as i32 + a[c + 4] as i32 + b[c] as i32 + b[c + 4] as i32;
            }
        }
        for ((s, blue), red) in sums.iter().zip(blue).zip(red) {
            (*blue, *red) = (one(CB, s[0], s[1], s[2]), one(CR, s[0], s[1], s[2]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    #[test]
    fn known_colours() {
        let one = |c: [u8; 3]| { let v = yuv420(&[c[0], c[1], c[2], 255].repeat(4), 2, 2); [v[0], v[4], v[5]] };
        assert_eq!(one([0, 0, 0]), [16, 128, 128]);
        assert_eq!(one([255, 255, 255]), [235, 128, 128]);
        // pure red, green and blue of HD video, as every table has them
        assert_eq!(one([255, 0, 0]), [63, 102, 240]);
        assert_eq!(one([0, 255, 0]), [173, 42, 26]);
        assert_eq!(one([0, 0, 255]), [32, 240, 118]);
    }

    /// cargo test --release -p encoder-ffmpeg -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_fast() {
        let rgba = vec![77u8; 1080 * 1920 * 4];
        let t = std::time::Instant::now();
        for _ in 0..100 {
            std::hint::black_box(yuv420(std::hint::black_box(&rgba), 1080, 1920));
        }
        println!("{:.2} ms a picture", t.elapsed().as_secs_f32() * 10.0);
    }

    #[test]
    fn the_same_colours_as_ffmpeg() {
        let (w, h) = (64usize, 48usize);
        // soft colours, as in a drawing; at hard edges the two ways to shrink colour differ
        let rgba: Vec<u8> = (0..w * h).flat_map(|i| { let (x, y) = (i % w, i / w); [(x * 4) as u8, (y * 5) as u8, (255 - x * 2 - y) as u8, 255] }).collect();
        let mut c = Command::new("ffmpeg")
            .args(["-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", "64x48", "-i", "-", "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-f", "rawvideo", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(&rgba).unwrap();
        let theirs = c.wait_with_output().unwrap().stdout;
        let ours = yuv420(&rgba, w, h);
        assert_eq!(ours.len(), theirs.len());
        let most = ours.iter().zip(&theirs).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(most <= 3, "one colour differs by {most} of 255");
    }
}
