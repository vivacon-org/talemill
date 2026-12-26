//! Is it well told? Not whether it is true (that is for the facts) but whether people stay:
//! rhythm, worn-out phrases, difficult words, an end that lectures. Only what code can see for
//! sure. Whether a first sentence is strong or a joke works it cannot see: rules for that were
//! tried on the 40 finished stories and blamed half of the good ones.
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Flaw {
    /// The first sentence only clears its throat: "There was", "Throughout history".
    SlowStart,
    /// The first sentence speaks about somebody or something that nobody knows yet.
    Hanging,
    /// "Little did they know".
    WornOut,
    /// Three sentences in a row begin with the same word.
    SameStart,
    /// The same two strong words twice, close together.
    Echo,
    /// A whole sentence that says what another one said already.
    Twice,
    /// Two or more difficult words in one sentence.
    Bookish,
    /// Five sentences in a row are equally long.
    Monotone,
    /// The end is a lesson.
    Lecture,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub flaw: Flaw,
    /// For the writer.
    pub text: String,
    /// The number of the sentence, from 0.
    pub at: usize,
}

/// Phrases that everybody has heard too often. A viewer who hears one knows that a machine wrote it.
const WORN_OUT: [&str; 34] = [
    "little did", "buckle up", "did you know", "in this video", "you won't believe", "believe it or not", "the rest is history", "let that sink in", "spoiler alert", "plot twist",
    "but here's the thing", "here's the kicker", "but wait, there's more", "fast forward to", "stood the test of time", "a testament to", "game changer", "game-changer", "needless to say", "at the end of the day",
    "truth is stranger", "mind-blowing", "mind blowing", "jaw-dropping", "what happened next", "have you ever wondered", "in a world where", "imagine a world", "it's important to note", "changed history forever", "changed the world forever", "only time will tell", "a stark reminder", "shrouded in mystery",
];

const SLOW: [&str; 9] = ["there was", "there were", "there is", "there are", "this is the story", "once upon", "it all started", "for centuries", "throughout history"];

const LESSONS: [&str; 11] = ["so next time", "so the next time", "remember,", "the lesson", "the moral", "and that is why", "and that's why", "in the end, we", "in conclusion", "to sum up", "today, we"];

/// From so many letters on a word is difficult.
const DIFFICULT: usize = 11;

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric() && c != '\'').map(|w| w.trim_matches('\'').to_lowercase()).filter(|w| !w.is_empty()).collect()
}

/// Names and numbers may be as difficult as they are.
fn difficult(s: &str) -> Vec<&str> {
    s.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| w.chars().count() >= DIFFICULT && w.starts_with(char::is_lowercase) && !w.contains('-')).collect()
}

/// "title": what the video is called; "all": the spoken sentences in order.
pub fn find(title: &str, all: &[String]) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    let mut add = |flaw, at, text: String| out.push(Found { flaw, text, at });
    if let Some(v) = all.first().and_then(|s| SLOW.iter().find(|v| s.to_lowercase().starts_with(*v))) {
        add(Flaw::SlowStart, 0, format!("the video begins with \"{v}\"; begin with the strangest fact"));
    }
    if let Some(w) = all.first().and_then(|s| words(s).into_iter().next()).filter(|w| matches!(w.as_str(), "he" | "she" | "it" | "they" | "his" | "her" | "its" | "their")) {
        add(Flaw::Hanging, 0, format!("nobody knows yet what \"{w}\" means; say who or what"));
    }
    for (i, s) in all.iter().enumerate() {
        let low = s.to_lowercase().replace('\u{2019}', "'");
        if let Some(p) = WORN_OUT.iter().find(|p| low.contains(*p)) {
            add(Flaw::WornOut, i, format!("\"{p}\" is a worn-out phrase; say it in another way"));
        }
        let hard = difficult(s);
        if hard.len() > 1 {
            add(Flaw::Bookish, i, format!("say it as you would tell a friend, without {}", hard.join(", ")));
        }
    }
    same_start(all, &mut add);
    echo(title, all, &mut add);
    twice(all, &mut add);
    for i in (0..all.len().saturating_sub(4)).step_by(5) {
        let n: Vec<usize> = all[i..i + 5].iter().map(|s| words(s).len()).collect();
        if n.iter().max().zip(n.iter().min()).is_some_and(|(a, b)| a - b <= 1) {
            add(Flaw::Monotone, i + 2, "five sentences in a row are equally long; make this one very short".into());
        }
    }
    if let Some(s) = all.last().filter(|s| LESSONS.iter().any(|l| s.to_lowercase().starts_with(l))) {
        add(Flaw::Lecture, all.len() - 1, format!("\"{s}\" is a lesson; end with a short, dry joke about this story"));
    }
    out.sort_by_key(|f| (f.at, f.flaw));
    out
}

