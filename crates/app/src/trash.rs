//! Taking a video away, and bringing it back. Nothing is really deleted: the database only marks
//! it, and the films wait in output/.trash/<channel>/, in a folder of their own.
use crate::Studio;
use crate::channels::safe;
use anyhow::{Context, Result, ensure};
use std::fs::{create_dir_all, rename};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

impl Studio {
    pub(crate) fn trash(&self, channel: &str) -> Result<PathBuf> {
        Ok(self.root.join("output/.trash").join(safe(channel)?))
    }

    /// Answers with the name it has in the trash.
    pub fn throw_away(&self, channel: &str, slug: &str) -> Result<String> {
        ensure!(self.has_video(channel, slug)?, "this video does not exist any more");
        let when = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let name = format!("{slug}-{when}");
        let (films, trash) = (self.films(channel, slug), self.trash(channel)?);
        if films.exists() {
            create_dir_all(&trash)?;
            rename(films, trash.join(&name))?;
        }
        ensure!(self.library.trash_video(channel, slug, when)?, "this video does not exist any more");
        self.forget_video(channel, slug)?;
        Ok(name)
    }

    /// Everything goes back to where it was. Answers with the name of the video.
    pub fn bring_back(&self, channel: &str, name: &str) -> Result<String> {
        let old = self.trash(channel)?.join(safe(name)?);
        let (slug, when) = name.rsplit_once('-').and_then(|(s, w)| Some((s, w.parse::<u64>().ok()?))).context("this is not in the trash")?;
        ensure!(self.library.restore_video(channel, slug, when)?, "this is no longer in the trash");
        let films = self.films(channel, slug);
        if old.exists() && !films.exists() {
            create_dir_all(films.parent().context("the folder of the films")?)?;
            rename(old, films)?;
        }
        if let Some(l) = &self.ledger {
            l.video_back(channel, slug, when)?;
        }
        Ok(slug.into())
    }
}
