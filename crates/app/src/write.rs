//! Topic -> narration -> staged script, all in one go. A writer (a small local model) only
//! writes the sentences. Facts, checks and all the staging are plain code.
use crate::Studio;
use crate::draft::{Brief, Draft, SYSTEM};
use crate::retell::in_its_language;
use crate::topics::in_spirit;
use anyhow::{Context, Result, bail};
use studio_domain::improve::Record;
use studio_domain::length::format;
use studio_domain::plan::Wish;
use studio_domain::stage::unsupported;
use studio_domain::truth::Truth;

/// What the user decides about one video.
#[derive(Debug, Clone, Default)]
pub struct How {
    pub truth: Truth,
    /// Without a hook.
    pub calm: bool,
    /// What keeps people in it (domain/tension.rs); "" = the studio chooses.
    pub tension: String,
}

impl Studio {
    /// Topic -> script in a channel, all in one go. Answers the name of the video and what a person
    /// should look at. "spirit": how this one should feel.
    pub fn write(&self, topic: &str, spirit: &str, channel: &str, how: &How, rounds: usize) -> Result<(String, Vec<String>)> {
        let c = self.channel(channel)?;
        // a topic of the list brings its own spirit, and knows whether it is invented
        let known = self.topics(&c.kind)?.into_iter().find(|t| t.topic.eq_ignore_ascii_case(topic.trim())).unwrap_or_default();
        let kind = self.kind(&c.kind).with(if known.invented { Truth::Invented } else { how.truth }).calm(how.calm).tension(&how.tension);
        let c = in_spirit(c, if spirit.is_empty() { &known.spirit } else { spirit });
        let say = |s: &str| {
            eprintln!("{s}");
            true
        };
        let mut d = if kind.computed() {
            let (text, warnings) = self.tell(topic, &c)?;
            Draft { text: self.recipe(&c, &kind).dress(&self.pitched(&text, &kind, &|| true)?), warnings, ..Default::default() }
        } else {
            let on = self.basis(topic, &kind, &[])?;
            let mut d = self.draft(&Brief { topic, facts: &on.facts, wish: &Wish::default(), channel: &c, kind: &on.kind, rounds, before: &[] }, &say)?;
            d.warnings.splice(0..0, on.note);
            d
        };
        let hints = if kind.play == "story" && !kind.computed() { self.hints(&d.text, &|_| true) } else { vec![] };
        let pictures = self.pictures_for(&d.text, &say)?;
        d.warnings.extend(self.look_at(&kind, &pictures));
        let s = self.stage_as(&kind, &d.text, &c, &hints, &pictures)?;
        let slug = self.free_slug(channel, topic)?;
        self.save_script(channel, &slug, &s)?;
        self.topic_told(known.id, channel, &slug)?;
        let p = self.polish_video(channel, &slug, &[format(&s)], &say)?;
        for t in d.records.iter().map(Record::text).chain([p.text()]) {
            eprintln!("{t}");
        }
        Ok((slug, d.warnings))
    }

    /// Changes one sentence as asked: "funnier", "shorter", "simpler"...
    pub fn rewrite(&self, sentence: &str, how: &str, around: &str) -> Result<Vec<String>> {
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        let ask = format!("Here is part of the narration of a short video:\n\n{around}\n\nRewrite only this sentence: \"{sentence}\"\nMake it {how}. Keep every fact, name and number as it is and add no new facts. At most 14 words per sentence.\nGive 3 different versions, one per line, without numbers, quotes or comments.{}", in_its_language(&format!("{around} {sentence}")));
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
