//! Kinds of video: what happens on the screen, not how it is drawn. A kind is a
//! small file (packs/kinds/*.toml) with the rules for the writer; "play" names
//! the way it is staged (see play.rs), so most new kinds need no code.
use crate::review::plain;
use crate::truth::{FICTION, FUN, Truth};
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
    /// "computed": numbers and words come from the physics engine, not from a writer;
    /// "invented": a story that is made up from the beginning to the end (packs/tales).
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
    /// The same way for an invented story, with rules of its own (packs/tales/*.toml). None: this
    /// way only tells what is true, or it is a joke anyway.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tale: Option<Box<Kind>>,
    /// What the user decided for the video that is made now.
    #[serde(skip)]
    pub truth: Truth,
    /// It begins without a hook (domain/hook.rs).
    #[serde(skip)]
    pub calm: bool,
    /// What keeps people in it (domain/tension.rs); "" = the studio chooses.
    #[serde(skip)]
    pub tension: String,
    /// Which part of one long story it is, from 1, and of how many; (0, 0) = it is the whole story.
    #[serde(skip)]
    pub part: (usize, usize),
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
            tale: None,
            truth: Truth::Only,
            calm: false,
            tension: String::new(),
            part: (0, 0),
        }
    }
}

impl Kind {
    /// Nothing in it is claimed to be true: a joke, or an invented story.
    pub fn fun(&self) -> bool {
        self.facts == "none" || self.invented()
    }
    /// It is made up. Unlike a joke it has events, names and numbers of its own.
    pub fn invented(&self) -> bool {
        self.facts == "invented"
    }
    /// What the header of its scripts says behind "own:"; "" = it needs sources.
    pub fn own(&self) -> &'static str {
        if self.invented() { FICTION } else if self.fun() { FUN } else { "" }
    }
    /// This way of telling for one video, as the user wants it.
    pub fn with(&self, truth: Truth) -> Kind {
        match (truth, &self.tale) {
            (Truth::Invented, Some(t)) => Kind { truth, calm: self.calm, tension: self.tension.clone(), ..(**t).clone() },
            _ => Kind { truth, ..self.clone() },
        }
    }
    /// The same without a hook, or with one. An invented story in its place begins in the same way.
    pub fn calm(mut self, calm: bool) -> Kind {
        self.calm = calm;
        self.tale = self.tale.map(|t| Box::new(t.calm(calm)));
        self
    }
    /// The same with these tools that keep people in it: "knows, falls", "none", or "" for any.
    pub fn tension(mut self, wanted: &str) -> Kind {
        self.tension = crate::tension::read(wanted);
        self.tale = self.tale.map(|t| Box::new(t.tension(wanted)));
        self
    }
    /// One part of a long story. Only the first one opens the video and only the last one ends it, so
    /// those between them have no hook, no last joke and no shape of their own.
    pub fn part(mut self, at: usize, of: usize) -> Kind {
        self.part = (at, of);
        self.shapes.clear();
        let calm = self.calm || self.goes_on();
        self.tension(crate::tension::NONE).calm(calm)
    }
    /// The viewer is in the middle of the story when it begins.
    pub fn goes_on(&self) -> bool {
        self.part.0 > 1
    }
    /// The story is not over when it ends.
    pub fn stays_open(&self) -> bool {
        self.part.0 < self.part.1
    }
    /// It tells several things that belong to one theme, never one story from its beginning to its end.
    pub fn many(&self) -> bool {
        matches!(self.facts.as_str(), "many" | "any")
    }
    /// How the story is told when nothing is found about it; None = then there is no story.
    pub fn instead(&self) -> Option<&Kind> {
        self.tale.as_deref().filter(|_| self.truth == Truth::Found)
    }
    /// No writer is needed: code works out what happens and tells it.
    pub fn computed(&self) -> bool {
        self.facts == "computed"
    }
    /// The words with which every video of this kind begins: people know it by them, so no hook
    /// takes them away, and they are no habit. "" = every beginning is fine.
    pub fn opens(&self) -> &'static str {
        if self.id == "you-are-there" && !self.goes_on() { "You wake up" } else { "" }
    }
    /// Does this first sentence belong to this kind?
    pub fn begins(&self, first: &str) -> bool {
        plain(first).starts_with(&plain(self.opens()))
    }
    /// Is it open how a video begins, and how it ends? In a talk, a chat or a quiz the form says it.
    pub fn free(&self) -> (bool, bool) {
        let told = self.play == "story" && !self.computed();
        (told && self.opens().is_empty() && !self.goes_on(), told && !self.stays_open())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_keeps_its_own_beginning() {
        let (story, you) = (Kind::default(), Kind { id: "you-are-there".into(), ..Default::default() });
        assert!(story.begins("A man runs.") && you.begins("You wake up as a baker.") && you.begins("\"You wake up.\""));
        assert!(!you.begins("Ancient Egyptians judged dough by hand.") && !you.begins(""));
        let talk = Kind { play: "talk".into(), ..Default::default() };
        assert_eq!((story.free(), you.free(), talk.free()), ((true, true), (false, true), (false, false)));
    }

    #[test]
    fn only_the_first_part_opens_and_only_the_last_one_ends() {
        let part = |at| Kind { shapes: vec!["riddle".into()], ..Default::default() }.part(at, 3);
        assert_eq!([part(1).free(), part(2).free(), part(3).free()], [(true, false), (false, false), (false, true)]);
        assert_eq!([part(1).calm, part(2).calm, part(3).calm], [false, true, true]);
        assert!(part(2).shapes.is_empty() && !Kind::default().goes_on() && !Kind::default().stays_open());
        // the viewer wakes up once
        let you = Kind { id: "you-are-there".into(), ..Default::default() };
        assert_eq!([you.clone().part(1, 3).opens(), you.part(2, 3).opens()], ["You wake up", ""]);
    }
}
