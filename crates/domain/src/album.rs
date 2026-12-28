//! "My pictures": a short video made of the user's own pictures, in the order they were put in. The
//! writer looks at them and tells their story in their own mood and language. What the user wrote for
//! a picture is said word for word; with a line for every picture nobody else has to write.
use crate::stage::split_sentences;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// More would be no short video any more.
pub const MOST: usize = 12;

/// What stands behind "pictures:" in the script of such a video. The checks, the payment rules and the
/// description know by it that nobody looked for free pictures.
pub const OWN: &str = "own";

/// A language in which such a video can be told.
#[derive(Debug, PartialEq)]
pub struct Tongue {
    /// As in "language:" of the script; "" = English, the language of all other videos.
    pub code: &'static str,
    /// How it calls itself, and its English name for the writer.
    pub name: &'static str,
    pub english: &'static str,
    /// Words a minute that sound good, and how fast the voice speaks for that.
    pub pace: (f32, f32),
    pub speed: &'static str,
}

/// Every written word of Vietnamese is one syllable, so there are more of them in a minute.
pub const TONGUES: [Tongue; 2] = [
    Tongue { code: "", name: "English", english: "English", pace: (150.0, 190.0), speed: "" },
    Tongue { code: "vi", name: "Tiếng Việt", english: "Vietnamese", pace: (170.0, 270.0), speed: "1.05" },
];

/// The language of a script; an unknown one counts as English.
pub fn tongue(code: &str) -> &'static Tongue {
    TONGUES.iter().find(|t| t.code == code).unwrap_or(&TONGUES[0])
}

/// How the pictures feel, and the music that fits (its moods in assets/music/catalog.json).
pub const MOODS: [(&str, &str); 6] = [("funny", "funny"), ("warm", "warm"), ("sad", "warm"), ("exciting", "adventure"), ("mysterious", "curious"), ("scary", "spooky")];

/// One picture of the user.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub file: String,
    /// What is said while it is seen; "" = the writer looks at it and writes this.
    pub text: String,
    /// What matters most in it, in percent from the left and from the top. The camera goes there.
    pub focus: Option<(u8, u8)>,
}

/// The pictures with everything that is said about them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Album {
    pub title: String,
    pub about: String,
    pub tags: String,
    /// "NOBODY|ASKED", or nothing when the first picture has a title of its own.
    pub thumb: String,
    /// One of [MOODS], or "".
    pub mood: String,
    pub pages: Vec<Page>,
}

pub const SYSTEM: &str = "You make short videos out of somebody's own pictures. You look at the pictures closely before you write: what happens, who wants what, what is written in them, and how they want people to feel. Then you tell their story in their own mood. When they are funny, you are funny in the same dry way; when they are tender, you are quiet. You never write stage directions, emojis or markdown.";

/// What the writer is asked while it looks at the pictures.
pub fn question(pages: &[Page], idea: &str, language: &str) -> String {
    let (n, tongue) = (pages.len(), tongue(language).english);
    let mut q = format!("These {n} pictures become one short video for phones. They are seen in this order, one after the other, and a storyteller speaks.\n");
    if !idea.trim().is_empty() {
        let _ = write!(q, "\nTHE USER SAYS ABOUT THEM\n{}\n", idea.trim());
    }
    let given: Vec<String> = pages.iter().enumerate().filter(|(_, p)| !p.text.trim().is_empty()).map(|(i, p)| format!("{}: {}", i + 1, p.text.trim())).collect();
    if !given.is_empty() {
        let _ = write!(q, "\nTHESE PICTURES HAVE THEIR WORDS ALREADY. Copy them, and let the others fit to them.\n{}\n", given.join("\n"));
    }
    let moods = MOODS.map(|m| m.0).join(", ");
    let _ = write!(
        q,
        "
Find out for yourself first: What are they about? What is the joke, or the feeling? What does the last picture change?
Then write what the storyteller says, in {tongue}, the way people really talk. Answer with exactly this form and nothing else:

title: <under 45 characters, in {tongue}, makes people curious and gives nothing away>
about: <two sentences for the description of the video, in {tongue}>
tags: <8 tags, separated by commas>
thumb: <2 to 4 words>|<1 to 3 words>, or only the word none when the first picture has a title in large letters
mood: <one of: {moods}>
---
[1 | x,y]
What is said while picture 1 is seen.

[2 | x,y]
What is said while picture 2 is seen.

Rules:
- One part for every picture, {n} parts, in this order. x,y is the place that matters most in the picture, in percent from the left and from the top: a face, or the thing that the joke is about. Never the words in it.
- 1 or 2 sentences for a picture, never more than 26 words for one picture. Short sentences, one thought each.
- People see the pictures themselves. Do not describe them. Say what cannot be seen: what somebody hoped, what it cost, what they think now.
- What is written in a picture is read there. Lead to it or answer it, but do not read it out.
- The very first sentence makes people stay: something strange or something they know from home, at most 12 words.
- The last sentence is the punch line: the shortest one, dry, and no moral.
- Use a name only when it stands in the pictures or was given by the user. Invent no facts about real people.
- A button like \"swipe\", a logo and the name of an account do not belong to the story."
    );
    q
}

