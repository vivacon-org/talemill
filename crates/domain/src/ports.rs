//! What the core needs from the outside. Each trait is a plug: a crate in
//! plugins/ implements it and crates/cli picks one from studio.toml.
use crate::acting::Manner;
use crate::channel::Channel;
use crate::files::{Source, Stored};
use crate::ledger::{Kept, Numbers, Post};
use crate::library::{Deed, Past, State, Topic, Written};
use crate::storyboard::{Aspect, Storyboard};
use crate::style::Style;
use crate::subtitle::Track;
use anyhow::{Result, bail};
use std::path::Path;

/// Speech for one line, with the time of every word.
#[derive(Debug, Clone, Default)]
pub struct Speech {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    /// (start, end) in seconds, one per space-separated word of the input.
    pub words: Vec<(f32, f32)>,
}

/// A word, and how it sounds. Two words that sound the same are one for somebody who only listens.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Said {
    pub word: String,
    pub sound: String,
    /// A name or a word of another language: whoever listens writes it as it sounds to them, "Owney" as "one".
    pub foreign: bool,
}

/// Something to choose from a list: a voice or a piece of music.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Choice {
    pub id: String,
    pub title: String,
    pub about: String,
    pub tags: Vec<String>,
    pub seconds: u32,
}

/// One job of the studio that a plug-in does, and the plug-ins that can do it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Part {
    /// As in studio.toml: "writer", "translator", "listener"...
    pub id: String,
    pub name: String,
    pub about: String,
    /// The plug-in that does it now; "none" = nobody.
    pub chosen: String,
    /// Can be switched off.
    pub optional: bool,
    pub plugs: Vec<Plug>,
}

/// A plug-in as the user sees it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Plug {
    pub id: String,
    pub name: String,
    pub about: String,
    /// What it is given leaves this computer.
    pub online: bool,
    /// "free", "uses your Claude plan".
    pub cost: String,
    /// What is missing before it can work; empty = ready.
    pub problem: String,
    /// It works, but it could do more: what the button gets then.
    #[serde(default)]
    pub more: String,
    /// It can fetch what is missing by itself: what the button says ("Download, 7 GB").
    pub fetch: String,
    /// How far the fetching is, while it runs.
    pub fetching: String,
    pub fields: Vec<Field>,
}

/// One setting of a plug-in.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Field {
    pub id: String,
    pub name: String,
    pub value: String,
    /// To choose from; empty = any text.
    pub options: Vec<Choice>,
    /// A key: "value" is then never the key, only what is known about it ("saved").
    #[serde(default)]
    pub secret: bool,
    /// Where the user gets this; empty = nothing to get.
    #[serde(default)]
    pub link: String,
}

/// Shows the plug-ins and changes them while the studio runs.
pub trait Plugs: Send + Sync {
    fn parts(&self) -> Vec<Part>;
    /// Gives a part to another plug-in, from now on.
    fn choose(&self, part: &str, plug: &str) -> Result<()>;
    fn set(&self, plug: &str, field: &str, value: &str) -> Result<()>;
    /// Lets the plug-in do something small and says how it went.
    fn test(&self, part: &str, plug: &str) -> Result<String>;
    /// Starts to fetch what the plug-in needs; "parts" shows how far it is.
    fn fetch(&self, plug: &str) -> Result<()>;
}

pub trait Voice: Send + Sync {
    fn name(&self) -> &str;
    fn voices(&self) -> Vec<Choice>;
    fn speak(&self, text: &str, voice: &str, speed: f32) -> Result<Speech>;
    /// The same with feeling. A voice that cannot act says it as always.
    fn act(&self, text: &str, voice: &str, speed: f32, _how: &Manner) -> Result<Speech> {
        self.speak(text, voice, speed)
    }
    /// Partly chance: this voice can say the same sentence a little differently.
    fn varies(&self, _voice: &str) -> bool {
        false
    }
    /// Says it once more; every "take" (1, 2, 3...) is a little different.
    fn again(&self, text: &str, voice: &str, speed: f32, how: &Manner, _take: u32) -> Result<Speech> {
        self.act(text, voice, speed, how)
    }
    /// Every word as this voice says it, with numbers and signs written out, and how it sounds: to compare it
    /// with what was heard. None = the voice does not know; then the letters are compared.
    fn said(&self, _text: &str, _voice: &str) -> Option<Vec<Said>> {
        None
    }
    /// Who speaks today for a voice that a script names; an old name may have a new voice.
    fn today(&self, voice: &str) -> String {
        voice.into()
    }
    /// Nobody needs it for a while: gives back the memory that it can fill again by itself.
    fn rest(&self) {}
}

