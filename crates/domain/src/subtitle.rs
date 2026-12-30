//! Subtitles in other languages: what is said and when, what a good translation looks
//! like, and the files that YouTube reads. No AI here: a plug-in translates, this checks.
use crate::storyboard::{Storyboard, TimedWord};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letters {
    Latin,
    Cyrillic,
    Arabic,
    Devanagari,
    Thai,
    Hangul,
    Kana,
    Han,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Language {
    /// Short name, for files.
    pub code: &'static str,
    /// As YouTube calls it.
    pub tag: &'static str,
    /// How it calls itself, and its English name for the translator.
    pub name: &'static str,
    pub english: &'static str,
    pub letters: Letters,
}

const fn l(code: &'static str, tag: &'static str, name: &'static str, english: &'static str, letters: Letters) -> Language {
    Language { code, tag, name, english, letters }
}

/// The language of most videos: not in the list, because nobody needs subtitles of it for them.
pub const ENGLISH: Language = l("en", "en", "English", "English", Letters::Latin);

/// The languages with the most viewers first. English is the language of most videos.
pub const LANGUAGES: [Language; 18] = [
    l("es", "es-419", "Español", "Latin American Spanish", Letters::Latin),
    l("pt", "pt-BR", "Português", "Brazilian Portuguese", Letters::Latin),
    l("hi", "hi", "हिन्दी", "Hindi", Letters::Devanagari),
    l("id", "id", "Bahasa Indonesia", "Indonesian", Letters::Latin),
    l("vi", "vi", "Tiếng Việt", "Vietnamese", Letters::Latin),
    l("de", "de", "Deutsch", "German", Letters::Latin),
    l("fr", "fr", "Français", "French", Letters::Latin),
    l("ja", "ja", "日本語", "Japanese", Letters::Kana),
    l("ko", "ko", "한국어", "Korean", Letters::Hangul),
    l("ar", "ar", "العربية", "Arabic", Letters::Arabic),
    l("ru", "ru", "Русский", "Russian", Letters::Cyrillic),
    l("zh", "zh-Hans", "简体中文", "Simplified Chinese", Letters::Han),
    l("it", "it", "Italiano", "Italian", Letters::Latin),
    l("tr", "tr", "Türkçe", "Turkish", Letters::Latin),
    l("pl", "pl", "Polski", "Polish", Letters::Latin),
    l("nl", "nl", "Nederlands", "Dutch", Letters::Latin),
    l("uk", "uk", "Українська", "Ukrainian", Letters::Cyrillic),
    l("th", "th", "ไทย", "Thai", Letters::Thai),
];

pub fn language(code: &str) -> Option<&'static Language> {
    all().find(|l| l.code == code)
}

/// English too: a story that is told in another language can have English subtitles.
pub fn all() -> impl Iterator<Item = &'static Language> {
    std::iter::once(&ENGLISH).chain(LANGUAGES.iter())
}

/// The ones for a video that is told in this language; "" = English.
pub fn others(told: &str) -> impl Iterator<Item = &'static Language> {
    let told = if told.is_empty() { ENGLISH.code } else { told }.to_string();
    all().filter(move |l| l.code != told)
}

impl Language {
    /// Letters in one line of a subtitle.
    pub fn line(&self) -> usize {
        match self.letters {
            Letters::Kana | Letters::Han => 16,
            Letters::Hangul => 20,
            Letters::Thai => 35,
            _ => 42,
        }
    }
    /// Letters that people can read in a second, when they hurry.
    pub fn pace(&self) -> f32 {
        match self.letters {
            Letters::Kana => 11.0,
            Letters::Han => 12.0,
            Letters::Hangul => 15.0,
            _ => 25.0,
        }
    }
    /// The letters of the studio can draw it into the picture.
    pub fn drawable(&self) -> bool {
        matches!(self.letters, Letters::Latin | Letters::Cyrillic)
    }
    /// Words are divided by spaces.
    fn spaced(&self) -> bool {
        !matches!(self.letters, Letters::Kana | Letters::Han | Letters::Thai)
    }
    fn own(&self, c: char) -> bool {
        let c = c as u32;
        let han = (0x3400..=0x9fff).contains(&c);
        match self.letters {
            Letters::Latin => c < 0x250 || (0x1e00..=0x1eff).contains(&c) || (0x300..=0x36f).contains(&c),
            Letters::Cyrillic => (0x400..=0x52f).contains(&c),
            Letters::Arabic => (0x600..=0x77f).contains(&c) || (0xfb50..=0xfeff).contains(&c),
            Letters::Devanagari => (0x900..=0x97f).contains(&c),
            Letters::Thai => (0xe00..=0xe7f).contains(&c),
            Letters::Hangul => (0xac00..=0xd7af).contains(&c) || (0x1100..=0x11ff).contains(&c),
            Letters::Kana => han || (0x3040..=0x30ff).contains(&c),
            Letters::Han => han,
        }
    }
}

