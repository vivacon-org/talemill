//! What can be typed after "studio". A script is a video of the studio, as "channel/video", or a
//! loose file.
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use studio_domain::truth::Truth;

#[derive(Parser)]
#[command(about = "Turns a script into a finished video")]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Open the studio in the browser
    Serve {
        /// Address and port; anything but this computer needs STUDIO_PASSWORD
        #[arg(long, default_value = "127.0.0.1:4100")]
        listen: std::net::SocketAddr,
        /// Show it in the browser
        #[arg(long)]
        open: bool,
    },
    /// Get the voice, the models and the music (once; about 8 GB, 1 GB without the writer)
    Setup {
        /// Skip the AI model that writes stories
        #[arg(long)]
        no_writer: bool,
        /// Also the painter for the painted styles: 5.5 GB, only for a Mac with an Apple chip
        #[arg(long)]
        painter: bool,
        /// Also what makes painted people move (the style "TV anime"): 21.7 GB more
        #[arg(long)]
        moves: bool,
        /// Also the voices for videos in Vietnamese: 0.6 GB
        #[arg(long)]
        vietnamese: bool,
    },
    /// Write a script about a topic with the local AI model and Wikipedia
    Write {
        /// A topic of the list, or a new one
        topic: String,
        #[arg(long)]
        channel: String,
        /// How it should feel; a topic of the list brings its own
        #[arg(long, default_value = "")]
        spirit: String,
        /// Must it be true? only: no source, no video; found: invented when nothing is found; invented
        #[arg(long, default_value = "only")]
        truth: Truth,
        /// Begin calmly, without a hook in the first ten seconds
        #[arg(long)]
        calm: bool,
        /// What keeps people in it: knows (the viewer knows more), thing (one thing comes back), falls (the
        /// hero loses once), several with commas, or none. Without it they take turns
        #[arg(long, default_value = "")]
        tension: String,
        /// How many times the model may correct itself
        #[arg(long, default_value_t = 3)]
        rounds: usize,
    },
    /// Write a teaser for a long video: a Short that stops right before the surprise
    Teaser {
        /// channel/video
        video: String,
        /// How it stops: question, twist, feeling, half or danger. Without it the writer chooses
        #[arg(long, default_value = "")]
        end: String,
    },
    /// Turn plain narration (.txt) into a staged script (.vs) next to it, without AI
    Stage {
        texts: Vec<PathBuf>,
        /// The kind of video (packs/kinds)
        #[arg(long, default_value = "story")]
        kind: String,
    },
    /// Check scripts for mistakes, without making anything
    Lint { scripts: Vec<String> },
    /// Correct the plan of scripts with code, without AI: more life, words that cover no face
    Improve {
        scripts: Vec<String>,
        /// Only say what would change
        #[arg(long)]
        look: bool,
    },
    /// Make the finished videos: sound, picture, thumbnail, report. A long one is 16:9, all others 9:16
    Build {
        scripts: Vec<String>,
        /// In 9:16, whatever it is
        #[arg(long)]
        tall: bool,
        /// In 16:9, whatever it is
        #[arg(long)]
        wide: bool,
        /// Half size, for a quick look
        #[arg(long)]
        draft: bool,
    },
    /// Paint the pictures of videos in a painted style, to look at them before the film is made
    Paint {
        scripts: Vec<String>,
        /// For 9:16, whatever it is
        #[arg(long)]
        tall: bool,
        /// For 16:9, whatever it is
        #[arg(long)]
        wide: bool,
        /// Let the writer describe the pictures first
        #[arg(long)]
        describe: bool,
        /// Only say what would be painted
        #[arg(long)]
        look: bool,
        /// The pictures that show the painted styles on their cards
        #[arg(long)]
        styles: bool,
    },
    /// Only the thumbnail and the text for the upload, without the video
    Package {
        scripts: Vec<String>,
        /// Write captions and upload text of all languages into this folder
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Translate the subtitles, and check them
    Subtitles {
        scripts: Vec<String>,
        /// Languages: es,pt,hi,id,vi,de,fr,ja,ko,ar,ru,zh,it,tr,pl,nl,uk,th
        #[arg(long, value_delimiter = ',', required = true)]
        to: Vec<String>,
        /// Also make the video with these words in the picture
        #[arg(long)]
        video: bool,
        /// Write captions and upload text of all languages into this folder
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// One picture with frames of the video side by side
    Sheet {
        script: String,
        #[arg(long)]
        wide: bool,
        /// Seconds between frames
        #[arg(long, default_value_t = 2.0)]
        every: f32,
        /// Or exact times: 1.5,3,8.2
        #[arg(long)]
        at: Option<String>,
        #[arg(long, default_value_t = 0.0)]
        from: f32,
        #[arg(long, default_value_t = 9999.0)]
        to: f32,
        #[arg(long, default_value_t = 8)]
        cols: usize,
        #[arg(long, default_value_t = 0.22)]
        scale: f32,
        /// Another style than the script asks for
        #[arg(long)]
        style: Option<String>,
        #[arg(long, default_value = "sheet.jpg")]
        out: PathBuf,
    },
    /// Time the drawing alone, without encoding
    Speed { script: String },
    /// What makes a video slow? Times every step of a script, nothing is kept
    Profile {
        script: String,
        /// Seconds of the video to draw
        #[arg(long, default_value_t = 10.0)]
        secs: f32,
    },
    /// Let several writers write the same story and compare time and mistakes
    Bench {
        /// Exact name of a Wikipedia article, so that all get the same facts
        topic: String,
        /// ollama:<model>, claude:<model>, server:<model>; more than one is possible
        #[arg(long = "with", required = true)]
        writers: Vec<String>,
        #[arg(long, default_value = "weird-history")]
        channel: String,
        /// Folder for the stories and the numbers
        #[arg(long, default_value = "output/bench")]
        out: PathBuf,
    },
    /// Measure finished videos again
    Check {
        scripts: Vec<String>,
        /// Before rendering: script, pace and picture only, and only the findings
        #[arg(long)]
        fast: bool,
    },
    /// Does a channel look like a factory? What comes again and again in its last videos
    Variety {
        /// All of them without it
        channel: Option<String>,
    },
    /// Look for new topics, strange true things that people collected, and put them on the list
    Ideas {
        channel: String,
        /// Make up stories instead: powers, visitors from space
        #[arg(long)]
        invented: bool,
    },
    /// The channels, one for each way of telling, and those that were removed
    Channels,
    /// What the next videos could be about, and in which spirit
    Topics {
        /// All of them without it
        channel: Option<String>,
    },
    /// Learn from a video that many people watched: why they stayed, and other stories that pull in the same way
    Learn {
        /// A text file with its words, as they were spoken
        words: PathBuf,
        /// The stories are for this channel
        #[arg(long)]
        channel: String,
        /// Invented stories instead of true ones
        #[arg(long)]
        invented: bool,
        /// How many stories
        #[arg(long, default_value_t = 5)]
        many: usize,
        /// Put them on the list of topics
        #[arg(long)]
        keep: bool,
    },
    /// Make a video of a removed channel again, from its script: the number in "topics"
    Again { topic: u64 },
    /// Bring folders with text files into the database: example/ shows how they look
    Import {
        #[arg(required = true)]
        folders: Vec<PathBuf>,
    },
    /// The database that the team shares: how much is in it; with "d1" it asks for a new key if the old one does not work
    Database { to: Option<String> },
    /// Write everything that is text into a new folder: channels, topics, scripts, subtitles
    Export { folder: PathBuf },
    /// Give a video to the channel of another way of telling
    Move {
        /// channel/video
        video: String,
        to: String,
    },
    /// End a channel: its films go, its topics and scripts stay on the list
    Retire {
        channel: String,
        #[arg(long, default_value = "")]
        why: String,
    },
    /// Is it boring? Somebody who does not know the story hears it and says where they would leave
    Watch {
        #[arg(required = true)]
        scripts: Vec<String>,
        /// Test the viewer instead: hides dull sentences in these stories and looks whether they are found
        #[arg(long)]
        prove: bool,
    },
    /// Prove the videos of tests/cases with code, without an AI (docs/TESTING.md)
    Test {
        /// Only the cases with these words in their name
        only: Vec<String>,
        /// Take the pictures of today as the right ones
        #[arg(long)]
        accept: bool,
    },
    /// List every actor, prop, background and sound a script can use
    Vocab { filter: Option<String> },
}
