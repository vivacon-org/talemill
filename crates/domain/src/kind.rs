//! Kinds of video: what happens on the screen, not how it is drawn. A kind is a
//! small file (packs/kinds/*.toml) with the rules for the writer; "play" names
//! the way it is staged (see play.rs), so most new kinds need no code.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Kind {
    /// The file name; not written into the file.
    pub id: String,
    pub name: String,
    /// One sentence for the person who chooses.
    pub about: String,
    pub good_for: String,
    /// "story", "versus", "talk", "chat", "quiz" or "photos".
    pub play: String,
    /// "needed": everything comes from looked-up sources.
    /// "many": the same, but from several articles that belong to one theme;
    /// "any": one article if there is one with this name, otherwise several.
    /// "none": a joke or a made-up talk that must not claim anything as true;
    /// "computed": numbers and words come from the physics engine, not from a writer.
    pub facts: String,
    /// Fewest and most words of the narration.
    pub words: (usize, usize),
    pub scenes: (usize, usize),
    /// What the payment rules of the platforms mean for this kind.
    pub pay: String,
    /// Topics to start with.
    pub topics: Vec<String>,
    /// What stands in the empty idea box.
    pub hint: String,
    /// The writer: who it is, what it must do, and the start of a good answer.
    pub system: String,
    pub rules: String,
    pub example: String,
    /// The ways of telling that fit (domain/variety.rs). They take turns; empty = the rules
    /// above say how it is told.
    pub shapes: Vec<String>,
}

impl Default for Kind {
    fn default() -> Self {
        Self {
            id: "story".into(),
            name: "Told story".into(),
            about: String::new(),
            good_for: String::new(),
            play: "story".into(),
            facts: "needed".into(),
            words: (150, 250),
            scenes: (6, 12),
            pay: String::new(),
            topics: vec![],
            hint: String::new(),
            system: String::new(),
            rules: String::new(),
            example: String::new(),
            shapes: vec![],
        }
    }
}

impl Kind {
    /// Nothing in it is claimed to be true.
    pub fn fun(&self) -> bool {
        self.facts == "none"
    }
    /// No writer is needed: code works out what happens and tells it.
    pub fn computed(&self) -> bool {
        self.facts == "computed"
    }
}
