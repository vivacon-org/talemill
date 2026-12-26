//! Names of everything that is too big for the database: films, thumbnails, real pictures.
//!
//! A name looks like a path, "output/weird-history/emu-war/emu-war-tall.mp4", and is the same
//! wherever the files are: in a folder of this computer, or in a bucket of S3 or R2. It is made from
//! the channel and the video, so it is written down nowhere, and nothing changes when they move.
use anyhow::{Result, ensure};
use std::path::PathBuf;

/// The films of all channels, with what belongs to them.
pub const FILMS: &str = "output";
/// Real pictures that videos show.
pub const PICTURES: &str = "pictures";

/// The folder of a video.
pub fn video(channel: &str, slug: &str) -> String {
    format!("{FILMS}/{channel}/{slug}")
}
/// Where the films of a channel wait after their videos were thrown away.
pub fn trash(channel: &str) -> String {
    format!("{FILMS}/.trash/{channel}")
}
pub fn picture(file: &str) -> String {
    format!("{PICTURES}/{file}")
}

/// One file, as a list shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stored {
    pub name: String,
    pub bytes: u64,
    /// In seconds since 1970, as in the database.
    pub changed: u64,
}

/// Where a browser gets a file.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// The studio sends it.
    Here(PathBuf),
    /// Somebody else does, at this address, which works for a while.
    Link(String),
}

fn good(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')
}

/// A short name for a text; the same text always has the same.
pub fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Any words as one step of a name.
pub fn plain(t: &str) -> String {
    t.chars().map(|c| if good(c) { c } else { '-' }).collect()
}

/// How many steps a name has. Parts of names come from outside, so one that leads somewhere else
/// is an error.
pub fn steps(name: &str) -> Result<usize> {
    let step = |s: &str| !matches!(s, "" | "." | "..") && s.chars().all(good);
    ensure!(name.split('/').all(step), "'{name}' is not the name of a file");
    Ok(name.split('/').count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_never_leads_somewhere_else() {
        assert_eq!(steps(&format!("{}/a_b-tall.mp4", video("weird-history", "a_b"))).unwrap(), 4);
        assert_eq!((steps(&trash("quiz")).unwrap(), steps(&picture("own-1.jpg")).unwrap(), steps(FILMS).unwrap()), (3, 2, 1));
        for bad in ["", "/", "/etc/passwd", "output/", "output//x", "output/../data/studio.db", "output/./x", "a\\b", "output/a b", "~/x", "output/x\0"] {
            assert!(steps(bad).is_err(), "{bad}");
        }
        assert_eq!(steps(&video("misc", &plain("My füm/no 1"))).unwrap(), 3);
    }
}