/// A line of the story and its translation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Pair {
    pub en: String,
    #[serde(default)]
    pub to: String,
    /// Written by the user: no translator changes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own: bool,
}

/// All of a video in one language. The English line finds its translation, not its
/// number: a story can change, and only the changed lines are translated again.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub language: String,
    pub title: Pair,
    pub about: Pair,
    pub line: Vec<Pair>,
}

impl Track {
    pub fn of(&self, en: &str) -> Option<&Pair> {
        self.line.iter().find(|p| p.en == en && !p.to.is_empty())
    }
}

/// A sentence with its time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Spoken {
    pub text: String,
    pub start: f32,
    pub end: f32,
}

/// What stands on the screen at one time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sub {
    pub start: f32,
    pub end: f32,
    pub text: String,
}

fn ends(word: &str) -> bool {
    const SHORT: [&str; 9] = ["Mr.", "Mrs.", "Ms.", "Dr.", "St.", "No.", "vs.", "Jr.", "Sr."];
    word.trim_end_matches(['"', '\u{201d}', '\'', '\u{2019}', ')']).ends_with(['.', '!', '?', '\u{2026}']) && !SHORT.contains(&word)
}

/// The story sentence by sentence: a translator needs whole sentences.
pub fn spoken(b: &Storyboard) -> Vec<Spoken> {
    let mut out: Vec<Spoken> = vec![];
    let mut open = false;
    for (i, w) in b.words.iter().enumerate() {
        match out.last_mut().filter(|_| open) {
            Some(s) => {
                s.text.push(' ');
                s.text += &w.text;
                s.end = w.end;
            }
            None => out.push(Spoken { text: w.text.clone(), start: w.start, end: w.end }),
        }
        // a long silence also ends a line, or a new scene
        let next = b.words.get(i + 1);
        let gap = next.is_some_and(|n| n.start - w.end > 1.2 || b.scenes.iter().any(|s| s.start > w.start && s.start <= n.start));
        open = !ends(&w.text) && !gap;
    }
    out
}

/// "3 | text", also "3. text" or "3) text", as writers do; what is not there stays None.
pub fn numbered(answer: &str, n: usize) -> Vec<Option<String>> {
    let mut out = vec![None; n];
    for l in answer.lines() {
        let l = l.trim().trim_start_matches(['*', '-', ' ']);
        let digits = l.chars().take_while(char::is_ascii_digit).count();
        let Some(i) = l[..digits].parse::<usize>().ok().filter(|i| (1..=n).contains(i)) else { continue };
        let rest = l[digits..].trim_start();
        let Some(t) = rest.strip_prefix(['|', '.', ')', ':']) else { continue };
        let t = t.trim_start_matches([' ', '|']).trim().trim_matches('*').trim();
        if !t.is_empty() && out[i - 1].is_none() {
            out[i - 1] = Some(t.to_string());
        }
    }
    out
}

