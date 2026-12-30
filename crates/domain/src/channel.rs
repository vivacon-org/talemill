//! A channel: one way of telling, one look, one voice. Every way (packs/kinds) has one channel;
//! videos live inside it, and its topics wait beside it (domain/library.rs).
use serde::{Deserialize, Serialize};

/// A topic somebody could make a video about, and why anybody would watch it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Idea {
    pub topic: String,
    pub hook: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Channel {
    /// Its name in addresses and folders; not written into the settings.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    /// @name, shown small in the corner of every video when "show_handle" is on.
    pub handle: String,
    pub show_handle: bool,
    /// What the channel is about; the writer reads this.
    pub about: String,
    /// How it talks; the writer reads this too.
    pub tone: String,
    /// Kinds of stories; ideas are looked for here.
    pub topics: Vec<String>,
    /// The face of the channel: a character of the studio, and the colour behind it.
    pub face: String,
    pub color: String,
    pub style: String,
    /// Other looks that take turns with "style", so that the videos do not look alike.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<String>,
    /// Its way of telling (packs/kinds). No other channel has the same.
    pub kind: String,
    pub voice: String,
    pub speed: f32,
    /// How new videos begin, unless the order says something else: the language they are told in ("" = English),
    /// and whether the words stand in the picture ("on", "off", "" = in tall videos only).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub captions: String,
    /// Moods of music that fit; empty = all.
    pub music: Vec<String>,
    /// Languages every new video gets subtitles in (domain::subtitle).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subtitles: Vec<String>,
    /// Added to the end of every description.
    pub footer: String,
    pub tags: String,
}

impl Channel {
    /// Only these looks. When the main one is not among them, the next one takes its place.
    pub fn keep_looks(&mut self, ok: impl Fn(&str) -> bool) {
        self.looks.retain(|l| ok(l));
        if !ok(&self.style) && !self.looks.is_empty() {
            self.style = self.looks.remove(0);
        }
    }
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "My channel".into(),
            handle: String::new(),
            show_handle: false,
            about: String::new(),
            tone: "a dry, clever friend telling a story in a bar: short sentences, simple words, deadpan jokes".into(),
            topics: vec![],
            face: "you".into(),
            color: "ffc93c".into(),
            style: "sticker".into(),
            looks: vec![],
            kind: "story".into(),
            voice: "am_michael".into(),
            speed: 1.12,
            language: String::new(),
            captions: String::new(),
            music: vec![],
            subtitles: vec![],
            footer: String::new(),
            tags: String::new(),
        }
    }
}
