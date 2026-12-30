//! How loud something is for people (ITU-R BS.1770, EBU R 128), and how high its curve goes between the
//! samples. For one or two channels, which take turns.
use std::f64::consts::PI;
use std::thread;

/// One step of a filter with two samples of memory, for all channels at once.
#[derive(Clone, Copy)]
struct Step {
    b: [f64; 3],
    a: [f64; 2],
}

/// How the head and the ear change a sound: high ones are louder, very low ones are not heard.
fn ear(rate: u32) -> [Step; 2] {
    let k = |hz: f64| (PI * hz / rate as f64).tan();
    let (q, k1) = (0.7071752369554196, k(1681.974450955533));
    let high = 10f64.powf(3.999843853973347 / 20.0);
    let middle = high.powf(0.4996667741545416);
    let a = 1.0 + k1 / q + k1 * k1;
    let shelf = Step { b: [(high + middle * k1 / q + k1 * k1) / a, 2.0 * (k1 * k1 - high) / a, (high - middle * k1 / q + k1 * k1) / a], a: [2.0 * (k1 * k1 - 1.0) / a, (1.0 - k1 / q + k1 * k1) / a] };
    let (q, k2) = (0.5003270373238773, k(38.13547087602444));
    let a = 1.0 + k2 / q + k2 * k2;
    [shelf, Step { b: [1.0, -2.0, 1.0], a: [2.0 * (k2 * k2 - 1.0) / a, (1.0 - k2 / q + k2 * k2) / a] }]
}

/// The energy of every tenth of a second, as an ear hears it.
fn tenths<const C: usize>(x: &[[f32; C]], rate: u32) -> Vec<f64> {
    let hop = (rate as usize + 5) / 10;
    let filter = ear(rate);
    // Every core takes a part. What was more than half a second ago is forgotten by the filter to the last bit
    // of a number, so each one begins that much earlier and all get what one alone would get.
    let before = hop * 5;
    shared(x.len() / hop, |from, to| {
        let mut z = [[[0f64; C]; 2]; 2];
        let mut hear = |s: &[f32; C]| {
            let mut v = s.map(f64::from);
            for (f, z) in filter.iter().zip(&mut z) {
                for c in 0..C {
                    let y = f.b[0] * v[c] + z[0][c];
                    z[0][c] = f.b[1] * v[c] - f.a[0] * y + z[1][c];
                    z[1][c] = f.b[2] * v[c] - f.a[1] * y;
                    v[c] = y;
                }
            }
            v
        };
        x[(from * hop).saturating_sub(before)..from * hop].iter().for_each(|s| {
            hear(s);
        });
        x[from * hop..to * hop].chunks_exact(hop).map(|t| {
            let mut sum = [0f64; C];
            for s in t {
                let v = hear(s);
                (0..C).for_each(|c| sum[c] += v[c] * v[c]);
            }
            sum.iter().sum::<f64>() / hop as f64
        }).collect::<Vec<f64>>()
    }).concat()
}

/// LUFS of the whole; what is much quieter than the rest does not count. Silence is minus infinity.
pub fn lufs<const C: usize>(x: &[[f32; C]], rate: u32) -> f64 {
    let level = |e: f64| 10.0 * e.log10() - 0.691;
    let blocks: Vec<f64> = tenths(x, rate).windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
    let mean = |least: f64| {
        let (sum, n) = blocks.iter().filter(|b| **b >= least).fold((0.0, 0u32), |(s, n), b| (s + b, n + 1));
        if n == 0 { 0.0 } else { sum / n as f64 }
    };
    let heard = mean(10f64.powf((-70.0 + 0.691) / 10.0));
    if heard == 0.0 { f64::NEG_INFINITY } else { level(mean(heard / 10.0)) }
}

const TAPS: usize = 12;
const BETWEEN: usize = 4;