/// Hears a WAV file and returns the words, to check the voice.
pub trait Listener: Send + Sync {
    /// "language": as in a script ("vi"); "" = English.
    fn transcribe(&self, wav: &Path, language: &str) -> Result<String>;
    /// So often a sentence may be said until it is clear; 1 = it is taken as it comes.
    fn takes(&self) -> u32 {
        1
    }
    /// Nobody needs it for a while: gives back the memory that it can fill again by itself.
    fn rest(&self) {}
}

/// Writes text from a prompt (a local model, or anything else).
pub trait Writer: Send + Sync {
    fn name(&self) -> &str;
    fn write(&self, system: &str, prompt: &str) -> Result<String>;
    /// The same, showing the text while it grows; "seen" answers false to stop.
    fn write_live(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        let t = self.write(system, prompt)?;
        seen(&t);
        Ok(t)
    }
    /// The words that people will hear. A writer with several models gives this to its best one
    /// and leaves the many small questions to the quick ones.
    fn write_well(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.write_live(system, prompt, seen)
    }
    /// Looks at pictures (JPEG, in the order in which the question speaks of them) and writes about them.
    fn look(&self, _system: &str, _prompt: &str, _pictures: &[Vec<u8>], _seen: &dyn Fn(&str) -> bool) -> Result<String> {
        anyhow::bail!("{} cannot look at pictures. Choose another writer under Settings, Plug-ins (Gemini is free and can), or write a line for every picture yourself.", self.name())
    }
    /// Nobody needs it for a while: a model on this computer leaves the memory. The next question
    /// brings it back.
    fn rest(&self) {}
    /// The studio closes: end what this plug-in started.
    fn stop(&self) {}
}

/// Looks up facts for a topic.
pub trait FactSource: Send + Sync {
    /// Returns (title, url, plain text) for the best matches.
    fn search(&self, words: &str) -> Result<Vec<(String, String)>>;
    /// For every name the real title of its page, or None; one question for all.
    fn titles(&self, names: &[String]) -> Result<Vec<Option<String>>>;
    /// The page with this name, if there is one.
    fn page(&self, name: &str) -> Result<Option<(String, String, String)>>;
    /// Strange and true things that somebody collected: (name of the page, what is strange
    /// about it). Another "turn" gives other ones.
    fn wonders(&self, _turn: usize) -> Result<Vec<(String, String)>> {
        Ok(vec![])
    }
}

/// A real picture that everybody may use, also to earn money.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Picture {
    /// The name of the picture where it comes from.
    pub id: String,
    pub title: String,
    pub author: String,
    /// "Public domain", "CC0".
    pub licence: String,
    /// The page that says so.
    pub page: String,
    /// A small version, to choose from.
    pub thumb: String,
    pub width: u32,
    pub height: u32,
}

/// Finds real pictures without copyright.
pub trait PictureSource: Send + Sync {
    /// Only pictures that are free for every use, the best match first.
    fn find(&self, words: &str) -> Result<Vec<Picture>>;
    /// The picture itself, large enough for a video, as JPEG or PNG.
    fn fetch(&self, p: &Picture) -> Result<Vec<u8>>;
    /// Where the small versions come from ("https://..."), so that the page may load them.
    fn site(&self) -> &str;
}

/// What a painter shall paint.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wanted {
    /// The look and what can be seen.
    pub words: String,
    pub width: u32,
    pub height: u32,
    /// The same number and the same words give the same picture.
    pub seed: u64,
    /// Pictures (JPEG or PNG) of the people who must look the same, the first one first.
    pub like: Vec<Vec<u8>>,
    /// For the film: as large as this on its long side, clear, and with the figure cut out. 0 = a
    /// sketch is enough.
    pub large: u32,
    /// Only the face of the first picture in "like" is painted again, and the whole picture comes back.
    /// The second one is white where somebody stands, if that is known.
    pub face: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Painted {
    /// JPEG or PNG.
    pub picture: Vec<u8>,
    /// White where somebody stands, black where the background is, as PNG; empty = it is not known.
    pub figure: Vec<u8>,
}

/// A picture in which something shall happen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Moving {
    /// JPEG or PNG. The movement begins with it.
    pub picture: Vec<u8>,
    /// What happens.
    pub words: String,
    /// What the picture shows. Without it nobody knows whether something white is dough or a bowl.
    pub shows: String,
    /// The one person in it, alone, so that they keep their face; empty = nobody, or more than one.
    pub like: Vec<u8>,
    /// So large is every drawing painted.
    pub width: u32,
    pub height: u32,
    pub seed: u64,
    /// And so large is it in the film, on its long side.
    pub large: u32,
}

