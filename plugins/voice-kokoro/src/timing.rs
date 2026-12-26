//! When is every word said? And the silence around the sentence is cut away.
use crate::engine::Spoken;
use crate::sounds::Sounds;
use studio_domain::ports::Speech;

const RATE: u32 = 24_000;
/// One duration step of the model is 600 samples.
const STEP: f32 = 600.0 / RATE as f32;

type Span = Option<(f32, f32)>;

fn join(a: Span, (from, to): (f32, f32)) -> Span {
    Some(a.map_or((from, to), |x| (x.0, to)))
}

pub fn speech(text: &str, sounds: &Sounds, said: &Spoken) -> Speech {
    let (spans, end) = of_tokens(sounds, &said.durations);
    let words = of_words(text, sounds, &spans);
    let first = words.iter().flatten().next().map_or(0.0, |x| x.0);
    let last = words.iter().flatten().last().map_or(end, |x| x.1);
    let cut = (first - 0.05).max(0.0);
    let stop = (last + 0.14).min(said.wave.len() as f32 / RATE as f32);
    let mut prev = 0.05;
    let words = words
        .into_iter()
        .map(|x| {
            let r = x.map_or((prev, prev + 0.05), |(a, b)| (a - cut, b - cut));
            prev = r.1;
            r
        })
        .collect();
    let samples = said.wave[(cut * RATE as f32) as usize..(stop * RATE as f32) as usize].to_vec();
    Speech { samples, sample_rate: RATE, words }
}

/// The time of every token, and the end of the last one.
fn of_tokens(s: &Sounds, durations: &[f32]) -> (Vec<Span>, f32) {
    let mut at = 0.0;
    let mut spans: Vec<Span> = vec![None; s.tokens.len()];
    for (d, o) in durations.iter().zip(&s.owner) {
        let end = at + d * STEP;
        if let Some(x) = spans.get_mut(*o) {
            *x = join(*x, (at, end));
        }
        at = end;
    }
    (spans, at)
}

/// Tokens -> the words of the input, by counting characters.
fn of_words(text: &str, s: &Sounds, spans: &[Span]) -> Vec<Span> {
    let input: Vec<usize> = text.split_whitespace().map(|w| w.chars().count()).collect();
    let mut words: Vec<Span> = vec![None; input.len()];
    let (mut w, mut used) = (0usize, 0usize);
    for (t, span) in s.tokens.iter().zip(spans) {
        let len = t.text.chars().filter(|c| !c.is_whitespace()).count();
        while w < input.len() && used >= input[w] {
            used -= input[w];
            w += 1;
        }
        if w >= input.len() {
            break;
        }
        let spoken = t.phonemes.as_deref().is_some_and(|p| p.chars().any(char::is_alphabetic));
        if let (Some(x), true) = (*span, spoken) {
            words[w] = join(words[w], x);
        }
        used += len;
    }
    words
}
