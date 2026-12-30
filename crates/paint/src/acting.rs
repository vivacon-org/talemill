//! How a painted figure acts. It is one picture, so it cannot lift an arm. But it can bend as a body
//! does: the eyes go first, then the head, then the body, and hair and clothes arrive last. When
//! everything starts and stops at the same moment, it looks like a robot.
use std::f32::consts::{PI, TAU};
use studio_art::gfx::*;

/// How often a second something new is drawn. Only the camera is smoother.
const DRAWINGS: f32 = 12.0;
/// How far a head goes to the side, as a part of the body's height.
const FAR: f32 = 0.015;
/// How long somebody crouches before something happens to them.
pub const WIND: f32 = 0.22;
/// After a shock everything stands still, so that one can see what happened.
pub const HOLD: f32 = 0.55;

/// The moment of the drawing that is seen now: each one stays for a twelfth of a second.
pub fn held(t: f32) -> f32 {
    (t * DRAWINGS + 0.01).floor() / DRAWINGS
}

/// From 0 to 1, a little too far, and to rest: nothing alive stops dead.
fn spring(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    1.0 - (-t * 7.5).exp() * ((t * 11.0).cos() + (t * 11.0).sin() * 0.68)
}

/// What the figure of a shot does between two cuts.
#[derive(Clone, Copy, Debug)]
pub struct Acting {
    pub seed: u32,
    /// Seconds since the cut.
    pub age: f32,
    /// How long it is until the next one.
    pub long: f32,
    /// Something happened at the cut.
    pub shock: bool,
    /// 0 to 1: something is about to happen.
    pub wind: f32,
}

impl Acting {
    /// When the head turns, and how far: once in a short shot, and back again in a long one.
    fn turns(&self) -> [(f32, f32); 2] {
        let side = if self.seed % 2 == 0 { 1.0 } else { -1.0 };
        let first = if self.shock { HOLD + 0.25 } else { 0.30 + rnd(self.seed, 41) * 0.35 };
        [(first, side), (first + 1.35 + rnd(self.seed, 42) * 0.5, side * -1.45)]
    }

    /// The eyes are closed right before the head turns.
    pub fn blinks(&self) -> bool {
        self.turns().iter().any(|(at, _)| (at - 0.17..at - 0.02).contains(&held(self.age)))
    }

    /// How far a point of the figure is moved, as parts of the body's height. "up" is 0 at the feet and
    /// 1 at the top of the head, "side" is -1 to 1.
    pub fn at(&self, side: f32, up: f32) -> (f32, f32) {
        let (t, up) = (held(self.age), up.clamp(0.0, 1.0));
        // the body follows the head, hair and clothes follow the body
        let late = 0.09 * (1.0 - up) + 0.12 * side * side;
        let bend = up.powf(1.7);
        let (mut x, mut y) = (0.0, 0.0);
        for (at, way) in self.turns() {
            // no turn that the next cut would tear apart
            if at + 0.45 < self.long {
                let k = t - at - late;
                x += FAR * way * bend * spring(k);
                // a head goes in a bow, never in a straight line
                y += FAR * 0.45 * bend * (clamp01(k / 0.3) * PI).sin();
            }
        }
        let calm = if self.shock { smooth((t - HOLD) / 0.6) } else { 1.0 };
        y -= 0.0036 * up * calm * ((t - late) * 1.9 + self.seed as f32 % 6.0).sin();
        if self.shock {
            // thrown up and back, and then slowly down again
            let k = t - late * 0.7;
            let back = if self.seed % 2 == 0 { -1.0 } else { 1.0 };
            y -= 0.030 * up * (-k.max(0.0) * 6.0).exp() * (k.max(0.0) * TAU * 1.9).cos();
            x += 0.012 * back * bend * spring(k + 0.08) * (1.0 - smooth((t - HOLD) / 0.7));
        }
        // lower and wider: strength is taken before it is used
        y += 0.022 * up * self.wind;
        x += 0.007 * side * self.wind;
        (x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: Acting = Acting { seed: 4, age: 0.0, long: 3.0, shock: false, wind: 0.0 };

    #[test]
    fn a_drawing_stays_for_a_twelfth_of_a_second() {
        let seen: std::collections::BTreeSet<i32> = (0..30).map(|f| (held(f as f32 / 30.0) * 1000.0) as i32).collect();
        assert_eq!(seen.len(), 12);
        assert_eq!(held(0.0), 0.0);
    }

    /// When a point has gone half of its way for the first time.
    fn half(side: f32, up: f32) -> f32 {
        let at = |t: f32| Acting { age: t, ..CALM }.at(side, up).0.abs() / up.powf(1.7);
        (0..150).map(|f| f as f32 / 100.0).find(|t| at(*t) > FAR * 0.5).unwrap()
    }

    #[test]
    fn the_eyes_go_first_and_the_hair_comes_last() {
        let eyes = (0..150).map(|f| f as f32 / 100.0).find(|t| Acting { age: *t, ..CALM }.blinks()).unwrap();
        let (head, chest, hair) = (half(0.0, 1.0), half(0.0, 0.4), half(1.0, 1.0));
        assert!(eyes < head && head < chest && head < hair, "{eyes} {head} {chest} {hair}");
    }

    #[test]
    fn the_feet_stand_and_nobody_is_torn_apart() {
        for (seed, shock, wind) in [(1, false, 0.0), (2, true, 0.0), (3, false, 1.0), (8, true, 1.0)] {
            for f in 0..90 {
                let a = Acting { seed, age: f as f32 / 30.0, long: 3.0, shock, wind };
                let feet = a.at(0.0, 0.0);
                assert!(feet.0.abs() < 1e-6 && feet.1.abs() < 1e-6, "{feet:?}");
                let (x, y) = a.at(0.6, 1.0);
                assert!(x.abs() < 0.045 && y.abs() < 0.06, "{seed} {f}: {x} {y}");
            }
        }
    }

    #[test]
    fn after_a_shock_it_stands_still_for_a_moment() {
        let a = |age: f32| Acting { age, shock: true, ..CALM }.at(0.0, 1.0);
        let move_ = |from: f32, to: f32| (a(from).0 - a(to).0).hypot(a(from).1 - a(to).1);
        assert!(move_(0.0, 0.2) > 0.015, "it is thrown: {}", move_(0.0, 0.2));
        assert!(move_(0.42, HOLD) < 0.006, "it rests: {}", move_(0.42, HOLD));
    }
}
