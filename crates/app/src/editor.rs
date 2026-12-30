//! The last hand on a story that is true and complete: it reads the whole once more after the
//! check has changed single sentences. The writer is only asked when code found something, so
//! a good story costs nothing. When it is asked, it also proposes other first sentences and
//! chooses: nothing decides more about a short video. And if the check took the last joke
//! away, it writes a new one.
use crate::claims::{self, Claim};
use crate::faults;
use crate::wording::about;
use std::collections::BTreeMap;
use studio_domain::craft::{self, Found};
use studio_domain::hook::holds;
use studio_domain::kind::Kind;

/// First sentences to choose from, besides the old one.
const OPENINGS: usize = 3;
/// A first or last sentence that is longer loses people.
const LONGEST: usize = 14;

/// What is not well told; nothing for kinds in which people talk: they have their own rhythm.
pub fn craft(text: &str, kind: &Kind) -> Vec<Found> {
    if kind.play != "story" {
        return vec![];
    }
    let title = text.lines().find_map(|l| l.strip_prefix("title:")).unwrap_or("");
    craft::find(title, &faults::listed(text).sentences)
}

/// What the editor is asked for: sentence -> why.
pub struct Wanted {
    sentences: BTreeMap<usize, String>,
    /// Also other first sentences to choose from. Not when the user wrote the first one.
    opening: bool,
    /// The story has lost its last sentence.
    ending: bool,
    /// How it is told: an invented story has no facts.
    kind: Kind,
}

impl Wanted {
    /// "drafted": the story before the check changed single sentences.
    pub fn find(text: &str, drafted: &str, facts: &str, kind: &Kind, opening: bool) -> Option<Self> {
        let mut sentences: BTreeMap<usize, String> = BTreeMap::new();
        for f in craft(text, kind) {
            sentences.entry(f.at).and_modify(|t| *t += &format!("; {}", f.text)).or_insert(f.text);
        }
        let (now, before) = (faults::listed(text).sentences, faults::listed(drafted).sentences);
        let (mut first, mut ending) = (false, false);
        if kind.play == "story" {
            for (i, s) in now.iter().enumerate().filter(|(_, s)| !before.contains(s) && claims::copied(s, facts)) {
                sentences.entry(i).or_insert(format!("\"{s}\" is copied from the FACTS; say it in your own simple words"));
            }
            (first, ending) = (now.first() != before.first(), now.last() != before.last() && !kind.stays_open());
        }
        // nothing in the first ten seconds holds anybody; a few words are no story yet
        first |= kind.play == "story" && !kind.calm && now.len() > 3 && !holds(&now);
        first |= now.first().is_some_and(|s| !kind.begins(s));
        // the first sentence is chosen, not corrected
        first |= opening && sentences.remove(&0).is_some();
        (!sentences.is_empty() || ending || (first && opening)).then_some(Self { sentences, opening, ending, kind: kind.clone() })
    }

    pub fn count(&self) -> usize {
        self.sentences.len().max(1)
    }