/// The numbers of a text as plain digits: "20,000", "20.000" and "٢٠٠٠٠" are the same.
fn numbers(t: &str) -> Vec<String> {
    let digit = |c: char| {
        let u = c as u32;
        [0x30, 0x660, 0x6f0, 0x966, 0xe50, 0xff10].iter().find(|z| (**z..**z + 10).contains(&u)).and_then(|z| char::from_digit(u - z, 10))
    };
    let c: Vec<char> = t.chars().collect();
    let (mut out, mut now) = (vec![], String::new());
    for (i, x) in c.iter().enumerate() {
        if let Some(d) = digit(*x) {
            now.push(d);
            continue;
        }
        // a mark or a small space inside a number belongs to it; a space only before three digits
        let more = c.get(i + 1).is_some_and(|n| digit(*n).is_some());
        let three = c[i + 1..].iter().take_while(|n| digit(**n).is_some()).count() == 3;
        let inside = !now.is_empty() && more && (matches!(x, '.' | ',' | '\'' | '\u{2019}' | '\u{66b}' | '\u{66c}') || (matches!(x, ' ' | '\u{a0}' | '\u{202f}') && three));
        if !inside && !now.is_empty() {
            out.push(std::mem::take(&mut now));
        }
    }
    if !now.is_empty() {
        out.push(now);
    }
    out
}

/// The most letters a line may have to be read in its time.
pub fn room(seconds: f32, lang: &Language) -> usize {
    // half a second more: a subtitle may stay until the next one comes
    ((seconds + 0.5) * lang.pace()).max(lang.pace()) as usize
}

/// What code can say about a translation without knowing the language.
pub fn mistakes(en: &str, to: &str, seconds: f32, lang: &Language) -> Vec<String> {
    let to = to.trim();
    if to.is_empty() {
        return vec!["is not translated yet".into()];
    }
    let mut out = vec![];
    let small = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    // names stay as they are; a whole sentence does not
    if en.split_whitespace().filter(|w| w.chars().all(|c| c.is_lowercase() || c.is_ascii_punctuation())).count() > 1 && small(en) == small(to) {
        out.push("is still English".into());
    }
    // "Die Bauern warenmostly Soldaten": words that no other language has, also glued to one of its own
    let left = en.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).find(|w| {
        (w.len() > 4 && w.ends_with("ly") && w.chars().all(|c| c.is_ascii_lowercase()) && to.contains(w)) || (["they", "were", "with", "which", "because", "would"].contains(w) && to.split_whitespace().any(|t| t == *w))
    });
    if let Some(w) = left {
        out.push(format!("still has the English word \"{w}\""));
    }
    let letters: Vec<char> = to.chars().filter(|c| c.is_alphabetic()).collect();
    let own = letters.iter().filter(|c| lang.own(**c)).count();
    // short lines may be only a name in Latin letters
    if letters.len() > 12 && own * 2 < letters.len() {
        out.push(format!("is not written in {}", lang.english));
    }
    // Asian languages count in ten thousands: 20,000 is 2万
    let ten_thousands = to.contains(['万', '億', '亿', '千', '百', '만', '억', '천', '백']);
    let have = numbers(to);
    let lost: Vec<String> = numbers(en).into_iter().filter(|n| !have.contains(n) && n.len() > 1).collect();
    if !lost.is_empty() && !ten_thousands {
        out.push(format!("lost the number {}", lost.join(", ")));
    }
    if to.contains(['{', '}', '<', '>', '|', '\n']) {
        out.push("has signs that are not text".into());
    }
    let (n, most) = (to.chars().count(), room(seconds, lang));
    if seconds > 0.0 && n > most + most / 5 {
        out.push(format!("is too long to read in {seconds:.1} seconds: {n} letters, {most} fit"));
    }
    out
}

