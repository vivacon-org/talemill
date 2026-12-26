//! Sound effects, synthesised: no samples, no licences.
use crate::dsp::*;
use std::f32::consts::TAU;

pub const NAMES: &[&str] = &[
    "pop", "tick", "swish", "whoosh", "slide", "paper", "thud", "stamp", "boom", "ding", "fail", "boing", "gun", "gunjam", "splash", "squeak", "scratch", "rimshot", "cash", "count", "buzz", "typing", "crowd", "snore", "tap", "bell",
    "horn", "crash", "fire", "zap", "slurp", "tada", "plop", "bubbles", "engine", "hush",
    "string", "octave", "chord", "clash", "whistle",
];

pub(crate) struct Noise(pub u32);
impl Noise {
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

fn make(secs: f32, mut f: impl FnMut(f32, f32) -> f32) -> Vec<f32> {
    let n = (secs * SR) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / SR;
            // no clicks at the ends
            let edge = (t / 0.002).min(1.0) * ((secs - t) / 0.008).min(1.0);
            f(t, t / secs) * edge
        })
        .collect()
}
pub(crate) fn dec(t: f32, half: f32) -> f32 {
    0.5f32.powf(t / half)
}
fn add(a: &mut Vec<f32>, b: &[f32], at: f32, g: f32) {
    let o = (at * SR) as usize;
    if a.len() < o + b.len() {
        a.resize(o + b.len(), 0.0);
    }
    for (i, v) in b.iter().enumerate() {
        a[o + i] += v * g;
    }
}
/// A tone whose pitch follows a function of time.
fn sweep(secs: f32, hz: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32, wave: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut ph = 0.0;
    make(secs, |t, _| {
        ph = (ph + hz(t) / SR) % 1.0;
        wave(ph) * amp(t)
    })
}
fn sine(p: f32) -> f32 {
    (p * TAU).sin()
}
fn soft(p: f32) -> f32 {
    // a warm organ-like wave
    ((p * TAU).sin() + 0.35 * (p * 2.0 * TAU).sin() + 0.18 * (p * 3.0 * TAU).sin()) / 1.4
}
fn brass(p: f32) -> f32 {
    (1..9).map(|k| (p * k as f32 * TAU).sin() / (k as f32).powf(0.85)).sum::<f32>() / 2.4
}
fn air(secs: f32, seed: u32, hz: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32) -> Vec<f32> {
    let (mut n, mut a, mut b, mut h) = (Noise(seed), Low::new(1000.0), Low::new(1000.0), Low::new(120.0));
    make(secs, |_t, k| {
        a.set(hz(k));
        b.set(hz(k));
        let v = b.run(a.run(n.next()));
        (v - h.run(v)) * amp(k) * 2.4
    })
}
fn knock(hz: f32, half: f32, seed: u32) -> Vec<f32> {
    let mut n = Noise(seed);
    let mut l = Low::new(2600.0);
    let mut ph = 0.0;
    make(half * 7.0, |t, _| {
        ph += hz * (1.0 + 0.6 * dec(t, 0.008)) / SR;
        sine(ph % 1.0) * dec(t, half) + l.run(n.next()) * dec(t, 0.006) * 0.7
    })
}
fn bell(hz: f32, secs: f32) -> Vec<f32> {
    make(secs, |t, _| [(1.0, 1.0, 0.30), (2.76, 0.45, 0.16), (5.4, 0.22, 0.07)].iter().map(|(m, a, h)| (t * hz * m * TAU).sin() * a * dec(t, *h)).sum::<f32>() * 0.6)
}

/// A plucked string: noise that goes round and round and gets softer.
fn pluck(hz: f32, secs: f32) -> Vec<f32> {
    let n = (SR / hz) as usize;
    let mut noise = Noise(77);
    let mut ring: Vec<f32> = (0..n).map(|_| noise.next()).collect();
    let mut i = 0;
    make(secs, |_, k| {
        let next = (ring[i] + ring[(i + 1) % n]) * 0.4985;
        let v = std::mem::replace(&mut ring[i], next);
        i = (i + 1) % n;
        v * (1.0 - k).powf(0.3)
    })
}
/// Notes that come one after the other and stay.
fn together(notes: &[(f32, f32)], stay: f32) -> Vec<f32> {
    let mut a = vec![];
    let end = notes.iter().map(|n| n.1).fold(0.0, f32::max) + stay;
    for (hz, at) in notes {
        let secs = end - at;
        add(&mut a, &sweep(secs, |_| *hz, |t| (t / 0.03).min(1.0) * ((secs - t) / 0.4).min(1.0), soft), *at, 0.4);
    }
    a
}