/// Words that would mean something to the studio, or that no voice can read.
fn plain(t: &str) -> String {
    let t: String = t.chars().map(|c| if matches!(c, '{' | '}' | '*' | '^' | '~' | '<' | '>' | '(' | ')' | '[' | ']' | '#' | '@' | '|' | '=' | '_') || c.is_control() { ' ' } else { c }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ").trim_start_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '"' | '\u{201c}')).to_string()
}

/// A line of the header: no line break and no quotation mark in it.
fn line(t: &str) -> String {
    t.replace(['"', '\u{201c}', '\u{201d}'], "").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "52, 41%": where to look. Some models count to 1000. What lies on the very edge is a mistake: then the
/// camera takes the middle.
fn spot(t: &str) -> Option<(u8, u8)> {
    let xy: Vec<f32> = t.split(',').filter_map(|v| v.trim().trim_end_matches('%').parse().ok()).collect();
    let [x, y] = xy.as_slice() else { return None };
    let k = if x.max(*y) > 100.0 { 0.1 } else { 1.0 };
    let fits = |v: f32| (4.0..=96.0).contains(&v);
    (fits(x * k) && fits(y * k)).then_some(((x * k) as u8, (y * k) as u8))
}

/// The answer of the writer, or what is wrong with it. The words of the user win.
pub fn read(answer: &str, pages: &[Page], language: &str) -> Result<Album, String> {
    let (head, body) = answer.split_once("\n---").ok_or("There is no line with --- after the header.")?;
    let get = |k: &str| head.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix(':')).map(|v| line(v)).unwrap_or_default();
    let mut found: Vec<Page> = vec![Page::default(); pages.len()];
    let mut at = None;
    for l in body.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("---")) {
        if let Some(mark) = l.strip_prefix('[').and_then(|l| l.split_once(']')) {
            let (n, focus) = mark.0.split_once('|').unwrap_or((mark.0, ""));
            at = n.trim().trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|n| *n < pages.len());
            found.iter_mut().skip(at.unwrap_or(usize::MAX)).take(1).for_each(|f| f.focus = spot(focus));
            if let (Some(i), false) = (at, mark.1.trim().is_empty()) {
                found[i].text = plain(mark.1);
            }
        } else if let Some(i) = at {
            found[i].text = format!("{} {}", found[i].text, plain(l)).trim().to_string();
        }
    }
    for (f, p) in found.iter_mut().zip(pages) {
        f.file = p.file.clone();
        f.focus = p.focus.or(f.focus);
        if !p.text.trim().is_empty() {
            f.text = plain(&p.text);
        }
    }
    let missing: Vec<String> = found.iter().enumerate().filter(|(_, p)| p.text.is_empty()).map(|(i, _)| (i + 1).to_string()).collect();
    if !missing.is_empty() {
        return Err(format!("Nothing is said about picture {}. Every picture needs its part.", missing.join(", ")));
    }
    let long: Vec<String> = found.iter().zip(pages).enumerate().filter(|(_, (f, p))| p.text.trim().is_empty() && f.text.split_whitespace().count() > 40).map(|(i, _)| (i + 1).to_string()).collect();
    if !long.is_empty() {
        return Err(format!("Too much is said about picture {}: at most 26 words.", long.join(", ")));
    }
    let all: String = found.iter().zip(pages).filter(|(_, p)| p.text.trim().is_empty()).map(|(f, _)| f.text.as_str()).collect();
    if language == "vi" && !all.is_empty() && !all.chars().any(|c| "ăâđêôơưạảấầẩậắặẹẻếềểệịỉọỏốồổộớờởợụủứừửựáàãéèíìóòúùý".contains(c)) {
        return Err("It is not in Vietnamese.".into());
    }
    let thumb = get("thumb");
    let mood = get("mood").to_lowercase();
    Ok(Album {
        title: get("title"),
        about: get("about"),
        tags: get("tags").to_lowercase(),
        thumb: if thumb.eq_ignore_ascii_case("none") { String::new() } else { thumb },
        mood: MOODS.iter().find(|m| mood.starts_with(m.0)).map_or(String::new(), |m| m.0.into()),
        pages: found,
    })
}

