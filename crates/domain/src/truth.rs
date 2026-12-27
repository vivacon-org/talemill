//! Must a video be true? The user decides it for every video. A story that nobody could prove is
//! no mistake as long as everybody can see that it is invented, so the header of its script says
//! "own: fiction", and from there the checks, the payment rules and the description know it.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Truth {
    /// Every sentence comes from a source. Without a source there is no video.
    #[default]
    Only,
    /// True when something is found. Otherwise the story is invented, and nothing stops.
    Found,
    /// Nobody looks anything up.
    Invented,
}

/// (choice, word for the command line, name, what it means)
pub const TRUTHS: [(Truth, &str, &str, &str); 3] = [
    (Truth::Only, "only", "Only true", "I look it up and check every sentence. If I find no source, I stop and tell you."),
    (Truth::Found, "found", "True if I find it", "I look it up first. If I find nothing, I invent the story and go on."),
    (Truth::Invented, "invented", "Invented", "Superpowers, aliens, a person with an IQ of 500. I look nothing up and make it all up."),
];

/// What stands behind "own:" in the script of an invented story, and in that of a joke.
pub const FICTION: &str = "fiction";
pub const FUN: &str = "fun";

/// Does a script with this behind "own:" need no source, because it claims nothing?
pub fn claims_nothing(own: &str) -> bool {
    matches!(own, FUN | FICTION)
}

impl std::str::FromStr for Truth {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let all = TRUTHS.map(|t| t.1).join(", ");
        TRUTHS.iter().find(|t| t.1 == s.trim().to_lowercase()).map(|t| t.0).ok_or(format!("choose one of: {all}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_the_same_everywhere() {
        for (t, word, ..) in TRUTHS {
            assert_eq!(word.parse(), Ok(t));
        }
        assert!("maybe".parse::<Truth>().unwrap_err().contains("only, found, invented"));
        assert_eq!(Truth::default(), Truth::Only, "nobody gets an invented story without asking for it");
    }
}
