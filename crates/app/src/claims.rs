//! Nothing invented goes into a video: a second reading compares every sentence
//! with the articles, and the wrong ones are written again. Only those: a whole new
//! text would only bring new mistakes.
use anyhow::{Result, bail};
use studio_domain::improve::{End, Limits, Loop, Record, mark};
use studio_domain::ports::Writer;

const CHECKER: &str = "Now you check the facts of a video before it is published. You are strict, exact and short, and you do not trust the writer.";

/// Sentences that may stay although no article has them, because they are only jokes.
const JOKES: usize = 3;

/// How every question about a story begins.
pub fn known(facts: &str) -> String {
    format!("FACTS\n{}\n\n", facts.trim())
}

/// A sentence, and the words in it that no article supports.
#[derive(Debug, Clone, PartialEq)]
pub struct Claim {
    pub sentence: String,
    pub what: String,
}

/// The spoken sentences of a narration, without places and shown words, and the
/// description of the video.
pub fn sentences(text: &str) -> Vec<String> {
    let (head, body) = text.split_once("\n---").unwrap_or(("", text));
    let about = head.lines().filter_map(|l| l.strip_prefix("about:"));
    let mut out = vec![];
    for l in about.chain(body.lines()).map(str::trim).filter(|l| !l.starts_with('[') && !l.starts_with("---")) {
        // "*SHOWN* spoken": every second part is only shown
        for part in l.split('*').step_by(2) {
            let mut from = 0;
            for (i, c) in part.char_indices() {
                let end = i + c.len_utf8();
                let next = part[end..].chars().next();
                if matches!(c, '.' | '!' | '?') && next.is_none_or(char::is_whitespace) {
                    out.push(part[from..end].trim().to_string());
                    from = end;
                }
            }
            out.push(part[from..].trim().to_string());
        }
    }
    out.retain(|s| s.split_whitespace().count() > 1);
    out
}

/// Quotation marks around the whole go; those inside stay, also the last one.
fn unquoted(s: &str) -> &str {
    let s = s.trim();
    s.strip_prefix('"').and_then(|x| x.strip_suffix('"')).filter(|x| !x.contains('"')).unwrap_or(s)
}

/// "3 | secret messages" -> (2, "secret messages")
pub(crate) fn numbered(answer: &str, many: usize) -> Vec<(usize, String)> {
    answer
        .lines()
        .filter_map(|l| {
            let l = l.trim().trim_start_matches(['-', '*', ' ']);
            // a small model forgets the line sometimes and writes "3. secret messages"
            let (n, rest) = l.split_once('|').or_else(|| l.split_once(". "))?;
            let n: usize = n.trim().trim_end_matches('.').parse().ok()?;
            (1..=many).contains(&n).then(|| (n - 1, unquoted(rest).to_string()))
        })
        .collect()
}

/// Can this be only a joke or an opinion? One with a name or a number claims something. The
/// first word has its capital anyway.
pub(crate) fn remark(sentence: &str) -> bool {
    let name = |w: &str| w.trim_start_matches(|c: char| !c.is_alphanumeric()).starts_with(char::is_uppercase) && !matches!(w.split('\'').next(), Some("I"));
    !sentence.contains(|c: char| c.is_ascii_digit()) && !sentence.split_whitespace().skip(1).any(name)
}

/// Does an article say this nearly word for word?
pub(crate) fn copied(sentence: &str, facts: &str) -> bool {
    let words = |t: &str| t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
    let (s, f) = (words(sentence), words(facts));
    let need = (s.len() * 7).div_ceil(10).max(5);
    s.windows(need).any(|w| f.windows(need).any(|x| x == w))
}

