//! A finished video once more, in another language: a video of its own in the list, with the same pictures.
use super::desk::Desk;
use super::make::describe;
use super::queue::Work;
use super::steps::{PROOF, RETELL, VOICE};
use super::worker::Next;
use crate::Server;
use anyhow::{Result, ensure};
use studio_api::Job;
use studio_domain::album::tongue;
use studio_domain::length::{format, is_long};

/// Puts the copy of this video on the list. Until it is told, the copy says what the first one says.
pub fn order(s: &Server, channel: &str, slug: &str, language: &str) -> Result<Job> {
    let st = &s.studio;
    st.ready_to_tell(language)?;
    // a video that shows other videos gets their scenes, and needs them no more
    let mut sc = st.whole_script(channel, slug)?;
    ensure!(sc.get("language") != language, "this video is told in {} already", tongue(language).name);
    ensure!(!sc.narration().trim().is_empty(), "there are no words yet");
    for k in ["posted", "teaser", "full"] {
        sc.meta.remove(k);
    }
    let title = sc.get("title").to_string();
    let base = st.free_slug(channel, &format!("{slug} {}", if language.is_empty() { "en" } else { language }))?;
    let free = |x: &String| !s.jobs.busy(channel, x) && st.has_video(channel, x).is_ok_and(|there| !there);
    let new = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(free).unwrap_or(base.clone());
    st.save_script(channel, &new, &sc)?;
    Ok(s.jobs.add(Work::Retell { channel: channel.into(), slug: new, language: language.into(), formats: vec![format(&sc)] }, &format!("{title} ({})", tongue(language).name)))
}

pub fn write(s: &Server, d: &Desk, channel: &str, slug: &str, language: &str) -> Result<Next> {
    let st = &s.studio;
    d.step(RETELL)?;
    if st.read_script(channel, slug)?.get("language") != language {
        st.retell_video(channel, slug, language, "", &|t| d.note(t))?;
    }
    let e = st.open_video(channel, slug)?;
    d.step(VOICE)?;
    st.speak_while(&e.script, &|| d.wanted())?;
    d.step(PROOF)?;
    // a sentence may have another length now, so the pauses and the places of the words are looked at again
    if !is_long(&e.script) {
        st.polish_video(channel, slug, &[format(&e.script)], &|t| d.note(t))?;
    }
    let e = st.open_video(channel, slug)?;
    describe(s, d, &e)?;
    Ok(Next { formats: vec![format(&e.script)], ..Default::default() })
}
