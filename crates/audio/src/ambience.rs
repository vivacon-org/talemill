//! The air of a place, made by code: waves at the shore, wind in the outback, birds in the
//! park, drops in a cave. Very quiet, below the music, so that every story sounds like the
//! place it is told in. Only for scripts with "ambience: yes"; older videos stay as they were.
use crate::dsp::*;
use crate::sfx::{Noise, dec};
use std::f32::consts::TAU;
use studio_domain::storyboard::Storyboard;

/// How loud it is on average, next to a voice of about 0.14.
const QUIET: f32 = 0.014;
/// Where one place changes into the next one.
const FADE: f32 = 0.35;

/// What a place sounds like; "" = nothing (a drawing, a photograph, a board).
fn sound_of(place: &str, night: bool, rain: bool) -> &'static str {
    match place {
        "sea" | "shore" | "deck" | "outback" | "road" | "farm" | "park" | "marsh" | "city" if rain => "rain",
        "sea" | "shore" | "deck" => "waves",
        "reef" => "deep",
        "outback" | "sky" | "road" if !night => "wind",
        "farm" | "park" | "marsh" if !night => "birds",
        "outback" | "road" | "farm" | "park" | "marsh" => "crickets",
        "city" | "stadium" => "street",
        "cave" | "sewer" => "drops",
        "lab" | "tech" => "hum",
        "room" => "clock",
        _ => "",
    }
}

/// Adds the sound of every place to the mix.
pub fn add(b: &Storyboard, mix: &mut [[f32; 2]], level: f32) {
    if b.meta.get("ambience").is_none_or(|v| v != "yes") {
        return;
    }
    // two scenes in the same place are one sound
    let mut parts: Vec<(f32, f32, &str)> = vec![];
    for s in &b.scenes {
        let name = sound_of(&s.bg, s.args.contains_key("night"), s.args.contains_key("rain"));
        match parts.last_mut() {
            Some(l) if l.2 == name => l.1 = s.end,
            _ => parts.push((s.start, s.end, name)),
        }
    }
    for (i, (from, to, name)) in parts.into_iter().enumerate().filter(|p| !p.1.2.is_empty()) {
        let secs = to - from + FADE;
        // the two ears hear the same place, not the same sound
        let ears = [make(name, secs, i as u32 * 2 + 3), make(name, secs, i as u32 * 2 + 4)];
        let start = (from * SR) as usize;
        for k in 0..ears[0].len() {
            let t = k as f32 / SR;
            let edge = (t / FADE).min(1.0) * ((secs - t) / FADE).clamp(0.0, 1.0);
            let Some(d) = mix.get_mut(start + k) else { break };
            for c in 0..2 {
                d[c] += (ears[c][k] * 0.75 + ears[1 - c][k] * 0.25) * edge * level;
            }
        }
    }
}