/// What these sentences say and the facts do not. "known": the facts, "sure": sentences
/// of the user.
pub fn invented(writer: &dyn Writer, system: &str, known: &str, all: &[String], sure: &str) -> Result<Vec<Claim>> {
    if all.is_empty() {
        return Ok(vec![]);
    }
    let list: Vec<String> = all.iter().enumerate().map(|(i, s)| format!("{}. {s}", i + 1)).collect();
    let ask = format!(
        "{known}{CHECKER}\n\nNARRATION of a video about it, one numbered sentence per line:\n{}\n\nCompare every sentence with the FACTS.\n\
         FINE: the FACTS say it, or it follows from them, or it is only a joke, an opinion, a comparison or a bridge to the next sentence that claims nothing new.\n\
         WRONG: it claims an event, a job, a use, a reason, a person, a place or a number that the FACTS do not contain, or it contradicts the FACTS.\n\
         Write one line for every WRONG sentence, in this form:\nnumber | the words that the FACTS do not contain\nIf no sentence is wrong, write only: NONE",
        list.join("\n")
    );
    let answer = writer.write(system, &ask)?;
    // a small model argues with itself first; its last word counts
    if answer.lines().rfind(|l| !l.trim().is_empty()).is_some_and(|l| l.trim().trim_matches(['*', '.']) == "NONE") {
        return Ok(vec![]);
    }
    let mut out: Vec<Claim> = vec![];
    for (i, what) in numbered(&answer, all.len()).into_iter().filter(|x| !matches!(x.1.trim_end_matches('.'), "NONE" | "FINE")) {
        if !sure.contains(&all[i]) && !out.iter().any(|c| c.sentence == all[i]) && !copied(&all[i], known) {
            out.push(Claim { sentence: all[i].clone(), what });
        }
    }
    Ok(out)
}

/// The narration with those sentences written again, or left out; and the ones that may
/// stay because they are only jokes.
fn repaired(writer: &dyn Writer, system: &str, known: &str, text: &str, wrong: &[Claim]) -> Result<(String, Vec<String>)> {
    let list: Vec<String> = wrong.iter().enumerate().map(|(i, c)| format!("{}. {} (not in the FACTS: {})", i + 1, c.sentence, c.what)).collect();
    let body = text.split_once("\n---").map_or(text, |x| x.1).trim();
    let ask = format!(
        "{known}NARRATION\n{body}\n\nThese sentences of the NARRATION say something that the FACTS do not say:\n{}\n\n\
         Write a new sentence for each of them. It says only what the FACTS say, but in simple words, as you would tell a friend: never copy the FACTS. It has the same tone, fits between its neighbours, says nothing that the NARRATION says already, and has under 14 words. If the old sentence is only a joke or an opinion, and nobody can take it for a fact, write KEEP. If the story is better without it, write DELETE.\n\
         One line for each, in this form:\nnumber | the new sentence",
        list.join("\n")
    );
    let mut new = numbered(&writer.write(system, &ask)?, wrong.len());
    let joke = |(i, s): &(usize, String)| s.trim_end_matches('.').eq_ignore_ascii_case("keep") && remark(&wrong[*i].sentence);
    let jokes: Vec<String> = new.iter().filter(|x| joke(x)).map(|(i, _)| wrong[*i].sentence.clone()).collect();
    new.retain(|(_, s)| !s.trim_end_matches('.').eq_ignore_ascii_case("keep"));
    Ok((swap(text, wrong, &new), jokes))
}

pub(crate) fn swap(text: &str, wrong: &[Claim], new: &[(usize, String)]) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for (i, s) in new {
        let old = wrong[*i].sentence.as_str();
        // some answers repeat the old sentence first: "3 | old | new"
        let s = s.rsplit('|').map(str::trim).find(|p| !p.is_empty()).unwrap_or("");
        let mut s = s.trim().replace(['*', '[', ']'], "");
        // nobody shouts a whole sentence
        if s.split_whitespace().count() > 2 && s == s.to_uppercase() {
            let low = s.to_lowercase();
            s = low.chars().take(1).flat_map(char::to_uppercase).chain(low.chars().skip(1)).collect();
        }
        let Some(l) = lines.iter_mut().find(|l| l.contains(old)) else { continue };
        let gone = s.trim_end_matches('.').eq_ignore_ascii_case("delete") || s.is_empty();
        // a scene without words is no scene
        if gone && l.trim_start_matches("about:").trim().len() <= old.len() + 1 {
            continue;
        }
        *l = l.replacen(old, if gone { "" } else { &s }, 1).split_whitespace().collect::<Vec<_>>().join(" ");
    }
    lines.join("\n") + "\n"
}

