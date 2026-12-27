//! What is wrong with a draft, found with code and not with an AI; what code can correct
//! by itself; and how the writer is told about the rest: only the sentences that are
//! wrong, not "write it all again".
use crate::claims;
use crate::wording::strip_stars;
use std::collections::BTreeMap;
use studio_domain::earning::bare;
use studio_domain::kind::Kind;
use studio_domain::play::{count, plain_text, speakers};
use studio_domain::stage::unsupported;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Sort {
    Format,
    Header,
    Short,
    Long,
    Scenes,
    Places,
    Hook,
    LongSentence,
    Invented,
    Unkind,
    Play,
    WornOut,
    SameStart,
    Bookish,
    Bare,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fault {
    pub sort: Sort,
    /// For the writer.
    pub text: String,
    /// How bad it is; half a point is not worth another round.
    pub cost: f32,
    /// The sentences it is about; none = the whole text.
    pub sentences: Vec<String>,
}

fn fault(sort: Sort, cost: f32, text: impl Into<String>) -> Fault {
    Fault { sort, text: text.into(), cost, sentences: vec![] }
}

pub fn cost(f: &[Fault]) -> f32 {
    f.iter().map(|f| f.cost).sum()
}

/// How far a number of words is from the allowed ones: 20 % too few cost 2 points.
fn length(words: usize, (least, most): (usize, usize)) -> Option<(Sort, f32)> {
    let far = |a: usize, b: usize| 0.3 + 10.0 * (a - b) as f32 / b.max(1) as f32;
    if words < least {
        Some((Sort::Short, 0.3 + 10.0 * (least - words) as f32 / least as f32))
    } else if words > most {
        Some((Sort::Long, far(words, most)))
    } else {
        None
    }
}

/// Names and numbers that are not in the facts. In an invented story all of them are invented.
pub(crate) fn unknown(text: &str, facts: &str, kind: &Kind) -> Vec<String> {
    if kind.fun() { vec![] } else { unsupported(text, facts) }
}

/// What code can say about a draft without understanding it.
pub fn find(text: &str, facts: &str, kind: &Kind) -> Vec<Fault> {
    let Some((head, body)) = text.split_once("\n---") else { return vec![fault(Sort::Format, 20.0, "the answer must have a header, then ---, then scenes")] };
    let mut out = vec![];
    for k in ["title:", "about:", "tags:", "thumb:"] {
        if !head.lines().any(|l| l.starts_with(k)) {
            out.push(fault(Sort::Header, 0.6, format!("the header has no {k}")));
        }
    }
    let sentences: Vec<String> = claims::sentences(text).into_iter().filter(|s| bare(s)).collect();
    if !sentences.is_empty() {
        out.push(Fault { sentences, ..fault(Sort::Bare, 3.0, "everybody in this video wears clothes, all the time; say something else here") });
    }
    if kind.play != "story" {
        of_play(&mut out, text, head, facts, kind);
        return out;
    }
    let spoken: String = body.lines().filter(|l| !l.trim_start().starts_with('[')).collect::<Vec<_>>().join("\n");
    let plain = strip_stars(&spoken);
    let words = plain.split_whitespace().count();
    let (least, most) = kind.words;
    if let Some((sort, cost)) = length(words, kind.words) {
        out.push(fault(sort, cost, format!("it has {words} words; write {} to {}", least + 20, most.saturating_sub(30))));
    }
    let scenes = body.split("\n\n").filter(|s| !s.trim().is_empty()).count();
    if !(kind.scenes.0..=kind.scenes.1).contains(&scenes) {
        let far = if scenes < kind.scenes.0 { kind.scenes.0 - scenes } else { scenes - kind.scenes.1 };
        out.push(fault(Sort::Scenes, far as f32, format!("it has {scenes} scenes; write {} to {}, with a blank line between them", kind.scenes.0 + 1, kind.scenes.1.saturating_sub(1))));
    }
    let places: Vec<&str> = body.lines().filter_map(|l| l.trim().strip_prefix('[')?.split_once(']').map(|x| x.0)).collect();
    if places.windows(2).filter(|w| w[0] == w[1]).count() > 1 {
        // the staging changes such places by itself
        out.push(fault(Sort::Places, 0.4, "the same place comes twice in a row; move those scenes to other places"));
    }
    let all: Vec<String> = claims::sentences(&format!("---{body}"));
    let n = |s: &str| s.split_whitespace().count();
    if let Some(s) = all.first().filter(|s| n(s) > 14) {
        out.push(Fault { sentences: vec![s.clone()], ..fault(Sort::Hook, 1.0, format!("the first sentence is too long: \"{s}\"")) });
    }
    for s in all.iter().skip(1).filter(|s| n(s) > 20).take(3) {
        out.push(Fault { sentences: vec![s.clone()], ..fault(Sort::LongSentence, 0.4, format!("split this long sentence: \"{s}\"")) });
    }
    // nobody is protected by what really happened when everything is made up
    if let Some(x) = studio_domain::earning::unkind(&plain).filter(|_| kind.invented()) {
        out.push(unkind(&x));
    }
    // from the whole text: a name at the start of a sentence is only seen there
    let made_up = unknown(&plain, facts, kind);
    if !made_up.is_empty() {
        let has = |s: &str, w: &str| s.split(|c: char| !c.is_alphanumeric() && c != ',').any(|x| x.trim_matches(',').replace(',', "") == w.replace(',', "") || x == w) || s.contains(w);
        let sentences: Vec<String> = all.iter().filter(|s| made_up.iter().any(|w| has(s, w))).cloned().collect();
        out.push(Fault { sentences, ..fault(Sort::Invented, 2.0 * made_up.len() as f32, format!("these are not in the FACTS, remove or correct them: {}", made_up.join(", "))) });
    }
    out
}

fn unkind(sentence: &str) -> Fault {
    fault(Sort::Unkind, 5.0, format!("this sentence is unkind to a whole group; joke about the habit, not about the people: \"{sentence}\""))
}

/// The same for talks, comparisons, quizzes and stories with real pictures.
fn of_play(out: &mut Vec<Fault>, text: &str, head: &str, facts: &str, kind: &Kind) {
    let plain = strip_stars(&plain_text(text));
    let words = plain.split_whitespace().count();
    let ((least, most), (few, many)) = (kind.words, kind.scenes);
    if let Some((sort, cost)) = length(words, kind.words) {
        out.push(fault(sort, cost, format!("it has {words} spoken words; write {} to {}", least + 15, most.saturating_sub(20))));
    }
    let n = count(text);
    if !(few..=many).contains(&n) {
        let far = if n < few { few - n } else { n - many };
        out.push(fault(Sort::Scenes, far as f32, format!("it has {n} scenes; write {few} to {many}, each one starts with [place]")));
    }
    let who = speakers(text);
    let people: Vec<&String> = who.iter().filter(|w| !["POINT", "Q", "A", "B", "C", "ANSWER", "WHY"].contains(&w.as_str())).collect();
    match kind.play.as_str() {
        "versus" | "talk" | "chat" => {
            if !head.lines().any(|l| l.starts_with("who:")) {
                out.push(fault(Sort::Play, 2.0, "the header has no who:"));
            }
            if people.len() < 2 {
                out.push(fault(Sort::Play, 5.0, "two people must speak; every line starts with a name and a colon, like MIA (smug): Hello."));
            }
        }
        "quiz" => {
            let q = text.lines().filter(|l| l.trim_start().starts_with("Q:")).count();
            for k in ["A:", "B:", "ANSWER:", "WHY:"] {
                if text.lines().filter(|l| l.trim_start().starts_with(k)).count() < q {
                    out.push(fault(Sort::Play, 2.0, format!("every question needs a line {k}")));
                }
            }
            let least = kind.scenes.0.saturating_sub(1);
            if q < least {
                out.push(fault(Sort::Play, 2.0, format!("it has {q} questions; write {}", least + 1)));
            }
        }
        "photos" if studio_domain::play::wanted_pictures(text).len() * 2 < n => out.push(fault(Sort::Play, 3.0, "most scenes must start with [photo: search words]")),
        _ => {}
    }
    if let Some(l) = plain.split_inclusive(['.', '!', '?']).find(|s| s.split_whitespace().count() > 22) {
        out.push(fault(Sort::LongSentence, 0.4, format!("split this long sentence: \"{}\"", l.trim())));
    }
    if let Some(x) = studio_domain::earning::unkind(&plain) {
        out.push(unkind(&x));
    }
    if kind.fun() && !kind.invented() {
        let c = studio_domain::earning::claims(&plain);
        if !c.is_empty() {
            out.push(fault(Sort::Invented, 2.0, format!("this is a joke, so nothing may sound like research; remove: {}", c.join(", "))));
        }
    } else {
        // wrong answers of a quiz are wrong on purpose
        let told: Vec<&str> = text.lines().filter(|l| !["A:", "B:", "C:"].iter().any(|k| l.trim_start().starts_with(k))).collect();
        let made_up = unknown(&strip_stars(&plain_text(&told.join("\n"))), facts, kind);
        if !made_up.is_empty() {
            out.push(fault(Sort::Invented, 2.0 * made_up.len() as f32, format!("these are not in the FACTS, remove or correct them: {}", made_up.join(", "))));
        }
    }
}

/// What needs no writer: a missing line in the header, a sentence that is two sentences,
/// a sentence that was said already.
pub fn mend(text: &str, topic: &str, kind: &Kind) -> String {
    let Some((head, body)) = text.split_once("\n---") else { return text.to_string() };
    let story = kind.play == "story";
    let body = body.lines().map(aloud).map(|l| if story { two(&l) } else { l }).collect::<Vec<_>>().join("\n");
    let mut head = head.trim_end().to_string();
    let has = |head: &str, k: &str| head.lines().any(|l| l.strip_prefix(k).is_some_and(|v| !v.trim().is_empty()));
    // the words that say what it is about
    let small = |w: &&str| w.len() > 2 && !["the", "and", "for", "was", "had", "has", "are", "not", "but", "its", "his", "her", "who", "how", "why", "with", "that", "this", "from", "when", "what", "where", "were", "their", "about", "into", "against", "because"].contains(&w.to_lowercase().as_str());
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    if !has(&head, "title:") {
        head.insert_str(0, &format!("title: {}\n", topic.trim()));
    }
    let title = head.lines().find_map(|l| l.strip_prefix("title:")).unwrap_or(topic).trim().to_string();
    let spoken = claims::sentences(&format!("---{body}"));
    if !has(&head, "about:") && !spoken.is_empty() {
        head += &format!("\nabout: {}", spoken.iter().take(2).cloned().collect::<Vec<_>>().join(" "));
    }
    if !has(&head, "tags:") {
        let mut tags: Vec<String> = vec![];
        for w in topic.split_whitespace().chain(title.split_whitespace()).filter(small).map(|w| bare(w).to_lowercase()) {
            if !w.is_empty() && !tags.contains(&w) {
                tags.push(w);
            }
        }
        head += &format!("\ntags: {}", tags.join(", "));
    }
    if !has(&head, "thumb:") {
        let big: Vec<String> = title.split_whitespace().filter(small).map(|w| bare(w).to_uppercase()).take(3).collect();
        if let Some((last, first)) = big.split_last().filter(|x| !x.1.is_empty()) {
            head += &format!("\nthumb: {}|{last}", first.join(" "));
        }
    }
    // a line that was there but empty would count twice
    let head: Vec<&str> = head.lines().filter(|l| !["title:", "about:", "tags:", "thumb:"].contains(&l.trim())).collect();
    let text = format!("{}\n---{body}", head.join("\n"));
    if story { claims::once(&text) } else { text }
}

/// Words in stars are only shown. In the middle of a sentence the voice would leave a hole:
/// "This plan *BACKFIRED* It got worse." There they are spoken.
fn aloud(line: &str) -> String {
    let parts: Vec<&str> = line.split('*').collect();
    if line.trim_start().starts_with('[') || parts.len() % 2 == 0 {
        return line.to_string();
    }
    let mut out = parts[0].to_string();
    for p in parts[1..].chunks(2) {
        let (shown, after) = (p[0], p[1]);
        let before = out.trim_end();
        if before.is_empty() || before.ends_with(['.', '!', '?', ':', '*', '"', '\u{201d}']) || shown.trim().is_empty() {
            out += &format!("*{shown}*{after}");
            continue;
        }
        let ends = after.trim_start().chars().next().is_none_or(char::is_uppercase) && !shown.trim().ends_with(['.', '!', '?']);
        out = format!("{before} {}{}{after}", shown.trim().to_lowercase(), if ends { "." } else { "" });
    }
    out
}

/// Cuts sentences of more than 20 words at ", and" or ", but", where both halves can stand
/// alone: only when a new subject follows.
fn two(line: &str) -> String {
    if line.trim_start().starts_with('[') {
        return line.to_string();
    }
    const SUBJECT: [&str; 14] = ["he", "she", "it", "they", "we", "you", "i", "the", "a", "his", "her", "their", "nobody", "everybody"];
    let mut line = line.to_string();
    for s in claims::sentences(&line).into_iter().filter(|s| s.split_whitespace().count() > 20) {
        let middle = s.len() / 2;
        let cuts = [", and ", ", but ", ", so ", "; "].iter().flat_map(|k| s.match_indices(k).map(|(i, k)| (i, k.len(), k.trim_matches([',', ';', ' ']))).collect::<Vec<_>>());
        let good = cuts.filter(|(i, n, _)| {
            let (a, b) = (&s[..*i], &s[i + n..]);
            a.split_whitespace().count() > 4 && b.split_whitespace().count() > 4 && b.split_whitespace().next().is_some_and(|w| SUBJECT.contains(&w.to_lowercase().as_str()))
        });
        if let Some((i, n, word)) = good.min_by_key(|(i, ..)| i.abs_diff(middle)) {
            let rest = &s[i + n..];
            // "and" is not needed at the start, "but" and "so" are
            let start = if word == "but" || word == "so" { format!("{word} {rest}") } else { rest.to_string() };
            let up: String = start.chars().take(1).flat_map(char::to_uppercase).chain(start.chars().skip(1)).collect();
            line = line.replacen(&s, &format!("{}. {up}", &s[..i]), 1);
        }
    }
    line
}

/// Can the writer correct this sentence by sentence? If the form is broken or a third
/// of the text is wrong or missing, a new text is quicker.
pub fn small(faults: &[Fault], text: &str, kind: &Kind) -> bool {
    let all = claims::sentences(text).len().max(1);
    let wrong: usize = faults.iter().map(|f| f.sentences.len()).sum();
    kind.play == "story"
        && wrong * 3 <= all
        && faults.iter().all(|f| match f.sort {
            Sort::Short | Sort::Long => f.cost < 3.5,
            Sort::Hook | Sort::LongSentence | Sort::Places | Sort::Header => true,
            Sort::Invented | Sort::Bare => !f.sentences.is_empty(),
            _ => false,
        })
}

/// The narration with a number before every sentence and a letter before every scene.
pub(crate) struct Listed {
    pub text: String,
    pub sentences: Vec<String>,
    scenes: usize,
}

pub(crate) fn listed(text: &str) -> Listed {
    let body = text.split_once("\n---").map_or(text, |x| x.1);
    let mut l = Listed { text: String::new(), sentences: vec![], scenes: 0 };
    for line in body.lines().filter(|x| !x.trim().is_empty()) {
        if line.trim_start().starts_with('[') {
            l.text += &format!("{}: {line}\n", (b'A' + (l.scenes % 26) as u8) as char);
            l.scenes += 1;
        } else {
            for s in claims::sentences(&format!("---\n{line}")) {
                l.sentences.push(s.clone());
                l.text += &format!("{}. {s}\n", l.sentences.len());
            }
        }
    }
    l
}

/// Asks for single sentences instead of a whole new text.
pub fn small_ask(text: &str, faults: &[Fault], kind: &Kind) -> String {
    let l = listed(text);
    let at = |s: &String| l.sentences.iter().position(|x| x == s).map(|i| (i + 1).to_string());
    let mut what = String::new();
    for f in faults.iter().filter(|f| !matches!(f.sort, Sort::Places | Sort::Header)) {
        let lines: Vec<String> = f.sentences.iter().filter_map(at).collect();
        what += &format!("\n- {}{}", f.text, if lines.is_empty() { String::new() } else { format!(" (sentence {})", lines.join(", ")) });
    }
    let words = strip_stars(&text.split_once("\n---").map_or(text, |x| x.1).lines().filter(|l| !l.trim_start().starts_with('[')).collect::<Vec<_>>().join(" ")).split_whitespace().count();
    let more = (kind.words.0 + 15).saturating_sub(words).div_ceil(9);
    let less = words.saturating_sub(kind.words.1.saturating_sub(10)).div_ceil(9);
    let mut ways = vec!["number | the new sentence that takes the place of this one"];
    let (add, cut) = (faults.iter().any(|f| f.sort == Sort::Short), faults.iter().any(|f| f.sort == Sort::Long));
    let many = if add { format!("Add {more} new sentences in all, in the scenes where they help the story.") } else if cut { format!("Delete {less} sentences in all, those that the story needs least.") } else { "Change only the sentences that are named.".into() };
    if add {
        ways.push("letter | a new sentence at the end of this scene");
    }
    if cut {
        ways.push("number | DELETE");
    }
    let from = if kind.fun() { "belongs to this story and moves it on" } else { "says only what the FACTS say or is an obvious joke" };
    format!(
        "YOUR LAST DRAFT, every scene with a letter and every sentence with a number:\n{}\nFix these problems:{what}\n\n{many} Every new sentence {from}, has 5 to 12 words, keeps the tone and fits between its neighbours.\nDo not send the whole text. Answer only with lines in these forms:\n{}",
        l.text,
        ways.join("\n")
    )
}

/// Puts the sentences of such an answer into the text. A sentence that would bring a new
/// mistake is not taken.
pub fn apply(text: &str, answer: &str, facts: &str, kind: &Kind) -> String {
    let l = listed(text);
    let known = |s: &str| unknown(&format!("x {s}"), facts, kind).is_empty();
    let (mut change, mut wrong, mut add) = (vec![], vec![], BTreeMap::<usize, Vec<String>>::new());
    for line in answer.lines() {
        let Some((at, rest)) = line.trim().trim_start_matches(['-', '*', ' ']).split_once('|') else { continue };
        let at = at.trim().trim_end_matches(['.', ':']).trim_start_matches("Scene ").trim();
        // some answers repeat the old sentence first: "3 | old | new"
        let new = rest.rsplit('|').map(str::trim).find(|p| !p.is_empty()).unwrap_or("").trim_matches('"').trim();
        let delete = new.trim_end_matches('.').eq_ignore_ascii_case("delete");
        let fine = delete || (new.split_whitespace().count() > 1 && new.split_whitespace().count() <= 20 && new.ends_with(['.', '!', '?', '"']) && known(new) && !l.sentences.iter().any(|s| s.eq_ignore_ascii_case(new)));
        if !fine {
            continue;
        }
        if let Some(s) = at.parse::<usize>().ok().and_then(|n| l.sentences.get(n.wrapping_sub(1))) {
            change.push((wrong.len(), new.to_string()));
            wrong.push(claims::Claim { sentence: s.clone(), what: String::new() });
        } else if let Some(c) = at.chars().next().filter(|c| at.len() == 1 && c.is_ascii_uppercase() && !delete) {
            add.entry((c as u8 - b'A') as usize).or_default().push(new.replace(['*', '[', ']'], ""));
        }
    }
    let text = claims::swap(text, &wrong, &change);
    if add.is_empty() {
        return text;
    }
    let (head, body) = text.split_once("\n---").unwrap_or(("", &text));
    let mut lines: Vec<String> = body.lines().map(str::to_string).collect();
    let starts: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.trim_start().starts_with('[')).map(|(i, _)| i).collect();
    for (scene, new) in add {
        let Some(from) = starts.get(scene) else { continue };
        let to = starts.get(scene + 1).copied().unwrap_or(lines.len());
        if let Some(last) = (from + 1..to).rev().find(|i| !lines[*i].trim().is_empty()) {
            lines[last] = format!("{} {}", lines[last].trim_end(), new.join(" "));
        }
    }
    format!("{head}\n---{}\n", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRAFT: &str = "title: The War\nabout: Birds. They won.\ntags: a, b\nthumb: WE LOST|TO BIRDS\n---\n[farm] emu\nBirds came in 1932. *THEY WON* They won.\n\n[city] you\nIn 1999 it ended. Nobody was proud.\n";
    const FACTS: &str = "In 1932 birds came to the farm and they won. Nobody was proud. Guns were used.";

    fn kind(words: (usize, usize)) -> Kind {
        Kind { words, scenes: (2, 4), ..Default::default() }
    }

    #[test]
    fn the_voice_leaves_no_hole() {
        assert_eq!(aloud("This plan *BACKFIRED* This only caused more."), "This plan backfired. This only caused more.");
        assert_eq!(aloud("The smell *WAS SO BAD* that they left."), "The smell was so bad that they left.");
        assert_eq!(aloud("The council had *A PLAN*"), "The council had a plan.");
        for fine in ["The army came. *THE BIRDS WON* The birds won.", "*20 YEARS* It stood for 20 years.", "BOB: *WAIT* What?", "[farm] emu *A*", "One star * only."] {
            assert_eq!(aloud(fine), fine);
        }
    }

    #[test]
    fn names_the_problems_and_where_they_are() {
        let f = find(DRAFT, FACTS, &kind((40, 60)));
        assert_eq!(f.iter().map(|f| f.sort).collect::<Vec<_>>(), [Sort::Short, Sort::Invented]);
        assert_eq!(f[1].sentences, ["In 1999 it ended."]);
        assert_eq!(find("Sure!", FACTS, &kind((5, 60)))[0].sort, Sort::Format);
        assert!(find(&DRAFT.replace("1999", "1932"), FACTS, &kind((5, 60))).is_empty());
    }

    #[test]
    fn a_word_too_few_is_not_worth_a_round_but_half_is() {
        assert!(length(149, (150, 250)).unwrap().1 < 0.5);
        assert!(length(120, (150, 250)).unwrap().1 > 2.0);
        assert!(length(260, (150, 250)).unwrap().1 > 0.5);
        assert_eq!(length(200, (150, 250)), None);
    }

    #[test]
    fn code_corrects_what_needs_no_writer() {
        let long = "The farmers asked the government for a lot of help with the many hungry birds, and the government sent them two very old machine guns.";
        let t = mend(&format!("title: The Big Emu War\nabout:\n---\n[farm] emu\nBirds came. {long} The end is near. The end is near.\n"), "the war against birds", &Kind::default());
        assert!(t.contains("hungry birds. The government sent"), "{t}");
        assert!(t.contains("about: Birds came.") && t.contains("tags: ") && t.contains("thumb: "), "{t}");
        assert_eq!(t.matches("about:").count(), 1);
        // it stays the same when nothing is wrong, and a second time
        assert_eq!(mend(&t, "the war against birds", &Kind::default()), t);
        assert_eq!(mend(DRAFT, "x", &Kind::default()), DRAFT);
        // no cut where the second half cannot stand alone
        let one = "They came with guns and with trucks and with a cameraman from the city, and shot at the birds the whole long day.";
        assert_eq!(two(one), one);
    }

    #[test]
    fn single_sentences_are_asked_for_and_put_in() {
        let k = kind((16, 60));
        let f = find(DRAFT, FACTS, &k);
        assert!(small(&f, DRAFT, &k));
        let ask = small_ask(DRAFT, &f, &k);
        assert!(ask.contains("A: [farm] emu\n1. Birds came in 1932.") && ask.contains("3. In 1999 it ended.") && ask.contains("(sentence 3)"), "{ask}");
        assert!(ask.contains("letter | a new sentence"), "it is too short, so scenes may grow: {ask}");
        let t = apply(DRAFT, "3 | In 1932 it ended.\nA | Guns were used.\nB | In 2005 the birds came back.\n4 | Nobody was proud.\nblah", FACTS, &k);
        assert!(t.contains("*THEY WON* They won. Guns were used.") && t.contains("In 1932 it ended. Nobody was proud."), "{t}");
        assert!(!t.contains("2005"), "a new sentence with a new mistake is not taken");
        assert!(find(&t, FACTS, &k).is_empty(), "{:?}", find(&t, FACTS, &k));
        assert_eq!(apply(DRAFT, "I am sorry, I cannot.", FACTS, &k), DRAFT.to_string());
        let t = apply(DRAFT, "4 | DELETE", FACTS, &k);
        assert!(!t.contains("proud"), "{t}");
    }

    #[test]
    fn an_invented_story_may_have_its_own_names_and_numbers() {
        let k = Kind { facts: "invented".into(), ..kind((5, 60)) };
        assert!(find(DRAFT, "", &k).is_empty(), "{:?}", find(DRAFT, "", &k));
        assert!(!find(DRAFT, "", &kind((5, 60))).is_empty(), "without facts nothing else may say that");
        assert!(apply(DRAFT, "3 | In 2450 it ended on Planet Bob.", "", &k).contains("Planet Bob"));
        assert!(!small_ask(DRAFT, &find(DRAFT, "", &k), &k).contains("FACTS"));
        // but it is not unkind
        let bad = DRAFT.replace("Nobody was proud.", "All women are stupid.");
        assert!(find(&bad, "", &k).iter().any(|f| f.sort == Sort::Unkind), "{:?}", find(&bad, "", &k));
    }

    #[test]
    fn a_broken_form_needs_a_new_text() {
        let k = kind((200, 300));
        assert!(!small(&find(DRAFT, FACTS, &k), DRAFT, &k), "nearly everything is missing");
        assert!(!small(&find("Sure!", FACTS, &k), "Sure!", &k));
    }
}