/// The drawings of a movement.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Moved {
    /// JPEG or PNG.
    pub drawings: Vec<Vec<u8>>,
    /// Which one is seen, for every moment of the movement (painting::RATE of them are a second). Where
    /// nothing moves, a drawing stays for more than one.
    pub shown: Vec<usize>,
}

/// Paints a picture from words. It takes a minute or two, so every picture is kept.
pub trait Painter: Send + Sync {
    fn name(&self) -> &str;
    /// An error says what it still needs before it can paint.
    fn ready(&self) -> Result<()> {
        Ok(())
    }
    /// "go_on" is asked again and again; no = stop with an error.
    fn paint(&self, w: &Wanted, go_on: &dyn Fn() -> bool) -> Result<Painted>;
    /// The same for pictures that move.
    fn can_move(&self) -> Result<()> {
        bail!("this painter makes only pictures that stand still")
    }
    /// All drawings of a movement. It takes ten to twenty minutes.
    fn moves(&self, _: &Moving, _go_on: &dyn Fn() -> bool) -> Result<Moved> {
        self.can_move()?;
        bail!("this painter makes only pictures that stand still")
    }
    /// Nobody needs it for a while: gives back the memory that it can fill again by itself.
    fn rest(&self) {}
}

/// Works out what happens and tells it, without a writer: the same idea and the same number
/// always give the same story.
pub trait Teller: Send + Sync {
    /// "seed" tells it in another way; "used" are the texts of the other videos, whose
    /// sentences should not come again. An error says in plain words what it cannot do.
    fn tell(&self, idea: &str, seed: u64, used: &[String]) -> Result<Told>;
    /// Ideas that work, the nearest to this one first.
    fn ideas(&self, near: &str, n: usize) -> Vec<String>;
}

/// A finished outline, in the format of the writer.
#[derive(Debug, Clone, Default)]
pub struct Told {
    pub outline: String,
    /// What its own rules did not like.
    pub faults: Vec<String>,
}

/// Draws one frame as RGBA. Must depend only on its input, so frames can be
/// drawn in any order on any core.
pub trait Artist: Send + Sync {
    fn frame(&self, board: &Storyboard, aspect: Aspect, t: f32, scale: f32) -> Result<Frame>;
    /// Only what lies where, for measuring a plan; an engine that can answer without drawing does so.
    fn boxes(&self, board: &Storyboard, aspect: Aspect, t: f32) -> Result<Vec<(String, [f32; 4])>> {
        Ok(self.frame(board, aspect, t, 0.1)?.boxes)
    }
    /// Can this computer draw this style? If not, the error says in plain words why.
    fn ready(&self, _style: &Style) -> Result<()> {
        Ok(())
    }
    /// Names the script may use, for checking: (actors, backgrounds).
    fn vocabulary(&self) -> (Vec<String>, Vec<String>);
    fn thumbnail(&self, board: &Storyboard, aspect: Aspect, scale: f32) -> Result<Frame>;
    /// One thing alone on a transparent picture, as PNG, for lists to choose from.
    fn portrait(&self, kind: &str, args: &crate::script::Args, style: &Style, size: u32) -> Result<Vec<u8>>;
    fn jpeg(&self, frame: &Frame, quality: u32) -> Result<Vec<u8>>;
    /// Nobody needs it for a while: forgets the drawings that it kept to be quicker.
    fn rest(&self) {}
}

pub struct Frame {
    pub width: i32,
    pub height: i32,
    pub rgba: Vec<u8>,
    /// What was drawn where, for the quality check: (name, x0, y0, x1, y1).
    pub boxes: Vec<(String, [f32; 4])>,
}

/// Mixes voice, music and effects into one WAV.
pub trait SoundMixer: Send + Sync {
    fn mix(&self, board: &Storyboard, voice_dir: &Path, out: &Path) -> Result<()>;
    /// Credit lines the licence of the music asks for.
    fn credits(&self, board: &Storyboard) -> Vec<String>;
}

/// The music and the sound effects there are.
pub trait SoundLibrary: Send + Sync {
    /// The music a script can name.
    fn tunes(&self) -> Vec<Choice>;
    fn tune_file(&self, id: &str) -> Option<std::path::PathBuf>;
    /// The sound effects a script can name, and one of them as WAV bytes.
    fn effects(&self) -> Vec<String>;
    fn effect(&self, name: &str) -> Result<Vec<u8>>;
}

