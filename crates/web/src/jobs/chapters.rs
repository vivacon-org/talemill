//! One idea -> chapters, each a short video of its own -> one long video.
use super::desk::{Desk, Telling};
use super::made::keep;
use super::make::translate;
use super::steps::{CHAPTERS, LINKS, VOICE};
use super::worker::Next;
use crate::Server;
use anyhow::{Result, ensure};
use studio_api::Order;
use studio_domain::storyboard::Aspect;

/// "again": the studio was closed during the first try.
pub fn write(s: &Server, d: &Desk, o: &Order, again: bool) -> Result<Next> {
    let st = &s.studio;
    let file = st.video_file(&o.channel, &o.slug)?;
    if !file.exists() {
        // every chapter that was ready is a video in the list; all of them again would double them
        ensure!(!again, "the studio was closed while it wrote the chapters. Those that were ready are in your list of videos; order the long video again for new ones");
        script(s, d, o)?;
    }
    let e = st.open(&file)?;
    d.step(VOICE)?;
    let (_, b) = s.shelf.plan(st, &e)?;
    if o.look_first {
        translate(s, d, &e, &b)?;
        return Ok(Next::default());
    }
    // the chapters become Shorts, one after the other
    let mut shorts = vec![];
    if o.formats.iter().any(|f| f == "tall") {
        for x in st.read_script(&o.channel, &o.slug)?.scenes.iter().filter(|x| !x.include.is_empty()) {
            let slug = x.include.rsplit('/').next().unwrap_or("").trim();
            shorts.push((slug.to_string(), st.read_script(&o.channel, slug)?.get("title").to_string()));
        }
    }
    Ok(Next { formats: vec![Aspect::Wide], shorts })
}

/// Writes the chapters and the video that joins them.
fn script(s: &Server, d: &Desk, o: &Order) -> Result<()> {
    let st = &s.studio;
    let mut channel = st.channel(&o.channel)?;
    for (to, v) in [(&mut channel.style, &o.style), (&mut channel.voice, &o.voice)] {
        if !v.is_empty() {
            to.clone_from(v);
        }
    }
    let kind = st.kind(if o.kind.is_empty() { &channel.kind } else { &o.kind });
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
    st.save_script(&o.channel, &o.slug, &script)?;
    let e = st.open(&st.video_file(&o.channel, &o.slug)?)?;
    keep(&e, "warnings.json", &warnings)?;
    // how long the writer took for every answer
    keep(&e, "writer.json", &st.clock.take())
}