/// The highest point of the curve through the samples, 1 = full. It is looked at in four places for every sample.
pub fn peak<const C: usize>(x: &[[f32; C]]) -> f32 {
    let curve: [[f32; BETWEEN]; TAPS] = std::array::from_fn(|t| {
        std::array::from_fn(|p| {
            let j = (t * BETWEEN + p) as f64;
            let all = (TAPS * BETWEEN) as f64;
            let (window, m) = (0.5 * (1.0 - (2.0 * PI * j / all).cos()), (j - all / 2.0) * PI / BETWEEN as f64);
            (if m.abs() > 1e-6 { window * m.sin() / m } else { window }) as f32
        })
    });
    // between samples that are all lower than this part of the highest point nothing can be higher
    let most = (0..BETWEEN).map(|p| curve.iter().map(|c| c[p].abs()).sum::<f32>()).fold(0.0, f32::max) * 1.0001;
    const PART: usize = 64;
    let loud = |s: &[[f32; C]]| s.as_flattened().iter().fold(0f32, |m, v| m.max(v.abs()));
    let look = |from: usize, mut high: f32| {
        for i in from..(from + PART).min(x.len()) {
            for c in 0..C {
                let mut sum = [0f32; BETWEEN];
                for (t, k) in curve.iter().enumerate().take(i + 1) {
                    let v = x[i - t][c];
                    (0..BETWEEN).for_each(|p| sum[p] += v * k[p]);
                }
                high = sum.iter().fold(high, |h, s| h.max(s.abs()));
            }
        }
        high
    };
    shared(x.len().div_ceil(PART), |from, to| {
        let parts = (from..to).map(|p| (loud(&x[(p * PART).saturating_sub(TAPS)..((p + 1) * PART).min(x.len())]), p * PART)).collect::<Vec<_>>();
        // the loudest one first: then most others need not be looked at
        let first = parts.iter().fold((0.0, 0), |a, b| if b.0 > a.0 { *b } else { a });
        parts.iter().fold(look(first.1, 0.0), |high, (l, at)| if l * most > high { look(*at, high) } else { high })
    }).into_iter().fold(0.0, f32::max)
}

/// Divides so many pieces of work among the cores; the answers come in the right order.
fn shared<T: Send>(pieces: usize, work: impl Fn(usize, usize) -> T + Sync) -> Vec<T> {
    let cores = thread::available_parallelism().map_or(1, |n| n.get()).min(pieces.div_ceil(64)).max(1);
    thread::scope(|s| {
        let all: Vec<_> = (0..cores).map(|c| (pieces * c / cores, pieces * (c + 1) / cores)).map(|(a, b)| { let work = &work; s.spawn(move || work(a, b)) }).collect();
        all.into_iter().map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, db: f64, secs: f64) -> Vec<[f32; 2]> {
        (0..(secs * 48_000.0) as usize).map(|i| [((i as f64 * hz * 2.0 * PI / 48_000.0).sin() * 10f64.powf(db / 20.0)) as f32; 2]).collect()
    }

    /// The signals of EBU Tech 3341: every meter must show these numbers.
    #[test]
    fn it_measures_as_the_broadcasters_ask() {
        let near = |parts: &[(f64, f64)], want: f64| {
            let x: Vec<[f32; 2]> = parts.iter().flat_map(|(db, secs)| tone(1000.0, *db, *secs)).collect();
            let l = lufs(&x, 48_000);
            assert!((l - want).abs() < 0.1, "{parts:?}: {l}");
        };
        near(&[(-23.0, 20.0)], -23.0);
        near(&[(-33.0, 20.0)], -33.0);
        near(&[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)], -23.0);
        near(&[(-72.0, 10.0), (-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0), (-72.0, 10.0)], -23.0);
        near(&[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)], -23.0);
        assert_eq!(lufs(&[[0f32; 2]; 96_000], 48_000), f64::NEG_INFINITY);
        assert_eq!(lufs(&[[0.5f32; 2]; 100], 48_000), f64::NEG_INFINITY);
        // one ear hears half of it: 3 LU less
        let one: Vec<[f32; 1]> = tone(1000.0, -23.0, 5.0).iter().map(|s| [s[0]]).collect();
        assert!((lufs(&one, 48_000) + 26.0).abs() < 0.1);
    }

    #[test]
    fn a_peak_between_two_samples_is_found() {
        // a quarter of the rate, turned by 45 degrees: the samples only see 0.707 of it
        let x: Vec<[f32; 2]> = (0..9000).map(|i| [((i as f64 + 0.5) * PI / 2.0).sin() as f32 * if i / 100 == 42 { 0.5 } else { 0.2 }; 2]).collect();
        let p = peak(&x);
        assert!((p - 0.5).abs() < 0.02, "{p}");
        assert_eq!(peak::<2>(&[]), 0.0);
        assert!(peak(&[[0.3f32]]) < 0.31);
    }
}
