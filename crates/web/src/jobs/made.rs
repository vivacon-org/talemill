//! What is written down about the finished files, for the page.
use anyhow::Result;
use studio_api::{Check, Finding};
use std::collections::BTreeMap;
use studio_app::{Episode, Studio};
use studio_domain::review::Report;
use studio_domain::storyboard::Aspect;

/// What the studio corrected by itself, in sentences for the user.
pub const IMPROVED: &str = "improved";
/// What a person should check, from the writer.
pub const WARNINGS: &str = "warnings";
/// How long the writer took for every answer.
pub const WRITER: &str = "writer";
const MADE: &str = "made";
/// Every measurement of the finished films: "tall" and "wide", each with its report. A film can be
/// drawn again from the script, but what was measured is nowhere else.
const REPORT: &str = "report";

/// The finished files of a video, and what they were made from.
#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct Made {
    pub key: String,
    pub check: Check,
}

/// Writes down from which script the finished files were made, and how good they are.
/// The page shows a video without this note as old.
pub fn note_made(st: &Studio, e: &Episode, key: String, reports: &[(Aspect, Report)]) -> Result<()> {
    let mut check = Check::default();
    for (i, (_, r)) in reports.iter().enumerate() {
        check.score += r.score() / reports.len() as f32;
        for (ok, text, at) in r.advice() {
            // both formats usually agree; say it once
            let f = Finding { ok, text, at, ..Default::default() };
            if !check.findings.contains(&f) && !(ok && i > 0) {
                check.findings.push(f);
            }
        }
    }
    st.keep_note(e, REPORT, &reports.iter().map(|(a, r)| (a.name(), r)).collect::<BTreeMap<_, _>>())?;
    st.keep_note(e, MADE, &Made { key, check })
}

/// Every measurement of the finished films, to read.
pub fn measured(st: &Studio, e: &Episode) -> String {
    let all: BTreeMap<String, Report> = st.note(e, REPORT).unwrap_or_default();
    all.iter().map(|(format, r)| format!("{}: {}", format.to_uppercase(), r.text())).collect::<Vec<_>>().join("\n")
}

pub fn made(st: &Studio, e: &Episode) -> Option<Made> {
    st.note(e, MADE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_testkit::{CHANNEL, Kit};

    /// The report was a file beside the film; now it is beside the script, and nothing of it is lost.
    #[test]
    fn what_was_measured_can_be_read_again() {
        let k = Kit::new().unwrap();
        let e = k.open("short", "title: Short\nown: 1\nmusic: none\n---\n== city\n@ major#a l\nHello there, major. (0.4)\n").unwrap();
        let (s, both) = (&k.studio, [Aspect::Tall, Aspect::Wide]);
        assert_eq!(measured(s, &e), "", "nothing is made yet");
        let reports = s.produce(&e, &s.plan(&e).unwrap(), &both, 0.1, &()).unwrap();
        let text = both.iter().zip(&reports).map(|(a, r)| format!("{}: {}", a.name().to_uppercase(), r.text())).collect::<Vec<_>>().join("\n");
        note_made(s, &e, "key".into(), &both.into_iter().zip(reports).collect::<Vec<_>>()).unwrap();
        // from the database, by whoever opens the video next
        let e = s.open_video(CHANNEL, "short").unwrap();
        assert!(text.contains("LUFS") && text.contains("voice understood"), "{text}");
        assert_eq!(measured(s, &e), text);
        assert_eq!(made(s, &e).unwrap().key, "key");
    }
}
