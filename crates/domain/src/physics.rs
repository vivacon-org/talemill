//! Physics, maths, sport and music as moving drawings (art/motion.rs): what the
//! words of a place mean, and the numbers the drawings show.

/// Name, how much faster something falls after every second (m/s per second),
/// sky, ground.
pub const WORLDS: [(&str, f32, u32, u32); 6] = [
    ("Earth", 9.81, 0x8fd0ee, 0x7db05e), ("Moon", 1.62, 0x141a33, 0xb9b7b2), ("Mars", 3.72, 0xe6b08a, 0xb5573a), ("Jupiter", 24.79, 0xe5c49a, 0xc58b5a), ("Venus", 8.87, 0xf0d58c, 0xb98a4a), ("Sun", 274.0, 0xffb02e, 0xff7a1c),
];

/// Seconds for a fall from this height in metres, without air.
pub fn fall_time(g: f32, height: f32) -> f32 {
    (2.0 * height / g).sqrt()
}

/// Height in metres of a sheet of paper that is folded n times.
pub fn paper(folds: u32) -> f64 {
    0.0001 * 2f64.powi(folds as i32)
}

/// Things to compare a height with: folds that are enough, name, metres.
pub const HEIGHTS: [(&str, f64); 7] = [("your hand", 0.1), ("a giraffe", 5.0), ("the Eiffel Tower", 330.0), ("Mount Everest", 8849.0), ("space", 100_000.0), ("across the USA", 4_500_000.0), ("the Moon", 384_400_000.0)];

/// "13.4 km"
pub fn metres(m: f64) -> String {
    let short = |x: f64| if x >= 100.0 { let mut s = format!("{x:.0}"); let mut i = s.len(); while i > 3 { i -= 3; s.insert(i, ','); } s } else if x >= 10.0 { format!("{x:.0}") } else { format!("{x:.1}") };
    if m >= 1000.0 { format!("{} km", short(m / 1000.0)) } else if m >= 1.0 { format!("{} m", short(m)) } else if m >= 0.01 { format!("{} cm", short(m * 100.0)) } else { format!("{} mm", short(m * 1000.0)) }
}

/// "4-3-3" -> places on a pitch: x from -1 to 1, y from 0 (own goal) to 1 (half way line).
pub fn formation(f: &str) -> Vec<(f32, f32)> {
    let rows: Vec<usize> = f.split('-').filter_map(|n| n.parse().ok()).filter(|n| (1..=6).contains(n)).collect();
    let mut out = vec![(0.0, 0.05)];
    for (i, n) in rows.iter().enumerate() {
        let y = 0.27 + 0.64 * i as f32 / (rows.len().max(2) - 1) as f32;
        for k in 0..*n {
            let x = if *n == 1 { 0.0 } else { (k as f32 / (*n - 1) as f32 - 0.5) * (0.62 + 0.24 * *n as f32).min(1.6) };
            // the outer players of a row stand a little higher
            out.push((x, y + if *n > 3 { 0.05 * (x.abs() / 0.8).powi(2) } else { 0.0 }));
        }
    }
    out
}

/// 22 cars on a ring road after u units of time: place on the ring (0 to 1) and
/// speed (1 = free road). Nobody makes a mistake, one car only starts a little
/// ahead, and still a jam grows and wanders backwards. The "optimal velocity"
/// model of Bando and others (1995); done with real cars in Japan in 2008.
pub fn ring_road(u: f32) -> Vec<(f32, f32)> {
    const N: usize = 22;
    const GAP: f32 = 2.0;
    const STEP: f32 = 0.1;
    let wanted = |gap: f32| (gap - 2.0).tanh() + 2f32.tanh();
    let around = N as f32 * GAP;
    let mut x: Vec<f32> = (0..N).map(|i| i as f32 * GAP).collect();
    let mut v = [wanted(GAP); N];
    x[0] += 0.8;
    for _ in 0..(u.clamp(0.0, 400.0) / STEP) as usize {
        let gap: Vec<f32> = (0..N).map(|i| if i + 1 < N { x[i + 1] - x[i] } else { x[0] + around - x[i] }).collect();
        for i in 0..N {
            v[i] = (v[i] + 0.8 * (wanted(gap[i]) - v[i]) * STEP).max(0.0);
        }
        for i in 0..N {
            x[i] += v[i] * STEP;
        }
    }
    x.iter().zip(v).map(|(x, v)| ((x / around).rem_euclid(1.0), v)).collect()
}

