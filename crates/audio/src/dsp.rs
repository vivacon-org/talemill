//! Small signal tools. Everything runs at 48 kHz.
pub const SR: f32 = 48_000.0;

/// First-order low pass; high pass is input minus this.
pub struct Low {
    y: f32,
    a: f32,
}
impl Low {
    pub fn new(hz: f32) -> Self {
        Self { y: 0.0, a: 1.0 - (-std::f32::consts::TAU * hz / SR).exp() }
    }
    pub fn set(&mut self, hz: f32) {
        self.a = 1.0 - (-std::f32::consts::TAU * hz / SR).exp();
    }
    pub fn run(&mut self, x: f32) -> f32 {
        self.y += (x - self.y) * self.a;
        self.y
    }
}

/// Biquad (RBJ cookbook).
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}
impl Biquad {
    fn new(b: [f32; 3], a0: f32, a1: f32, a2: f32) -> Self {
        Self { b: b.map(|v| v / a0), a: [a1 / a0, a2 / a0], z: [0.0; 2] }
    }
    pub fn highpass(hz: f32, q: f32) -> Self {
        let w = std::f32::consts::TAU * hz / SR;
        let (c, al) = (w.cos(), w.sin() / (2.0 * q));
        Self::new([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn band(hz: f32, q: f32) -> Self {
        let w = std::f32::consts::TAU * hz / SR;
        let (c, al) = (w.cos(), w.sin() / (2.0 * q));
        Self::new([al, 0.0, -al], 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn peak(hz: f32, q: f32, db: f32) -> Self {
        let w = std::f32::consts::TAU * hz / SR;
        let (c, al, g) = (w.cos(), w.sin() / (2.0 * q), 10f32.powf(db / 40.0));
        Self::new([1.0 + al * g, -2.0 * c, 1.0 - al * g], 1.0 + al / g, -2.0 * c, 1.0 - al / g)
    }
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

pub fn db(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

/// Windowed-sinc resampling, good enough for speech.
///
/// Between the usual rates only a few places between two samples ever come up (from 24,000 to 48,000 two of them),
/// so the curve is worked out once for each place and not for every sample again.
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    const HALF: usize = 16;
    const WIDE: usize = 2 * HALF;
    if from == to || from == 0 || to == 0 {
        return x.to_vec();
    }
    let common = { let (mut a, mut b) = (from, to); while b > 0 { (a, b) = (b, a % b) } a };
    let (step, places) = ((from / common) as usize, (to / common) as usize);
    let cut = (to as f32 / from as f32).min(1.0);
    let curves: Vec<[f32; WIDE]> = (0..places)
        .map(|p| {
            std::array::from_fn(|k| {
                let d = p as f32 / places as f32 + (HALF - 1) as f32 - k as f32;
                let window = 0.5 + 0.5 * (std::f32::consts::PI * d / HALF as f32).cos();
                let a = std::f32::consts::PI * d * cut;
                window * cut * if a.abs() < 1e-5 { 1.0 } else { a.sin() / a }
            })
        })
        .collect();
    // silence around it, so that every sample has all its neighbours
    let mut wide = vec![0f32; x.len() + WIDE];
    wide[HALF - 1..HALF - 1 + x.len()].copy_from_slice(x);
    (0..x.len() * places / step)
        .map(|i| {
            let at = i * step;
            let near = &wide[at / places..][..WIDE];
            let mut sum = [0f32; 8];
            for (n, c) in near.chunks_exact(8).zip(curves[at % places].chunks_exact(8)) {
                (0..8).for_each(|j| sum[j] += n[j] * c[j]);
            }
            sum.iter().sum()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same worked out slowly and exactly for one sample.
    fn exact(x: &[f32], from: u32, to: u32, i: usize) -> f64 {
        let (p, cut) = (i as f64 * f64::from(from) / f64::from(to), (f64::from(to) / f64::from(from)).min(1.0));
        let near = p.floor() as i64 - 15..=p.floor() as i64 + 16;
        near.filter_map(|k| {
            let (v, d) = (f64::from(*x.get(usize::try_from(k).ok()?)?), p - k as f64);
            let a = std::f64::consts::PI * d * cut;
            Some(v * (0.5 + 0.5 * (std::f64::consts::PI * d / 16.0).cos()) * cut * if a.abs() < 1e-9 { 1.0 } else { a.sin() / a })
        }).sum()
    }

    #[test]
    fn another_rate_is_the_same_sound_also_late_in_a_long_sentence() {
        let x: Vec<f32> = (0..24_000 * 20).map(|i| ((i % 240) as f32 / 240.0 * std::f32::consts::TAU).sin() * 0.5).collect();
        for (from, to) in [(24_000, 48_000), (44_100, 48_000), (48_000, 16_000)] {
            let y = resample(&x, from, to);
            assert_eq!(y.len(), (x.len() as u64 * u64::from(to) / u64::from(from)) as usize);
            for i in (0..y.len()).step_by(977).chain(y.len() - 40..y.len()) {
                assert!((f64::from(y[i]) - exact(&x, from, to, i)).abs() < 1e-5, "{from} to {to}, sample {i}");
            }
        }
        assert_eq!(resample(&x, 48_000, 48_000), x);
        assert!(resample(&[], 24_000, 48_000).is_empty());
    }
}
