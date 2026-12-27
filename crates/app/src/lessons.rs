//! The studio remembers what each writer got wrong in its last first drafts, and says so
//! before the next one. That is cheaper than a correction afterwards. A lesson that is
//! learned disappears by itself, because only the last drafts count.
use crate::faults::{Fault, Sort};
use std::path::{Path, PathBuf};
use studio_domain::craft::{Flaw, Found};
use studio_domain::kind::Kind;

/// So many drafts are remembered; a mistake in a third of them becomes a lesson.
const LAST: usize = 9;
/// More would only make the question longer.
const MOST: usize = 3;

fn file(root: &Path, writer: &str, kind: &Kind) -> PathBuf {
    let safe = |t: &str| t.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>();
    // what is wrong in a true story may be right in an invented one
    let made_up = if kind.invented() { "-invented" } else { "" };
    root.join(".cache/lessons").join(format!("{}-{}{made_up}.json", safe(writer), safe(&kind.id)))
}

fn read(f: &Path) -> Vec<Vec<Sort>> {
    std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Remembers a first draft. Losing this is no reason to lose a story.
pub fn note(root: &Path, writer: &str, kind: &Kind, faults: &[Fault], craft: &[Found]) {
    let f = file(root, writer, kind);
    let mut all = read(&f);
    let mut sorts: Vec<Sort> = faults.iter().filter(|f| f.cost > 0.5).map(|f| f.sort).chain(craft.iter().filter_map(|f| habit(f.flaw))).collect();
    sorts.sort();
    sorts.dedup();
    all.push(sorts);
    let from = all.len().saturating_sub(LAST);
    let _ = f.parent().map(std::fs::create_dir_all);
    let _ = serde_json::to_vec(&all[from..]).map(|b| std::fs::write(&f, b));
}

/// How a writer tells is a habit too; the other flaws depend on the story.
fn habit(f: Flaw) -> Option<Sort> {
    match f {
        Flaw::WornOut => Some(Sort::WornOut),
        Flaw::SameStart => Some(Sort::SameStart),
        Flaw::Bookish => Some(Sort::Bookish),
        Flaw::SlowStart | Flaw::Hanging | Flaw::Echo | Flaw::Twice | Flaw::Monotone | Flaw::Lecture => None,
    }
}

/// What to tell this writer before it starts; "" = nothing.
pub fn lessons(root: &Path, writer: &str, kind: &Kind) -> String {
    let all = read(&file(root, writer, kind));
    let mut often: Vec<(usize, Sort)> = vec![];
    for s in all.iter().flatten() {
        match often.iter_mut().find(|o| o.1 == *s) {
            Some(o) => o.0 += 1,
            None => often.push((1, *s)),
        }
    }
    often.retain(|o| o.0 >= 2 && o.0 * 3 >= all.len());
    often.sort_by_key(|o| std::cmp::Reverse(o.0));
    let lines: Vec<String> = often.iter().filter_map(|o| advice(o.1, kind)).take(MOST).map(|t| format!("- {t}\n")).collect();
    if lines.is_empty() { String::new() } else { format!("\nMISTAKES OF YOUR LAST DRAFTS, avoid them:\n{}", lines.concat()) }
}

fn advice(s: Sort, kind: &Kind) -> Option<String> {
    let (least, most) = kind.words;
    Some(match s {
        Sort::Format => "The format was wrong. Start with title: and put --- between the header and the scenes.".into(),
        Sort::Short => format!("The text was too short. Write at least {} words.", least + (most - least) / 3),
        Sort::Long => format!("The text was too long. Write at most {} words.", most - (most - least) / 4),
        Sort::Scenes => format!("The number of scenes was wrong. Write {} to {}.", kind.scenes.0 + 1, kind.scenes.1.saturating_sub(1).max(kind.scenes.0 + 1)),
        Sort::Hook => "The first sentence was too long. It has at most 12 words.".into(),
        Sort::LongSentence => "Some sentences were too long. No sentence has more than 14 words.".into(),
        Sort::Invented => "There were names and numbers that are not in the FACTS. Use only those that are there, written the same way.".into(),
        Sort::Unkind => "There was a joke about a whole group of people. Joke about habits.".into(),
        Sort::WornOut => "There were worn-out phrases that every video uses. Say it plainly.".into(),
        Sort::SameStart => "Many sentences in a row began with the same word (They, He). Begin them in different ways.".into(),
        Sort::Bookish if kind.invented() => "There were difficult words. Use the words of a talk with a friend.".into(),
        Sort::Bookish => "There were difficult words copied from the FACTS. Use the words of a talk with a friend.".into(),
        // code or the staging corrects these
        Sort::Header | Sort::Places | Sort::Play | Sort::Bare => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lesson_comes_and_goes() {
        let root = std::env::temp_dir().join(format!("studio-lessons-{}", std::process::id()));
        let k = Kind::default();
        let bad = |sort| vec![Fault { sort, text: String::new(), cost: 2.0, sentences: vec![] }];
        assert_eq!(lessons(&root, "gemma4:12b", &k), "");
        note(&root, "gemma4:12b", &k, &bad(Sort::Short), &[]);
        assert_eq!(lessons(&root, "gemma4:12b", &k), "", "once is no habit");
        note(&root, "gemma4:12b", &k, &bad(Sort::Short), &[]);
        assert!(lessons(&root, "gemma4:12b", &k).contains("too short"));
        assert_eq!(lessons(&root, "sonnet", &k), "", "every writer has its own");
        for _ in 0..LAST {
            note(&root, "gemma4:12b", &k, &[], &[]);
        }
        assert_eq!(lessons(&root, "gemma4:12b", &k), "", "learned");
        let _ = std::fs::remove_dir_all(root);
    }
}
