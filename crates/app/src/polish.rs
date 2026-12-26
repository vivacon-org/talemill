//! The quality check before the drawing. Drawing takes minutes, measuring the plan a second
//! or two: so what code can correct is corrected first, and the film is drawn once.
//!
//! Every correction is measured. It stays only when the score rises, no other check gets
//! worse and, where it says that something moves, the picture really changes: a check must
//! not be satisfied by a change that nobody can see.
use crate::{Episode, Studio};
use anyhow::{Result, ensure};
use std::path::Path;
use std::time::Instant;
use studio_domain::compile::{LineTiming, compile};
use studio_domain::improve::{Limits, Loop, Record, mark};
use studio_domain::library::Written;
use studio_domain::repair::{Idea, ideas};
use studio_domain::review::{Check, Report, Sample, review};
use studio_domain::script::{Script, parse, print};
use studio_domain::storyboard::{Aspect, Storyboard};

/// So long may it look for better plans. The drawing that it saves takes longer.
const TIME: f32 = 40.0;
const ROUNDS: usize = 16;

pub struct Polished {
    pub script: Script,
    pub before: f32,
    pub after: f32,
    /// What was changed, in sentences for the user.
    pub done: Vec<String>,
    /// What is still open after it.
    pub open: Vec<String>,
    pub record: Record,
}

impl Polished {
    /// The script as it was written, with the better scenes. The one that was measured also has
    /// what the channel and the packs add.
    fn over(&self, was: &str) -> Result<Option<Script>> {
        if self.done.is_empty() {
            return Ok(None);
        }
        let own = parse(was)?;
        ensure!(own.scenes.iter().all(|s| s.include.is_empty()), "a video made of other videos cannot be corrected here");
        Ok(Some(Script { scenes: self.script.scenes.clone(), ..own }))
    }
    pub fn text(&self) -> String {
        let done = if self.done.is_empty() { String::new() } else { format!(" {}", self.done.join(" ")) };
        format!("The plan: {:.0} of 100 points, before the corrections {:.0}.{done}", self.after, self.before)
    }
}

struct Plan {
    script: Script,
    board: Storyboard,
    reports: Vec<Report>,
    /// What is where, for every format.
    seen: Vec<Vec<Sample>>,
}

impl Plan {
    fn score(&self) -> f32 {
        self.reports.iter().map(Report::score).sum::<f32>() / self.reports.len().max(1) as f32
    }
    /// What is not fine, the most important first; tall and wide together.
    fn faults(&self) -> Vec<&Check> {
        let mut v: Vec<&Check> = self.reports.iter().flat_map(|r| &r.checks).filter(|c| c.score < 0.99).collect();
        v.sort_by(|a, b| (b.weight * (1.0 - b.score)).total_cmp(&(a.weight * (1.0 - a.score))));
        v
    }
}

impl Studio {
    /// The same for a video that was just written; the better script is saved.
    pub fn polish_video(&self, channel: &str, slug: &str, aspects: &[Aspect], say: &dyn Fn(&str) -> bool) -> Result<Polished> {
        let was = self.written(channel, slug)?;
        let mut p = self.polish(&self.open_video(channel, slug)?, aspects, say)?;
        if let Some(own) = p.over(&was.script)? {
            // somebody changed it while we looked: what a person wrote is worth more
            if self.library.save_video(&Written { script: print(&own), changed_at: 0, ..was.clone() }, Some(was.version))?.is_none() {
                p.done = vec![];
            }
        }
        Ok(p)
    }

    /// The same for a loose file.
    pub fn polish_file(&self, file: &Path, aspects: &[Aspect], say: &dyn Fn(&str) -> bool) -> Result<Polished> {
        let p = self.polish(&self.open(file)?, aspects, say)?;
        if let Some(own) = p.over(&std::fs::read_to_string(file)?)? {
            std::fs::write(file, print(&own))?;
        }
        Ok(p)
    }

    /// Corrects the plan of a new video. The voice must be there already, and stays as it is.
    pub fn polish(&self, e: &Episode, aspects: &[Aspect], say: &dyn Fn(&str) -> bool) -> Result<Polished> {
        let start = Instant::now();
        let voice = self.speak(&e.script)?;
        let mut now = self.measured(e, e.script.clone(), &voice, aspects)?;
        let before = now.score();
        let mut done: Vec<String> = vec![];
        let mut work = Loop::new("The plan", Limits { rounds: ROUNDS, seconds: TIME, good: 0.05, patience: 1 });
        loop {
            let names = now.faults().iter().map(|c| c.name.clone()).collect();
            if work.look((), mark(&print(&now.script)), 100.0 - now.score(), names, start.elapsed().as_secs_f32()).is_some() {
                break;
            }
            ensure!(say(&format!("{:.0} of 100, correcting: {}", now.score(), now.faults()[0].name)), "stopped");
            // the first correction that really helps; if there is none, the next look ends it
            if let Some((better, what)) = self.better(e, &now, &voice, aspects, &|| start.elapsed().as_secs_f32() < TIME)? {
                now = better;
                if !done.contains(&what) {
                    done.push(what);
                }
            }
        }
        let mut open: Vec<String> = now.reports.iter().flat_map(Report::advice).filter(|a| !a.0).map(|a| a.1).collect();
        open.sort();
        open.dedup();
        let after = now.score();
        let record = work.best().map(|b| b.2).unwrap_or_default();
        Ok(Polished { script: now.script, before, after, done, open, record })
    }