    pub fn ask(&self, known: &str, text: &str) -> String {
        let listed = faults::listed(text);
        let mut o = format!("{known}You are the editor of this story, the last one who reads it before it is recorded:\n{}\n", listed.text);
        let mut form = String::new();
        if !self.sentences.is_empty() {
            let list: Vec<String> = self.sentences.iter().map(|(i, why)| format!("- sentence {}: {why}", i + 1)).collect();
            o += &format!("Only these need your hand:\n{}\nFor each of them write one that says the same in 4 to 12 simple words, like a dry, clever friend in a bar. No new names, numbers or events. If the story is better without it, write CUT.\n\n", list.join("\n"));
            form += &self.sentences.keys().map(|i| format!("{} |\n", i + 1)).collect::<String>();
        }
        if self.opening {
            let next = listed.sentences.get(1).map_or("", |s| s);
            let own = Some(self.kind.opens()).filter(|o| !o.is_empty()).map_or(String::new(), |o| format!(" Every one of them starts with \"{o}\"."));
            let (or, only) = if self.kind.fun() { ("or something that cannot be, said as if it were normal", "what happens in this story") } else { ("or something true that sounds impossible", "what the FACTS say") };
            o += &format!("The beginning: people decide in one second whether they stay. Write {OPENINGS} other first sentences with at most 12 words.{own} They say the most dangerous or the strangest moment of this story at once, as if it happened right now, {or}. Only {only}, and not with \"he\", \"she\" or \"they\": nobody knows yet who that is. The next sentence is \"{next}\": do not say the same. Then choose like a viewer who wants to scroll on: which one stops you, the old one (0) or one of the new ones?\n\n");
            form += &format!("{}BEST | the number, 0 to {OPENINGS}\n", "OPEN |\n".repeat(OPENINGS));
        }
        if self.ending {
            o += "The end: the story just stops now. Write one more sentence for after the last one, with at most 10 words: a short, dry joke or opinion about this story. No facts, no names, no numbers.\n\n";
            form += "END |\n";
        }
        format!("{o}Fill in this form, line by line, and write nothing else:\n{form}")
    }

    /// What the editor wants to change. Nothing that was not asked for.
    pub fn read(&self, text: &str, answer: &str, facts: &str) -> Vec<Change> {
        let all = faults::listed(text).sentences;
        let mut out: Vec<Change> = vec![];
        for (i, new) in claims::numbered(answer, all.len()) {
            if self.sentences.contains_key(&i) && !out.iter().any(|c| c.old == all[i]) && !new.is_empty() && new != all[i] {
                out.push(Change { old: all[i].clone(), new, place: Place::Instead });
            }
        }
        if let (true, Some(old)) = (self.opening, all.first())
            && let Some(new) = best_opening(answer, old, facts, &self.kind)
            && !all.contains(&new)
        {
            // the second sentence may need what the old first one says: "She did not stop."
            // But nobody wakes up twice.
            let twice = !self.kind.opens().is_empty() && self.kind.begins(old);
            let place = if about(old, &new) < 0.5 && !twice { Place::Before } else { Place::Instead };
            out.push(Change { old: old.clone(), new, place });
        }
        if let (true, Some(old), Some(new)) = (self.ending, all.last(), lines(answer, "END").into_iter().next())
            && fits(&new)
            && claims::remark(&new)
        {
            out.push(Change { old: old.clone(), new, place: Place::After });
        }
        out
    }
}

/// Where a new sentence stands, seen from the old one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Instead,
    Before,
    /// Only the last joke.
    After,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub old: String,
    pub new: String,
    pub place: Place,
}

impl Change {
    /// Something new to say; not when a sentence only goes.
    pub fn says(&self) -> Option<&str> {
        (!self.new.eq_ignore_ascii_case("cut")).then_some(&self.new)
    }

    fn on(&self, text: &str) -> String {
        let new = match (self.says(), self.place) {
            (None, _) => "DELETE".to_string(),
            (Some(n), Place::Instead) => n.to_string(),
            (Some(n), Place::Before) => format!("{n} {}", self.old),
            (Some(n), Place::After) => format!("{} {n}", self.old),
        };
        claims::swap(text, &[Claim { sentence: self.old.clone(), what: String::new() }], &[(0, new)])
    }
}

/// The story with these changes, one by one, and without those that bring a new mistake.
pub fn apply(text: &str, changes: &[Change], facts: &str, kind: &Kind) -> String {
    let bad = |t: &str| (faults::cost(&faults::find(t, facts, kind)), craft(t, kind).len());
    let mut best = (text.to_string(), bad(text));
    for c in changes {
        let new = c.on(&best.0);
        let b = bad(&new);
        if b.0 <= best.1.0 + 0.01 && b.1 <= best.1.1 {
            best = (new, b);
        }
    }
    best.0
}