/// How likely it is that two of n people have the same birthday.
pub fn shared_birthday(n: usize) -> f32 {
    1.0 - (0..n).map(|i| (365.0 - i as f32).max(0.0) / 365.0).product::<f32>()
}

/// The moving drawings of this file. The words after the first one choose what is shown.
pub fn scene(words: &[&str], has: &dyn Fn(&[&str]) -> bool) -> Option<String> {
    let first = words.first()?.to_lowercase();
    Some(match first.as_str() {
        "fall" | "gravity" => {
            let on: Vec<&str> = WORLDS.iter().map(|w| w.0).filter(|w| has(&[&w.to_lowercase()])).collect();
            if has(&["space", "sheet", "spacetime"]) { "fall show=sheet".into() } else if has(&["cat"]) { "fall show=cat".into() } else if has(&["feather", "air", "vacuum", "hammer"]) { "fall show=feather".into() } else if has(&["lift", "elevator", "station"]) { "fall show=lift".into() } else if on.is_empty() { "fall on=\"Earth|Moon|Jupiter\"".into() } else { format!("fall on=\"{}\"", on[..on.len().min(4)].join("|")) }
        }
        "curve" | "slope" | "derivative" => format!("curve show={}", if has(&["coaster", "hill", "rollercoaster", "mountain"]) { "coaster" } else if has(&["zoom", "magnify", "closer"]) { "zoom" } else { "car" }),
        "kick" | "ball" => format!("kick show={}", if has(&["angle", "angles", "far", "distance"]) { "angles" } else if has(&["spin", "air", "magnus"]) { "spin" } else { "bend" }),
        "pitch" => match words.iter().skip(1).find(|w| w.split('-').count() > 1 && w.split('-').all(|n| n.parse::<u32>().is_ok())) {
            Some(f) => format!("pitch show=team f={f}"),
            None => format!("pitch show={}", if has(&["offside"]) { "offside" } else if has(&["pass", "passing", "passes"]) { "pass" } else { "team" }),
        },
        "wave" | "sound" | "note" => format!("wave show={}", if has(&["octave", "notes", "high", "low"]) { "octave" } else if has(&["chord", "harmony"]) { "chord" } else if has(&["clash", "wrong", "noise"]) { "clash" } else { "string" }),
        "wheel" | "circle" => format!("wheel show={}", if has(&["sine", "wave", "swing"]) { "sine" } else { "pi" }),
        "double" | "fold" => format!("double show={}", if has(&["rice", "chess", "chessboard", "grain", "grains"]) { "chess" } else { "paper" }),
        "chance" | "galton" => "chance".into(),
        "traffic" | "jam" => "traffic".into(),
        "birthday" | "birthdays" => "birthday".into(),
        "swing" | "pendulum" => "swing".into(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_right() {
        assert!((fall_time(9.81, 10.0) - 1.43).abs() < 0.01 && (fall_time(1.62, 10.0) - 3.51).abs() < 0.01);
        // 42 folds reach the Moon, 41 do not
        assert!(paper(42) > HEIGHTS[6].1 && paper(41) < HEIGHTS[6].1);
        assert!(paper(27) > HEIGHTS[3].1 && paper(26) < HEIGHTS[3].1);
        assert_eq!((metres(0.0001).as_str(), metres(0.1024).as_str(), metres(13421.8).as_str(), metres(439_804_651.0).as_str()), ("0.1 mm", "10 cm", "13 km", "439,805 km"));
        assert!((shared_birthday(23) - 0.507).abs() < 0.001 && shared_birthday(22) < 0.5 && shared_birthday(70) > 0.999);
        let (start, later) = (ring_road(0.0), ring_road(60.0));
        assert!(start.iter().all(|c| c.1 > 0.9) && later.iter().any(|c| c.1 < 0.2) && later.iter().any(|c| c.1 > 1.5));
        assert_eq!((formation("4-3-3").len(), formation("4-2-3-1").len()), (11, 11));
        assert!(formation("5-4-1").iter().all(|p| p.0.abs() <= 1.0 && p.1 <= 1.0));
    }
}
