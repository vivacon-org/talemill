//! From a storyboard to the finished, checked files. What does not need the result of
//! something else is done beside it: the thumbnails while the sound is mixed, the listening
//! and the measuring while the films are drawn.
use crate::{Episode, Studio};
use anyhow::{Context, Result, anyhow};
use std::thread::{ScopedJoinHandle, scope};
use studio_domain::review::Report;
use studio_domain::storyboard::{Aspect, Storyboard};

/// Sees how far a production is, and can stop it with an error.
pub trait Watch: Sync {
    fn drawing(&self, _: Aspect) -> Result<()> {
        Ok(())
    }
    /// 0..1 of the film that is being drawn; false stops it.
    fn progress(&self, _: f32) -> bool {
        true
    }
    fn checking(&self) -> Result<()> {
        Ok(())
    }
}

/// Nobody looks.
impl Watch for () {}

fn done<T>(h: ScopedJoinHandle<'_, Result<T>>, what: &str) -> Result<T> {
    h.join().map_err(|_| anyhow!("{what} broke"))?
}

impl Studio {
    /// All files of a video in these formats, and a report for each. "scale": 1 for the real thing.
    pub fn produce(&self, e: &Episode, b: &Storyboard, formats: &[Aspect], scale: f32, watch: &dyn Watch) -> Result<Vec<Report>> {
        std::fs::create_dir_all(&e.out)?;
        let inspector = &self.inspector();
        scope(|s| {
            let papers = s.spawn(|| self.package(e, b));
            let wav = self.sound(e, b)?;
            let heard = s.spawn({
                let wav = wav.clone();
                move || inspector.heard(&wav)
            });
            let mut films = vec![];
            for a in formats {
                watch.drawing(*a)?;
                let film = self.render(e, b, *a, scale, &wav, &|p| watch.progress(p)).context("drawing")?;
                films.push((*a, s.spawn(move || inspector.film(&film))));
            }
            done(papers, "the packing")?;
            watch.checking()?;
            let heard = done(heard, "the listener")?;
            films
                .into_iter()
                .map(|(a, facts)| {
                    let r = inspector.judge(&e.script, b, a, &done(facts, "the measuring")?, heard.as_deref())?;
                    self.keep_report(e, a, &r)?;
                    Ok(r)
                })
                .collect()
        })
    }
}
