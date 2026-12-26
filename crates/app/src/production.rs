//! From a storyboard to the finished, checked files. What does not need the result of
//! something else is done beside it: the thumbnails while the sound is mixed, the listening,
//! the measuring and the keeping while the films are drawn.
use crate::film::Reel;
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
        let (inspector, room) = (&self.inspector(), self.workroom()?);
        let wav = &room.file("sound.wav");
        scope(|s| {
            let papers = s.spawn(|| self.package(e, b));
            self.sound_to(b, wav)?;
            let heard = s.spawn(|| {
                self.files.put(&e.file("sound.wav"), wav)?;
                inspector.heard(wav)
            });
            let mut films = vec![];
            for a in formats {
                watch.drawing(*a)?;
                let film = self.film_maker().make(&Reel { dir: room.dir(), slug: &e.slug, aspect: *a, scale }, b, wav, &|p| watch.progress(p)).context("drawing")?;
                films.push((*a, s.spawn(move || {
                    self.files.put(&e.film(a.name()), &film)?;
                    inspector.film(&film)
                })));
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