/// Every picture has the words of the user: nobody needs to look.
pub fn told(pages: &[Page]) -> Option<Album> {
    if pages.is_empty() || pages.iter().any(|p| plain(&p.text).is_empty()) {
        return None;
    }
    Some(Album { pages: pages.iter().map(|p| Page { text: plain(&p.text), ..p.clone() }).collect(), ..Default::default() })
}

/// The script. "head": lines for its header, such as the voice and the music.
pub fn script(a: &Album, idea: &str, language: &str, head: &[(&str, &str)]) -> String {
    let first = a.pages.first().map(|p| split_sentences(&p.text).into_iter().next().unwrap_or_default()).unwrap_or_default();
    let short = |t: &str| t.trim_end_matches(['.', '!', ',']).chars().take(70).collect::<String>();
    let title = [a.title.clone(), line(idea.lines().next().unwrap_or("")), line(&first)].into_iter().find(|t| !t.is_empty()).map(|t| short(&t)).unwrap_or_default();
    let about = if a.about.is_empty() { title.clone() } else { a.about.clone() };
    // the first picture is the cover: the maker of a comic drew it for that
    let mut out = format!("title: {title}\nabout: {about}\ntags: {}\nthumb: 0.3 \"{}\"\nkind: photos\nown: {}\npictures: {OWN}\n", a.tags, a.thumb.to_uppercase(), crate::truth::FUN);
    let tongue = tongue(language);
    for (k, v) in [("language", tongue.code), ("speed", tongue.speed)].iter().chain(head).filter(|x| !x.1.is_empty()) {
        let _ = writeln!(out, "{k}: {}", line(v));
    }
    out += "---\n";
    let last = a.pages.len().saturating_sub(1);
    for (n, p) in a.pages.iter().enumerate() {
        let (x, y) = p.focus.unwrap_or((50, 45));
        let cut = if n == 0 { "" } else { " cut=slide" };
        let _ = writeln!(out, "\n== photo file=\"{}\" fit=whole focus={:.2},{:.2}{cut}", p.file, x as f32 / 100.0, y as f32 / 100.0);
        let all = split_sentences(&p.text);
        for (k, s) in all.iter().enumerate() {
            let end = k + 1 == all.len();
            let (start, middle) = moves(k, n == last && end);
            let words: Vec<&str> = s.split_whitespace().collect();
            for (i, w) in words.iter().enumerate() {
                // a long sentence has a second, slow move in its middle
                let cue = if i == 0 { start } else if i == words.len() / 2 && words.len() > 5 { middle } else { "" };
                let _ = if cue.is_empty() { write!(out, "{w} ") } else { write!(out, "{{{cue}}} {w} ") };
            }
            // time to look; and after the joke, time to laugh
            let _ = writeln!(out, "{}", if n == last && end { "(1)" } else if end { "(0.35)" } else { "" });
        }
    }
    out
}

/// Does this voice speak the language of a video? A voice without the name of a language speaks English.
pub fn speaks(v: &crate::ports::Choice, language: &str) -> bool {
    let other = |t: &String| TONGUES.iter().any(|x| !x.code.is_empty() && x.code == t);
    if language.is_empty() { !v.tags.iter().any(other) } else { v.tags.iter().any(|t| t == language) }
}

/// The order of files in a folder, as people count: "2.png" before "10.png".
pub fn by_name(name: &str) -> Vec<(u64, String)> {
    let (mut out, mut digits, mut word) = (vec![], String::new(), String::new());
    for c in name.to_lowercase().chars() {
        if c.is_ascii_digit() {
            if !word.is_empty() {
                out.push((u64::MAX, std::mem::take(&mut word)));
            }
            digits.push(c);
        } else {
            if !digits.is_empty() {
                out.push((std::mem::take(&mut digits).parse().unwrap_or(u64::MAX), String::new()));
            }
            word.push(c);
        }
    }
    out.push((digits.parse().unwrap_or(u64::MAX), word));
    out
}