/// The parts of a text that must not be cut: words, or what stands for words in
/// languages without spaces. Thai is cut only at its spaces; players know its words.
fn units(text: &str, lang: &Language) -> Vec<String> {
    #[derive(PartialEq, Clone, Copy)]
    enum Sign {
        Open,
        Mark,
        Kata,
        Hira,
        Han,
        Other,
    }
    use Sign::*;
    if lang.spaced() {
        return text.split_whitespace().map(str::to_string).collect();
    }
    if lang.letters == Letters::Thai {
        return text.split_inclusive(' ').map(str::to_string).collect();
    }
    let sign = |c: char| match c as u32 {
        _ if "「『（(【〈《“".contains(c) => Open,
        0x30fc | 0x30a1..=0x30fa => Kata,
        0x3041..=0x309f => Hira,
        0x3400..=0x9fff => Han,
        _ if c.is_alphanumeric() => Other,
        _ => Mark,
    };
    let mut out: Vec<String> = vec![];
    let mut old = Mark;
    for c in text.chars() {
        let new = sign(c);
        let cut = match (old, new) {
            (_, Mark) | (Open, _) => false,
            (Mark, _) | (_, Open) => true,
            // Chinese: every sign is a word, a number is one
            (a, b) if lang.letters == Letters::Han => a != Other || b != Other,
            // Japanese: a word and the small signs behind it stay together, a number and what it counts too
            (Hira, b) => b != Hira,
            (Kata, b) => b != Kata && b != Hira,
            (Han, b) => b != Han && b != Hira,
            (Other, _) => false,
        };
        match out.last_mut().filter(|_| !cut) {
            Some(u) => u.push(c),
            None => out.push(c.into()),
        }
        old = new;
    }
    out
}

fn len(t: &str) -> usize {
    t.chars().count()
}

/// A translated sentence in pieces that fit on the screen, each with its share of the time.
fn pieces(text: &str, lang: &Language, most: usize) -> Vec<String> {
    let gap = usize::from(lang.spaced());
    // equal pieces read better than one full and one short
    let want = len(text).div_ceil(len(text).div_ceil(most).max(1));
    let mut out: Vec<String> = vec![];
    for u in units(text, lang) {
        match out.last_mut().filter(|p| len(p) + gap + len(&u) <= most && len(p) < want) {
            Some(p) => {
                if gap == 1 {
                    p.push(' ');
                }
                *p += &u;
            }
            None => out.push(u),
        }
    }
    out
}

/// One or two lines of about the same length, divided behind a comma if there is one.
fn two_lines(t: &str, lang: &Language) -> String {
    let u = units(t, lang);
    if len(t) <= lang.line() || u.len() < 2 {
        return t.trim().into();
    }
    let gap = if lang.spaced() { " " } else { "" };
    let cut = |i: usize| (u[..i].join(gap), u[i..].join(gap));
    let cost = |i: &usize| {
        let (a, b) = cut(*i);
        let rest = a.trim_end().ends_with([',', '.', ':', ';', '、', '。', '，', '：', '،']);
        len(&a).max(len(&b)) + if rest { 0 } else { lang.line() / 7 }
    };
    let (a, b) = cut((1..u.len()).min_by_key(cost).unwrap_or(1));
    format!("{}\n{}", a.trim(), b.trim())
}

/// The subtitles of a video. Lines without a translation are left out.
pub fn subtitles(said: &[Spoken], track: &Track, lang: &Language) -> Vec<Sub> {
    let mut out: Vec<Sub> = vec![];
    for s in said {
        let Some(p) = track.of(&s.text) else { continue };
        let parts = pieces(&p.to, lang, lang.line() * 2 - 6);
        let all = parts.iter().map(|p| p.chars().count()).sum::<usize>().max(1) as f32;
        let mut at = s.start;
        for p in parts {
            let end = at + (s.end - s.start) * p.chars().count() as f32 / all;
            out.push(Sub { start: at, end, text: two_lines(&p, lang) });
            at = end;
        }
    }
    // each may stay a little longer, but never into the next one
    for i in 0..out.len() {
        let next = out.get(i + 1).map_or(f32::MAX, |n| n.start);
        out[i].end = (out[i].end + 0.5).min(next - 0.04).max(out[i].start + 0.05);
    }
    out
}

