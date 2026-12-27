//! Small tools for the texts of a writer: cleaning, cutting, comparing.
use crate::claims;
use std::collections::BTreeSet;
use studio_domain::earning::bare;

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

/// The story without the sentences in which somebody has no clothes on, and how many went. The writer was
/// asked for others; this is for the case that it did not listen, or that a check brought them back.
pub(crate) fn dressed(text: &str) -> (String, usize) {
    let mut gone = 0;
    let mut line = |l: &str| {
        if !bare(l) || l.starts_with('[') {
            return l.to_string();
        }
        // "*SHOWN* spoken"
        let part = |(i, p): (usize, &str)| {
            let shown = i % 2 == 1;
            let all = if shown { vec![p.to_string()] } else { claims::sentences(p) };
            let n = all.len();
            let good: Vec<String> = all.into_iter().filter(|s| !bare(s)).collect();
            gone += n - good.len();
            if shown { good.iter().map(|s| format!("*{s}*")).collect() } else { good.join(" ") }
        };
        l.split('*').enumerate().map(part).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
    };
    let Some((head, body)) = text.split_once("\n---") else { return (text.to_string(), 0) };
    let scene = |s: &str| {
        let lines: Vec<String> = s.lines().map(&mut line).collect();
        // a scene without words is no scene
        let spoken = lines.iter().any(|l| !l.starts_with('[') && l.split('*').step_by(2).any(|p| !p.trim().is_empty()));
        spoken.then(|| lines.join("\n"))
    };
    let body = body.split("\n\n").filter_map(scene).collect::<Vec<_>>().join("\n\n");
    let head = head.lines().map(|l| l.strip_prefix("about:").map_or(l.to_string(), |a| format!("about: {}", claims::sentences(a).into_iter().filter(|s| !bare(s)).collect::<Vec<_>>().join(" ")))).collect::<Vec<_>>();
    (format!("{}\n---\n{}", head.join("\n"), body.trim_start_matches('\n')), gone)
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
    fn nobody_is_without_clothes() {
        let t = "title: X\nabout: One day in a chimney. You are naked.\n---\n[city] you\nYou wake up as a sweep. It is 5 a.m.\n\n[living] you\n*STARK NAKED* You strip off your clothes.\n\n[living] you\n*9 BY 9* The flue is narrow. Naked, you climb it. You push the brush.\n";
        assert_eq!(dressed(t), ("title: X\nabout: One day in a chimney.\n---\n[city] you\nYou wake up as a sweep. It is 5 a.m.\n\n[living] you\n*9 BY 9* The flue is narrow. You push the brush.".into(), 3));
        let good = "title: X\n---\n[city] you\nYou wake up. *SOOT* It is black.\n\n[lab] you\nYou see it with the naked eye.";
        assert_eq!(dressed(good), (good.into(), 0));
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
