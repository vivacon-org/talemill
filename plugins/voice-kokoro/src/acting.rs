//! Feeling. The model makes a sentence in two steps: first how long every sound is, how high and
//! how loud; then the voice. Between the two an actor changes the plan, as a person would: somebody
//! sad speaks lower, slower and flatter, somebody happy higher and with a wider melody, and a word
//! that matters is higher, longer and louder than its neighbours.
use crate::sounds::{NOBODY, Sounds};
use studio_domain::acting::Manner;

/// Numbers for one moment of the model: what the second half reads.
pub const DEPTH: usize = 512;
/// Pitch and loudness have two values for every step of 25 ms.
const HALF: f32 = 0.0125;
/// Under this there is no pitch: a consonant, or silence.
const VOICED: f32 = 45.0;

/// How a sentence will sound.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// How long every sound is, in steps.
    pub steps: Vec<usize>,
    /// The same before it was rounded: what the model wanted.
    pub lengths: Vec<f32>,
    /// DEPTH rows, one column for every step.
    pub shape: Vec<f32>,
    /// Hertz, two for every step.
    pub pitch: Vec<f32>,
    /// About the logarithm of the power, two for every step.
    pub power: Vec<f32>,
}

/// What a mood does to a voice. Heights are in semitones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colour {
    /// Higher or lower than usual.
    pub height: f32,
    /// A wider (more than 1) or a flatter melody.
    pub melody: f32,
    pub speed: f32,
    pub power: f32,
    /// How much a word that matters stands out.
    pub weight: f32,
    /// Where the voice goes in the last part of the sentence.
    pub end: f32,
    /// A trembling voice.
    pub shake: f32,
    /// Silence before the last word that matters, in seconds.
    pub wait: f32,
    /// Only breath, no voice.
    pub whisper: bool,
    /// More (or less) of the high tones, in decibels: a voice with force is brighter.
    pub bright: f32,
    /// Louder or quieter at the end of it all, in decibels.
    pub loud: f32,
}

const AS_IS: Colour = Colour { height: 0.0, melody: 1.0, speed: 1.0, power: 0.0, weight: 0.0, end: 0.0, shake: 0.0, wait: 0.0, whisper: false, bright: 0.0, loud: 0.0 };

/// How far a lively storyteller goes up and down, in semitones around the middle. Some voices of the
/// model are flat (2.4), some sing (5): every one comes nearer to this.
const NATURAL: f32 = 4.0;

/// The colours of the moods in studio_domain::acting::MOODS.
pub fn colour(mood: &str) -> Colour {
    match mood {
        "lively" => Colour { melody: 1.22, weight: 1.0, ..AS_IS },
        "joy" => Colour { height: 1.5, melody: 1.4, speed: 1.04, power: 0.3, weight: 1.1, bright: 1.5, loud: 0.5, ..AS_IS },
        "excited" => Colour { height: 2.4, melody: 1.5, speed: 1.1, power: 0.6, weight: 1.3, bright: 2.5, loud: 1.2, ..AS_IS },
        "wow" => Colour { height: 1.8, melody: 1.6, speed: 0.94, power: 0.4, weight: 1.6, end: 0.8, bright: 1.5, loud: 0.8, ..AS_IS },
        "warm" => Colour { height: -0.4, melody: 1.1, speed: 0.93, power: -0.3, weight: 0.7, end: -0.5, bright: -1.5, loud: -0.8, ..AS_IS },
        "sad" => Colour { height: -1.5, melody: 0.65, speed: 0.84, power: -0.5, weight: 0.6, end: -1.8, bright: -3.0, loud: -1.5, ..AS_IS },
        "serious" => Colour { height: -1.3, melody: 0.9, speed: 0.92, power: 0.1, weight: 1.0, end: -0.8, bright: -1.0, ..AS_IS },
        "tense" => Colour { height: -0.7, melody: 0.75, speed: 0.89, power: -0.3, weight: 1.2, end: 0.6, wait: 0.16, bright: -1.0, loud: -0.8, ..AS_IS },
        "scary" => Colour { height: -2.6, melody: 0.9, speed: 0.8, power: -0.3, weight: 1.3, end: -1.6, shake: 0.22, wait: 0.24, bright: -2.5, loud: -0.5, ..AS_IS },
        "whisper" => Colour { speed: 0.9, power: -0.4, weight: 0.8, whisper: true, loud: 4.0, ..AS_IS },
        "afraid" => Colour { height: 1.9, melody: 1.15, speed: 1.05, weight: 0.9, end: 0.8, shake: 0.5, loud: -0.3, ..AS_IS },
        "angry" => Colour { height: 0.7, melody: 1.25, speed: 1.05, power: 0.9, weight: 1.7, end: -0.6, bright: 3.0, loud: 1.8, ..AS_IS },
        "dry" => Colour { height: -0.7, melody: 0.6, speed: 0.96, weight: 0.5, end: -0.8, wait: 0.14, ..AS_IS },
        "curious" => Colour { height: 0.6, melody: 1.3, speed: 0.97, weight: 1.0, end: 2.2, ..AS_IS },
        // a word that matters also stands out when nobody named a mood
        _ => Colour { weight: 1.0, ..AS_IS },
    }
}