/// One place for so many seconds, always equally loud.
fn make(name: &str, secs: f32, seed: u32) -> Vec<f32> {
    let n = (secs * SR) as usize;
    let mut noise = Noise(seed.wrapping_mul(2_654_435_761) | 1);
    let (mut a, mut b, mut low) = (Low::new(900.0), Low::new(900.0), Low::new(90.0));
    // slow waves that never come together
    let slow = |t: f32, every: f32| 0.5 + 0.5 * ((t / every + seed as f32 * 0.31) * TAU).sin();
    let mut air = |t: f32, hz: f32| {
        // the filter moves slowly: every 64th sample is enough
        if (t * SR) as usize % 64 == 0 {
            a.set(hz);
            b.set(hz);
        }
        let v = b.run(a.run(noise.next()));
        v - low.run(v)
    };
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SR;
            match name {
                "waves" => air(t, 500.0 + 1900.0 * slow(t, 7.3)) * (0.25 + slow(t, 7.3).powi(2) + 0.4 * slow(t, 4.7).powi(3)),
                "deep" => air(t, 260.0 + 120.0 * slow(t, 5.1)),
                "rain" => air(t, 5200.0) * (0.85 + 0.15 * slow(t, 2.9)),
                "wind" => air(t, 380.0 + 700.0 * slow(t, 6.1) * slow(t, 3.7)) * (0.4 + slow(t, 6.1)),
                "birds" => air(t, 700.0) * 0.35,
                "crickets" => air(t, 500.0) * 0.25,
                "street" => air(t, 420.0 + 160.0 * slow(t, 9.0)) * (0.7 + 0.5 * slow(t, 4.3)),
                "drops" => air(t, 300.0) * 0.3,
                "hum" => air(t, 240.0) * 0.4 + (t * 100.0 * TAU).sin() * 0.05 + (t * 200.0 * TAU).sin() * 0.02,
                _ => air(t, 200.0) * 0.3,
            }
        })
        .collect();
    let mut dice = Noise(seed.wrapping_mul(40_503) | 1);
    let mut chance = |from: f32, to: f32| from + (dice.next() * 0.5 + 0.5) * (to - from);
    let mut put = |at: f32, long: f32, f: &dyn Fn(f32) -> f32| {
        let o = (at * SR) as usize;
        for k in 0..(long * SR) as usize {
            if let Some(d) = out.get_mut(o + k) {
                *d += f(k as f32 / SR);
            }
        }
    };
    let mut t = chance(0.2, 1.5);
    while t < secs {
        match name {
            // two to four short calls of one bird, far away
            "birds" => {
                let (hz, up, far) = (chance(2300.0, 4200.0), chance(-900.0, 1300.0), chance(0.05, 0.16));
                for k in 0..chance(2.0, 4.9) as usize {
                    put(t + k as f32 * 0.13, 0.08, &|x| ((hz + up * x / 0.08) * x * TAU).sin() * (x / 0.08 * TAU / 2.0).sin().max(0.0) * far);
                }
                t += chance(1.1, 3.4);
            }
            "crickets" => {
                let hz = chance(4100.0, 4400.0);
                for k in 0..3 {
                    put(t + k as f32 * 0.045, 0.03, &|x| (hz * x * TAU).sin() * (x / 0.03 * TAU / 2.0).sin().max(0.0) * 0.07);
                }
                t += chance(0.4, 0.9);
            }
            "drops" => {
                let hz = chance(700.0, 1500.0);
                // the walls answer three times
                for k in 0..4 {
                    put(t + k as f32 * 0.19, 0.12, &|x| (hz * (1.0 + 2.0 * x) * x * TAU).sin() * dec(x, 0.018) * 0.3 * 0.45f32.powi(k));
                }
                t += chance(0.9, 3.0);
            }
            "clock" => {
                put(t, 0.03, &|x| (1900.0 * x * TAU).sin() * dec(x, 0.003) * 0.22);
                t += 1.0;
            }
            _ => break,
        }
    }
    let rms = (out.iter().map(|v| v * v).sum::<f32>() / n.max(1) as f32).sqrt().max(1e-6);
    out.iter_mut().for_each(|v| *v = (*v * QUIET / rms).clamp(-0.12, 0.12));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_domain::storyboard::Scene;

    fn board(places: &[&str], on: bool) -> Storyboard {
        let scenes = places.iter().enumerate().map(|(i, p)| Scene { bg: p.to_string(), start: i as f32 * 2.0, end: i as f32 * 2.0 + 2.0, ..Default::default() }).collect();
        let meta = if on { [("ambience".to_string(), "yes".to_string())].into() } else { Default::default() };
        Storyboard { scenes, meta, duration: places.len() as f32 * 2.0, ..Default::default() }
    }

    fn loud(x: &[[f32; 2]]) -> f32 {
        (x.iter().flatten().map(|v| v * v).sum::<f32>() / (x.len() * 2) as f32).sqrt()
    }

    #[test]
    fn every_place_has_its_quiet_sound_and_a_photograph_none() {
        let all = ["shore", "reef", "outback", "farm", "city", "cave", "lab", "room"];
        for p in all {
            let mut mix = vec![[0f32; 2]; SR as usize * 2];
            add(&board(&[p], true), &mut mix, 1.0);
            let l = loud(&mix);
            assert!((0.004..0.02).contains(&l) && mix.iter().flatten().all(|v| v.is_finite() && v.abs() < 0.2), "{p}: {l}");
        }
        let mut mix = vec![[0f32; 2]; SR as usize * 4];
        add(&board(&["photo", "paper"], true), &mut mix, 1.0);
        assert_eq!(loud(&mix), 0.0);
    }

    #[test]
    fn a_video_that_does_not_ask_for_it_stays_as_it_was() {
        let mut mix = vec![[0f32; 2]; SR as usize * 2];
        add(&board(&["shore"], false), &mut mix, 1.0);
        assert_eq!(loud(&mix), 0.0);
    }
}
