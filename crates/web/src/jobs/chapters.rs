//! One idea -> chapters, each a short video of its own -> one long video.
use super::desk::{Desk, Telling};
use super::made::{WARNINGS, WRITER};
use super::make::{describe, translate};
use super::steps::{CHAPTERS, LINKS, VOICE};
use super::worker::Next;
use crate::Server;
use anyhow::{Result, ensure};
use studio_api::Order;
use studio_app::topics::in_spirit;
use studio_domain::length::format;

/// "again": the studio was closed during the first try.
pub fn write(s: &Server, d: &Desk, o: &Order, again: bool) -> Result<Next> {
    let st = &s.studio;
    if !st.has_video(&o.channel, &o.slug)? {
        // every chapter that was ready is a video in the list; all of them again would double them
        ensure!(!again, "the studio was closed while it wrote the chapters. Those that were ready are in your list of videos; order the long video again for new ones");
        script(s, d, o)?;
        // the long video shows the pictures of its chapters, so they are described there
        for x in st.read_script(&o.channel, &o.slug)?.scenes.iter().filter(|x| !x.include.is_empty()) {
            describe(s, d, &st.open_video(&o.channel, x.include.rsplit('/').next().unwrap_or("").trim())?)?;
        }
    }
    let e = st.open_video(&o.channel, &o.slug)?;
    d.step(VOICE)?;
    let (_, b) = s.shelf.plan(st, &e)?;
    if o.look_first {
        translate(s, d, &e, &b)?;
        return Ok(Next::default());
    }
    // the chapters become Shorts, one after the other; each says where the full video is
    let mut shorts = vec![];
    if o.shorts {
        for x in st.read_script(&o.channel, &o.slug)?.scenes.iter().filter(|x| !x.include.is_empty()) {
            let slug = x.include.rsplit('/').next().unwrap_or("").trim();
            let mut chapter = st.read_script(&o.channel, slug)?;
            chapter.meta.insert("full".into(), o.slug.clone());
            st.save_script(&o.channel, slug, &chapter)?;
            shorts.push((slug.to_string(), chapter.get("title").to_string()));
        }
    }
    Ok(Next { formats: vec![format(&e.script)], shorts, teaser: true })
}

/// Writes the chapters and the video that joins them.
fn script(s: &Server, d: &Desk, o: &Order) -> Result<()> {
    let st = &s.studio;
    let mut channel = in_spirit(st.channel_as(&o.channel, &o.kind)?, &o.spirit);
    for (to, v) in [(&mut channel.style, &o.style), (&mut channel.voice, &o.voice)] {
        if !v.is_empty() {
            to.clone_from(v);
        }
    }
    let kind = st.kind(&channel.kind).with(o.truth).calm(o.calm);
    // the looks of a channel take turns from video to video, not from chapter to chapter
    if o.style.is_empty() {
        let look = st.recipe(&channel, &kind).style;
        if !look.is_empty() {
            channel.style = look;
        }
    }
    channel.looks.clear();
    d.step(CHAPTERS)?;
    // a chapter that is written is spoken while the next one is being written
    let (warnings, mut script) = st.rehearse(|voice| -> Result<_> {
        let (chapters, warnings) = st.write_chapters(&o.idea, &channel, &kind, &o.wish.points, &Telling { desk: d, voice, stage: &|_| None })?;
        d.step(LINKS)?;
        Ok((warnings, st.join_chapters(&o.idea, &channel, &kind, &chapters)?))
    })?;
    if !o.music.is_empty() {
        script.meta.insert("music".into(), o.music.clone());
    }
    if o.teaser {
        // whoever looks first gets the teaser when the film is made
        script.meta.insert("teaser".into(), "yes".into());
    }
    st.save_script(&o.channel, &o.slug, &script)?;
    st.topic_told(o.topic, &o.channel, &o.slug)?;
    let e = st.open_video(&o.channel, &o.slug)?;
    st.keep_note(&e, WARNINGS, &warnings)?;
    st.keep_note(&e, WRITER, &st.clock.take())
}