/// The sounds of every word that matters: first and last.
fn weighty(s: &Sounds, how: &Manner, text: &str) -> Vec<(usize, usize)> {
    let words = s.words(text);
    let mut out: Vec<(usize, usize, usize)> = vec![];
    for (i, owner) in s.owner.iter().enumerate().filter(|(i, _)| s.letter(*i)) {
        let Some(w) = words.get(*owner).copied().flatten().filter(|w| how.stress.contains(w)) else { continue };
        match out.last_mut() {
            Some(l) if l.2 == w => l.1 = i,
            _ => out.push((i, i, w)),
        }
    }
    out.into_iter().map(|x| (x.0, x.1)).collect()
}

/// Longer and shorter sounds, and the silence before a word.
fn stretch(p: &Plan, longer: &[f32], extra: &[usize]) -> Plan {
    let mut steps = vec![];
    let mut from: Vec<f32> = vec![]; // for every new step: where it was
    let mut hush: Vec<bool> = vec![];
    let mut start = 0;
    // a sound has only two to four steps: what is rounded away goes to the next one, or a little
    // shorter would never be shorter
    let mut owed = 0.0;
    for (i, n) in p.steps.iter().enumerate() {
        let want = p.lengths[i] * longer[i] + owed;
        let new = if *n == 0 { 0 } else { (want.round() as usize).max(1) };
        if *n > 0 {
            owed = (want - new as f32).clamp(-1.0, 1.0);
        }
        let own: Vec<f32> = (0..new).map(|k| start as f32 + (k as f32 + 0.5) * *n as f32 / new as f32).collect();
        // the silence comes where it is quietest already: anywhere else it cuts a sound, which clicks
        let loud = |x: f32| [0, 1].iter().map(|h| p.power.get(x as usize * 2 + h).copied().unwrap_or(0.0) + if p.pitch.get(x as usize * 2 + h).is_some_and(|f| *f > VOICED) { 20.0 } else { 0.0 }).sum::<f32>();
        let quiet = (0..new).min_by(|a, b| loud(own[*a]).total_cmp(&loud(own[*b]))).unwrap_or(0);
        let voiced = own.get(quiet).is_some_and(|x| loud(*x) > 15.0);
        for (k, x) in own.iter().enumerate() {
            let pause = if k == quiet { extra[i] } else { 0 };
            if !voiced {
                from.push(*x);
                hush.push(false);
            }
            from.extend(std::iter::repeat_n(*x, pause));
            hush.extend(std::iter::repeat_n(true, pause));
            if voiced {
                from.push(*x);
                hush.push(false);
            }
        }
        steps.push(new + extra[i]);
        start += n;
    }
    let old = start.max(1);
    let mut shape = Vec::with_capacity(DEPTH * from.len());
    for row in p.shape.chunks_exact(old) {
        shape.extend(from.iter().map(|x| row[(*x as usize).min(old - 1)]));
    }
    let at = |v: &[f32], x: f32| {
        let x = (x - 0.5).clamp(0.0, (v.len() - 1) as f32);
        let (a, b) = (v[x as usize], v[(x as usize + 1).min(v.len() - 1)]);
        // between a voice and no voice there is nothing in the middle
        if (a < VOICED) == (b < VOICED) { a + (b - a) * x.fract() } else if x.fract() < 0.5 { a } else { b }
    };
    let (mut pitch, mut power) = (vec![], vec![]);
    for (x, quiet) in from.iter().zip(&hush) {
        for half in [-0.25f32, 0.25] {
            let x = (x + half) * 2.0;
            pitch.push(if *quiet { 0.0 } else { at(&p.pitch, x) });
            power.push(if *quiet { -8.0 } else { at(&p.power, x) });
        }
    }
    Plan { lengths: steps.iter().map(|n| *n as f32).collect(), steps, shape, pitch, power }
}

