//! Topic -> narration -> staged script, all in one go. A writer (a small local model) only
//! writes the sentences. Facts, checks and all the staging are plain code.
use crate::Studio;
use crate::draft::{Brief, Draft, SYSTEM};
use anyhow::{Context, Result, bail};
use std::path::PathBuf;
use studio_domain::improve::Record;
use studio_domain::plan::Wish;
use studio_domain::stage::unsupported;
use studio_domain::storyboard::Aspect;

impl Studio {
    /// Topic -> script file in a channel, all in one go.
    pub fn write(&self, topic: &str, channel: &str, kind: Option<&str>, rounds: usize) -> Result<(PathBuf, Vec<String>)> {
        let c = self.channel(channel)?;
        let kind = self.kind(kind.unwrap_or(&c.kind));
        let say = |s: &str| {
            eprintln!("{s}");
            true
        };
        let mut d = if kind.computed() {
            let (text, warnings) = self.tell(topic, &c)?;
            Draft { text: self.recipe(&c, &kind).dress(&text), warnings, ..Default::default() }
        } else {
            self.draft(&Brief { topic, facts: &self.facts_for(topic, &kind)?, wish: &Wish::default(), channel: &c, kind: &kind, rounds }, &say)?
        };
        let hints = if kind.play == "story" && !kind.computed() { self.hints(&d.text, &|_| true) } else { vec![] };
        let pictures = self.pictures_for(&d.text, &say)?;
        d.warnings.extend(self.look_at(&kind, &pictures));
        let s = self.stage_as(&kind, &d.text, &c, &hints, &pictures)?;
        let slug = self.free_slug(channel, topic)?;
        self.save_script(channel, &slug, &s)?;
        let file = self.video_file(channel, &slug)?;
        let p = self.polish_file(&file, &[Aspect::Tall, Aspect::Wide], &say)?;
        for t in d.records.iter().map(Record::text).chain([p.text()]) {
            eprintln!("{t}");
        }
        Ok((file, d.warnings))
    }

    /// Changes one sentence as asked: "funnier", "shorter", "simpler"...
    pub fn rewrite(&self, sentence: &str, how: &str, around: &str) -> Result<Vec<String>> {
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        let ask = format!("Here is part of the narration of a short video:\n\n{around}\n\nRewrite only this sentence: \"{sentence}\"\nMake it {how}. Keep every fact, name and number as it is and add no new facts. At most 14 words per sentence.\nGive 3 different versions, one per line, without numbers, quotes or comments.");
        let text = writer.write(SYSTEM, &ask)?;
        let known = format!("{around} {sentence}");
        let clean = |l: &str| l.trim().trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ')' | '-' | '*' | ' ')).trim_matches(['"', '*', ' ']).replace('\u{2019}', "'").replace(['\u{201c}', '\u{201d}'], "\"");
        let out: Vec<String> = text.lines().map(clean).filter(|l| l.split_whitespace().count() > 1 && unsupported(l, &known).is_empty() && l != sentence).take(3).collect();
        if out.is_empty() {
            bail!("The writer had no better version. Try again, or change it yourself.");
        }
        Ok(out)
    }
}
