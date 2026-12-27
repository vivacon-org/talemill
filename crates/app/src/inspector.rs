//! The quality check: the film is measured, the voice is heard, the pictures are sampled.
//! Each of the three can be done beside other work; "judge" puts them together.
use anyhow::Result;
use rayon::prelude::*;
use std::path::Path;
use std::sync::Arc;
use studio_domain::ports::{Artist, Listener, MediaFacts, Meter};
use studio_domain::review::{Report, Sample, review};
use studio_domain::script::Script;
use studio_domain::storyboard::{Aspect, Storyboard};

pub struct Inspector<'a> {
    pub artist: &'a dyn Artist,
    pub meter: &'a dyn Meter,
    /// Without one the check has a line less.
    pub listener: Option<Arc<dyn Listener>>,
}

impl Inspector<'_> {
    pub fn film(&self, file: &Path) -> Result<MediaFacts> {
        self.meter.probe(file)
    }

    pub fn heard(&self, s: &Script, wav: &Path) -> Result<Option<String>> {
        // it knows only English, and would find every other word wrong
        self.listener.as_ref().filter(|_| s.get("language").is_empty()).map(|l| l.transcribe(wav)).transpose()
    }

    /// The same from a finished film. "wav": where its sound may be put for that.
    pub fn heard_in(&self, s: &Script, film: &Path, wav: &Path) -> Result<Option<String>> {
        if self.listener.is_none() {
            return Ok(None);
        }
        self.meter.sound(film, wav)?;
        self.heard(s, wav)
    }

    pub fn judge(&self, s: &Script, b: &Storyboard, aspect: Aspect, film: &MediaFacts, heard: Option<&str>) -> Result<Report> {
        Ok(review(s, b, aspect, Some(film), &self.samples(b, aspect)?, heard))
    }

    /// The same review without a finished film: only script, pace and picture.
    pub fn plan(&self, s: &Script, b: &Storyboard, aspect: Aspect) -> Result<Report> {
        Ok(review(s, b, aspect, None, &self.samples(b, aspect)?, None))
    }

    /// What is where, twice a second.
    pub fn samples(&self, b: &Storyboard, aspect: Aspect) -> Result<Vec<Sample>> {
        let n = (b.duration * 2.0) as usize;
        (0..n)
            .into_par_iter()
            .map(|i| {
                let t = i as f32 / 2.0 + 0.05;
                Ok(Sample { t, boxes: self.artist.boxes(b, aspect, t)? })
            })
            .collect()
    }
}
