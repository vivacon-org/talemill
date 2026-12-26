//! Small mathematics that gives the same bits on every computer: the sine of the operating
//! system may differ in the last digit, the one of "libm" does not.
pub use libm::{acos, asin, atan2, cos, exp, log, pow, sin, tanh};

pub const PI: f64 = std::f64::consts::PI;
pub const TAU: f64 = std::f64::consts::TAU;

/// One step of the Runge-Kutta method of fourth order: exact enough for everything
/// that moves smoothly.
pub fn rk4<const N: usize>(y: &[f64; N], t: f64, dt: f64, f: &dyn Fn(f64, &[f64; N]) -> [f64; N]) -> [f64; N] {
    let plus = |a: &[f64; N], k: f64| -> [f64; N] { std::array::from_fn(|i| y[i] + a[i] * k) };
    let a = f(t, y);
    let b = f(t + dt / 2.0, &plus(&a, dt / 2.0));
    let c = f(t + dt / 2.0, &plus(&b, dt / 2.0));
    let d = f(t + dt, &plus(&c, dt));
    std::array::from_fn(|i| y[i] + dt / 6.0 * (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i]))
}

/// Repeatable random numbers (SplitMix64).
#[derive(Debug, Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// 0 up to, but not, 1.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }
}

/// A number for a text, the same on every computer.
pub fn seed_of(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}
