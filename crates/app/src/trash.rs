//! Taking a video away, and bringing it back. Nothing is really deleted: the database only marks
//! it, and the films wait in output/.trash/<channel>/, in a folder of their own (domain/files.rs).
use crate::Studio;
use crate::channels::safe;
use anyhow::{Context, Result, ensure};
use std::time::{SystemTime, UNIX_EPOCH};
use studio_domain::files;

impl Studio {
    /// Answers with the name it has in the trash.
    pub fn throw_away(&self, channel: &str, slug: &str) -> Result<String> {
        ensure!(self.has_video(channel, slug)?, "this video does not exist any more");
        let when = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let name = format!("{slug}-{when}");
        self.files.rename(&files::video(channel, slug), &format!("{}/{name}", files::trash(channel)))?;
        ensure!(self.library.trash_video(channel, slug, when)?, "this video does not exist any more");
        self.forget_video(channel, slug)?;
        Ok(name)
    }

    /// Everything goes back to where it was. Answers with the name of the video.
    pub fn bring_back(&self, channel: &str, name: &str) -> Result<String> {
        let old = format!("{}/{}", files::trash(safe(channel)?), safe(name)?);
        let (slug, when) = name.rsplit_once('-').and_then(|(s, w)| Some((s, w.parse::<u64>().ok()?))).context("this is not in the trash")?;
        ensure!(self.library.restore_video(channel, slug, when)?, "this is no longer in the trash");
        self.films_go(&old, &files::video(channel, slug))?;
        if let Some(l) = &self.ledger {
            l.video_back(channel, slug, when)?;
        }
        Ok(slug.into())
    }

    /// The films of a video follow it. Where others are already they stay: they are newer.
    pub(crate) fn films_go(&self, from: &str, to: &str) -> Result<()> {
        if self.files.list(to)?.is_empty() { self.files.rename(from, to) } else { Ok(()) }
    }
}
