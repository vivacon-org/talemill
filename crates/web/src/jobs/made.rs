//! What is written down beside the finished files, for the page.
use anyhow::Result;
use studio_api::{Check, Finding};
use studio_app::Episode;
use studio_domain::review::Report;

/// What the studio corrected by itself, in sentences for the user.
pub const IMPROVED: &str = "improved.json";

/// Writes something down in the folder of the video.
pub fn keep(e: &Episode, name: &str, what: &impl serde::Serialize) -> Result<()> {
    std::fs::create_dir_all(&e.out)?;
    Ok(std::fs::write(e.out.join(name), serde_json::to_vec(what)?)?)
}

/// The finished files of a video, and what they were made from.
#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct Made {
    pub key: String,
    pub check: Check,
}

/// Writes down from which script the finished files were made, and how good they are.
/// The page shows a video without this note as old.
pub fn note_made(e: &Episode, key: String, reports: &[Report]) -> Result<()> {
    let mut check = Check::default();
    for (i, r) in reports.iter().enumerate() {
        check.score += r.score() / reports.len() as f32;
        for (ok, text, at) in r.advice() {
            // both formats usually agree; say it once
            let f = Finding { ok, text, at, ..Default::default() };
            if !check.findings.contains(&f) && !(ok && i > 0) {
                check.findings.push(f);
            }
        }
    }
    keep(e, "made.json", &Made { key, check })
}

pub fn made(e: &Episode) -> Option<Made> {
    serde_json::from_slice(&std::fs::read(e.out.join("made.json")).ok()?).ok()
}
