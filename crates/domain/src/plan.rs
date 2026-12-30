//! Planning a story together with the user, before a word of it is written: which
//! facts are worth telling, how it opens and in which order it goes.
use crate::stage::{bare, split_sentences};
use serde::{Deserialize, Serialize};

/// A sentence of a source.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub text: String,
    /// The name of the article.
    pub from: String,
    /// One of the best: chosen from the start.
    pub strong: bool,
}

/// What was found about an idea.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    /// (name, address) of the articles.
    pub pages: Vec<(String, String)>,
    pub facts: Vec<Fact>,
}

/// Proposals of the writer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Thoughts {
    pub openings: Vec<String>,
    pub points: Vec<String>,
}

/// What the user decided. Empty = the writer decides alone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wish {
    /// Names of the articles to use.
    pub pages: Vec<String>,
    pub facts: Vec<String>,
    /// Things the user knows; nobody checked them.
    pub own: Vec<String>,
    /// The first sentence, word for word.
    pub opening: String,
    pub points: Vec<String>,
}

/// A chapter of a long video that is written: whoever begins again goes on after it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ready {
    /// Its name in the channel; "" = it is no video of its own.
    pub slug: String,
    /// What it was to be about.
    pub topic: String,
    /// The line with the people who are in all chapters.
    pub who: String,
    /// The script itself, as it is printed: nobody finds it anywhere else.
    pub script: String,
    /// All parts of the one story it belongs to, "name | what happens"; empty = a story of its own.
    pub plan: Vec<String>,
}

const SURPRISE: &[&str] = &[
    "first", "only", "never", "largest", "smallest", "biggest", "fastest", "oldest", "longest", "highest", "secret", "secretly", "accidentally", "accident", "stolen", "stole", "banned", "failed", "refused", "mistake", "wrong", "strange", "unusual", "surprise", "famous", "died", "killed", "lost", "found", "discovered", "invented", "world", "million", "billion",
    "instead", "despite", "although", "however", "because", "myth", "legend", "rumor", "record", "won", "paid", "sold", "bought", "sued", "court", "exploded", "escaped", "hidden", "buried", "destroyed", "survived", "twice", "nobody", "impossible",
];
/// A sentence that starts like this needs the one before it.
const LEANS: &[&str] = &["he", "she", "it", "they", "this", "these", "those", "his", "her", "their", "its", "such", "both", "another", "also", "then", "however", "similarly", "in", "but"];

/// The sentences of the articles that are most worth telling, in the order of the articles.
pub fn pick(pages: &[(String, String)], most: usize) -> Vec<Fact> {
    let mut all: Vec<(f32, usize, Fact)> = vec![];
    for (p, (name, text)) in pages.iter().enumerate() {
        for par in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('=')) {
            for s in split_sentences(par) {
                let words: Vec<String> = s.split_whitespace().map(bare).collect();
                let letters = s.chars().filter(|c| c.is_alphabetic()).count();
                let odd = s.chars().filter(|c| c.is_alphabetic() && !c.is_ascii()).count();
                if !(7..=62).contains(&words.len()) || odd * 8 > letters || s.contains("ISBN") || s.contains("http") || !s.ends_with(['.', '!', '"']) || !s.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit() || c == '"') {
                    continue;
                }
                let numbers = words.iter().filter(|w| w.chars().any(|c| c.is_ascii_digit())).count().min(2) as f32;
                let wow = words.iter().filter(|w| SURPRISE.contains(&w.as_str())).count().min(3) as f32;
                let mut score = numbers * 1.2 + wow * 1.3 - (words.len() as f32 - 17.0).abs() * 0.03;
                score += if s.contains('"') { 0.6 } else { 0.0 };
                score -= if words.first().is_some_and(|w| LEANS.contains(&w.as_str())) { 0.8 } else { 0.0 };
                score -= s.matches(['(', ';', ':']).count() as f32 * 0.4;
                // the first article is the one that fits best
                score -= p as f32 * 0.7;
                all.push((score, all.len(), Fact { text: s, from: name.clone(), strong: false }));
            }
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    all.dedup_by(|a, b| a.2.text == b.2.text);
    all.truncate(most);
    for (i, x) in all.iter_mut().enumerate() {
        x.2.strong = i < 9;
    }
    all.sort_by_key(|x| x.1);
    all.into_iter().map(|x| x.2).collect()
}