/// What the camera does at the beginning and in the middle of a sentence. The picture is seen whole first,
/// then the eye is led to what matters. The punch line shows all of it again.
fn moves(sentence: usize, punch: bool) -> (&'static str, &'static str) {
    match sentence {
        // gently: what stands in a speech bubble has to stay readable
        0 => ("", "cam zoom=1.07 dur=2.4"),
        _ if punch => ("cam zoom=1 dur=0.6", "cam zoom=1.08 dur=2.4"),
        k if k % 2 == 1 => ("cam zoom=1.2 dur=0.9", "cam zoom=1.27 dur=2.4"),
        _ => ("cam zoom=1.03 dur=0.9", "cam zoom=1.12 dur=2.4"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{Cue, parse, print};

    fn pages(texts: &[&str]) -> Vec<Page> {
        texts.iter().enumerate().map(|(i, t)| Page { file: format!("own-{i}.png"), text: t.to_string(), focus: None }).collect()
    }

    const ANSWER: &str = "title: \"Phi vụ lỗ vốn nhất năm\"\nabout: Ba mẹ mua đồ chơi. Con chọn cái thùng.\ntags: Gia đình, hài\nthumb: NONE\nmood: Funny.\n---\n[1 | 52, 41%]\nĐây là khoản đầu tư lỗ nhất nhà mình. Con thì chưa biết gì cả.\n\n[Picture 2 | 30,60] Ba mẹ hồi hộp chờ {con} khen (0.5).\n";

    #[test]
    fn an_answer_becomes_a_video() {
        let p = pages(&["", ""]);
        let a = read(ANSWER, &p, "vi").unwrap();
        assert_eq!((a.title.as_str(), a.thumb.as_str(), a.mood.as_str(), a.tags.as_str()), ("Phi vụ lỗ vốn nhất năm", "", "funny", "gia đình, hài"));
        assert_eq!((a.pages[0].focus, a.pages[1].focus), (Some((52, 41)), Some((30, 60))));
        assert_eq!(a.pages[1].text, "Ba mẹ hồi hộp chờ con khen 0.5 .", "nothing in it is a command");
        assert_eq!([spot("500, 410"), spot("50, 100"), spot("the box"), spot("12,96")], [Some((50, 41)), None, None, Some((12, 96))]);
        let text = script(&a, "", "vi", &[("voice", "vi_truc_ly"), ("music", "")]);
        let s = parse(&text).unwrap();
        assert_eq!((s.get("language"), s.get("pictures"), s.get("own"), s.get("voice"), s.get("kind"), s.get("speed")), ("vi", OWN, "fun", "vi_truc_ly", "photos", "1.05"));
        assert!(!s.meta.contains_key("music"));
        assert_eq!(s.scenes.len(), 2);
        assert_eq!((s.scenes[0].bg.as_str(), s.scenes[0].args["file"].as_str(), s.scenes[0].args["fit"].as_str(), s.scenes[0].args["focus"].as_str()), ("photo", "own-0.png", "whole", "0.52,0.41"));
        assert_eq!(s.narration(), "Đây là khoản đầu tư lỗ nhất nhà mình. Con thì chưa biết gì cả. Ba mẹ hồi hộp chờ con khen 0.5 .");
        let cameras = s.scenes[0].lines.iter().flat_map(|l| &l.words).flat_map(|w| &w.cues).filter(|c| matches!(c, Cue::Camera(..))).count();
        assert_eq!(cameras, 3, "{text}");
        assert_eq!(parse(&print(&s)).unwrap().narration(), s.narration());
    }

    #[test]
    fn the_words_of_the_user_are_not_changed() {
        let p = pages(&["", "Mẹ: \"Trời ơi!\""]);
        let a = read(ANSWER, &p, "vi").unwrap();
        assert_eq!(a.pages[1].text, "Mẹ: \"Trời ơi!\"");
        assert!(question(&p, "about toys", "vi").contains("2: Mẹ: \"Trời ơi!\""));
        assert!(told(&p).is_none(), "one picture still needs a writer");
        let all = pages(&["We bought toys. Many toys.", "He took the box."]);
        let s = parse(&script(&told(&all).unwrap(), "", "", &[])).unwrap();
        assert_eq!((s.get("title"), s.get("language"), s.narration().as_str()), ("We bought toys", "", "We bought toys. Many toys. He took the box."));
    }

    #[test]
    fn files_are_counted_as_people_count() {
        let mut v = vec!["10.png", "2.png", "IMG_12.jpg", "img_3.jpg", "00.png"];
        v.sort_by_key(|n| by_name(n));
        assert_eq!(v, ["00.png", "2.png", "10.png", "img_3.jpg", "IMG_12.jpg"]);
        let voice = |tag: &str| crate::ports::Choice { tags: vec![tag.into()], ..Default::default() };
        assert!(speaks(&voice("vi"), "vi") && !speaks(&voice("vi"), "") && speaks(&voice("calm"), "") && !speaks(&voice("calm"), "vi"));
    }

    #[test]
    fn a_bad_answer_says_what_is_missing() {
        let three = pages(&["", "", ""]);
        assert!(read(ANSWER, &three, "vi").unwrap_err().contains("picture 3"));
        assert!(read("Here you are!", &three, "vi").is_err());
        let english = "title: X\n---\n[1]\nWe bought toys.\n[2]\nHe took the box.\n[7]\nNothing.";
        assert!(read(english, &pages(&["", ""]), "vi").unwrap_err().contains("Vietnamese"));
        assert!(read(english, &pages(&["", ""]), "").is_ok());
        assert!(read(&format!("title: X\n---\n[1]\n{}", "word ".repeat(60)), &pages(&[""]), "").unwrap_err().contains("Too much"));
    }
}
