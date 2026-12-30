//! How the videos of a channel were told so far, so that the next one is told in another way
//! (domain/variety.rs has the rules).
use crate::Studio;
use studio_domain::channel::Channel;
use studio_domain::kind::Kind;
use studio_domain::ports::Choice;
use studio_domain::script::Script;
use studio_domain::teaser::is_teaser;
use studio_domain::variety::{Print, Recipe, Variety, look, next};

impl Studio {
    /// The videos of a channel, the newest first, without "but". A long video that shows other
    /// videos, and a teaser that shows a part of one, repeat them on purpose and do not count.
    pub fn prints(&self, channel: &Channel, but: &str) -> Vec<Print> {
        let others = self.scripts(&channel.id).into_iter().filter(|s| s.0 != but).map(|s| s.1);
        others.filter(|s| s.scenes.iter().all(|x| x.include.is_empty()) && !is_teaser(s)).map(|s| Print::of(&s, channel).chosen(&self.kind_of(&s))).collect()
    }

    /// Would somebody who sees the last videos one after the other see a pattern?
    pub fn variety(&self, channel: &Channel) -> Variety {
        let mut v = look(&self.prints(channel, ""));
        for h in v.habits.iter_mut() {
            // "baltic-levity" -> "Baltic Levity", "painted-anime" -> "Anime film"
            let name = match h.what.as_str() {
                "Music" => self.sounds.tunes().into_iter().find(|t| t.id == h.value).map(|t| t.title),
                "Look" => self.styles().into_iter().find(|s| s.id == h.value).map(|s| s.name),
                _ => None,
            };
            h.value = name.unwrap_or(std::mem::take(&mut h.value));
        }
        v
    }

    /// What the videos of a channel told already: their titles, and their sources in one text.
    pub fn told(&self, channel: &str) -> (Vec<String>, String) {
        let made: Vec<Script> = self.scripts(channel).into_iter().map(|s| s.1).collect();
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
        self.recipe_after(&[], channel, kind)
    }

    /// The same, after stories that nobody finds in the channel because they are chapters of the long
    /// video that is being written; the newest first.
    pub(crate) fn recipe_after(&self, chapters: &[Print], channel: &Channel, kind: &Kind) -> Recipe {
        let (before, now) = ([chapters.to_vec(), self.prints(channel, "")].concat(), self.with_looks_in_use(channel));
        let mut r = next(&before, &now, kind, &self.tunes_for(channel), before.len() * 31 + 7);
        if r.style.is_empty() && now.style != channel.style {
            r.style = now.style;
        }
        r
    }
}