/// The storyboard with the words of the captions in another language.
pub fn in_language(b: &Storyboard, track: &Track, lang: &Language) -> Storyboard {
    let mut words = vec![];
    for s in spoken(b) {
        let Some(p) = track.of(&s.text) else { continue };
        let all: Vec<&str> = p.to.split_whitespace().collect();
        let letters = all.iter().map(|w| w.chars().count() + 1).sum::<usize>().max(1) as f32;
        let (mut at, mut run) = (s.start, 0);
        for (i, w) in all.iter().enumerate() {
            let n = w.chars().count() + 1;
            let end = at + (s.end - s.start) * n as f32 / letters;
            run += n;
            let next = all.get(i + 1).map_or(0, |w| w.chars().count() + 1);
            // the same rule as for the English captions
            let breaks = w.ends_with(['.', ',', '!', '?', ':', ';']) || i + 1 == all.len() || run + next > 20;
            if breaks {
                run = 0;
            }
            words.push(TimedWord { text: w.to_string(), start: at, end, breaks });
            at = end;
        }
    }
    let mut b = b.clone();
    b.words = words;
    b.meta.insert("language".into(), lang.code.into());
    // whoever asks for the words in the picture wants to see them, also in a wide video
    b.meta.insert("captions".into(), "on".into());
    b
}