pub fn make_sfx(name: &str, variant: u32) -> Vec<f32> {
    let v = 1.0 + ((variant * 37 % 11) as f32 - 5.0) * 0.018;
    match name {
        "pop" => sweep(0.09, |t| 420.0 * v + 5200.0 * t, |t| dec(t, 0.018), sine),
        "plop" => sweep(0.16, |t| 760.0 * v * dec(t, 0.05) + 170.0, |t| dec(t, 0.035), sine),
        "tick" => {
            let mut a = knock(1500.0 * v, 0.006, 5);
            a.iter_mut().for_each(|x| *x *= 0.55);
            a
        }
        "tap" => {
            let mut a = vec![];
            for i in 0..3 {
                add(&mut a, &knock(1900.0 + i as f32 * 60.0, 0.010, 9 + i), i as f32 * 0.15, 0.9);
            }
            a
        }
        "swish" => air(0.17, 11 + variant, |k| 900.0 * v + 4200.0 * (k * 3.14).sin(), |k| (k * 3.14).sin().powi(2) * 0.8),
        "whoosh" => air(0.42, 21 + variant, |k| 350.0 + 3600.0 * v * (k * 3.14).sin().powi(2), |k| (k * 3.14).sin().powi(2) * 1.2),
        "slide" => air(0.34, 31 + variant, |k| 800.0 + 3200.0 * k, |k| (k * 3.14).sin() * 0.7),
        "paper" => {
            let mut n = Noise(77 + variant);
            let mut l = Low::new(700.0);
            let mut hold = 0.0;
            make(0.36, |t, k| {
                if (t * SR) as usize % 90 == 0 {
                    hold = n.next().abs().powi(2);
                }
                let x = n.next();
                (x - l.run(x)) * hold * (k * 3.14).sin().powf(0.6) * 0.9
            })
        }
        "thud" => knock(82.0 * v, 0.055, 3),
        "stamp" => {
            let mut a = knock(120.0, 0.04, 4);
            add(&mut a, &air(0.08, 8, |_| 2600.0, |k| 1.0 - k), 0.0, 0.8);
            a
        }
        "boom" => {
            let mut a = sweep(0.9, |t| 46.0 + 80.0 * dec(t, 0.05), |t| dec(t, 0.16), sine);
            add(&mut a, &air(0.7, 13, |k| 900.0 * (1.0 - k) + 90.0, |k| (1.0 - k).powi(2)), 0.0, 1.0);
            a
        }
        "crash" => {
            let mut a = make_sfx("boom", 0);
            let mut n = Noise(5);
            let mut b = Biquad::band(3400.0, 0.8);
            add(&mut a, &make(0.9, |t, _| b.run(n.next()) * dec(t, 0.12) * 2.0), 0.0, 0.8);
            for i in 0..6 {
                add(&mut a, &bell(1700.0 + 410.0 * i as f32, 0.25), 0.05 + 0.07 * i as f32, 0.16);
            }
            a
        }
        "ding" => bell(1320.0, 0.9),
        // music that can be heard while it is drawn: a string, one note in three heights,
        // three notes that fit, two that do not
        "string" => pluck(110.0, 2.6),
        "octave" => together(&[(220.0, 0.0), (440.0, 0.8), (880.0, 1.6)], 1.6),
        "chord" => together(&[(261.6, 0.0), (327.0, 0.8), (392.4, 1.6)], 2.6),
        "clash" => together(&[(261.6, 0.0), (277.2, 0.8)], 2.4),
        "whistle" => sweep(0.55, |t| 2350.0 + 120.0 * (t * 42.0 * TAU).sin(), |t| (t / 0.02).min(1.0) * ((0.55 - t) / 0.06).min(1.0) * 0.6, soft),
        "bell" => {
            let mut a = vec![];
            for i in 0..10 {
                add(&mut a, &bell(if i % 2 == 0 { 1960.0 } else { 2210.0 }, 0.2), i as f32 * 0.062, 0.7);
            }
            a
        }
        "tada" => {
            let mut a = vec![];
            for (hz, at, d) in [(392.0, 0.0, 0.16), (523.0, 0.15, 0.7), (659.0, 0.15, 0.7), (784.0, 0.15, 0.7)] {
                add(&mut a, &sweep(d, |_| hz, |t| (t / 0.02).min(1.0) * dec(t, d * 0.45), brass), at, 0.32);
            }
            a
        }
        "fail" => {
            // the sad trombone
            let mut a = vec![];
            for (i, hz) in [311.0f32, 293.7, 277.2, 261.6].iter().enumerate() {
                let last = i == 3;
                let d = if last { 0.95 } else { 0.27 };
                add(&mut a, &sweep(d, |t| hz * (1.0 + if last { (t * 5.6 * TAU).sin() * 0.022 - t * 0.05 } else { 0.0 }), |t| (t / 0.03).min(1.0) * ((d - t) / 0.08).clamp(0.0, 1.0), brass), i as f32 * 0.29, 0.42);
            }
            let mut l = Low::new(1500.0);
            a.iter_mut().for_each(|x| *x = l.run(*x) * 1.3);
            a
        }
        "boing" => sweep(0.6, |t| 170.0 * v + 120.0 * dec(t, 0.2) * (t * 15.0 * TAU).sin() + 210.0 * t, |t| dec(t, 0.14), soft),
        "gun" => {
            let mut a = vec![];
            for i in 0..9 {
                let mut n = Noise(900 + i);
                let mut l = Low::new(2100.0);
                let shot = make(0.12, |t, _| (l.run(n.next()) * 1.8 + (t * 95.0 * TAU).sin()) * dec(t, 0.018));
                add(&mut a, &shot, i as f32 * 0.092, 0.9);
            }
            a
        }
        "gunjam" => {
            let mut a = vec![];
            for i in 0..3 {
                add(&mut a, &knock(900.0 - i as f32 * 120.0, 0.012, 40 + i), i as f32 * 0.17, 0.8);
                add(&mut a, &knock(2400.0, 0.006, 50 + i), i as f32 * 0.17 + 0.03, 0.5);
            }
            a
        }
        "splash" => air(0.6, 41, |k| 3800.0 * (1.0 - k).powi(2) + 300.0, |k| (1.0 - k).powi(2) * (k * 30.0).min(1.0)),
        "squeak" => sweep(0.16, |t| 2100.0 * v + 900.0 * (t * 18.0 * TAU).sin(), |t| (t / 0.01).min(1.0) * dec(t, 0.05) * 0.5, sine),
        "scratch" => {
            let mut n = Noise(66);
            let mut b = Biquad::band(1700.0, 1.4);
            let mut ph = 0.0;
            make(0.42, |t, k| {
                let sp = (k * 2.0 * TAU).sin();
                ph += (300.0 + 1500.0 * sp.abs()) / SR;
                (b.run(n.next()) * 2.2 + brass(ph % 1.0) * 0.4) * sp.abs() * dec(t, 0.3)
            })
        }
        "rimshot" => {
            let mut a = knock(190.0, 0.05, 1);
            add(&mut a, &knock(150.0, 0.06, 2), 0.16, 0.9);
            let mut n = Noise(3);
            let mut l = Low::new(5200.0);
            add(&mut a, &make(0.9, |t, _| { let x = n.next(); (x - l.run(x)) * dec(t, 0.12) }), 0.36, 0.65);
            a
        }
        "cash" => {
            let mut a = knock(1300.0, 0.01, 6);
            add(&mut a, &bell(2093.0, 0.8), 0.08, 0.7);
            add(&mut a, &bell(2637.0, 0.8), 0.15, 0.7);
            a
        }
        "count" => {
            let mut a = vec![];
            for i in 0..14 {
                add(&mut a, &knock(1100.0 + 60.0 * i as f32, 0.005, i), i as f32 * 0.058, 0.45);
            }
            add(&mut a, &bell(1568.0, 0.5), 0.86, 0.45);
            a
        }
        "buzz" => sweep(0.5, |_| 116.0, |t| (t / 0.01).min(1.0) * 0.5, |p| if p < 0.5 { 0.6 } else { -0.6 }),
        "typing" => {
            let mut a = vec![];
            let mut n = Noise(8);
            let mut at = 0.0;
            for i in 0..9 {
                add(&mut a, &knock(1700.0 + 300.0 * n.next(), 0.007, 70 + i), at, 0.55);
                at += 0.075 + 0.03 * n.next().abs();
            }
            a
        }
        "crowd" => {
            let mut n = Noise(12);
            let (mut a, mut b) = (Biquad::band(900.0, 0.7), Biquad::band(1700.0, 1.0));
            make(1.7, |t, k| {
                let x = n.next();
                (a.run(x) + b.run(x) * 0.7) * (k * 3.14).sin().powf(0.7) * (0.8 + 0.2 * (t * 9.0).sin()) * 1.3
            })
        }
        "snore" => {
            let mut n = Noise(17);
            let mut b = Biquad::band(240.0, 1.6);
            make(1.3, |t, k| b.run(n.next()) * (0.5 + 0.5 * (t * 27.0 * TAU).sin()) * (k * 3.14).sin().powi(2) * 5.0)
        }
        "horn" => {
            let mut a = vec![];
            for (at, d) in [(0.0, 0.17), (0.23, 0.42)] {
                add(&mut a, &sweep(d, |_| 349.0, |t| (t / 0.01).min(1.0), brass), at, 0.4);
                add(&mut a, &sweep(d, |_| 440.0, |t| (t / 0.01).min(1.0), brass), at, 0.35);
            }
            a
        }
        "fire" => {
            let (mut n, mut l) = (Noise(23), Low::new(700.0));
            let mut c = 0.0;
            make(1.5, |_, k| {
                let x = n.next();
                c = if n.next() > 0.9994 { 1.0 } else { c * 0.985 };
                (l.run(x) * 1.6 + x * c * 0.7) * (k * 3.14).sin().sqrt() * 0.9
            })
        }
        "zap" => sweep(0.3, |t| 1900.0 * dec(t, 0.06) + 90.0 + 300.0 * (t * 70.0 * TAU).sin(), |t| dec(t, 0.09), |p| p * 2.0 - 1.0).iter().map(|x| x * 0.5).collect(),
        "slurp" => {
            let mut n = Noise(19);
            let mut b = Biquad::band(1300.0, 3.0);
            make(0.55, |t, k| b.run(n.next()) * (0.6 + 0.4 * (t * 38.0 * TAU).sin()) * (0.3 + k) * (1.0 - k).sqrt() * 5.0)
        }
        "bubbles" => {
            let mut a = vec![];
            for i in 0..8u32 {
                add(&mut a, &sweep(0.09, |t| 360.0 + (i * 97 % 5) as f32 * 110.0 + 3600.0 * t, |t| dec(t, 0.02), sine), i as f32 * 0.095 + (i * 31 % 7) as f32 * 0.006, 0.6);
            }
            a
        }
        "engine" => {
            let mut n = Noise(29);
            let mut l = Low::new(500.0);
            let mut ph = 0.0;
            make(1.4, |t, k| {
                ph = (ph + (42.0 + 16.0 * (k * 3.14).sin()) / SR) % 1.0;
                l.run(brass(ph) * 1.2 + n.next() * 0.35 + if (t * 12.0).fract() < 0.1 { 0.5 } else { 0.0 }) * (k * 3.14).sin().sqrt()
            })
        }
        _ => vec![],
    }
}

/// Peak-normalised, so gains in the mixer mean the same for every sound.
pub fn sound(name: &str, variant: u32) -> Vec<f32> {
    let mut a = make_sfx(name, variant);
    let p = a.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if p > 0.0 {
        a.iter_mut().for_each(|x| *x /= p);
    }
    a
}
