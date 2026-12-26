//! The studio as text files. The database is the only place where people work; a folder is for
//! looking at everything with an editor, for a copy, and for taking it to another studio:
//!
//!   topics.toml, past-channels.toml
//!   <channel>/channel.toml, topics.toml
//!   <channel>/videos/<video>.vs
//!   <channel>/subtitles/<video>.<language>.toml
//!
//! example/ is such a folder. A studio without channels begins with it.
use crate::Studio;
use crate::channels::{read_channel, safe};
use crate::topics::topics_of;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::fs::{create_dir_all, read_dir, read_to_string, write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use studio_domain::channel::Channel;
use studio_domain::library::{Past, Topic, Written};
use studio_domain::script::{self, Script};
use studio_domain::subtitle::{LANGUAGES, Track, language};

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Lists {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    topic: Vec<Topic>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    past: Vec<Past>,
}

const TOPICS: &str = "topics.toml";
const PAST: &str = "past-channels.toml";

fn inside(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
    v.sort();
    v
}

fn of_kind(dir: &Path, kind: &str) -> Vec<(String, PathBuf)> {
    let name = |f: &PathBuf| f.file_name()?.to_str()?.strip_suffix(kind).map(String::from);
    inside(dir).into_iter().filter_map(|f| Some((name(&f)?, f))).collect()
}

fn lists(f: &Path) -> Result<Lists> {
    if !f.exists() {
        return Ok(Lists::default());
    }
    toml::from_str(&read_to_string(f)?).with_context(|| f.display().to_string())
}

/// When the file was changed, in seconds since 1970.
fn when(f: &Path) -> u64 {
    f.metadata().and_then(|m| m.modified()).ok().and_then(|t| Some(t.duration_since(UNIX_EPOCH).ok()?.as_secs())).unwrap_or(0)
}

impl Studio {
    /// Brings a folder into the studio: one channel, or many. Only what is new comes in; what the
    /// studio has already stays as it is. Answers what happened, one sentence each.
    pub fn bring(&self, dir: &Path) -> Result<Vec<String>> {
        let one = dir.join("channel.toml").exists();
        let channels: Vec<PathBuf> = if one { vec![dir.into()] } else { inside(dir).into_iter().filter(|d| d.join("channel.toml").exists()).collect() };
        let mut said = vec![];
        for c in &channels {
            said.push(self.bring_channel(c)?);
        }
        if !one {
            let new = self.library.add_topics(&lists(&dir.join(TOPICS))?.topic)?;
            let known = self.library.past_channels()?;
            let past: Vec<Past> = lists(&dir.join(PAST))?.past.into_iter().filter(|p| known.iter().all(|k| k.channel.id != p.channel.id)).collect();
            for p in past.iter().filter(|p| !channels.iter().any(|c| c.ends_with(&p.channel.id))) {
                self.library.retire_channel(p, &[])?;
            }
            said.push(format!("{new} new topics, {} channels of the past", past.len()));
        }
        ensure!(!channels.is_empty() || said.iter().any(|s| !s.starts_with("0 new topics, 0 ")), "there is no channel and no new topic in {}", dir.display());
        Ok(said)
    }

    fn bring_channel(&self, dir: &Path) -> Result<String> {
        let id = safe(dir.canonicalize()?.file_name().and_then(|n| n.to_str()).unwrap_or(""))?.to_string();
        let c = Channel { id: id.clone(), ..read_channel(&dir.join("channel.toml"))? };
        let c = Channel { kind: self.kind(&c.kind).id, ..c };
        let wanted: Vec<Topic> = lists(&dir.join(TOPICS))?.topic.into_iter().map(|t| if t.kind.is_empty() { Topic { kind: c.kind.clone(), ..t } } else { t }).collect();
        let videos: Vec<(String, u64, String, Script)> = of_kind(&dir.join("videos"), ".vs").into_iter().map(|(slug, f)| {
            let text = read_to_string(&f)?;
            let s = script::parse(&text).with_context(|| f.display().to_string())?;
            Ok((slug, when(&f), text, s))
        }).collect::<Result<_>>()?;
        let all = self.library.channels()?;
        let there = all.iter().any(|o| o.id == id);
        if let Some(o) = all.iter().find(|o| o.kind == c.kind).filter(|_| !there) {
            // nothing is lost: what it told becomes topics for the channel that is there
            let mut topics = self.apart(topics_of(&c, videos.iter().map(|v| v.3.clone()).collect()))?;
            topics.extend(wanted);
            let past = Past { videos: videos.len(), why: format!("every way of telling has one channel, and this one is told by \"{}\"", o.name), channel: c, ..Default::default() };
            self.library.retire_channel(&past, &topics)?;
            return Ok(format!("{}: {} tells in this way already, so its {} topics are on the list", past.channel.name, o.name, topics.len()));
        }
        if !there {
            self.save_channel(c.clone())?;
        }
        let (mut new, mut tracks) = (0, 0);
        for (slug, at, text, s) in videos {
            if self.has_video(&id, &slug)? {
                continue;
            }
            self.library.save_video(&Written { channel: id.clone(), title: s.get("title").into(), script: text, changed_at: at, slug: slug.clone(), ..Default::default() }, None)?;
            new += 1;
            for l in LANGUAGES.iter() {
                let f = dir.join("subtitles").join(format!("{slug}.{}.toml", l.code));
                if f.exists() {
                    let t: Track = toml::from_str(&read_to_string(&f)?).with_context(|| f.display().to_string())?;
                    self.library.save_track(&id, &slug, &Track { language: l.code.into(), ..t }, when(&f))?;
                    tracks += 1;
                }
            }
        }
        let topics = self.library.add_topics(&wanted)?;
        Ok(format!("{}: {new} new videos, {tracks} subtitles, {topics} new topics", c.name))
    }

    /// Writes everything that is text into a new folder.
    pub fn hand_out(&self, dir: &Path) -> Result<()> {
        ensure!(inside(dir).is_empty(), "{} is not empty; choose a new folder", dir.display());
        for c in self.library.channels()? {
            let to = dir.join(&c.id);
            create_dir_all(to.join("videos"))?;
            write(to.join("channel.toml"), toml::to_string_pretty(&Channel { id: String::new(), ..c.clone() })?)?;
            for w in self.library.videos(&c.id)? {
                write(to.join("videos").join(format!("{}.vs", w.slug)), &w.script)?;
                for (t, _) in self.library.tracks(&c.id, &w.slug)? {
                    create_dir_all(to.join("subtitles"))?;
                    let head = format!("# {} subtitles. Change what stands after \"to\"; own = true keeps a line as you wrote it.\n", language(&t.language).map_or(t.language.as_str(), |l| l.english));
                    write(to.join("subtitles").join(format!("{}.{}.toml", w.slug, t.language)), head + &toml::to_string_pretty(&t)?)?;
                }
            }
        }
        let topic = self.library.topics("")?.into_iter().map(|t| Ok(Topic { id: 0, ..self.library.topic(t.id)?.unwrap_or(t) })).collect::<Result<_>>()?;
        write(dir.join(TOPICS), toml::to_string_pretty(&Lists { topic, ..Default::default() })?)?;
        Ok(write(dir.join(PAST), toml::to_string_pretty(&Lists { past: self.library.past_channels()?, ..Default::default() })?)?)
    }
}
