//! What the next videos could be about. A topic belongs to a way of telling and has a spirit: how
//! it should feel. It waits in the database until somebody tells it, also when its channel is gone.
use crate::Studio;
use crate::channels::pinned;
use crate::learn::LEARNED;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeSet;
use studio_domain::channel::Channel;
use studio_domain::library::{Past, State, Topic};
use studio_domain::script::{self, Script};
use studio_domain::truth::{FICTION, Truth};

/// Who brings a topic, when it is no channel that is gone.
pub const FOUND: &str = "found";
pub const TEAM: &str = "team";
/// It came with the way of telling (packs/kinds).
pub const STUDIO: &str = "studio";

impl Studio {
    /// The topics that nobody told yet in this way, the newest first.
    pub fn topics(&self, kind: &str) -> Result<Vec<Topic>> {
        Ok(self.library.topics(kind)?.into_iter().filter(|t| t.state == State::Open).collect())
    }

    /// Somebody has an idea for later.
    pub fn add_topic(&self, channel: &Channel, t: Topic) -> Result<()> {
        let line = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        let t = Topic { id: 0, kind: channel.kind.clone(), topic: line(&t.topic), hook: line(&t.hook), spirit: line(&t.spirit), origin: if t.origin == LEARNED { LEARNED } else { TEAM }.into(), country: t.country, invented: t.invented, ..Default::default() };
        ensure!(!t.topic.is_empty(), "write a few words about the topic first");
        ensure!([&t.topic, &t.hook, &t.spirit].iter().all(|x| x.len() < 600) && t.country.len() < 20, "this is too long for a topic");
        if self.library.add_topics(std::slice::from_ref(&t))? == 0 {
            // what was taken off the list may come back
            let old = self.library.topics(&t.kind)?.into_iter().find(|o| o.state == State::Dropped && o.topic.eq_ignore_ascii_case(&t.topic));
            self.want_topic(old.context("this topic is on the list already, or there is a video about it")?.id)?;
            self.library.add_topics(&[t])?;
        }
        Ok(())
    }

    /// Asks for new ones and puts them on the list.
    pub fn find_topics(&self, channel: &Channel, truth: Truth) -> Result<Vec<Topic>> {
        let kind = self.kind(&channel.kind).with(truth);
        let (mut have, used) = self.told(&channel.id);
        // also those that nobody wanted: they are not offered twice
        have.extend(self.library.topics(&kind.id)?.into_iter().map(|t| t.topic));
        let new: Vec<Topic> = self.ideas(channel, &kind, &have, &used)?.into_iter().map(|i| Topic { kind: kind.id.clone(), topic: i.topic, hook: i.hook, origin: FOUND.into(), invented: kind.invented(), ..Default::default() }).collect();
        ensure!(self.library.add_topics(&new)? > 0, "No new ideas this time. Try again.");
        self.topics(&kind.id)
    }

    /// Nobody wants it.
    pub fn drop_topic(&self, id: u64) -> Result<()> {
        self.library.topic_is(id, State::Dropped, "")
    }
    /// Somebody wants it again.
    pub fn want_topic(&self, id: u64) -> Result<()> {
        self.library.topic_is(id, State::Open, "")
    }

    /// There is a video about it now.
    pub fn topic_told(&self, id: u64, channel: &str, slug: &str) -> Result<()> {
        if id == 0 { Ok(()) } else { self.library.topic_is(id, State::Made, &format!("{channel}/{slug}")) }
    }

    /// It was a video once: brings back its script. Answers the channel and the video.
    pub fn tell_again(&self, id: u64) -> Result<(String, String)> {
        let t = self.library.topic(id)?.context("this topic does not exist any more")?;
        ensure!(!t.script.is_empty(), "this topic was never a video, so there is no script to bring back");
        let channel = self.library.channels()?.into_iter().find(|c| c.kind == t.kind).context("no channel tells its stories in this way")?;
        let s = script::parse(&t.script)?;
        let slug = self.free_slug(&channel.id, s.get("title"))?;
        self.save_script(&channel.id, &slug, &s)?;
        self.topic_told(id, &channel.id, &slug)?;
        Ok((channel.id, slug))
    }

    /// Two channels told about the same article: the second story is known by its title.
    pub(crate) fn apart(&self, mut all: Vec<Topic>) -> Result<Vec<Topic>> {
        let have = self.library.topics("")?;
        for t in all.iter_mut().filter(|t| !t.script.is_empty() && !t.hook.is_empty()) {
            if have.iter().any(|h| (&h.kind, &h.topic) == (&t.kind, &t.topic) && h.origin != t.origin && (h.state != State::Open || !h.script.is_empty())) {
                t.topic.clone_from(&t.hook);
            }
        }
        Ok(all)
    }

    /// Channels that were removed, and what they were like.
    pub fn past_channels(&self) -> Result<Vec<Past>> {
        self.library.past_channels()
    }
}

/// The channel as the writer sees it who gets this topic.
pub fn in_spirit(mut c: Channel, spirit: &str) -> Channel {
    let spirit = spirit.trim();
    if !spirit.is_empty() {
        c.tone = [c.tone.trim(), &format!("The spirit of this video: {spirit}")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(". ");
    }
    c
}

/// How a channel talks, as the spirit of its topics.
fn spirit(c: &Channel) -> String {
    [c.tone.trim(), c.about.trim()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(". ")
}

/// What stays of a channel: every video as a topic with its script.
pub(crate) fn topics_of(c: &Channel, videos: Vec<Script>) -> Vec<Topic> {
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for s in videos {
        // a script that says nothing is a told story
        let kind = Some(s.get("kind")).filter(|k| !k.is_empty()).unwrap_or("story").to_string();
        let title = s.get("title").to_string();
        // the article it was made from; a second video about the same one has only its title
        let article = s.sources.first().and_then(|x| x.split('"').nth(1)).unwrap_or(&title).to_string();
        let topic = [article, title.clone()].into_iter().find(|t| !t.is_empty() && seen.insert((kind.clone(), t.clone())));
        let Some(topic) = topic else { continue };
        let invented = s.get("own") == FICTION;
        // a video that is made of others cannot come back without them
        let whole = s.scenes.iter().all(|x| x.include.is_empty());
        let script = if whole { script::print(&pinned(s, c)) } else { String::new() };
        out.push(Topic { kind, topic, hook: title, spirit: spirit(c), origin: c.name.clone(), script, invented, ..Default::default() });
    }
    out
}