/// What the form says behind this word.
pub(crate) fn lines(answer: &str, word: &str) -> Vec<String> {
    let part = |l: &str| l.trim().trim_start_matches(['-', '*', ' ']).split_once('|').filter(|x| x.0.trim().eq_ignore_ascii_case(word)).map(|x| x.1.trim().trim_matches(['"', '*']).trim().to_string());
    answer.lines().filter_map(part).collect()
}

/// One whole sentence that is short enough.
fn fits(s: &str) -> bool {
    (3..=LONGEST).contains(&s.split_whitespace().count()) && s.ends_with(['.', '!', '?']) && claims::sentences(&format!("---\n{s}")).len() == 1
}

/// The first sentence that the editor likes best. One that does not belong to this kind of video goes
/// in any case, for the first that does.
fn best_opening(answer: &str, old: &str, facts: &str, kind: &Kind) -> Option<String> {
    let n: Option<usize> = lines(answer, "BEST").first().and_then(|b| b.split(|c: char| !c.is_ascii_digit()).find(|p| !p.is_empty())?.parse().ok());
    let good = |s: &&String| fits(s) && kind.begins(s) && faults::unknown(s, facts, kind).is_empty();
    let all = lines(answer, "OPEN");
    let best = n.and_then(|n| all.get(n.checked_sub(1)?)).filter(good);
    best.or_else(|| all.iter().find(good).filter(|_| !kind.begins(old))).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACTS: &str = "In 1932 birds came to the farm and they won. The army sent two guns and 10,000 bullets. Farmers asked for help. Soldiers shot at the emus and missed.";
    const TEXT: &str = "title: The War\nabout: Birds.\ntags: a\nthumb: A|B\n---\n[farm] emu\nThere was a war in 1932. They came to eat.\n\n[city] you\nThey ate it all. They won.\n";

    fn kind() -> Kind {
        Kind { words: (5, 60), scenes: (2, 4), ..Default::default() }
    }
    fn wanted(opening: bool) -> Option<Wanted> {
        Wanted::find(TEXT, TEXT, FACTS, &kind(), opening)
    }
    fn told(answer: &str, opening: bool) -> String {
        apply(TEXT, &wanted(opening).unwrap().read(TEXT, answer, FACTS), FACTS, &kind())
    }

    #[test]
    fn asks_only_for_what_needs_it() {
        let q = wanted(true).unwrap().ask("FACTS\n", TEXT);
        assert!(q.contains("- sentence 4: 3 sentences in a row begin with \"they\"") && q.contains("4. They won."), "{q}");
        assert!(q.ends_with("nothing else:\n4 |\nOPEN |\nOPEN |\nOPEN |\nBEST | the number, 0 to 3\n"), "the first sentence is chosen, not corrected: {q}");
        let q = wanted(false).unwrap().ask("", TEXT);
        assert!(q.ends_with("nothing else:\n1 |\n4 |\n") && !q.contains("OPEN"), "{q}");
        // people who talk have their own rhythm
        assert!(Wanted::find(TEXT, "", FACTS, &Kind { play: "talk".into(), ..kind() }, true).is_none());
        // a good story, and one that the check had to change
        let good = "title: X\n---\n[farm] emu\nBirds won a war. The army sent two guns and 10,000 bullets. Nobody was proud.\n";
        let was = |now: &str, before: &str| Wanted::find(good, &good.replace(now, before), FACTS, &kind(), true).map(|w| w.ask("", good));
        assert!(was("", "").is_none());
        let q = was("The army sent two guns and 10,000 bullets.", "The army had a wizard.").unwrap();
        assert!(q.contains("- sentence 2: \"The army sent two guns and 10,000 bullets.\" is copied") && !q.contains("END"), "{q}");
        assert!(was("Birds won a war.", "A wizard won a war.").unwrap().ends_with("nothing else:\nOPEN |\nOPEN |\nOPEN |\nBEST | the number, 0 to 3\n"));
        assert!(was("proud.", "proud. The wizard was fired.").unwrap().ends_with("0 to 3\nEND |\n"), "the last joke is gone");
    }

    #[test]
    fn a_video_of_this_kind_begins_as_all_of_them() {
        let you = Kind { id: "you-are-there".into(), ..kind() };
        let old = "title: X\n---\n[farm] emu\nBirds won a war. The army sent two guns and 10,000 bullets. Nobody was proud.\n";
        let ask = |t: &str| Wanted::find(t, t, FACTS, &you, true);
        assert!(Wanted::find(old, old, FACTS, &kind(), true).is_none() && Wanted::find(old, old, FACTS, &you, false).is_none(), "the user wrote it so");
        let w = ask(old).unwrap();
        assert!(w.ask("", old).contains("Every one of them starts with \"You wake up\""));
        let first = |w: &Wanted, t: &str, a: &str| apply(t, &w.read(t, a, FACTS), FACTS, &you).lines().nth(3).unwrap().to_string();
        let new = "OPEN | Soldiers shot at birds.\nOPEN | You wake up and birds are in your farm.\nOPEN | You wake up with two guns.\nBEST | ";
        for (best, want) in [("3", "You wake up with two guns."), ("0", "You wake up and birds are in your farm."), ("1", "You wake up and birds are in your farm."), ("", "You wake up and birds are in your farm.")] {
            assert_eq!(first(&w, old, &format!("{new}{best}")), format!("{want} Birds won a war. The army sent two guns and 10,000 bullets. Nobody was proud."), "{best}");
        }
        // one that begins well stays, or another one takes its place: nobody wakes up twice
        let good = old.replace("Birds won a war.", "You wake up at a farm. Birds came. Birds ate. Birds won.");
        let w = ask(&good).unwrap();
        assert!(first(&w, &good, &format!("{new}0")).starts_with("You wake up at a farm. Birds came."));
        assert!(first(&w, &good, &format!("{new}3")).starts_with("You wake up with two guns. Birds came."));
    }

    #[test]
    fn takes_what_is_better_and_nothing_else() {
        let new = "2 | Nobody asked for this.\n4 | The birds won.\nOPEN | In 1932 a war went wrong.\nOPEN | In 1850 birds won.\nOPEN | Soldiers shot at birds and missed.\nBEST | 1";
        let t = told(new, true);
        assert!(t.contains("\nIn 1932 a war went wrong. They came to eat.") && t.contains("They ate it all. The birds won."), "{t}");
        // one that tells something else stands in front, so that nothing hangs in the air
        let t = told(&new.replace("BEST | 1", "BEST | 3"), true);
        assert!(t.contains("\nSoldiers shot at birds and missed. There was a war in 1932."), "{t}");
        // a year that no article knows, a choice that does not exist, no choice
        for a in ["BEST | 2", "BEST | 7", "BEST | 0", ""] {
            assert!(told(&new.replace("BEST | 1", a), true).contains("\nThere was a war in 1932."), "{a}");
        }
        assert!(told(&new.replace("BEST", "4 | x\nBEST"), false).contains("There was a war in 1932."));
        assert_eq!(told("I like it.", true), TEXT);
        assert!(told("4 | CUT", true).ends_with("They ate it all.\n"));
        // a new last joke, but no new claim
        let w = Wanted::find(TEXT, &TEXT.replace("They won.", "They won. A wizard left."), FACTS, &kind(), true).unwrap();
        let end = |l: &str| apply(TEXT, &w.read(TEXT, l, FACTS), FACTS, &kind());
        assert!(end("END | Bread was never the same again.").ends_with("They won. Bread was never the same again.\n"));
        for bad in ["END | Then Napoleon ate the bread.", "END | It cost 40 loaves of bread.", "END |", "END | Oh no"] {
            assert_eq!(end(bad), TEXT, "{bad}");
        }
    }
}