/// Keeps what everybody shares (domain/library.rs). It is the only place where these things are:
/// what the page changes is changed here, and nowhere else. Every method is one trip, so that it may
/// also be a database somewhere else.
pub trait Library: Send + Sync {
    fn channels(&self) -> Result<Vec<Channel>>;
    /// A new one, or the one with this id as it is now. Two channels cannot tell in the same way.
    fn save_channel(&self, c: &Channel) -> Result<()>;
    /// Both as they are now, in one go: each may have the way of telling that the other one had.
    fn swap_channels(&self, a: &Channel, b: &Channel) -> Result<()>;
    /// The channel goes with its videos and subtitles. What stays is what it was, and its topics.
    fn retire_channel(&self, p: &Past, topics: &[Topic]) -> Result<()>;
    fn past_channels(&self) -> Result<Vec<Past>>;

    /// The videos of a channel, the one changed last first.
    fn videos(&self, channel: &str) -> Result<Vec<Written>>;
    fn video(&self, channel: &str, slug: &str) -> Result<Option<Written>>;
    /// Answers the new version. "seen" is the version that the change was made to: None = never
    /// mind; when somebody else was quicker, nothing is saved and the answer is None.
    fn save_video(&self, w: &Written, seen: Option<u64>) -> Result<Option<u64>>;
    /// Into the trash, at this second; false = it was not there.
    fn trash_video(&self, channel: &str, slug: &str, when: u64) -> Result<bool>;
    /// Out of the trash, where it went at this second.
    fn restore_video(&self, channel: &str, slug: &str, when: u64) -> Result<bool>;
    /// To another channel, with everything that belongs to it.
    fn move_video(&self, channel: &str, slug: &str, to: &str) -> Result<bool>;

    /// The subtitles of a video in all languages, and when each was changed.
    fn tracks(&self, channel: &str, slug: &str) -> Result<Vec<(Track, u64)>>;
    /// "at": when it was changed, 0 = now.
    fn save_track(&self, channel: &str, slug: &str, t: &Track, at: u64) -> Result<()>;
    fn remove_track(&self, channel: &str, slug: &str, language: &str) -> Result<()>;

    /// Something that was found out about a video, as JSON: "made", "warnings", "viewer"...
    fn note(&self, channel: &str, slug: &str, name: &str) -> Result<Option<String>>;
    fn keep_note(&self, channel: &str, slug: &str, name: &str, value: &str) -> Result<()>;

    /// All topics for a way of telling, the newest first, without their scripts; "" = for all ways.
    fn topics(&self, kind: &str) -> Result<Vec<Topic>>;
    /// One topic with its script.
    fn topic(&self, id: u64) -> Result<Option<Topic>>;
    /// Answers how many brought something new; one that is known already only gets the spirit and
    /// the script that it did not have.
    fn add_topics(&self, all: &[Topic]) -> Result<usize>;
    fn topic_is(&self, id: u64, state: State, video: &str) -> Result<()>;

    /// Small things (domain::library::records): name and value, the newest first.
    fn records(&self, what: &str) -> Result<Vec<(String, String)>>;
    fn keep(&self, what: &str, id: &str, value: &str) -> Result<()>;
    fn forget(&self, what: &str, id: &str) -> Result<()>;

    /// What was chosen on the page Plug-ins, as "section.name" and a value as JSON; it wins over
    /// studio.toml. It belongs to this computer and is not shared. Never a key.
    fn choices(&self) -> Result<Vec<(String, String)>>;
    fn choose(&self, name: &str, value: &str) -> Result<()>;

    /// Writes down what somebody did. The same again soon after is counted, not listed.
    fn remember(&self, d: &Deed) -> Result<()>;
    /// The last ones, the newest first.
    fn deeds(&self, n: u32) -> Result<Vec<Deed>>;
}

