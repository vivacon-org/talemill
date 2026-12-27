//! What everybody who works with the studio shares. The database is the one place where it is:
//! channels, topics, videos as text, subtitles, notes, choices, and who did what. The port
//! [`crate::ports::Library`] keeps it; migrations/ has the tables, docs/DATABASE.md the rules.
use crate::channel::Channel;
use serde::{Deserialize, Serialize};

/// A video as it is written down.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Written {
    pub channel: String,
    pub slug: String,
    pub title: String,
    /// The whole script (docs/SCRIPT-FORMAT.md).
    pub script: String,
    /// Goes up with every change, so that two people do not write over each other.
    pub version: u64,
    /// Seconds since 1970; 0 = now, when it is saved.
    pub changed_at: u64,
}

/// What somebody hears who was not the first to save.
pub const OTHERS: &str = "somebody else changed this video in the meantime, so your last change was not saved";

/// What became of a topic.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Nobody has told it yet, or not in this channel.
    #[default]
    Open,
    /// There is a video about it.
    Made,
    /// Nobody wants it.
    Dropped,
}

/// Something to make a video about, and the spirit to tell it in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Topic {
    #[serde(skip_serializing_if = "none")]
    pub id: u64,
    /// The way of telling that fits (packs/kinds). Every way has one channel: that one shows it.
    pub kind: String,
    /// The name of an article, a situation, or an experiment: what the writer gets.
    pub topic: String,
    /// Why anybody would watch it.
    pub hook: String,
    /// How it should feel: the angle, the joke, the mood.
    pub spirit: String,
    /// Who brought it: the name of a channel that is gone, "found", "team", "research".
    pub origin: String,
    /// The country whose people it is for, as "AU"; empty = everybody.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub country: String,
    /// A story that is made up: nobody looks for an article about it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub invented: bool,
    pub state: State,
    /// "channel/video", when it was made.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub video: String,
    /// It was a video once, and its script is kept: it can be made again without a writer.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub script: String,
}

fn none(n: &u64) -> bool {
    *n == 0
}

/// A channel that was removed: enough to begin it again one day, and no films.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Past {
    pub channel: Channel,
    /// So many videos it had; their topics and scripts are among the topics.
    pub videos: usize,
    /// "2026-12-26"; empty = today.
    pub removed_on: String,
    pub why: String,
}

/// Something that somebody did in the studio.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deed {
    /// Seconds since 1970.
    pub at: u64,
    /// The name that somebody typed in on the page; empty = not known.
    pub who: String,
    /// "changed the story".
    pub what: String,
    pub channel: String,
    /// The video, or what else it was done to.
    pub thing: String,
    /// So often, one time after the other.
    pub times: u32,
}

/// Small things that need no table of their own; each is a name and a value as JSON.
pub mod records {
    /// Looks that somebody made on the page.
    pub const STYLES: &str = "style";
    /// Who made a real picture, and why it is free.
    pub const PICTURES: &str = "picture";
    /// What was chosen on the page Plug-ins; it wins over studio.toml. Never a key.
    pub const SETTINGS: &str = "setting";
    /// Since when a channel or a style is in the archive.
    pub const AWAY_CHANNELS: &str = "away-channels";
    pub const AWAY_STYLES: &str = "away-styles";
}
