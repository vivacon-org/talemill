//! A script -> the finished files: films, thumbnails, subtitles, report.
use super::desk::Desk;
use super::made::{made, note_made};
use super::steps::{DESCRIBE, PAINT, RETELL, TRANSLATE, VOICE, drawing};
use crate::Server;
use crate::shelf::Shelf;
use anyhow::{Context, Result, anyhow, bail};
use studio_api::Order;
use studio_app::{Episode, Studio};
use studio_app::production::Watch;
use studio_domain::channel::Channel;
use studio_domain::length::format;
use studio_domain::lint::Level;
use studio_domain::shots::is_painted;
use studio_domain::script::{self, Script};
use studio_domain::storyboard::{Aspect, Storyboard};

pub fn films(s: &Server, d: &Desk, e: &Episode, formats: &[Aspect]) -> Result<()> {
    let st = &s.studio;
    let bad: Vec<String> = st.lint(e).into_iter().filter(|f| f.level == Level::Error).map(|f| f.message).collect();
    if !bad.is_empty() {
        bail!("{}", bad.join("; "));
    }
    d.step(VOICE)?;
    let (key, b) = s.shelf.plan(st, e)?;
    // a translator waits for an answer most of the time; drawing needs the processor
    let reports = std::thread::scope(|t| {
        let words = t.spawn(|| translate(s, d, e, &b));
        let reports = st.produce(e, &b, formats, 1.0, d);
        words.join().map_err(|_| anyhow!("the translator broke"))?.and(reports)
    })?;
    // a format that was not made again would show the old story
    if made(st, e).is_none_or(|m| m.key != key) {
        for a in [Aspect::Tall, Aspect::Wide].iter().filter(|a| !formats.contains(a)) {
            st.files.remove(&e.film(a.name()))?;
            st.files.remove(&e.file(&format!("thumbnail-{}.jpg", a.name())))?;
        }
    }
    note_made(st, e, key, &formats.iter().copied().zip(reports).collect::<Vec<_>>())?;
    // the card of a painted style shows a painted picture; the video is ready also without it
    if is_painted(&b.style) {
        let _ = st.paint_sample(&st.style(&b.style.id), &|_, _, _| d.wanted());
    }
    Ok(())
}

/// Only the pictures of a painted film, so that somebody can look at them first.
pub fn paint(s: &Server, d: &Desk, e: &Episode, formats: &[Aspect], shot: Option<usize>) -> Result<()> {
    let st = &s.studio;
    d.step(VOICE)?;
    let (_, b) = s.shelf.plan(st, e)?;
    d.step(PAINT)?;
    let brush = |what: &str, done, all| d.painting(what, done, all);
    match shot {
        Some(i) => st.paint_shot(&b, i, formats, &brush)?,
        None => st.paint(&b, formats, &brush)?,
    };
    Ok(())
}

/// The story that was written in English, in the language that was ordered. Answers whether it was told now.
/// It lies in the list already: when nobody can tell it, the order goes on here the next time.
pub fn retold(s: &Server, d: &Desk, o: &Order) -> Result<bool> {
    let st = &s.studio;
    if o.language.is_empty() || !o.pictures.is_empty() || st.read_script(&o.channel, &o.slug)?.get("language") == o.language {
        return Ok(false);
    }
    d.step(RETELL)?;
    st.retell_video(&o.channel, &o.slug, &o.language, &o.voice, &|t| d.note(t))?;
    Ok(true)
}

/// The writer says what the pictures of a painted film show. Without an answer the rules say it, and
/// the video is just as complete.
pub fn describe(s: &Server, d: &Desk, e: &Episode) -> Result<()> {
    let st = &s.studio;
    if !is_painted(&e.style) || !st.writer.is_some() {
        return Ok(());
    }
    d.extra(DESCRIBE)?;
    if let Err(x) = imagine(s, e, false, &|t| d.note(t)) {
        d.go_on()?;
        log::warn!("{}: the pictures are described by the rules: {x:#}", e.slug);
        d.note("The writer did not answer; the rules describe them");
    }
    Ok(())
}

/// The same for a story that will be a part of a long video, before it is anywhere in the list.
pub fn described(st: &Studio, shelf: &Shelf, d: &Desk, channel: &Channel, script: Script) -> Result<Script> {
    let e = st.episode("chapter", channel.clone(), script.clone())?;
    if !is_painted(&e.style) || !st.writer.is_some() {
        return Ok(script);
    }
    d.extra(DESCRIBE)?;
    let (_, b) = shelf.plan(st, &e)?;
    match st.imagine(&e, &script, &b, false, &|t| d.note(t)) {
        Ok(new) => Ok(new),
        Err(x) => {
            d.go_on()?;
            log::warn!("\"{}\": the pictures are described by the rules: {x:#}", script.get("title"));
            Ok(script)
        }
    }
}

/// Asks the writer, and keeps the answer in the script.
pub fn imagine(s: &Server, e: &Episode, all: bool, go_on: &dyn Fn(&str) -> bool) -> Result<Script> {
    let st = &s.studio;
    let was = st.written(&e.channel.id, &e.slug)?;
    let (_, b) = s.shelf.plan(st, e)?;
    let new = st.imagine(e, &script::parse(&was.script)?, &b, all, go_on)?;
    st.save_script_after(&e.channel.id, &e.slug, &new, Some(was.version))?;
    Ok(new)
}

/// Brings all languages of a video up to date. A translator that fails must not cost the
/// video: the page shows which lines are still open.
pub fn translate(s: &Server, d: &Desk, e: &Episode, b: &Storyboard) -> Result<()> {
    let st = &s.studio;
    let open: Vec<_> = st.languages_of(e).into_iter().filter(|l| st.untranslated(e, b, l).unwrap_or(1) > 0).collect();
    if open.is_empty() || !st.translator.is_some() {
        return Ok(());
    }
    d.beside(TRANSLATE, || {
        for l in open {
            if let Err(x) = st.translate(e, b, l, &|t| d.note_at(TRANSLATE, t)) {
                d.go_on()?;
                log::warn!("{} in {}: {x:#}", e.slug, l.english);
            }
        }
        Ok(())
    })
}

/// The video once more, with the words in the picture in another language.
pub fn words(s: &Server, d: &Desk, e: &Episode, code: &str) -> Result<()> {
    let st = &s.studio;
    let lang = studio_app::subtitles::known(code)?;
    d.step(TRANSLATE)?;
    let (_, b) = s.shelf.plan(st, e)?;
    if st.untranslated(e, &b, lang)? > 0 {
        st.translate(e, &b, lang, &|t| d.note(t))?;
    }
    let b = st.board_in(e, &b, lang)?;
    let a = format(&e.script);
    st.paint(&b, &[a], &|what, done, all| d.painting(what, done, all))?;
    d.step(drawing(a))?;
    st.render(e, &b, a, 1.0, &|p| d.progress(p)).context("drawing")?;
    Ok(())
}