/// A sentence that was said already is left out, when its scene has others.
pub fn once(text: &str) -> String {
    let (head, body) = text.split_once("\n---").map_or(("", text), |(h, b)| (h, b));
    let mut seen = std::collections::BTreeSet::new();
    let lines: Vec<String> = body
        .lines()
        .map(|l| {
            let mut l = l.to_string();
            for s in sentences(&l).into_iter().filter(|s| s.split_whitespace().count() > 3) {
                if !seen.insert(s.to_lowercase()) && l.trim().len() > s.len() + 1 {
                    // the later one goes
                    if let Some(at) = l.rfind(&s) {
                        l.replace_range(at..at + s.len(), "");
                        l = l.split_whitespace().collect::<Vec<_>>().join(" ");
                    }
                }
            }
            l
        })
        .collect();
    if head.is_empty() { lines.join("\n") + "\n" } else { format!("{head}\n---{}\n", lines.join("\n")) }
}

/// What came out of the check.
pub struct Checked {
    pub text: String,
    /// Still not in the facts; the user should look at them.
    pub left: Vec<Claim>,
    /// Not in the facts either, but only meant as jokes.
    pub jokes: Vec<String>,
    /// How much of the first text was invented, 0 to 1.
    pub share: f32,
    pub record: Record,
}

