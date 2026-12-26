//! Taking a video away, and bringing it back. Nothing is really deleted: script, subtitles and
//! films go to channels/<channel>/.trash, into a folder of their own.
use crate::Studio;
use crate::channels::safe;
use anyhow::{Context, Result, ensure};
use std::fs::{create_dir_all, rename};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use studio_domain::subtitle::LANGUAGES;

impl Studio {
    fn trash(&self, channel: &str, name: &str) -> Result<PathBuf> {
        Ok(self.root.join("channels").join(safe(channel)?).join(".trash").join(safe(name)?))
    }

    /// Answers with the name it has in the trash.
    pub fn throw_away(&self, channel: &str, slug: &str) -> Result<String> {
        let f = self.video_file(channel, slug)?;
        ensure!(f.exists(), "this video does not exist any more");
        let name = format!("{slug}-{}", SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs());
        let to = self.trash(channel, &name)?;
        create_dir_all(&to)?;
        rename(&f, to.join(format!("{slug}.vs")))?;
        for (l, f) in self.track_files(channel, slug) {
            rename(f, to.join(format!("{slug}.{}.toml", l.code)))?;
        }
        let films = self.films(channel, slug);
        if films.exists() {
            rename(films, to.join("output"))?;
        }
        self.forget_video(channel, slug)?;
        Ok(name)
    }

    /// Everything goes back to where it was. Answers with the name of the video.
    pub fn bring_back(&self, channel: &str, name: &str) -> Result<String> {
        let from = self.trash(channel, name)?;
        let (slug, when) = name.rsplit_once('-').and_then(|(s, w)| Some((s, w.parse::<u64>().ok()?))).context("this is not in the trash")?;
        let script = from.join(format!("{slug}.vs"));
        ensure!(script.exists(), "this is no longer in the trash");
        let to = self.video_file(channel, slug)?;
        ensure!(!to.exists(), "there is a new video with the same name now");
        rename(script, to)?;
        for l in LANGUAGES {
            let f = from.join(format!("{slug}.{}.toml", l.code));
            if f.exists() {
                rename(f, self.track_file(channel, slug, &l)?)?;
            }
        }
        let (films, old) = (self.films(channel, slug), from.join("output"));
        if old.exists() && !films.exists() {
            rename(old, films)?;
        }
        if let Some(l) = &self.ledger {
            l.video_back(channel, slug, when)?;
        }
        // only when nothing is left in it
        let _ = std::fs::remove_dir(from);
        Ok(slug.into())
    }

    fn films(&self, channel: &str, slug: &str) -> PathBuf {
        self.root.join("output").join(channel).join(slug)
    }
}
