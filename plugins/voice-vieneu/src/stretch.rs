//! Speaks faster or slower without another pitch. The model has no wish for a speed, so the finished sound is
//! cut into short pieces that lie nearer together or farther apart. Every piece is moved a little to where
//! its wave fits the one before it.

/// Seconds of one piece, and how far it may be moved to fit.
const PIECE: f32 = 0.03;
const REACH: f32 = 0.008;

pub fn stretch(sound: Vec<f32>, rate: u32, speed: f32) -> Vec<f32> {
    let (piece, reach) = ((rate as f32 * PIECE) as usize & !1, (rate as f32 * REACH) as usize);
    if (speed - 1.0).abs() < 0.01 || sound.len() < piece * 4 {
        return sound;
    }
    let speed = speed.clamp(0.5, 2.0);
    let half = piece / 2;
    let long = (sound.len() as f32 / speed) as usize;
    let mut out = vec![0.0f32; long + piece];
    let fade: Vec<f32> = (0..piece).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / piece as f32).cos()).collect();
    // the first piece begins loud: before it nothing fades out
    out[..half].copy_from_slice(&sound[..half]);
    let mut from = 0;
    for (n, to) in (0..long).step_by(half).enumerate() {
        if n > 0 {
            // what would follow the last piece if nothing were changed
            let next = from + half;
            let wish = (to as f32 * speed) as usize;
            let (low, high) = (wish.saturating_sub(reach), (wish + reach).min(sound.len().saturating_sub(piece)));
            if next + piece > sound.len() || low >= high {
                // the end comes as it is
                let rest = &sound[next.min(sound.len())..];
                for (i, v) in rest.iter().take(out.len() - to).enumerate() {
                    out[to + i] += v * if i < half { fade[i] } else { 1.0 };
                }
                out.truncate((to + rest.len()).min(out.len()));
                return out;
            }
            let like = |at: usize| -> f32 {
                // every fourth sample says enough
                let (a, b) = (&sound[next..next + half], &sound[at..at + half]);
                let (mut same, mut loud) = (0.0f32, 1e-6f32);
                for i in (0..half).step_by(4) {
                    same += a[i] * b[i];
                    loud += b[i] * b[i];
                }
                same / loud.sqrt()
            };
            from = (low..high).step_by(2).map(|at| (at, like(at))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(wish, |x| x.0);
        }
        for i in if n == 0 { half..piece } else { 0..piece } {
            if let Some(o) = out.get_mut(to + i) {
                *o += sound[from + i] * fade[i];
            }
        }
    }
    out.truncate(long);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_length_changes() {
        let rate = 48_000;
        let tone: Vec<f32> = (0..rate).map(|i| (i as f32 * std::f32::consts::TAU * 200.0 / rate as f32).sin() * 0.5).collect();
        for speed in [0.85, 0.93, 1.07, 1.3] {
            let s = stretch(tone.clone(), rate, speed);
            assert!((s.len() as f32 * speed / rate as f32 - 1.0).abs() < 0.05, "{speed}: {}", s.len());
            // the pitch stays: as many waves in a second as before, and no holes in the loudness
            let ups = s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 / (s.len() as f32 / rate as f32);
            assert!((ups - 200.0).abs() < 6.0, "{speed}: {ups} waves");
            let loud: Vec<f32> = s.chunks_exact(960).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / 960.0).sqrt()).collect();
            assert!(loud[1..loud.len() - 2].iter().all(|v| (0.27..0.43).contains(v)), "{speed}: {loud:?}");
        }
        assert_eq!(stretch(tone.clone(), rate, 1.0), tone);
        assert!(stretch(vec![0.1; 50], rate, 1.2).len() == 50);
    }
}