/// Reads every sentence once more. What was found right is not read again, only the new
/// sentences: so the list can only get shorter, and it never argues about the same thing twice.
pub fn check(writer: &dyn Writer, system: &str, known: &str, text: String, sure: &str, say: &dyn Fn(&str) -> bool) -> Result<Checked> {
    let start = std::time::Instant::now();
    let go = |t: &str| if say(t) { Ok(()) } else { bail!("stopped") };
    go("Checking every sentence against the facts")?;
    let all = sentences(&text);
    let mut left = invented(writer, system, known, &all, sure)?;
    let share = left.len() as f32 / all.len().max(1) as f32;
    let mut work = Loop::new("The facts", Limits { rounds: 3, seconds: 300.0, good: 0.0, patience: 1 });
    let mut text = text;
    let mut jokes: Vec<String> = vec![];
    loop {
        let names = left.iter().map(|c| c.sentence.clone()).collect();
        let end = work.look((text.clone(), left.clone()), mark(&text), left.len() as f32, names, start.elapsed().as_secs_f32());
        if end.is_some() {
            break;
        }
        go(&if left.len() == 1 { "Correcting 1 sentence".to_string() } else { format!("Correcting {} sentences", left.len()) })?;
        let (new, only_jokes) = repaired(writer, system, known, &text, &left)?;
        jokes.extend(only_jokes);
        jokes.truncate(JOKES);
        let old = sentences(&text);
        let fresh: Vec<String> = sentences(&new).into_iter().filter(|s| !old.contains(s)).collect();
        // what is still there although it was wrong stays wrong
        let mut still: Vec<Claim> = left.iter().filter(|c| new.contains(&c.sentence) && !jokes.contains(&c.sentence)).cloned().collect();
        still.extend(invented(writer, system, known, &fresh, sure)?);
        (text, left) = (new, still);
    }
    let Some((_, (text, left), record)) = work.best() else { bail!("nothing was checked") };
    debug_assert!(record.end != Some(End::Good) || left.is_empty());
    let end = sentences(&text);
    jokes.retain(|j| end.contains(j));
    Ok(Checked { text, left, jokes, share, record })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives its answers one after the other.
    struct Says(std::sync::Mutex<Vec<&'static str>>);
    impl Writer for Says {
        fn name(&self) -> &str {
            "says"
        }
        fn write(&self, _: &str, _: &str) -> Result<String> {
            let mut l = self.0.lock().unwrap();
            Ok(if l.is_empty() { "NONE".into() } else { l.remove(0).into() })
        }
    }
    const FACTS: &str = "FACTS\nIn 1518 the city council gave up authority to the physicians. Between 50 and 400 people danced.\n\n";
    const TOLD: &str = "title: X\n---\n[city] you\nIt was 1518. The council gave up authority to the physicians. A wizard helped them.\n\n[city] you\nThey really needed a chair.\n";

    fn checked(answers: &[&'static str]) -> Checked {
        check(&Says(answers.to_vec().into()), "", FACTS, TOLD.into(), "", &|_| true).unwrap()
    }

    #[test]
    fn a_checker_that_thinks_again_is_right_in_the_end() {
        let c = checked(&["3 | a wizard - wait, let me read again. It is FINE.\n\nNONE"]);
        assert_eq!((c.text.as_str(), c.share), (TOLD, 0.0));
    }

    #[test]
    fn jokes_stay_and_true_sentences_are_not_blamed() {
        let c = checked(&["2 | gave up authority\n3 | a wizard\n4 | needed a chair", "1 | Nobody knew what to do.\n2 | KEEP"]);
        assert!(c.text.contains("the physicians. Nobody knew what to do.") && c.text.contains("They really needed a chair."), "{}", c.text);
        assert_eq!((c.jokes, c.left), (vec!["They really needed a chair.".to_string()], vec![]));
        // a number or a name claims something, whatever the writer calls it
        for claim in ["They needed 900 chairs.", "Then came Michael Faraday."] {
            let told = TOLD.replace("They really needed a chair.", claim);
            let c = check(&Says(vec!["4 | this", "1 | KEEP"].into()), "", FACTS, told, "", &|_| true).unwrap();
            assert_eq!((c.jokes.len(), c.left.len()), (0, 1), "{claim}");
        }
        assert!(remark("London smelled like a dumpster fire.") && remark("And I'm still not over it."));
    }

    #[test]
    fn a_list_of_all_sentences_is_understood() {
        let c = checked(&["1. NONE\n2 | FINE\n3. a wizard\n4. NONE", "1 | Nobody knew what to do."]);
        assert!(c.text.contains("Nobody knew what to do.") && c.jokes.is_empty());
        assert_eq!(checked(&["1. NONE\n2. NONE\n3. NONE\n4. NONE"]).share, 0.0);
    }

    #[test]
    fn quotation_marks_stay_in_pairs() {
        assert_eq!(numbered("1 | He said \"dance yourself free.\"\n2 | \"It worked.\"", 2), [(0, "He said \"dance yourself free.\"".to_string()), (1, "It worked.".into())]);
    }

    #[test]
    fn nothing_is_said_twice() {
        let t = "title: X\n---\n[sea] paul\nA dog was bred to smell people. It began early.\n\n[lab] you\nThey are gentle dogs. A dog was bred to smell people.\n";
        assert_eq!(once(t), "title: X\n---\n[sea] paul\nA dog was bred to smell people. It began early.\n\n[lab] you\nThey are gentle dogs.\n");
        let new = swap("---\nIt never forgets a thing.\n", &[Claim { sentence: "It never forgets a thing.".into(), what: String::new() }], &[(0, "IT SMELLS VERY WELL.".into())]);
        assert!(new.contains("It smells very well."));
    }

    #[test]
    fn finds_sentences_and_swaps_them() {
        let t = "title: X\nabout: An octopus knew it.\n---\n[sea] paul\nHe was right 85.7 percent of the time. *ALWAYS RIGHT* He won every time. Wow!\n\n[lab] you\nIt was magic.\n";
        assert_eq!(sentences(t), ["An octopus knew it.", "He was right 85.7 percent of the time.", "He won every time.", "It was magic."]);
        let wrong: Vec<Claim> = ["He won every time.", "It was magic."].map(|s| Claim { sentence: s.into(), what: String::new() }).into();
        let new = numbered("1 | He won 12 of 14 times.\n2. | DELETE\nnonsense", 2);
        let out = swap(t, &wrong, &new);
        assert!(out.contains("*ALWAYS RIGHT* He won 12 of 14 times. Wow!"), "{out}");
        assert!(out.contains("It was magic."), "the only sentence of a scene stays");
        assert!(numbered("NONE", 5).is_empty());
        let out = swap(t, &wrong[..1], &numbered("1 | He won every time. | He won 12 of 14 times.", 1));
        assert!(out.contains("He won 12 of 14 times. Wow!") && !out.contains('|'), "{out}");
    }
}
