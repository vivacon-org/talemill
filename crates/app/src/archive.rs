//! The archive of channels and styles. What is in it stays where and as it is, it is only not
//! offered any more, until it is deleted for good. A channel that is deleted leaves its topics.
use crate::Studio;
use crate::channels::safe;
use crate::topics::topics_of;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::path::Path;
pub use studio_domain::archive::{Archive, Item, What};
use studio_domain::channel::Channel;
use studio_domain::library::{Past, records};
use studio_domain::style::Style;

/// How many bytes are in a folder.
fn size(dir: &Path) -> u64 {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    all.filter_map(|f| f.metadata().ok().map(|m| if m.is_dir() { size(&f.path()) } else { m.len() })).sum()
}

fn wipe(dir: &Path) -> Result<()> {
    if dir.exists() { std::fs::remove_dir_all(dir).with_context(|| dir.display().to_string()) } else { Ok(()) }
}

fn is_day(t: &str) -> bool {
    t.len() == 10 && t.bytes().enumerate().all(|(i, b)| if matches!(i, 4 | 7) { b == b'-' } else { b.is_ascii_digit() })
}

fn shelf(what: What) -> &'static str {
    match what {
        What::Channels => records::AWAY_CHANNELS,
        What::Styles => records::AWAY_STYLES,
    }
}

impl Studio {
    fn away(&self, what: What) -> Result<BTreeMap<String, String>> {
        Ok(self.library.records(shelf(what))?.into_iter().map(|(id, day)| (id, serde_json::from_str(&day).unwrap_or_default())).collect())
    }

    /// What is in the archive. When nobody can tell, everything is shown.
    pub fn archive(&self) -> Archive {
        let all = |what| self.away(what).unwrap_or_else(|e| { eprintln!("{e:#}"); BTreeMap::new() });
        Archive { channels: all(What::Channels), styles: all(What::Styles) }
    }

    /// Into the archive, on this day; an empty day takes it out again.
    pub fn put_away(&self, what: What, id: &str, day: &str) -> Result<()> {
        safe(id)?;
        if day.is_empty() {
            return self.library.forget(shelf(what), id);
        }
        ensure!(is_day(day), "'{day}' is not a day");
        let there = match what {
            What::Channels => self.channel(id).is_ok(),
            What::Styles => self.style(id).id == id,
        };
        ensure!(there, "'{id}' does not exist any more");
        ensure!(what != What::Styles || id != Style::default().id, "this look always stays: it stands in when another one is missing");
        self.library.keep(shelf(what), id, &serde_json::to_string(day)?)
    }

    /// All channels or all styles, with what hangs on them.
    pub fn items(&self, what: What) -> Vec<Item> {
        let (away, channels) = (self.archive(), self.channels());
        let since = |id: &str| away.of(what).get(id).cloned().unwrap_or_default();
        if what == What::Channels {
            let item = |c: Channel| Item {
                since: since(&c.id),
                videos: self.videos(&c.id).map_or(0, |v| v.len()),
                bytes: size(&self.root.join("output").join(&c.id)),
                id: c.id.clone(),
                name: c.name.clone(),
                channel: Some(c),
                ..Default::default()
            };
            return channels.into_iter().map(item).collect();
        }
        let mut used = BTreeMap::<String, usize>::new();
        for c in &channels {
            for (_, s) in self.scripts(&c.id) {
                let own = s.get("style");
                *used.entry(if own.is_empty() { &c.style } else { own }.to_string()).or_default() += 1;
            }
        }
        let normal = Style::default().id;
        let next: Vec<Channel> = channels.iter().filter(|c| !away.has(What::Channels, &c.id)).map(|c| self.with_looks_in_use(c)).collect();
        let item = |s: Style| Item {
            since: since(&s.id),
            videos: used.get(&s.id).copied().unwrap_or(0),
            used_by: next.iter().filter(|c| c.style == s.id).map(|c| (c.id.clone(), c.name.clone())).collect(),
            stays: s.id == normal,
            id: s.id,
            name: s.name,
            ..Default::default()
        };
        // what this computer cannot draw is not offered, but it can be thrown out of the archive
        self.styles().into_iter().filter(|s| away.has(What::Styles, &s.id) || self.artist.ready(s).is_ok()).map(item).collect()
    }

    /// Deletes something in the archive with all that belongs to it. There is no way back, but of
    /// a channel the topics stay, and what it was like.
    pub fn delete_for_good(&self, what: What, id: &str) -> Result<()> {
        safe(id)?;
        ensure!(self.away(what)?.contains_key(id), "only what is in the archive can be deleted");
        match what {
            What::Channels => self.retire(id, "").map(|_| ())?,
            What::Styles => self.delete_style(id)?,
        }
        self.put_away(what, id, "")
    }

    /// Ends a channel: its films, scripts, subtitles and numbers go. Its topics wait for another day
    /// in the channels that tell in the same way. Answers how many topics that were.
    pub fn retire(&self, id: &str, why: &str) -> Result<usize> {
        let c = self.channel(safe(id)?)?;
        let videos: Vec<_> = self.scripts(id).into_iter().map(|s| s.1).collect();
        let past = Past { videos: videos.len(), why: why.into(), channel: c, ..Default::default() };
        let topics = self.apart(topics_of(&past.channel, videos))?;
        wipe(&self.root.join("output").join(id))?;
        wipe(&self.trash(id)?)?;
        if let Some(l) = &self.ledger {
            l.channel_deleted(id)?;
        }
        // last: when something stops this, the channel is still there
        self.library.retire_channel(&past, &topics)?;
        Ok(topics.len())
    }

    /// The channel as its next video sees it: looks in the archive take no turn. A channel that
    /// has no other look keeps the one it has.
    pub(crate) fn with_looks_in_use(&self, channel: &Channel) -> Channel {
        let away = self.archive();
        let mut c = channel.clone();
        c.keep_looks(|l| !away.has(What::Styles, l));
        c
    }
}