/// Remembers the work of the studio and what became of the videos (domain/ledger.rs). A question is one trip, so that it may also be
/// a database somewhere else.
pub trait Ledger: Send + Sync {
    /// The jobs for the page, the oldest first: all that are not over, and the last ones that are.
    fn jobs(&self) -> Result<Vec<Kept>>;
    /// The highest number a job ever had; 0 = there was none.
    fn last_job(&self) -> Result<u64>;
    /// Writes a job down as it is now.
    fn keep_job(&self, k: &Kept) -> Result<()>;
    /// The page does not show it any more.
    fn hide_job(&self, id: u64) -> Result<()>;
    /// Where a video was posted, the first one first, with the newest numbers.
    fn posts(&self, channel: &str, slug: &str) -> Result<Vec<Post>>;
    /// The videos of a channel that were posted somewhere.
    fn posted(&self, channel: &str) -> Result<Vec<String>>;
    /// Its number is given here.
    fn add_post(&self, p: &Post) -> Result<u64>;
    /// It was a mistake: takes a post away with its numbers.
    fn remove_post(&self, id: u64) -> Result<()>;
    /// Numbers of a day. What is not known now stays as it was.
    fn count(&self, post: u64, n: &Numbers) -> Result<()>;
    /// The video is gone. Its posts stay for the statistics, but a new video with this name
    /// does not get them.
    fn video_removed(&self, channel: &str, slug: &str) -> Result<()>;
    /// It was taken out of the trash, where it went at "when" (seconds since 1970): its posts
    /// belong to it again.
    fn video_back(&self, channel: &str, slug: &str, when: u64) -> Result<()>;
    /// A channel was deleted for good: its posts, their numbers and its jobs go, too.
    fn channel_deleted(&self, channel: &str) -> Result<()>;
}

/// Keeps what is too big for the database: films, thumbnails, real pictures. Names are like paths
/// (domain/files.rs); only the plug-in knows where that is, and it may be far away. So a page asks
/// once for a whole folder instead of once for each file, and nobody builds a path from a name.
/// A file is there completely or not at all.
pub trait Files: Send + Sync {
    /// Keeps a copy of a file of this computer. One that had this name before is replaced.
    fn put(&self, name: &str, file: &Path) -> Result<()>;
    /// The same with something small that never was a file.
    fn write(&self, name: &str, bytes: &[u8]) -> Result<()>;
    /// None = it is not there.
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>>;
    /// Copies it to this computer, for a program that needs a real file; false = it is not there.
    fn take(&self, name: &str, to: &Path) -> Result<bool>;
    /// All files in a folder and in its folders, by name. Nobody has to make a folder first: one that
    /// does not exist is empty.
    fn list(&self, folder: &str) -> Result<Vec<Stored>>;
    /// Gives a folder another name, with all that is in it. The new one must be empty.
    fn rename(&self, folder: &str, to: &str) -> Result<()>;
    /// Removes a file, or a folder with all that is in it. What is not there is no error, but a name
    /// of only one step is: that would be everything.
    fn remove(&self, name: &str) -> Result<()>;
    /// Where a browser gets it; None = it is not there. With "save_as" it is saved under this name
    /// instead of shown: a link has to say that itself.
    fn source(&self, name: &str, save_as: Option<&str>) -> Result<Option<Source>>;
    /// Where the links lead ("https://..."), so that the page may show them; "" = there are none.
    fn site(&self) -> &str {
        ""
    }
}

pub trait Encoder: Send + Sync {
    /// Opens a video file; frames, packed by the same encoder, are then pushed in order.
    fn open(&self, out: &Path, size: (i32, i32), fps: u32, audio: Option<&Path>) -> Result<Box<dyn FrameSink>>;
    /// Gets a frame ready for "push": afterwards "rgba" holds the bytes that the file wants.
    /// The core that drew the frame does this, so that the one that writes has little to do.
    fn pack(&self, f: Frame) -> Frame {
        f
    }
}

/// Writes single pictures: thumbnails and sheets.
pub trait ImageFiles: Send + Sync {
    fn save_image(&self, frame: &Frame, out: &Path) -> Result<()>;
    /// A picture (JPEG or PNG) as a JPEG with no side longer than this, for a writer that looks at it.
    fn smaller(&self, picture: &[u8], longest: u32) -> Result<Vec<u8>>;
}

/// Measures a finished film.
pub trait Meter: Send + Sync {
    fn probe(&self, file: &Path) -> Result<MediaFacts>;
    /// The sound of a film as a WAV file, for the listener.
    fn sound(&self, film: &Path, wav: &Path) -> Result<()>;
}

pub trait FrameSink: Send {
    fn push(&mut self, frame: &Frame) -> Result<()>;
    fn finish(self: Box<Self>) -> Result<()>;
}

#[derive(Debug, Clone, Default)]
pub struct MediaFacts {
    pub duration: f32,
    pub width: i32,
    pub height: i32,
    pub loudness: f32,
    pub true_peak: f32,
    pub black_seconds: f32,
    pub longest_freeze: f32,
    pub longest_silence: f32,
}