impl Wish {
    pub fn is_empty(&self) -> bool {
        self.facts.is_empty() && self.own.is_empty() && self.opening.trim().is_empty() && self.points.is_empty()
    }
    /// The plan, as the writer has to read it.
    pub fn ask(&self) -> String {
        let list = |l: &[String]| l.iter().map(|x| format!("- {}\n", x.trim())).collect::<String>();
        let mut out = String::new();
        if !self.facts.is_empty() || !self.own.is_empty() {
            out += &format!("\nTHE FACTS THAT MUST BE TOLD (the others only help you to understand)\n{}{}", list(&self.facts), list(&self.own));
        }
        if !self.opening.trim().is_empty() {
            out += &format!("\nTHE FIRST SENTENCE OF SCENE 1, word for word: {}\n", self.opening.trim());
        }
        if !self.points.is_empty() {
            let points: String = self.points.iter().enumerate().map(|(i, p)| format!("{}. {}\n", i + 1, p.trim())).collect();
            out += &format!("\nTHE ORDER OF THE STORY: one or two scenes for each point, no other points\n{points}");
        }
        out
    }
}

/// Makes sure that a story opens with the sentence the user chose.
pub fn open_with(outline: &str, opening: &str) -> String {
    let opening = opening.trim();
    let Some((head, body)) = outline.split_once("\n---").filter(|_| !opening.is_empty()) else { return outline.into() };
    let mut done = false;
    let lines: Vec<String> = body.lines().map(|l| {
        let t = l.trim();
        if done || t.is_empty() || t.starts_with('[') || t.starts_with("---") {
            return l.to_string();
        }
        done = true;
        // "MIA (smug): words" keeps its name
        let (who, said) = t.split_once(": ").filter(|x| x.0.len() < 26 && x.0.starts_with(|c: char| c.is_uppercase()) && x.0.split(' ').next().is_some_and(|n| n == n.to_uppercase())).map_or(("", t), |x| x);
        let said = split_sentences(said);
        let same = |a: &str, b: &str| a.split_whitespace().map(bare).eq(b.split_whitespace().map(bare));
        // the writer may have cut the sentence in two, or left it out
        let skip = (1..=said.len().min(3)).find(|n| same(&said[..*n].join(" "), opening)).unwrap_or(1);
        let rest = said[skip..].join(" ");
        format!("{}{}{}", if who.is_empty() { String::new() } else { format!("{who}: ") }, opening, if rest.is_empty() { rest } else { format!(" {rest}") })
    }).collect();
    format!("{head}\n---{}", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_what_is_worth_telling() {
        let text = "Pickles was a dog.\n== Theft ==\nThe World Cup trophy was stolen on 20 March 1966 in London, four months before the tournament. The exhibition had many visitors from different places and it was open in the week. He was called Dave. It was found by a dog named Pickles seven days later, wrapped in newspaper.";
        let f = pick(&[("Pickles".into(), text.into())], 2);
        assert_eq!(f.len(), 2);
        assert!(f[0].text.contains("stolen on 20 March 1966") && f[1].text.contains("wrapped in newspaper"), "{f:?}");
        assert!(f.iter().all(|x| x.strong && x.from == "Pickles"));
    }
    #[test]
    fn opens_as_the_user_wants() {
        let story = "title: T\n---\n[park] you\nA dog found a cup. It was a big cup.\n\n[city] you\nMore.";
        assert_eq!(open_with(story, "Nobody asked the dog."), "title: T\n---\n[park] you\nNobody asked the dog. It was a big cup.\n\n[city] you\nMore.");
        assert_eq!(open_with(story, "A dog found a cup. It was a big cup."), story);
        assert_eq!(open_with(story, ""), story);
        assert!(open_with("title: T\n---\n[park]\nMIA (smug): Hello you. Bye.", "Where is my cup?").contains("MIA (smug): Where is my cup? Bye."));
    }
    #[test]
    fn a_plan_says_everything() {
        let w = Wish { facts: vec!["A".into()], own: vec!["B".into()], opening: "C.".into(), points: vec!["D".into(), "E".into()], ..Default::default() };
        let a = w.ask();
        assert!(["- A\n", "- B\n", "word for word: C.", "1. D\n2. E\n"].iter().all(|x| a.contains(x)), "{a}");
        assert!(Wish::default().is_empty() && Wish::default().ask().is_empty() && !w.is_empty());
    }
}
