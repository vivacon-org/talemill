//! The teaser of a long video: a video of its own in the list, written and drawn like all others.
use super::desk::Desk;
use super::made::IMPROVED;
use super::make::describe;
use super::queue::Work;
use super::steps::{MOMENT, PROOF, VOICE};
use super::worker::Next;
use crate::Server;
use anyhow::{Context, Result, ensure};
use studio_api::Job;
use studio_domain::length::{format, is_long};
use studio_domain::script::Script;

/// The note beside a long video that its teaser was ordered: the film can be made again and again,
/// and somebody who threw the teaser away does not get it back each time.
const ORDERED: &str = "teaser";

/// Puts a new teaser for this video on the list.
pub fn order(s: &Server, channel: &str, long: &str) -> Result<Job> {
    let st = &s.studio;
    let e = st.open_video(channel, long)?;
    ensure!(is_long(&e.script), "only a long video needs a teaser: this one is a Short itself");
    let base = st.free_slug(channel, &format!("teaser {long}"))?;
    let free = |x: &String| !s.jobs.busy(channel, x) && st.has_video(channel, x).is_ok_and(|there| !there);
    let slug = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(free).context("name")?;
    st.keep_note(&e, ORDERED, &true)?;
    Ok(s.jobs.add(Work::Teaser { channel: channel.into(), slug, long: long.into() }, &format!("Teaser: {}", e.script.get("title"))))
}

/// The teaser that was wanted together with a long video, when the film is made for the first time.
pub fn with_the_film(s: &Server, channel: &str, long: &str) -> Result<()> {
    let e = s.studio.open_video(channel, long)?;
    if e.script.get("teaser") == "yes" && s.studio.note::<bool>(&e, ORDERED).is_none() {
        order(s, channel, long)?;
    }
    Ok(())
}

pub fn write(s: &Server, d: &Desk, channel: &str, slug: &str, long: &str) -> Result<Next> {
    let st = &s.studio;
    // a video means that the studio was closed after the writing
    if !st.has_video(channel, slug)? {
        d.step(MOMENT)?;
        let script: Script = st.tease(channel, long, &|t| d.note(t))?;
        st.save_script(channel, slug, &script)?;
    }
    let e = st.open_video(channel, slug)?;
    d.step(VOICE)?;
    st.speak_while(&e.script, &|| d.wanted())?;
    d.step(PROOF)?;
    let p = st.polish_video(channel, slug, &[format(&e.script)], &|t| d.note(t))?;
    st.keep_note(&e, IMPROVED, &[p.text()])?;
    let e = st.open_video(channel, slug)?;
    describe(s, d, &e)?;
    Ok(Next { formats: vec![format(&e.script)], ..Default::default() })
}
