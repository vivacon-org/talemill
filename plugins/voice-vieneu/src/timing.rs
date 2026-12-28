//! When each word is spoken. The model only says how long the whole sentence is. In Vietnamese every
//! written word is one syllable, and all syllables take about the same time; the pauses at commas and
//! full stops can be heard in the sound itself.
use studio_domain::ports::Speech;

/// Quieter than this part of the loudest moment is silence.
const QUIET: f32 = 0.035;
/// Seconds of one look at the loudness.
const LOOK: f32 = 0.01;
/// A shorter silence belongs to a letter ("t", "k") and not to a comma.
const PAUSE: f32 = 0.07;
/// So much silence stays around the words.
const EDGE: f32 = 0.04;

/// "words": what is said for every word of the script; one may be several ("hai mươi").
pub fn speech(mut samples: Vec<f32>, rate: u32, words: &[String]) -> Speech {
    let loud = loudness(&samples, rate);
    let top = loud.iter().fold(0.0f32, |m, v| m.max(*v));
    let heard = |v: &f32| *v > top * QUIET;
    let (Some(first), Some(last)) = (loud.iter().position(heard), loud.iter().rposition(heard)) else {
        // nothing to hear: better wrong times than none
        let long = samples.len() as f32 / rate as f32;
        return Speech { samples, sample_rate: rate, words: spread(words, 0.0, long) };
    };
    // the silence around the sentence belongs to the script, which has pauses of its own
    let edge = (EDGE / LOOK) as usize;
    let (from, to) = (first.saturating_sub(edge), (last + 1 + edge).min(loud.len()));
    let step = (rate as f32 * LOOK) as usize;
    samples.truncate((to * step).min(samples.len()));
    samples.drain(..from * step);
    let (start, end) = ((first - from) as f32 * LOOK, (last + 1 - from) as f32 * LOOK);
    let gaps = gaps(&loud[from..to], top, (first - from, last - from));

    // the sentence falls into parts that end where a sign says so
    let mut parts: Vec<&[String]> = words.split_inclusive(|w| w.trim_end_matches(['"', '\'', ')']).ends_with([',', '.', '!', '?', ';', ':', '\u{2026}'])).collect();
    let mut out = vec![];
    let mut at = start;
    let mut free = gaps.as_slice();
    while parts.len() > 1 {
        let part = parts.remove(0);
        // where the pause must be if everybody speaks evenly, and the real one near it
        let (mine, rest): (f32, f32) = (part.iter().map(|w| weight(w)).sum(), parts.iter().flat_map(|p| p.iter()).map(|w| weight(w)).sum());
        let still: f32 = free.iter().map(|g| g.1 - g.0).sum();
        let guess = at + (end - at - still).max(0.0) * mine / (mine + rest).max(0.1);
        let near = |g: &(f32, f32)| (g.0 - guess).abs() - (g.1 - g.0) * 1.5;
        let found = free.iter().enumerate().filter(|(_, g)| (g.0 - guess).abs() < 0.7 && g.0 > at + 0.05).min_by(|a, b| near(a.1).total_cmp(&near(b.1))).map(|x| x.0);
        let (stop, next) = match found {
            Some(i) => {
                let g = free[i];
                free = &free[i + 1..];
                g
            }
            None => (guess, guess),
        };
        out.extend(spread(part, at, stop));
        at = next;
    }
    out.extend(spread(parts.first().copied().unwrap_or_default(), at, end));
    Speech { samples, sample_rate: rate, words: out }
}

/// The sentences of a text. What has no letter ("...") belongs to the one before it.
pub fn sentences(words: &[String]) -> Vec<&[String]> {
    let end = |w: &String| w.trim_end_matches(['"', '\'', ')', '\u{201d}', '\u{bb}']).ends_with(['.', '!', '?', '\u{2026}']);
    let (mut out, mut from) = (vec![], 0);
    for i in 0..words.len() {
        let speaks = |l: &[String]| l.iter().any(|w| w.contains(char::is_alphanumeric));
        if i + 1 == words.len() || end(&words[i]) && speaks(&words[from..=i]) && speaks(&words[i + 1..]) {
            out.push(&words[from..=i]);
            from = i + 1;
        }
    }
    out
}

/// Nothing is missing: no long silence inside, and enough sound for so many syllables. Between two sentences
/// the voice takes a breath of up to a second.
pub fn whole(s: &Speech) -> bool {
    let loud = loudness(&s.samples, s.sample_rate);
    let top = loud.iter().fold(0.0f32, |m, v| m.max(*v));
    let heard = loud.iter().filter(|v| **v > top * QUIET).count() as f32 * LOOK;
    let hole = gaps(&loud, top, (0, loud.len().saturating_sub(1))).iter().map(|g| g.1 - g.0).fold(0.0, f32::max);
    top > 0.0 && hole < 1.0 && heard > s.words.len() as f32 * 0.09
}

pub fn join(mut a: Speech, b: Speech, pause: f32) -> Speech {
    let rate = a.sample_rate as f32;
    a.samples.extend(std::iter::repeat_n(0.0, (pause * rate) as usize));
    let from = a.samples.len() as f32 / rate;
    a.samples.extend(b.samples);
    a.words.extend(b.words.iter().map(|w| (w.0 + from, w.1 + from)));
    a
}