/// The third one of a row is the one to change.
fn same_start(all: &[String], add: &mut impl FnMut(Flaw, usize, String)) {
    // "the" alone is hardly heard: "The truck", "The birds" are different beginnings
    let start = |s: &String| {
        let w = words(s);
        let n = if w.first().is_some_and(|w| matches!(w.as_str(), "the" | "a" | "an")) { 2 } else { 1 };
        w.into_iter().take(n).collect::<Vec<_>>().join(" ")
    };
    let first: Vec<String> = all.iter().map(start).collect();
    let mut row = 1;
    for i in 1..first.len() {
        row = if first[i] == first[i - 1] { row + 1 } else { 1 };
        if row == 3 {
            add(Flaw::SameStart, i, format!("{row} sentences in a row begin with \"{}\"; begin this one with something else", first[i]));
            row = 1;
        }
    }
}

const SMALL: [&str; 15] = ["more", "from", "with", "that", "they", "them", "their", "were", "have", "into", "this", "then", "than", "when", "what"];

/// "thirty people" is the same as "30 people".
fn digits(w: String) -> String {
    const TENS: [&str; 9] = ["ten", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    TENS.iter().position(|t| *t == w).map_or(w, |i| ((i + 1) * 10).to_string())
}

/// "She danced for a week without any music" after "Frau Troffea danced for a week without
/// musical accompaniment". The last sentence may come back to the beginning.
fn twice(all: &[String], add: &mut impl FnMut(Flaw, usize, String)) {
    let strong = |s: &String| -> BTreeSet<String> { words(s).into_iter().map(digits).filter(|w| (w.len() > 3 && !SMALL.contains(&w.as_str())) || (w.len() == 2 && w.parse::<u32>().is_ok_and(|n| n > 9))).map(|w| w.chars().take(4).collect()).collect() };
    let said: Vec<BTreeSet<String>> = all.iter().map(strong).collect();
    for i in 1..said.len().saturating_sub(1) {
        let same = |j: &usize| {
            let (a, b) = (&said[i], &said[*j]);
            let both = a.intersection(b).count();
            // close together, three words may be a joke: "You fall. You climb out. You fall into the next hole."
            both > if i - j < 4 { 3 } else { 2 } && both * 4 >= a.len().min(b.len()) * 3
        };
        if let Some(j) = (0..i).find(same) {
            add(Flaw::Twice, i, format!("sentence {} says the same; make this one a dry remark, or leave it out", j + 1));
        }
    }
}

/// "extreme exhaustion" twice within four sentences. What the story is about may come often.
fn echo(title: &str, all: &[String], add: &mut impl FnMut(Flaw, usize, String)) {
    let title = words(title);
    let pairs = |s: &String| -> BTreeSet<String> {
        let w: Vec<&str> = s.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).collect();
        let strong = |w: &&str| w.len() > 4 && w.starts_with(char::is_lowercase) && !title.contains(&w.to_string());
        w.windows(2).filter(|p| p.iter().all(strong)).map(|p| p.join(" ")).collect()
    };
    let said: Vec<BTreeSet<String>> = all.iter().map(pairs).collect();
    for i in 1..said.len() {
        let near = |p: &&String| said[i.saturating_sub(3)..i].iter().any(|s| s.contains(*p));
        let rare = |p: &&String| p.split(' ').all(|w| all.iter().filter(|s| words(s).iter().any(|x| x == w)).count() == 2);
        if let Some(p) = said[i].iter().find(|p| near(p) && rare(p)) {
            add(Flaw::Echo, i, format!("\"{p}\" was said just before; use other words"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn story(t: &[&str]) -> Vec<Flaw> {
        find("The War Australia Lost to Birds", &t.iter().map(|s| s.to_string()).collect::<Vec<_>>()).into_iter().map(|f| f.flaw).collect()
    }

    #[test]
    fn a_story_does_not_clear_its_throat() {
        assert_eq!(story(&["There was a big problem in the old city."]), [Flaw::SlowStart]);
        for good in ["In 1932, Australia went to war with birds.", "The winner of this race was running on rat poison.", "A government paid people to kill rats."] {
            assert_eq!(story(&[good]), [], "{good}");
        }
    }

    #[test]
    fn what_it_is_about_may_come_often() {
        assert_eq!(story(&["A man sells tomato pills.", "Everybody wants tomato pills.", "Then a rival sells tomato pills too."]), []);
        assert_eq!(story(&["Dancers died of extreme exhaustion.", "Nobody cured extreme exhaustion."]), [Flaw::Echo]);
    }

    #[test]
    fn the_first_sentence_says_who() {
        assert_eq!(story(&["It was a bad time to live here.", "The river was full of waste."]), [Flaw::Hanging]);
        assert_eq!(story(&["The river was full of waste.", "It was a bad time to live here."]), []);
    }

    #[test]
    fn nothing_is_told_twice() {
        assert_eq!(story(&["Frau Troffea danced for a week without any musical accompaniment.", "She danced for a week without any music.", "So in 1518 the birds stayed quiet."]), [Flaw::Twice]);
        assert_eq!(story(&["So the city banned dancing in public.", "Saint Vitus was angry.", "They wore red shoes.", "People prayed for help.", "The council banned public dancing.", "Nobody listened."]), [Flaw::Twice]);
        let more = ["Within days, 30 people were dancing alone.", "By August, the group grew to 400.", "They were sweating.", "Nobody knew why.", "Within days, more than thirty people joined her.", "The council was confused."];
        assert_eq!(story(&more), [Flaw::Twice]);
        assert_eq!(story(&["The army sent two guns and 10,000 bullets.", "The emus ran.", "The guns jammed.", "Nobody was hurt.", "Then they had used 9,860 bullets."]), [], "a number is one word");
        assert_eq!(story(&["Australia went to war with birds.", "The birds had no idea.", "So Australia went to war with birds."]), [], "a joke may come back to the beginning");
    }

    #[test]
    fn a_good_story_has_nothing() {
        let t = ["In 1932, Australia went to war with birds.", "The birds won.", "Farmers asked for something reasonable.", "Machine guns.", "They sent Major Meredith, two guns, and 10,000 bullets.", "That is how sure they were.", "The emus did not surrender.", "Nobody has asked the birds for a rematch."];
        assert_eq!(story(&t), []);
    }

    #[test]
    fn sees_what_a_machine_does() {
        let t = ["In 1518, nobody could stop dancing.", "Little did they know.", "They suffered from extreme exhaustion.", "They collapsed from extreme exhaustion.", "They accommodated the uncontrollably moving people.", "Music was no help.", "Some historians disagree.", "So next time, sit down."];
        assert_eq!(story(&t), [Flaw::WornOut, Flaw::Echo, Flaw::SameStart, Flaw::Bookish, Flaw::Lecture]);
    }

    #[test]
    fn a_row_of_the_same_people_is_a_list() {
        assert_eq!(story(&["Birds came.", "They ate the wheat.", "They won the war.", "They went home."]), [Flaw::SameStart]);
        assert_eq!(story(&["The emus came.", "The emus ate the wheat.", "The emus won the war."]), [Flaw::SameStart]);
        assert_eq!(story(&["The truck came.", "The ride was rough.", "The gun jammed.", "The men went home."]), []);
    }

    #[test]
    fn five_equal_sentences_are_a_lullaby() {
        let t = ["In 1932 birds came to town.", "The farmers saw them and ran.", "A soldier took his big gun.", "Some birds ate all the wheat.", "One truck broke on the road."];
        assert_eq!(story(&t), [Flaw::Monotone]);
    }

    #[test]
    fn short_texts_do_not_break_it() {
        assert!(find("", &[]).is_empty());
        for n in 1..9 {
            find("x", &vec!["Hm.".to_string(); n]);
        }
    }
}
