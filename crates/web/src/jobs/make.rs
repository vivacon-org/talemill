//! A script -> the finished files: films, thumbnails, subtitles, report.
use super::desk::Desk;
use super::made::{made, note_made};
use super::steps::{TRANSLATE, VOICE, drawing};
use crate::Server;
use anyhow::{Context, Result, anyhow, bail};
use studio_app::Episode;
use studio_app::production::Watch;
use studio_domain::lint::Level;
use studio_domain::storyboard::{Aspect, Storyboard};

pub fn films(s: &Server, d: &Desk, e: &Episode, formats: &[Aspect]) -> Result<()> {
    let st = &s.studio;
    let bad: Vec<String> = st.lint(e).into_iter().filter(|f| f.level == Level::Error).map(|f| f.message).collect();
    if !bad.is_empty() {
        bail!("{}", bad.join("; "));
    }
    d.step(VOICE)?;
    let (key, b) = s.shelf.plan(st, e)?;
    std::fs::create_dir_all(&e.out)?;
    std::fs::write(e.out.join("storyboard.json"), serde_json::to_vec(&*b)?)?;
    // a translator waits for an answer most of the time; drawing needs the processor
    let reports = std::thread::scope(|t| {
        let words = t.spawn(|| translate(s, d, e, &b));
        let reports = st.produce(e, &b, formats, 1.0, d);
        words.join().map_err(|_| anyhow!("the translator broke"))?.and(reports)
    })?;
    st.package_languages(e, &b)?;
    // a format that was not made again would show the old story
    if made(st, e).is_none_or(|m| m.key != key) {
        for a in [Aspect::Tall, Aspect::Wide].iter().filter(|a| !formats.contains(a)) {
            let _ = std::fs::remove_file(e.out.join(format!("{}-{}.mp4", e.slug, a.name())));
        }
    }
    note_made(st, e, key, &reports)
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
                eprintln!("{} in {}: {x:#}", e.slug, l.english);
            }
        }
        Ok(())
    })
}

/// The tall video once more, with the words in the picture in another language.
pub fn words(s: &Server, d: &Desk, e: &Episode, code: &str) -> Result<()> {
    let st = &s.studio;
    let lang = studio_app::subtitles::known(code)?;
    d.step(TRANSLATE)?;
    let (_, b) = s.shelf.plan(st, e)?;
    if st.untranslated(e, &b, lang)? > 0 {
        st.translate(e, &b, lang, &|t| d.note(t))?;
    }
    std::fs::create_dir_all(&e.out)?;
    let b = st.board_in(e, &b, lang)?;
    let wav = st.sound(e, &b)?;
    d.step(drawing(Aspect::Tall))?;
    st.render(e, &b, Aspect::Tall, 1.0, &wav, &|p| d.progress(p)).context("drawing")?;
    Ok(())
}
