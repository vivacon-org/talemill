//! Small tools for the texts of a writer: cleaning, cutting, comparing.
use std::collections::BTreeSet;

/// The words that matter, cut short: "photos" and "photography" are the same here.
pub(crate) fn stems(t: &str) -> BTreeSet<String> {
    key_words(t).into_iter().map(|w| w.chars().take(5).collect()).collect()
}

pub(crate) fn key_words(idea: &str) -> Vec<String> {
    const SMALL: &[&str] = &["the", "and", "for", "was", "were", "with", "that", "this", "from", "when", "what", "where", "why", "how", "who", "time", "story", "about", "because", "into", "they", "their", "got", "get", "had", "have", "did", "its", "his", "her", "are", "you", "your", "once", "ever", "almost", "really", "very", "tried", "video", "thing", "things"];
    idea.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|w| w.len() > 2 && !SMALL.contains(&w.as_str())).collect()
}

/// How much of an idea a page speaks about, 0 to 1.
pub(crate) fn about(idea: &str, page: &str) -> f32 {
    let (want, has) = (stems(idea), stems(page));
    if want.is_empty() { 0.0 } else { want.intersection(&has).count() as f32 / want.len() as f32 }
}

/// "1. **Emu War**" -> "Emu War"
pub(crate) fn clean_name(l: &str) -> String {
    let l = l.trim();
    // a number at the start belongs to the list, unless it is a year or the name itself
    let digits = l.chars().take_while(char::is_ascii_digit).count();
    let l = if digits > 0 && l[digits..].starts_with(['.', ')']) { &l[digits + 1..] } else { l };
    l.trim_matches(|c: char| matches!(c, '*' | '"' | ' ' | '-' | '\u{201c}' | '\u{201d}' | '_')).to_string()
}

pub(crate) fn strip_stars(t: &str) -> String {
    t.split('*').enumerate().filter(|(i, _)| i % 2 == 0).map(|x| x.1).collect::<Vec<_>>().join(" ")
}

/// "to dance all alone dance all alone" -> once. Three words or more: "again and again" and
/// "a very, very long day" are meant. Words in stars are shown and spoken, so they may come twice.
pub(crate) fn once_said(t: &str) -> String {
    let once = |l: &str| {
        let mut w: Vec<&str> = l.split(' ').collect();
        let same = |a: &[&str], b: &[&str]| a.iter().zip(b).all(|(a, b)| !a.contains('*') && !b.contains('*') && a.chars().any(char::is_alphabetic) && a.eq_ignore_ascii_case(b));
        let mut i = 0;
        while i < w.len() {
            match (3..=8).rev().find(|n| i + 2 * n <= w.len() && same(&w[i..i + n], &w[i + n..i + 2 * n])) {
                Some(n) => drop(w.drain(i..i + n)),
                None => i += 1,
            }
        }
        w.join(" ")
    };
    t.split('\n').map(once).collect::<Vec<_>>().join("\n")
}

/// Models like to add code fences and talk around the answer.
pub(crate) fn tidy(t: &str) -> String {
    let t = t.replace("**", "*").replace('\u{2019}', "'").replace(['\u{201c}', '\u{201d}'], "\"").replace(['\u{2014}', '\u{2013}'], ", ");
    let from = t.find("title:").unwrap_or(0);
    let t = t[from..].trim_end_matches(['\u{60}', '\n', ' ']);
    // a blank line before every scene, none inside
    let mut out = String::new();
    let mut body = false;
    // some put a line of the header under it, where it would be spoken
    let late: Vec<&str> = t.lines().map(str::trim).skip_while(|l| !l.starts_with("---")).filter(|l| l.starts_with("shape:")).collect();
    for l in t.lines().map(str::trim) {
        if l.starts_with("---") {
            if !body {
                late.iter().take(1).for_each(|l| out += &format!("{l}\n"));
            }
            if !body {
                out += "---\n";
            }
            body = true;
        } else if l.is_empty() || l.starts_with("\u{60}\u{60}\u{60}") || (body && l.starts_with("shape:")) {
        } else {
            if body && l.starts_with('[') && !out.ends_with("---\n") {
                out.push('\n');
            }
            out += l;
            out.push('\n');
        }
    }
    match out.split_once("---\n") {
        Some((head, body)) => format!("{head}---\n{}", studio_domain::stage::whole_sentences(body)),
        None => out,
    }
}

/// An answer that nobody can use goes into the log, all of it: only there can somebody see later what
/// was wrong with it.
pub(crate) fn unusable(what: &str, answer: &str) {
    log::warn!("{what}: this answer of the writer cannot be used:\n{}", if answer.trim().is_empty() { "(nothing)" } else { clip(answer, 8000) });
}

pub(crate) fn clip(t: &str, n: usize) -> &str {
    if t.len() <= n {
        return t;
    }
    let mut e = n;
    while !t.is_char_boundary(e) {
        e -= 1;
    }
    &t[..t[..e].rfind(". ").map_or(e, |p| p + 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_said_twice_in_a_row() {
        assert_eq!(once_said("She starts to dance all alone dance all alone without music.\nAgain and again and again."), "She starts to dance all alone without music.\nAgain and again and again.");
        assert_eq!(once_said("*DANCE ALL ALONE* dance all alone. He ran."), "*DANCE ALL ALONE* dance all alone. He ran.");
    }

    #[test]
    fn a_header_line_in_the_wrong_place_is_not_spoken() {
        let t = tidy("title: X\n---\nshape: myth\n\n[city] you\nHe ran away.");
        assert_eq!(t, "title: X\nshape: myth\n---\n[city] you\nHe ran away.\n");
    }
    #[test]
    fn tidies_a_chatty_answer() {
        let t = tidy("Sure!\n\u{60}\u{60}\u{60}\ntitle: X\n---\n[farm] you\nHi there.\n[city] you\nBye.\n\u{60}\u{60}\u{60}");
        assert_eq!(t, "title: X\n---\n[farm] you\nHi there.\n\n[city] you\nBye.\n");
    }
    #[test]
    fn a_page_must_speak_about_the_idea() {
        let idea = "the time pigeons got tiny cameras to take spy photos";
        assert!(about(idea, "Pigeon photography is an aerial photography technique. A homing pigeon was fitted with a small camera. Spies took notice of the tiny camera.") > 0.6);
        assert!(about(idea, "A one-hit wonder is a song that charted once. Many songs of the time were tiny hits.") < 0.5);
    }
}