fn stamp(t: f32, dot: char) -> String {
    let ms = (t * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}{dot}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// For YouTube, Facebook, LinkedIn and most players.
pub fn srt(subs: &[Sub]) -> String {
    subs.iter().enumerate().map(|(i, s)| format!("{}\n{} --> {}\n{}\n\n", i + 1, stamp(s.start, ','), stamp(s.end, ','), s.text)).collect()
}

/// For web pages.
pub fn vtt(subs: &[Sub]) -> String {
    let body: String = subs.iter().map(|s| format!("{} --> {}\n{}\n\n", stamp(s.start, '.'), stamp(s.end, '.'), s.text)).collect();
    format!("WEBVTT\n\n{body}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storyboard::Scene;

    fn board(text: &str) -> Storyboard {
        let words = text.split_whitespace().enumerate().map(|(i, w)| TimedWord { text: w.into(), start: i as f32 * 0.4, end: i as f32 * 0.4 + 0.35, breaks: false }).collect();
        Storyboard { duration: 60.0, words, scenes: vec![Scene { end: 60.0, ..Default::default() }], ..Default::default() }
    }
    fn track(pairs: &[(&str, &str)]) -> Track {
        Track { language: "es".into(), line: pairs.iter().map(|(en, to)| Pair { en: en.to_string(), to: to.to_string(), own: false }).collect(), ..Default::default() }
    }

    #[test]
    fn sentences_have_their_times() {
        let s = spoken(&board("Dr. Smith had a plan. It failed! \"Why?\" he asked"));
        assert_eq!(s.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["Dr. Smith had a plan.", "It failed!", "\"Why?\"", "he asked"]);
        assert!((s[1].start - 2.0).abs() < 0.01 && (s[1].end - 2.75).abs() < 0.01);
    }

    #[test]
    fn a_new_scene_ends_a_line() {
        let mut b = board("one two three four");
        b.scenes = vec![Scene { end: 0.8, ..Default::default() }, Scene { start: 0.8, end: 9.0, ..Default::default() }];
        assert_eq!(spoken(&b).iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["one two", "three four"]);
    }

    #[test]
    fn reads_numbered_answers() {
        let a = numbered("Sure!\n1 | Hola.\n2. Los pájaros ganaron.\n**4** | no\n3) | Fin\n9 | nada", 4);
        assert_eq!(a, [Some("Hola.".into()), Some("Los pájaros ganaron.".into()), Some("Fin".into()), None]);
    }

    #[test]
    fn finds_the_mistakes_of_a_translation() {
        let es = language("es").unwrap();
        let ok = |en: &str, to: &str| mistakes(en, to, 4.0, es);
        assert!(ok("20,000 emus marched in 1932.", "20.000 emús marcharon en 1932.").is_empty());
        assert!(ok("20,000 emus marched.", "20 000 emús marcharon.").is_empty());
        assert!(ok("20,000 emus marched.", "2000 emús marcharon.")[0].contains("20000"));
        assert!(ok("The birds won the war.", "The birds won the war.")[0].contains("English"));
        assert!(ok("Major Meredith.", "Major Meredith.").is_empty(), "a name stays");
        assert!(mistakes("The farmers were mostly retired soldiers.", "Die Bauern warenmostly ehemalige Soldaten.", 4.0, language("de").unwrap())[0].contains("mostly"));
        assert!(ok("The general was an animal lover.", "El general amaba a los animales.").is_empty(), "words that both languages have");
        assert!(ok("It failed.", "")[0].contains("not translated"));
        assert!(ok("It failed.", "Fracasó | {x}")[0].contains("signs"));
        assert!(mistakes("It failed.", &"muy largo ".repeat(20), 1.0, es).iter().any(|m| m.contains("too long")));
        assert!(mistakes("The birds won the war.", "Los pájaros ganaron la guerra.", 4.0, language("ja").unwrap())[0].contains("Japanese"));
        assert!(mistakes("20,000 emus came.", "2万羽のエミューがやって来た。", 4.0, language("ja").unwrap()).is_empty());
        assert!(mistakes("It was 1932.", "كان عام ١٩٣٢.", 4.0, language("ar").unwrap()).is_empty());
    }

    #[test]
    fn subtitles_fit_the_screen_and_never_overlap() {
        let b = board("In 1932 Australia went to war with birds and nobody in the whole government thought that this could possibly go wrong. The birds won.");
        let said = spoken(&b);
        let t = track(&[(&said[0].text, "En 1932 Australia fue a la guerra contra unos pájaros y nadie en todo el gobierno pensó que esto pudiera salir mal de ninguna manera posible."), ("The birds won.", "Ganaron los pájaros.")]);
        let es = language("es").unwrap();
        let s = subtitles(&said, &t, es);
        assert!(s.len() >= 3);
        assert!(s.windows(2).all(|w| w[0].end < w[1].start), "{s:?}");
        assert!(s.iter().all(|s| s.text.lines().count() <= 2 && s.text.lines().all(|l| l.chars().count() <= es.line() + 6)), "{s:?}");
        let all = s.iter().map(|s| s.text.replace('\n', " ")).collect::<Vec<_>>().join(" ");
        assert_eq!(all, format!("{} {}", t.line[0].to, t.line[1].to), "no word is lost");
        assert!(srt(&s).starts_with("1\n00:00:00,000 --> ") && vtt(&s).starts_with("WEBVTT\n\n00:00:00.000"));
    }

    #[test]
    fn lines_are_divided_behind_a_comma() {
        let es = language("es").unwrap();
        assert_eq!(two_lines("Mandaron al mayor Meredith, 2 ametralladoras y 10,000 balas.", es), "Mandaron al mayor Meredith,\n2 ametralladoras y 10,000 balas.");
        assert_eq!(two_lines("Ganaron las aves.", es), "Ganaron las aves.");
    }

    #[test]
    fn languages_without_spaces_are_divided_too() {
        let ja = language("ja").unwrap();
        let p = pieces("オーストラリアは鳥と戦争をして、そして負けた。誰もそんなことになるとは思っていなかった。", ja, 26);
        assert!(p.len() == 2 && p.iter().all(|x| x.chars().count() <= 28 && !x.starts_with(['、', '。'])), "{p:?}");
        // no word is cut in the middle
        assert_eq!(two_lines("1932年、オーストラリアは鳥と戦争を始めた。", ja), "1932年、オーストラリアは\n鳥と戦争を始めた。");
        assert_eq!(units("2万羽のエミューが来た", ja), ["2万羽の", "エミューが", "来た"]);
        let zh = language("zh").unwrap();
        assert_eq!(units("在1932年，鸟赢了", zh), ["在", "1932", "年，", "鸟", "赢", "了"]);
    }

    #[test]
    fn captions_in_the_picture_keep_the_time_of_the_sentence() {
        let b = board("The birds won. Nobody was surprised.");
        let t = track(&[("The birds won.", "Ganaron los pájaros."), ("Nobody was surprised.", "Nadie se sorprendió.")]);
        let c = in_language(&b, &t, language("es").unwrap());
        assert_eq!(c.words.len(), 6);
        assert!((c.words[2].end - b.words[2].end).abs() < 0.01 && c.words[2].breaks && c.words[3].start >= c.words[2].end);
    }
}
