//! How the videos of a channel were told so far, so that the next one is told in another way
//! (domain/variety.rs has the rules).
use crate::Studio;
use studio_domain::channel::Channel;
use studio_domain::kind::Kind;
use studio_domain::ports::Choice;
use studio_domain::script::Script;
use studio_domain::variety::{Print, Recipe, Variety, look, next};

impl Studio {
    /// The videos of a channel, the newest first, without "but". A long video that shows
    /// other videos repeats them on purpose and does not count.
    pub fn prints(&self, channel: &Channel, but: &str) -> Vec<Print> {
        let slugs = self.videos(&channel.id).unwrap_or_default().into_iter().filter(|s| s != but);
        slugs.filter_map(|s| self.read_script(&channel.id, &s).ok()).filter(|s| s.scenes.iter().all(|x| x.include.is_empty())).map(|s| Print::of(&s, channel)).collect()
    }

    /// Would somebody who sees the last videos one after the other see a pattern?
    pub fn variety(&self, channel: &Channel) -> Variety {
        let mut v = look(&self.prints(channel, ""));
        let tunes = self.sounds.tunes();
        for h in v.habits.iter_mut() {
            // "baltic-levity" -> "Baltic Levity"
            if let Some(t) = tunes.iter().find(|t| h.what == "Music" && t.id == h.value) {
                h.value = t.title.clone();
            }
        }
        v
    }

    /// What the videos of a channel told already: their titles, and their sources in one text.
    pub fn told(&self, channel: &str) -> (Vec<String>, String) {
        let made: Vec<Script> = self.videos(channel).unwrap_or_default().iter().filter_map(|v| self.read_script(channel, v).ok()).collect();
        (made.iter().map(|m| m.get("title").to_string()).collect(), made.iter().flat_map(|m| m.sources.clone()).collect::<Vec<_>>().join("\n"))
    }

    /// The music that fits a channel; all of it, when nothing fits.
    pub(crate) fn tunes_for(&self, channel: &Channel) -> Vec<String> {
        let tunes = self.sounds.tunes();
        let fits = |c: &&Choice| channel.music.is_empty() || c.tags.iter().any(|t| channel.music.contains(t));
        let music: Vec<String> = tunes.iter().filter(fits).map(|t| t.id.clone()).collect();
        if music.is_empty() { tunes.into_iter().map(|t| t.id).collect() } else { music }
    }

    /// How the next video of a channel is told.
    pub fn recipe(&self, channel: &Channel, kind: &Kind) -> Recipe {
        let (before, now) = (self.prints(channel, ""), self.with_looks_in_use(channel));
        let mut r = next(&before, &now, kind, &self.tunes_for(channel), before.len() * 31 + 7);
        if r.style.is_empty() && now.style != channel.style {
            r.style = now.style;
        }
        r
    }
}
