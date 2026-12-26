//! One idea -> chapters, each a short video of its own -> one long video.
use super::desk::{Desk, Telling};
use super::made::keep;
use super::make::translate;
use super::steps::{CHAPTERS, LINKS, VOICE};
use super::worker::Next;
use crate::Server;
use anyhow::Result;
use studio_api::Order;
use studio_domain::storyboard::Aspect;

pub fn write(s: &Server, d: &Desk, o: &Order) -> Result<Next> {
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
    let (chapters, warnings, mut script) = st.rehearse(|voice| -> Result<_> {
        let (chapters, warnings) = st.write_chapters(&o.idea, &channel, &kind, &o.wish.points, &Telling { desk: d, voice, stage: &|_| None })?;
        d.step(LINKS)?;
        let script = st.join_chapters(&o.idea, &channel, &kind, &chapters)?;
        Ok((chapters, warnings, script))
    })?;
    if !o.music.is_empty() {
        script.meta.insert("music".into(), o.music.clone());
    }
    st.save_script(&o.channel, &o.slug, &script)?;
    let e = st.open(&st.video_file(&o.channel, &o.slug)?)?;
    keep(&e, "warnings.json", &warnings)?;
    // how long the writer took for every answer
    keep(&e, "writer.json", &st.clock.take())?;
    d.step(VOICE)?;
    let (_, b) = s.shelf.plan(st, &e)?;
    if o.look_first {
        translate(s, d, &e, &b)?;
        return Ok(Next::default());
    }
    // the chapters become Shorts, one after the other
    let shorts = if o.formats.iter().any(|f| f == "tall") { chapters.into_iter().map(|c| (c.slug, c.title)).collect() } else { vec![] };
    Ok(Next { formats: vec![Aspect::Wide], shorts })
}
