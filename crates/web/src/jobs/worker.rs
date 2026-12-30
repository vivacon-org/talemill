//! A background thread: takes the jobs of its hand in order, for ever.
use super::desk::Desk;
use super::queue::{Hand, Taken, Work};
use super::{chapters, make, order, retell, teaser};
use crate::Server;
use anyhow::Result;
use std::panic::{AssertUnwindSafe, catch_unwind};
use studio_domain::ledger::STOPPED;
use studio_domain::storyboard::Aspect;

/// What comes after the writing.
#[derive(Default)]
pub struct Next {
    /// The same job goes on with drawing these.
    pub formats: Vec<Aspect>,
    /// Other videos to draw after it: slug and title.
    pub shorts: Vec<(String, String)>,
    /// It is a long one that may need a teaser.
    pub teaser: bool,
}

pub fn work(s: &Server, hand: Hand) {
    loop {
        let job = s.jobs.take(hand);
        let desk = Desk::new(&s.jobs, &job);
        // a bug in one video must not stop the studio
        match catch_unwind(AssertUnwindSafe(|| one(s, &desk, &job))) {
            Ok(Ok(next)) if !next.formats.is_empty() => hand_over(s, &desk, &job, next),
            Ok(Ok(_)) => desk.over(String::new()),
            Ok(Err(e)) if format!("{e:#}").ends_with(STOPPED) => desk.over(STOPPED.into()),
            Ok(Err(e)) => desk.over(format!("{e:#}")),
            Err(_) => desk.over(crate::BROKE.into()),
        }
    }
}

fn one(s: &Server, d: &Desk, job: &Taken) -> Result<Next> {
    let episode = || {
        let (channel, slug) = job.work.whose();
        s.studio.open_video(channel, slug)
    };
    match &job.work {
        Work::Order(o) if o.is_long() => return chapters::write(s, d, o),
        Work::Order(o) => return order::write(s, d, o),
        Work::Teaser { channel, slug, long, end } => return teaser::write(s, d, channel, slug, (long, end)),
        Work::Retell { channel, slug, language, .. } => return retell::write(s, d, channel, slug, language),
        Work::Make { formats, .. } => make::films(s, d, &episode()?, formats)?,
        Work::Words { language, .. } => make::words(s, d, &episode()?, language)?,
        Work::Paint { formats, shot, .. } => make::paint(s, d, &episode()?, formats, *shot)?,
    }
    Ok(Next::default())
}

/// The story is written: the same job now waits for the drawer.
fn hand_over(s: &Server, d: &Desk, job: &Taken, next: Next) {
    let channel = job.work.whose().0;
    let film = |slug: &str, formats| Work::Make { channel: channel.into(), slug: slug.into(), formats };
    d.written(&next.formats);
    if next.teaser
        && let Err(e) = teaser::with_the_film(s, channel, job.work.whose().1)
    {
        // the long video is made anyway, and its page has a button for a teaser
        log::warn!("no teaser: {e:#}");
    }
    s.jobs.go_on(d.id, film(job.work.whose().1, next.formats));
    for (slug, title) in &next.shorts {
        s.jobs.add(film(slug, vec![Aspect::Tall]), title);
    }
}