    fn measured(&self, e: &Episode, script: Script, voice: &[LineTiming], aspects: &[Aspect]) -> Result<Plan> {
        let board = compile(&script, voice, &e.style);
        let seen = aspects.iter().map(|a| self.samples(&board, *a)).collect::<Result<Vec<_>>>()?;
        let reports = aspects.iter().zip(&seen).map(|(a, s)| review(&script, &board, *a, None, s, None)).collect();
        Ok(Plan { script, board, reports, seen })
    }

    fn better(&self, e: &Episode, now: &Plan, voice: &[LineTiming], aspects: &[Aspect], time: &dyn Fn() -> bool) -> Result<Option<(Plan, String)>> {
        let mut tried: Vec<&str> = vec![];
        for c in now.faults() {
            // the same check of the other format has the same ideas, unless it is about places
            if tried.contains(&c.name.as_str()) && c.group != "picture" {
                continue;
            }
            tried.push(&c.name);
            for idea in ideas(&now.script, &now.board, c) {
                if !time() {
                    return Ok(None);
                }
                let what = idea.what.clone();
                let new = self.measured(e, idea.script.clone(), voice, aspects)?;
                if fair(now, &new) && nothing_cut(now, &new, aspects) && self.visible(now, &new, &idea, aspects[0])? {
                    return Ok(Some((new, what)));
                }
            }
        }
        Ok(None)
    }

    /// Does the picture look different after each movement that the idea claims?
    fn visible(&self, old: &Plan, new: &Plan, idea: &Idea, aspect: Aspect) -> Result<bool> {
        for t in &idea.moves {
            // the movement needs a moment
            let t = t + 0.45;
            let (a, b) = (self.artist.frame(&old.board, aspect, t, 0.15)?, self.artist.frame(&new.board, aspect, t, 0.15)?);
            let differ = a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)).filter(|(x, y)| x.iter().zip(*y).any(|(p, q)| p.abs_diff(*q) > 24)).count();
            if differ * 100 < a.rgba.len() / 4 {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// So much of a box may leave the picture: around everything drawn there is an empty edge of
/// about a quarter.
const CUT: f32 = 0.2;

/// How much of a box can be seen.
fn share(b: &[f32; 4], (w, h): (f32, f32)) -> f32 {
    let area = (b[2] - b[0]) * (b[3] - b[1]);
    let seen = (b[2].min(w) - b[0].max(0.0)).max(0.0) * (b[3].min(h) - b[1].max(0.0)).max(0.0);
    if area > 0.0 { seen / area } else { 1.0 }
}

/// Nothing that was in the picture is pushed out of it. No check asks for this, because a
/// script may do it on purpose; a correction may not.
fn nothing_cut(old: &Plan, new: &Plan, aspects: &[Aspect]) -> bool {
    // with other pauses the same moment is another moment
    if (old.board.duration - new.board.duration).abs() > 0.01 {
        return true;
    }
    aspects.iter().zip(old.seen.iter().zip(&new.seen)).all(|(a, (x, y))| {
        let size = (a.size().0 as f32, a.size().1 as f32);
        x.iter().zip(y).all(|(x, y)| x.boxes.iter().all(|(n, b)| y.boxes.iter().filter(|z| z.0 == *n).all(|z| share(&z.1, size) > share(b, size) - CUT)))
    })
}

/// Better in all, and nothing got worse.
fn fair(old: &Plan, new: &Plan) -> bool {
    let worse = old.reports.iter().zip(&new.reports).any(|(a, b)| a.checks.iter().zip(&b.checks).any(|(x, y)| x.name == y.name && y.score < x.score - 0.01));
    new.score() > old.score() + 0.02 && !worse
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_how_much_is_left_of_a_thing() {
        assert_eq!(share(&[0.0, 0.0, 10.0, 10.0], (100.0, 100.0)), 1.0);
        assert_eq!(share(&[-5.0, 0.0, 5.0, 10.0], (100.0, 100.0)), 0.5);
        assert_eq!(share(&[200.0, 0.0, 210.0, 10.0], (100.0, 100.0)), 0.0);
    }
}
