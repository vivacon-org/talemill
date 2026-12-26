//! From one scene to the next: two finished pictures become one. The same moves as in the flat engine.
use studio_art::gfx::{in_cubic, lerp, out_cubic, rnd, smooth};

/// Seconds a change of scene takes.
pub const LONG: f32 = 0.34;
/// The colour of torn paper, for the edge between two pictures.
const EDGE: [u8; 4] = [0xfd, 0xf6, 0xe6, 255];

/// k = 0..1, how far the change is. Unknown names cut hard.
pub fn cut(how: &str, old: &[u8], new: Vec<u8>, w: usize, h: usize, k: f32) -> Vec<u8> {
    match how {
        "slide" => {
            let by = ((smooth(k) * w as f32) as usize).min(w) * 4;
            let mut out = Vec::with_capacity(new.len());
            for (a, b) in old.chunks_exact(w * 4).zip(new.chunks_exact(w * 4)) {
                out.extend_from_slice(&a[by..]);
                out.extend_from_slice(&b[..by]);
            }
            out
        }
        "whip" => {
            // the new picture comes from above
            let by = ((out_cubic(k) * h as f32) as usize).min(h) * w * 4;
            let mut out = Vec::with_capacity(new.len());
            out.extend_from_slice(&new[new.len() - by..]);
            out.extend_from_slice(&old[..old.len() - by]);
            out
        }
        "iris" => iris(old, new, w, h, k),
        "tear" => tear(old, new, w, h, k),
        _ => new,
    }
}

fn blend(to: &mut [u8], c: &[u8], k: f32) {
    if k > 0.0 {
        to.iter_mut().zip(c).for_each(|(a, b)| *a = lerp(*a as f32, *b as f32, k.min(1.0)).round() as u8);
    }
}

/// A hole that opens.
fn iris(old: &[u8], mut new: Vec<u8>, w: usize, h: usize, k: f32) -> Vec<u8> {
    let (wf, hf) = (w as f32, h as f32);
    let unit = wf.max(hf) / 1920.0;
    let r = in_cubic(k) * (wf.hypot(hf) / 2.0 + 60.0 * unit) + 10.0 * unit;
    for (i, p) in new.chunks_exact_mut(4).enumerate() {
        let d = ((i % w) as f32 + 0.5 - wf / 2.0).hypot((i / w) as f32 + 0.5 - hf * 0.44) - r;
        if d > -1.0 {
            blend(p, &EDGE, d + 0.5);
            blend(p, &old[i * 4..i * 4 + 4], d - 19.0 * unit + 0.5);
        }
    }
    new
}

/// The old picture tears down the middle, and its halves fall to the sides.
fn tear(old: &[u8], mut new: Vec<u8>, w: usize, h: usize, k: f32) -> Vec<u8> {
    const N: usize = 16;
    let (wf, hf) = (w as f32, h as f32);
    let unit = wf.max(hf) / 1920.0;
    let q = in_cubic(k * 0.9 + 0.1);
    let edge: Vec<f32> = (0..=N).map(|j| wf * 0.5 + ((rnd(77, j as u32) - 0.5) * 90.0 + (j as f32 / N as f32 - 0.5) * -260.0) * unit).collect();
    let edge_at = |y: f32| {
        let j = (y / hf * N as f32).clamp(0.0, N as f32 - 0.001);
        lerp(edge[j as usize], edge[j as usize + 1], j.fract())
    };
    for m in [-1.0f32, 1.0] {
        let (sin, cos) = (m * q * 7.0).to_radians().sin_cos();
        for (i, p) in new.chunks_exact_mut(4).enumerate() {
            // where this point was before the half moved
            let (x, y) = ((i % w) as f32 - m * q * wf * 0.75, (i / w) as f32 - q * 80.0 * unit);
            let (x, y) = (x * cos + y * sin, y * cos - x * sin);
            if x < 0.0 || y < 0.0 || x >= wf || y >= hf {
                continue;
            }
            let inside = (x - edge_at(y)) * m;
            if inside > -17.0 * unit {
                let from = (y as usize * w + x as usize) * 4;
                p.copy_from_slice(if inside > 0.0 { &old[from..from + 4] } else { &EDGE });
            }
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_begins_with_the_old_picture_and_ends_with_the_new_one() {
        let (w, h) = (64, 36);
        let (old, new) = ([10, 20, 30, 255].repeat(w * h), [200, 190, 180, 255].repeat(w * h));
        for how in ["slide", "whip", "iris", "tear", "cut"] {
            let share = |k: f32| cut(how, &old, new.clone(), w, h, k).chunks(4).filter(|p| p[0] == 200).count() as f32 / (w * h) as f32;
            assert_eq!(cut(how, &old, new.clone(), w, h, 0.5).len(), new.len(), "{how}");
            assert!(how == "cut" || share(0.0) < 0.1, "{how} begins with {}", share(0.0));
            assert!(share(0.999) > 0.9, "{how} ends with {}", share(0.999));
        }
    }
}
