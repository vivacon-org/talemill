//! What the browser and the server say to each other. Both are built from these
//! types, so they cannot misunderstand one another.
use serde::{Deserialize, Serialize};
pub use studio_domain as domain;
pub use studio_domain::archive::{Archive, Item, What};
pub use studio_domain::album::{MOST, Page, TONGUES};
use studio_domain::channel::Channel;
use studio_domain::earning::Note;
use studio_domain::kind::Kind;
use studio_domain::plan::{Ready, Wish};
use studio_domain::ports::{Choice, Picture};
pub use studio_domain::ledger::{Job, Mark, NewPost, Numbers, Post, Step};
pub use studio_domain::library::{Deed, Past, State, Topic};
pub use studio_domain::ports::{Field, Part, Plug};
use studio_domain::script::Script;
use studio_domain::length::SHORT_ENDS;
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_domain::style::Style;
use studio_domain::truth::Truth;

/// Everything there is to choose from; loaded once.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Boot {
    /// Without those in the archive.
    pub channels: Vec<Channel>,
    /// All of them: older videos need the names. What is in the archive is not offered.
    pub styles: Vec<Style>,
    #[serde(default)]
    pub archive: Archive,
    /// Ways of telling: told story, side by side, conversation... Each has one channel.
    pub kinds: Vec<Kind>,
    /// The ways that have no channel yet.
    #[serde(default)]
    pub free: Vec<String>,
    pub voices: Vec<Choice>,
    pub tunes: Vec<Choice>,
    pub sounds: Vec<String>,
    /// Named characters: name -> (kind, arguments).
    pub cast: std::collections::BTreeMap<String, (String, studio_domain::script::Args)>,
    /// Drawn things and emoji-like icons.
    pub things: Vec<String>,
    pub icons: Vec<String>,
    /// A writer (local AI) is set up.
    pub writer: bool,
    /// Real pictures can be looked for.
    pub pictures: bool,
}

/// One video in the list of a channel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub slug: String,
    pub title: String,
    pub series: String,
    pub kind: String,
    pub style: String,
    /// The format it has: "tall" or "wide".
    #[serde(default)]
    pub format: String,
    /// It brings people to this long video: a teaser, or one of its chapters.
    #[serde(default)]
    pub full: String,
    /// Finished films: "tall", "wide". An older video can have both.
    pub ready: Vec<String>,
    /// Changed after the last finished video.
    pub stale: bool,
    pub score: Option<f32>,
    pub seconds: f32,
    /// Changes when the picture changes, so the browser loads it again.
    pub stamp: u64,
    /// When its newest film was made, 0 = never. The same script can be made again: the film is a
    /// new one then, and only this tells of it.
    #[serde(default)]
    pub made: u64,
    pub published: bool,
    /// Why it cannot be opened; empty = it can.
    #[serde(default)]
    pub broken: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Video {
    pub card: Card,
    /// None while it is still being written.
    pub script: Option<Script>,
    /// Things a person should check, from the writer.
    pub warnings: Vec<String>,
    /// Who saves says which version they changed, so that nobody writes over somebody else.
    #[serde(default)]
    pub version: u64,
}

/// Two steps of a job by which the page knows what the writer is doing before there are words.
pub const FACTS: &str = "Finding facts";
pub const STORY: &str = "Writing the story";

/// The words of a video that many people watched, and how many other stories somebody wants.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Study {
    pub words: String,
    pub many: usize,
}

