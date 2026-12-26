//! What no file tells: the jobs, where a video was posted, and how many people watched it.
//! The port [`crate::ports::Ledger`] remembers it; migrations/ has the tables.
use crate::catalog::Named;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    #[default]
    Waiting,
    Doing,
    Done,
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub name: String,
    pub mark: Mark,
    pub note: String,
    /// How long it took, when it is done.
    #[serde(default)]
    pub seconds: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: u64,
    pub channel: String,
    pub slug: String,
    pub title: String,
    pub steps: Vec<Step>,
    /// 0-1 inside the step that is being done.
    pub progress: f32,
    pub over: bool,
    pub error: String,
    /// The story while it is being written.
    pub text: String,
    /// The work so far. Less than all steps together when some are done side by side.
    #[serde(default)]
    pub seconds: f32,
}

/// The error of a job that the user stopped.
pub const STOPPED: &str = "stopped";

/// A job, and what is needed to go on with it after the studio was closed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    pub job: Job,
    /// What has to be done, as JSON; "" = nobody knows any more.
    pub work: String,
    /// Somebody is at it; otherwise it waits.
    pub doing: bool,
    /// How often somebody began with it.
    pub tries: u32,
}

impl Kept {
    pub fn state(&self) -> &'static str {
        match (self.job.over, self.job.error.as_str()) {
            (false, _) if self.doing => "doing",
            (false, _) => "waiting",
            (true, "") => "done",
            (true, STOPPED) => "stopped",
            (true, _) => "failed",
        }
    }
}

/// Where a video can be posted. The tall and the wide YouTube are two places for people.
pub const PLACES: [Named; 5] = [("shorts", "YouTube Shorts"), ("youtube", "YouTube"), ("tiktok", "TikTok"), ("instagram", "Instagram"), ("facebook", "Facebook")];

/// A place as the platform and the format of the film.
pub fn place(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "shorts" => ("youtube", "tall"),
        "youtube" => ("youtube", "wide"),
        "tiktok" => ("tiktok", "tall"),
        "instagram" => ("instagram", "tall"),
        "facebook" => ("facebook", "tall"),
        _ => return None,
    })
}

/// The name of the place for people.
pub fn place_name(platform: &str, aspect: &str) -> &'static str {
    PLACES.iter().find(|p| place(p.0) == Some((platform, aspect))).map_or("Somewhere else", |p| p.1)
}

/// Does this address belong to the platform?
pub fn at_home(platform: &str, link: &str) -> bool {
    let sites: &[&str] = match platform {
        "youtube" => &["youtube.com", "youtu.be"],
        "tiktok" => &["tiktok.com"],
        "instagram" => &["instagram.com"],
        "facebook" => &["facebook.com", "fb.watch"],
        _ => &[],
    };
    let Some(rest) = link.strip_prefix("https://").or(link.strip_prefix("http://")) else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    sites.iter().any(|s| host == *s || host.strip_suffix(s).is_some_and(|h| h.ends_with('.')))
}

/// The name that the platform gave a video, out of its address. A short address does not have it.
pub fn remote(platform: &str, link: &str) -> Option<String> {
    if !at_home(platform, link) {
        return None;
    }
    let marks: &[&str] = match platform {
        "youtube" => &["youtu.be/", "?v=", "&v=", "/shorts/", "/live/"],
        "tiktok" => &["/video/"],
        "instagram" => &["/reel/", "/reels/", "/p/"],
        _ => &["/reel/", "/videos/", "?v="],
    };
    let id: String = marks.iter().find_map(|m| link.split_once(m))?.1.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    (!id.is_empty()).then_some(id)
}

/// What the user says after posting a video.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewPost {
    /// One of PLACES.
    pub place: String,
    /// May be empty.
    pub link: String,
    /// "2026-12-26"; empty = today.
    pub day: String,
}

/// What a video was like when it was posted.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub title: String,
    pub kind: String,
    pub style: String,
    pub voice: String,
    pub music: String,
    pub seconds: Option<f32>,
    pub score: Option<f32>,
    /// The fingerprint of the script the film was made from.
    pub made_from: String,
    /// How it was told: "opening" -> "question".
    pub told: BTreeMap<String, String>,
}

/// A video at one place.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Post {
    pub id: u64,
    pub channel: String,
    pub slug: String,
    pub platform: String,
    pub aspect: String,
    pub language: String,
    pub link: String,
    pub posted_on: String,
    pub was: Snapshot,
    /// The newest ones.
    pub numbers: Option<Numbers>,
}

/// What a post had reached by the end of a day: totals. None = not known.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Numbers {
    /// "2026-12-26"; empty = today.
    pub day: String,
    pub views: Option<i64>,
    pub likes: Option<i64>,
    pub comments: Option<i64>,
    pub shares: Option<i64>,
    /// People who follow because of it.
    pub followers: Option<i64>,
    pub minutes: Option<i64>,
    /// How much of it people watch, in percent.
    pub kept: Option<f32>,
    /// Earned, in US cents.
    pub cents: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_gives_the_name_of_the_video() {
        let id = |p: &str, l: &str| remote(p, l).unwrap_or_default();
        assert_eq!(id("youtube", "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=3"), "dQw4w9WgXcQ");
        assert_eq!(id("youtube", "https://youtu.be/dQw4w9WgXcQ?si=x"), "dQw4w9WgXcQ");
        assert_eq!(id("youtube", "https://youtube.com/shorts/a-b_c?feature=share"), "a-b_c");
        assert_eq!(id("tiktok", "https://www.tiktok.com/@me/video/7301234567890123456?lang=en"), "7301234567890123456");
        assert_eq!(id("instagram", "https://www.instagram.com/reel/Cx1_-z/"), "Cx1_-z");
        assert_eq!(id("facebook", "https://www.facebook.com/reel/123"), "123");
        // a short address is right, it only does not say which video it is
        assert!(at_home("tiktok", "https://vm.tiktok.com/ZM123/") && remote("tiktok", "https://vm.tiktok.com/ZM123/").is_none());
        for wrong in ["", "youtube.com/watch?v=a", "javascript:alert(1)//youtube.com/", "https://notyoutube.com/watch?v=a", "https://evil.com/?youtube.com/watch?v=a", "https://tiktok.com/@me/video/1"] {
            assert!(!at_home("youtube", wrong) && remote("youtube", wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn every_place_has_a_platform_and_a_name() {
        for (id, name) in PLACES {
            let (platform, aspect) = place(id).unwrap();
            assert_eq!(place_name(platform, aspect), name);
        }
        assert_eq!(place("myspace"), None);
    }
}
