//! What a video teaches that many people watched to the end: why they stayed, what they felt step by step,
//! and other stories that pull in the same way. Its words belong to somebody else, so nothing of them is
//! kept, and code throws away every proposal that repeats them.
use crate::library::Topic;
use crate::review::plain;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What the viewer feels at one point, and what a story does there: a rule for any story.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub feels: String,
    pub does: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lesson {
    pub why: Vec<String>,
    pub steps: Vec<Step>,
    /// Other stories; their spirit holds the steps, so whoever tells one of them knows how it must feel.
    pub stories: Vec<Topic>,
}

/// How many stories somebody can ask for.
pub const MANY: [usize; 3] = [3, 5, 8];

/// Fewer words show no pattern.
pub const LEAST: usize = 60;

/// The words as they were spoken: without the times, the "[Music]" and the names of chapters that a
/// page puts between them.
pub fn spoken(pasted: &str) -> String {
    let time = |w: &str| w.contains(':') && w.chars().all(|c| c.is_ascii_digit() || c == ':');
    let mut out = String::new();
    let mut inside = false;
    for w in pasted.split_whitespace() {
        inside |= w.starts_with('[');
        if !inside && !time(w) {
            out += w;
            out.push(' ');
        }
        inside &= !w.trim_end_matches(['.', ',']).ends_with(']');
    }
    out.trim_end().to_string()
}

/// So many words in a row are a copy.
const ROW: usize = 5;

/// Small words say nothing about what it is about.
fn telling(w: &&String) -> bool {
    w.chars().count() > 2 && !["the", "and", "for", "was", "had", "has", "are", "not", "but", "its", "his", "her", "who", "how", "why", "with", "that", "this", "from", "when", "what", "where", "were", "their", "about", "into", "against", "because", "one", "out", "than", "then", "they", "you", "your"].contains(&w.as_str())
}

/// The words of a video, to compare new ideas with them.
pub struct Source {
    rows: BTreeSet<Vec<String>>,
    words: BTreeSet<String>,
    names: BTreeSet<String>,
}

impl Source {
    pub fn of(spoken: &str) -> Self {
        let all = plain(spoken);
        // a big letter in the middle of a sentence; a text without any sentences shows no names
        let mut names = BTreeSet::new();
        let mut begins = true;
        for w in spoken.split_whitespace() {
            let bare: String = w.chars().filter(|c| c.is_alphanumeric()).collect();
            if !begins && bare.chars().count() > 2 && bare.starts_with(char::is_uppercase) && !bare.chars().all(char::is_uppercase) {
                names.insert(bare.to_lowercase());
            }
            begins = w.trim_end_matches(['"', '\'', '\u{201d}']).ends_with(['.', '!', '?', ':']);
        }
        Self { rows: all.windows(ROW).map(<[String]>::to_vec).collect(), words: all.into_iter().collect(), names }
    }
    /// Is it a sentence of the video, or one of its names?
    pub fn takes(&self, text: &str) -> bool {
        let all = plain(text);
        all.windows(ROW).any(|w| self.rows.contains(w)) || all.iter().any(|w| self.names.contains(w))
    }
    /// Is this the same story again? Then almost every word that says something was in the video.
    pub fn tells(&self, topic: &str) -> bool {
        let all = plain(topic);
        let all: Vec<&String> = all.iter().filter(telling).collect();
        let known = all.iter().filter(|w| self.words.contains(**w)).count();
        self.takes(topic) || (!all.is_empty() && known * 4 >= all.len() * 3)
    }
}

/// How a story must feel that pulls like this one, in the words of a topic.
pub fn spirit(steps: &[Step], most: usize) -> String {
    let mut t = String::new();
    for s in steps {
        let next = format!("{}{} ({})", if t.is_empty() { "The viewer feels one after the other: " } else { "; " }, s.feels, s.does);
        if t.len() + next.len() > most {
            break;
        }
        t += &next;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "0:00 In 1932 the army of [Music] Australia fought against birds. 0:12 The soldiers of Major Meredith had two machine guns and lost anyway.";

    #[test]
    fn times_and_music_are_not_spoken() {
        assert_eq!(spoken("0:00 Hello there. [Music] 1:02:03 The [loud music] end."), "Hello there. The end.");
    }

    #[test]
    fn a_proposal_that_repeats_the_video_is_known() {
        let s = Source::of(&spoken(WORDS));
        for bad in ["Birds against the Australia army", "What Meredith did next", "They had two machine guns and lost", "The birds fought soldiers"] {
            assert!(s.tells(bad), "{bad}");
        }
        for good in ["The dentist who counted pigeons", "A lighthouse without a light", "Great Stink"] {
            assert!(!s.tells(good) && !s.takes(good), "{good}");
        }
        assert!(!s.takes("The hero loses against somebody much smaller"), "a rule may use the same small words");
    }

    #[test]
    fn the_steps_fit_into_a_topic() {
        let steps = vec![Step { feels: "wonder".into(), does: "a rule of the world is broken".into() }, Step { feels: "worry".into(), does: "it gets worse".into() }];
        assert_eq!(spirit(&steps, 500), "The viewer feels one after the other: wonder (a rule of the world is broken); worry (it gets worse)");
        assert!(spirit(&steps, 90).ends_with("broken)") && spirit(&[], 90).is_empty());
    }
}
