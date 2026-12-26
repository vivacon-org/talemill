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
pub fn resample(x: &[f32], from: f32, to: f32) -> Vec<f32> {
    if (from - to).abs() < 1.0 {
        return x.to_vec();
    }
    let n = (x.len() as f32 * to / from) as usize;
    let half = 16i32;
    let cut = (to / from).min(1.0);
    (0..n)
        .map(|i| {
            let p = i as f32 * from / to;
            let c = p.floor() as i32;
            let mut s = 0.0;
            for k in (c - half + 1)..=(c + half) {
                let Some(v) = usize::try_from(k).ok().and_then(|k| x.get(k)) else { continue };
                let d = p - k as f32;
                let w = 0.5 + 0.5 * (std::f32::consts::PI * d / half as f32).cos();
                let a = std::f32::consts::PI * d * cut;
                s += v * w * cut * if a.abs() < 1e-5 { 1.0 } else { a.sin() / a };
            }
            s
        })
        .collect()
}
