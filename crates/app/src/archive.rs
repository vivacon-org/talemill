//! The archive of channels and styles: a list of names in archive.toml. What is on it stays
//! where and as it is, it is only not offered any more, until it is deleted for good.
use crate::Studio;
use crate::channels::{safe, save};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
pub use studio_domain::archive::{Archive, Item, What};
use studio_domain::channel::Channel;
use studio_domain::style::Style;

/// Two changes at the same moment must not lose one of them.
static ONE: Mutex<()> = Mutex::new(());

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

impl Studio {
    fn read_archive(&self) -> Result<Archive> {
        let f = self.root.join("archive.toml");
        if !f.exists() {
            return Ok(Archive::default());
        }
        toml::from_str(&std::fs::read_to_string(&f)?).with_context(|| f.display().to_string())
    }

    /// What is in the archive. When its file cannot be read, everything is shown.
    pub fn archive(&self) -> Archive {
        self.read_archive().map_err(|e| eprintln!("{e:#}")).unwrap_or_default()
    }

    fn home_of(&self, what: What, id: &str) -> Result<PathBuf> {
        Ok(match what {
            What::Channels => self.root.join("channels").join(safe(id)?),
            What::Styles => self.root.join("packs/styles").join(format!("{}.toml", safe(id)?)),
        })
    }

    /// Into the archive, on this day; an empty day takes it out again.
    pub fn put_away(&self, what: What, id: &str, day: &str) -> Result<()> {
        let there = self.home_of(what, id)?.exists();
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut a = self.read_archive()?;
        if day.is_empty() {
            a.of_mut(what).remove(id);
        } else {
            ensure!(is_day(day), "'{day}' is not a day");
            ensure!(there, "'{id}' does not exist any more");
            ensure!(what != What::Styles || id != Style::default().id, "this look always stays: it stands in when another one is missing");
            a.of_mut(what).insert(id.into(), day.into());
        }
        save(&self.root.join("archive.toml"), &format!("# What the page Settings does not show any more. Nothing here is deleted.\n{}", toml::to_string(&a)?))
    }

    /// All channels or all styles, with what hangs on them.
    pub fn items(&self, what: What) -> Vec<Item> {
        let (away, channels) = (self.archive(), self.channels());
        let since = |id: &str| away.of(what).get(id).cloned().unwrap_or_default();
        if what == What::Channels {
            let item = |c: Channel| Item {
                since: since(&c.id),
                videos: self.videos(&c.id).map_or(0, |v| v.len()),
                bytes: size(&self.root.join("channels").join(&c.id)) + size(&self.root.join("output").join(&c.id)),
                id: c.id.clone(),
                name: c.name.clone(),
                channel: Some(c),
                ..Default::default()
            };
            return channels.into_iter().map(item).collect();
        }
        let mut used = BTreeMap::<String, usize>::new();
        for c in &channels {
            for s in self.videos(&c.id).unwrap_or_default().iter().filter_map(|v| self.read_script(&c.id, v).ok()) {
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

    /// Deletes something in the archive with all that belongs to it. There is no way back.
    pub fn delete_for_good(&self, what: What, id: &str) -> Result<()> {
        let home = self.home_of(what, id)?;
        ensure!(self.read_archive()?.has(what, id), "only what is in the archive can be deleted");
        match what {
            What::Channels => {
                wipe(&self.root.join("output").join(id))?;
                if let Some(l) = &self.ledger {
                    l.channel_deleted(id)?;
                }
                // last: when something stops this, the channel is still in the archive
                wipe(&home)?;
            }
            What::Styles if home.exists() => std::fs::remove_file(&home)?,
            // somebody deleted the file by hand
            What::Styles => {}
        }
        self.put_away(what, id, "")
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