fn loudness(samples: &[f32], rate: u32) -> Vec<f32> {
    samples.chunks(((rate as f32 * LOOK) as usize).max(1)).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect()
}

/// The silences between the first and the last sound, in seconds.
fn gaps(loud: &[f32], top: f32, (first, last): (usize, usize)) -> Vec<(f32, f32)> {
    let (mut out, mut from) = (vec![], None);
    for (i, v) in loud.iter().enumerate().take(last + 1).skip(first) {
        match (from, *v <= top * QUIET) {
            (None, true) => from = Some(i),
            (Some(f), false) => {
                if (i - f) as f32 * LOOK >= PAUSE {
                    out.push((f as f32 * LOOK, i as f32 * LOOK));
                }
                from = None;
            }
            _ => {}
        }
    }
    out
}

/// How long a word takes, compared to others: each syllable the same, a long one a little more. A Vietnamese
/// word has one group of vowels; an English one may have several.
fn weight(word: &str) -> f32 {
    let syllables = |s: &str| {
        let vowel = |c: char| !matches!(c.to_lowercase().next().unwrap_or(c), 'b'..='d' | 'f'..='h' | 'j'..='n' | 'p'..='t' | 'v'..='x' | 'z' | '\u{111}') && c.is_alphabetic();
        let mut last = false;
        s.chars().filter(|c| std::mem::replace(&mut last, vowel(*c)) != last && last).count().max(1)
    };
    word.split_whitespace()
        .map(|s| {
            let n = syllables(s);
            0.8 * n as f32 + 0.06 * s.chars().filter(|c| c.is_alphabetic()).count().min(6 * n) as f32
        })
        .sum::<f32>()
        .max(0.3)
}

fn spread(words: &[String], from: f32, to: f32) -> Vec<(f32, f32)> {
    let all: f32 = words.iter().map(|w| weight(w)).sum();
    let mut at = from;
    words
        .iter()
        .map(|w| {
            let start = at;
            at += (to - from).max(0.0) * weight(w) / all.max(0.1);
            (start, at)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone where somebody speaks.
    fn sound(parts: &[(f32, bool)]) -> Vec<f32> {
        parts.iter().flat_map(|(long, on)| (0..(long * 1000.0) as usize).map(move |i| if *on { (i as f32 * 0.9).sin() * 0.5 } else { 0.0 })).collect()
    }

    #[test]
    fn words_stop_where_the_voice_stops() {
        let words: Vec<String> = "Đẹp quá, con thích lắm!".split(' ').map(String::from).collect();
        // silence, two syllables, the comma, three syllables, silence
        let s = speech(sound(&[(0.5, false), (0.5, true), (0.3, false), (0.75, true), (0.6, false)]), 1000, &words);
        assert_eq!(s.words.len(), 5);
        assert!((s.samples.len() as f32 / 1000.0 - 1.63).abs() < 0.03, "the silence around it is gone: {}", s.samples.len());
        assert!((s.words[1].1 - 0.54).abs() < 0.03 && (s.words[2].0 - 0.84).abs() < 0.03, "{:?}", s.words);
        assert!((s.words[4].1 - 1.59).abs() < 0.03 && s.words.windows(2).all(|w| w[0].1 <= w[1].0 + 0.001), "{:?}", s.words);
    }

    #[test]
    fn sentences_are_said_one_by_one() {
        let words = |t: &str| t.split_whitespace().map(String::from).collect::<Vec<_>>();
        let w = words("Đẹp quá! \"Trời ơi!\" Con thích lắm ... Nhé");
        assert_eq!(sentences(&w).iter().map(|s| s.len()).collect::<Vec<_>>(), [2, 2, 4, 1]);
        assert!(sentences(&[]).is_empty());
        let (a, b) = (speech(sound(&[(0.5, true)]), 1000, &words("Đẹp quá!")), speech(sound(&[(0.6, true)]), 1000, &words("Con thích")));
        assert!(whole(&a) && !whole(&speech(sound(&[(0.2, true), (1.2, false), (0.2, true)]), 1000, &words("Con thích lắm"))));
        assert!(weight("computer") > 2.0 * weight("con") && weight("nguyệt") < 1.3 * weight("con"));
        let s = join(a, b, 0.3);
        assert!(s.words.len() == 4 && (s.words[2].0 - 0.8).abs() < 0.03 && (s.samples.len() as f32 / 1000.0 - 1.4).abs() < 0.03, "{:?}", s.words);
    }

    #[test]
    fn silence_and_a_missing_pause_break_nothing() {
        let words: Vec<String> = "Một, hai, ba".split(' ').map(String::from).collect();
        assert_eq!(speech(vec![0.0; 900], 1000, &words).words.len(), 3);
        let s = speech(sound(&[(0.9, true)]), 1000, &words);
        assert!(s.words.len() == 3 && s.words[2].1 <= 0.91, "{:?}", s.words);
        assert!(speech(vec![], 1000, &[]).words.is_empty());
    }
}