/// How far the melody goes around its middle, in semitones.
fn width(pitch: &[f32], home: f32) -> f32 {
    let v: Vec<f32> = pitch.iter().filter(|f| **f > VOICED).map(|f| 12.0 * (f / home).log2()).collect();
    let mean = v.iter().sum::<f32>() / v.len().max(1) as f32;
    (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

fn middle(pitch: &[f32]) -> Option<f32> {
    let mut v: Vec<f32> = pitch.iter().copied().filter(|f| *f > VOICED).collect();
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied()
}

/// A hill between two moments, 0 at its feet and 1 at its top, which comes early.
fn hill(x: f32, from: f32, to: f32) -> f32 {
    let x = (x - from) / (to - from).max(0.001);
    if !(0.0..=1.0).contains(&x) {
        return 0.0;
    }
    let top = 0.4;
    let y = if x < top { x / top } else { (1.0 - x) / (1.0 - top) };
    y * y * (3.0 - 2.0 * y)
}

/// The plan of the model, changed for this feeling.
pub fn act(p: &Plan, s: &Sounds, text: &str, how: &Manner) -> Plan {
    let c = colour(&how.mood);
    let heavy = weighty(s, how, text);
    let mut longer = vec![1.0f32; p.steps.len()];
    let mut extra = vec![0usize; p.steps.len()];
    for (a, b) in &heavy {
        for (i, l) in longer.iter_mut().enumerate().take(b + 1).skip(*a) {
            // the vowels carry the weight
            *l = 1.0 + c.weight * if s.vowel(i) { 0.24 } else { 0.08 };
        }
    }
    // who gives a word its time takes a little from the others: the sentence keeps its pace
    let is_heavy = |i: usize| heavy.iter().any(|(a, b)| (*a..=*b).contains(&i));
    let more: f32 = p.lengths.iter().zip(&longer).map(|(n, l)| n * (l - 1.0)).sum();
    let rest: f32 = p.lengths.iter().enumerate().filter(|(i, _)| !is_heavy(*i)).map(|(_, n)| n).sum();
    let less = (1.0 - more / rest.max(1.0)).clamp(0.92, 1.0);
    for (i, l) in longer.iter_mut().enumerate() {
        if !is_heavy(i) {
            *l = less;
        }
    }
    if let Some((a, _)) = heavy.last().filter(|h| c.wait > 0.0 && h.0 > 1) {
        // in the gap between two words, never inside one
        if !s.letter(a - 1) {
            extra[a - 1] = (c.wait / (2.0 * HALF)).round() as usize;
        }
    }
    let mut out = stretch(p, &longer, &extra);
    // when every sound begins, in half steps
    let mut begins = vec![0.0f32];
    for n in &out.steps {
        begins.push(begins.last().copied().unwrap_or(0.0) + 2.0 * *n as f32);
    }
    let last = s.owner.iter().rposition(|o| *o != NOBODY).map_or(0.0, |i| begins[i + 1]);
    let first = begins[1];
    let Some(home) = middle(&out.pitch) else { return out };
    // half of the way to the natural width, and then what the mood wants
    let melody = c.melody * if how.mood.is_empty() { 1.0 } else { (NATURAL / width(&out.pitch, home).max(1.0)).sqrt().clamp(0.75, 1.3) };
    let hills: Vec<(f32, f32)> = heavy.iter().map(|(a, b)| (begins[*a] - 3.0, begins[b + 1] + 3.0)).collect();
    // in a low, flat voice a word stands out by its length and force more than by its height
    let lift = 2.3 * c.weight * c.melody.clamp(0.5, 1.2);
    for i in 0..out.pitch.len() {
        let x = i as f32;
        let hill = hills.iter().map(|(a, b)| hill(x, *a, *b)).fold(0.0, f32::max);
        if out.power[i] > -4.0 {
            out.power[i] += c.power + 0.7 * c.weight * hill;
        }
        if out.pitch[i] <= VOICED {
            continue;
        }
        if c.whisper {
            out.pitch[i] = 0.0;
            continue;
        }
        let along = ((x - first) / (last - first).max(1.0)).clamp(0.0, 1.0);
        let end = c.end * ((along - 0.6) / 0.4).max(0.0).powi(2);
        let seconds = x * HALF;
        // two waves together: nobody trembles like a machine
        let shake = c.shake * ((seconds * 5.7 * std::f32::consts::TAU).sin() + 0.5 * (seconds * 8.3 * std::f32::consts::TAU).sin());
        let own = 12.0 * (out.pitch[i] / home).log2();
        let new = (own * melody).clamp(-8.0, 10.0) + c.height + lift * hill + end + shake;
        out.pitch[i] = (home * 2f32.powf(new / 12.0)).clamp(55.0, 520.0);
    }
    out
}

/// The colour of the finished sound: more or less of the tones over 2500 Hertz, louder or quieter.
pub fn tint(wave: &mut [f32], rate: f32, c: &Colour) {
    let force = |decibels: f32| 10f32.powf(decibels / 20.0);
    let (high, loud, k) = (force(c.bright) - 1.0, force(c.loud), 1.0 - (-std::f32::consts::TAU * 2500.0 / rate).exp());
    let mut low = 0.0;
    for v in wave {
        low += k * (*v - low);
        *v = loud * (*v + high * (*v - low));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "no one": n o _ w ʌ n, two steps for every sound and four of silence around them.
    fn words() -> Sounds {
        let signs: Vec<char> = " no wʌn ".chars().collect();
        Sounds { ids: vec![0; signs.len()], owner: vec![NOBODY, 0, 0, 0, 1, 1, 1, NOBODY], signs, tokens: ["no", "one"].map(|t| misaki_rs::MToken { phonemes: Some(t.into()), ..misaki_rs::MToken::new(t.into(), String::new(), " ".into()) }).into() }
    }

    fn plan() -> Plan {
        let steps = vec![4, 2, 2, 2, 2, 2, 2, 4];
        let all: usize = steps.iter().sum();
        // the melody falls from 150 to about 100 Hertz; no voice before, between and after the words
        let voice = |i: usize| (8..16).contains(&i) || (20..32).contains(&i);
        Plan {
            shape: (0..DEPTH * all).map(|i| (i % all) as f32).collect(),
            pitch: (0..2 * all).map(|i| if voice(i) { 150.0 - 2.0 * (i as f32 - 8.0) } else { 0.0 }).collect(),
            power: (0..2 * all).map(|i| if voice(i) { 6.0 } else { -9.0 }).collect(),
            lengths: steps.iter().map(|n| *n as f32).collect(),
            steps,
        }
    }

    fn said(mood: &str, stress: &[usize]) -> Plan {
        let p = act(&plan(), &words(), "no one", &Manner { mood: mood.into(), stress: stress.to_vec() });
        let all: usize = p.steps.iter().sum();
        assert_eq!((p.pitch.len(), p.power.len(), p.shape.len()), (2 * all, 2 * all, DEPTH * all), "{mood}: the parts of the plan belong together");
        assert!(p.pitch.iter().all(|f| *f < VOICED || (55.0..=520.0).contains(f)), "{mood}");
        p
    }

    #[test]
    fn every_mood_has_a_colour_of_its_own() {
        let all: Vec<Colour> = studio_domain::acting::MOODS.iter().map(|m| colour(m.0)).chain([colour("")]).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| a != b), "{i}");
        }
    }

    #[test]
    fn joy_is_high_and_sadness_low_and_flat() {
        let look = |m: &str| { let p = said(m, &[]); let h = middle(&p.pitch).unwrap(); (h, width(&p.pitch, h)) };
        let (plain, joy, sad) = (look("lively"), look("joy"), look("sad"));
        assert!(joy.0 > plain.0 && plain.0 > sad.0, "{joy:?} {plain:?} {sad:?}");
        assert!(joy.1 > plain.1 && plain.1 > sad.1, "{joy:?} {plain:?} {sad:?}");
        assert!(said("whisper", &[]).pitch.iter().all(|f| *f < VOICED), "a whisper has no voice");
    }

    #[test]
    fn a_word_that_matters_is_higher_longer_and_louder() {
        let (a, b) = (said("", &[]), said("angry", &[1]));
        assert_eq!(a, plan(), "without a mood and a weight nothing changes");
        let top = |p: &Plan, from: usize| p.power[from..].iter().copied().fold(f32::MIN, f32::max);
        assert!(b.steps[5] > a.steps[5] && b.steps[2] <= a.steps[2], "{:?}", b.steps);
        assert!(top(&b, 20) > top(&a, 20) + 1.0);
    }

    #[test]
    fn a_word_with_weight_does_not_slow_the_sentence_down() {
        let (a, b) = (said("lively", &[]), said("lively", &[1]));
        let all = |p: &Plan| p.steps.iter().sum::<usize>();
        assert!(b.steps[4..7].iter().sum::<usize>() > a.steps[4..7].iter().sum(), "{:?}", b.steps);
        assert!(all(&b) <= all(&a) + 1, "{:?} {:?}", a.steps, b.steps);
    }

    #[test]
    fn what_is_rounded_away_is_not_lost() {
        // the model wants 1.75 steps for every sound; rounded one by one all would have two
        let p = Plan { lengths: vec![4.0, 1.75, 1.75, 1.75, 1.75, 1.75, 1.75, 4.0], ..plan() };
        let said = act(&p, &words(), "no one", &Manner { mood: "lively".into(), stress: vec![] });
        assert_eq!(said.steps.iter().sum::<usize>(), 19, "18.5 steps: {:?}", said.steps);
    }

    #[test]
    fn the_silence_comes_between_the_words() {
        let (a, b) = (said("", &[]), said("scary", &[1]));
        assert!(b.steps[3] > a.steps[3] + 6, "{:?}", b.steps);
        let from = 2 * b.steps[..3].iter().sum::<usize>();
        assert!(b.pitch[from..from + 2 * b.steps[3]].iter().all(|f| *f < VOICED));
    }
}