/// What the user asks for on the first page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    pub channel: String,
    /// The way of telling for this one video; "" = the one of the channel.
    pub kind: String,
    /// The idea, or the title of an own story.
    pub idea: String,
    /// The user's own words; empty = let the writer write.
    pub text: String,
    /// The user's own pictures, in the order in which they are seen; the video is made of them.
    pub pictures: Vec<Page>,
    /// The language in which it is told ("" = English), as in domain::album::TONGUES.
    pub language: String,
    /// Whether the words stand in the picture while they are said: "on", "off", or "" = as usual for its format.
    pub captions: String,
    /// Only with pictures: who made them.
    pub credit: String,
    /// The topic of the list that it is about, and how it should feel; 0 and "" = none.
    pub topic: u64,
    pub spirit: String,
    /// Must it be true?
    pub truth: Truth,
    /// What the user decided while planning.
    pub wish: Wish,
    pub style: String,
    pub voice: String,
    pub music: String,
    /// It begins calmly, without a hook in the first ten seconds.
    pub calm: bool,
    /// What keeps people in it: "knows, thing, falls", "none"; "" = the studio chooses.
    pub tension: String,
    /// Only a long video: it tells several stories that belong to the idea, one after the other. Without
    /// it the whole video tells one story, the one that was asked for.
    pub several: bool,
    /// Only a long video, and only when the user wants them: also a teaser for it, and a Short from
    /// every one of several stories.
    pub teaser: bool,
    /// How the teaser stops (domain::teaser::ENDS); "" = the writer chooses.
    pub teaser_end: String,
    pub shorts: bool,
    /// "short", "quick" or "long" (see domain::length).
    pub length: String,
    /// Stop before the video is made, so that the user can look first.
    pub look_first: bool,
    /// Set by the server: the file name, and "nothing in it is claimed to be true".
    pub slug: String,
    pub fun: bool,
    /// Set by the server: code tells it, no writer is needed.
    pub computed: bool,
    /// Set by the server: the chapters that are written already.
    pub ready: Vec<Ready>,
}

impl Order {
    /// Made of chapters. Own words are always one video.
    pub fn is_long(&self) -> bool {
        self.length == "long" && self.text.trim().is_empty() && self.pictures.is_empty()
    }
    /// What it will be, before there is a script (domain::length::format).
    pub fn format(&self) -> Aspect {
        let seconds = self.text.split_whitespace().count() as f32 / 2.8;
        if self.is_long() || seconds > SHORT_ENDS { Aspect::Wide } else { Aspect::Tall }
    }
}

/// A script with every moment worked out; "key" opens its pictures and sound.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub key: String,
    pub board: Storyboard,
    /// Mistakes in the script, in plain words.
    pub mistakes: Vec<String>,
    /// The finished video is not made from this.
    pub stale: bool,
    /// For every scene of the script: how many scenes and words it brings.
    pub parts: Vec<(usize, usize)>,
    /// The version of the script that is saved now.
    #[serde(default)]
    pub version: u64,
}

/// One line of the quality check.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub ok: bool,
    pub text: String,
    pub value: String,
    /// Where to look, in seconds.
    pub at: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub score: f32,
    pub findings: Vec<Finding>,
    /// What the payment rules of the platforms say about it.
    #[serde(default)]
    pub earning: Vec<Note>,
    /// What the studio corrected by itself before drawing.
    #[serde(default)]
    pub improved: Vec<String>,
    /// Every measurement of the finished films, as a table to read; empty until they are made.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub measured: String,
}

/// A real picture that is kept in the studio.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub file: String,
    /// Who made it and why it is free.
    pub credit: String,
    pub about: Picture,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Rewrite {
    pub sentence: String,
    pub how: String,
    pub around: String,
}

/// Something under the mouse: name and place in the full-size picture.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub id: String,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// A video in another language.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Subtitles {
    /// As in domain::subtitle::LANGUAGES.
    pub code: String,
    pub lines: Vec<SubLine>,
    /// Lines that are not translated yet.
    pub open: usize,
    /// A tall video with these words in the picture is there; "old" = something changed since.
    pub video: bool,
    pub old: bool,
    /// When that video was made, 0 = never.
    #[serde(default)]
    pub made: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SubLine {
    /// "title", "about", or empty for what is said.
    pub what: String,
    pub en: String,
    pub to: String,
    /// The user wrote it.
    pub own: bool,
    pub start: f32,
    /// What the checks found.
    pub mistakes: Vec<String>,
}

/// The user's own words for a line.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewLine {
    pub en: String,
    pub to: String,
}

/// Who shall do a part, or a new value for a setting.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Choose {
    pub value: String,
}