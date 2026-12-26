//! Where the videos were posted, and what became of them. The ledger remembers it, together with
//! what a video was like on that day: later this says which look and which beginning work.
use crate::{Episode, Studio};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use studio_domain::ledger::{NewPost, Numbers, Post, Snapshot, at_home, place, place_name};
use studio_domain::ports::Ledger;
use studio_domain::variety::Print;

/// What is known about the finished film.
#[derive(Default)]
pub struct Film {
    pub seconds: Option<f32>,
    pub score: Option<f32>,
    /// The fingerprint of the script it was made from.
    pub made_from: String,
}

impl Studio {
    fn book(&self) -> Result<&dyn Ledger> {
        self.ledger.as_deref().context("nobody remembers this: write ledger = \"sqlite\" into studio.toml and start the studio again")
    }

    pub fn posts(&self, channel: &str, slug: &str) -> Result<Vec<Post>> {
        self.ledger.as_ref().map_or(Ok(vec![]), |l| l.posts(channel, slug))
    }

    /// The videos of a channel that were posted. A list of videos is worth showing without it.
    pub fn posted(&self, channel: &str) -> BTreeSet<String> {
        let all = self.ledger.as_ref().map_or(Ok(vec![]), |l| l.posted(channel));
        all.unwrap_or_else(|e| { eprintln!("{e:#}"); vec![] }).into_iter().collect()
    }

    pub fn add_post(&self, e: &Episode, n: &NewPost, film: Film) -> Result<u64> {
        let (platform, aspect) = place(&n.place).context("choose where you posted it")?;
        let link = n.link.trim();
        ensure!(link.is_empty() || (link.len() < 500 && at_home(platform, link)), "this is not an address of {}; copy it from there, with https://", place_name(platform, aspect));
        let s = &e.script;
        let p = Print::of(s, &e.channel);
        let told = [("shape", p.shape.as_str()), ("opening", p.opening), ("ending", p.ending), ("hand", &p.hand), ("place", &p.place), ("length", s.get("length")), ("series", s.get("series"))];
        let told: BTreeMap<String, String> = told.into_iter().filter(|t| !t.1.is_empty()).map(|(k, v)| (k.into(), v.into())).collect();
        self.book()?.add_post(&Post {
            channel: e.channel.id.clone(),
            slug: e.slug.clone(),
            platform: platform.into(),
            aspect: aspect.into(),
            language: "en".into(),
            link: link.into(),
            posted_on: n.day.clone(),
            was: Snapshot { title: p.title, kind: p.kind, style: e.style.id.clone(), voice: s.get("voice").into(), music: p.music, seconds: film.seconds, score: film.score, made_from: film.made_from, told },
            ..Default::default()
        })
    }

    pub fn remove_post(&self, id: u64) -> Result<()> {
        self.book()?.remove_post(id)
    }

    pub fn count(&self, post: u64, n: &Numbers) -> Result<()> {
        let all = [n.views, n.likes, n.comments, n.shares, n.minutes, n.cents];
        ensure!(all.iter().flatten().all(|x| *x >= 0) && n.kept.is_none_or(|k| k >= 0.0), "these numbers cannot be less than 0");
        ensure!(all.iter().any(Option::is_some) || n.kept.is_some() || n.followers.is_some(), "type in at least one number");
        self.book()?.count(post, n)
    }

    /// The posts stay for the statistics; a new video with this name does not get them.
    pub fn forget_video(&self, channel: &str, slug: &str) -> Result<()> {
        self.ledger.as_ref().map_or(Ok(()), |l| l.video_removed(channel, slug))
    }
}
