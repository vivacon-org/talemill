//! Facts -> a checked narration. The writer writes; code checks the text and asks for
//! corrections, a second reading looks at whether it is true, an editor at how it is told.
use crate::audience::Audience;
use crate::faults::{self, Fault};
use crate::research::Facts;
use crate::wording::{about, clip, dressed, once_said, tidy, unusable};
use crate::editor::Place;
use crate::{Studio, claims, editor, lessons};
use anyhow::{Context, Result, bail, ensure};
use std::sync::Arc;
use std::time::Instant;
use studio_domain::channel::Channel;
use studio_domain::hook;
use studio_domain::improve::{Limits, Loop, Record, mark};
use studio_domain::kind::Kind;
use studio_domain::plan::{Wish, open_with};
use studio_domain::ports::Writer;
use studio_domain::truth::Truth;
use studio_domain::variety::{Print, Recipe};

pub(crate) const SYSTEM: &str = "You write narration for short, funny, true animated videos for an American audience. \
You sound like a dry, clever friend telling a story in a bar: short sentences, simple words, surprising facts, deadpan jokes. \
You never invent facts, names, dates, numbers or quotes: everything comes from the FACTS you are given. \
You never write stage directions, emojis, markdown, or phrases like 'buckle up', 'little did they know', 'did you know' or 'in this video'.";

/// The same friend, when the story is made up.
const TALES: &str = "You write narration for short, invented stories in animated videos for an American audience. \
You sound like a dry, clever friend who tells an impossible story in a bar as if it were normal: short sentences, simple words, surprising turns, deadpan jokes. \
Everything is invented, but it fits together: one impossible thing, and then only what would really follow from it. \
You never use real persons, and never people, names or worlds from films, comics, books or games: you make your own. \
You never write stage directions, emojis, markdown, or phrases like 'buckle up', 'little did they know', 'what if I told you' or 'in this video'.";

/// Who the writer is for this way of telling.
pub(crate) fn voice(kind: &Kind) -> &str {
    match kind.system.trim() {
        "" if kind.invented() => TALES,
        "" => SYSTEM,
        own => own,
    }
}

/// What to write about, for whom, and how.
pub struct Brief<'a> {
    pub topic: &'a str,
    pub facts: &'a Facts,
    pub wish: &'a Wish,
    pub channel: &'a Channel,
    pub kind: &'a Kind,
    /// Versions at most.
    pub rounds: usize,
    /// How the chapters before it were told, the newest first; only in a long video.
    pub before: &'a [Print],
}

#[derive(Default)]
pub struct Draft {
    /// Header and scenes in plain sentences; "stage" turns it into a script.
    pub text: String,
    /// Things a person should check before publishing.
    pub warnings: Vec<String>,
    /// How much of the first text was not in the facts, 0 to 1. It is corrected, but
    /// a high number means that the facts do not tell this story.
    pub invented: f32,
    /// How often it was corrected, and why that ended.
    pub records: Vec<Record>,
}

/// Writing and correcting a story may take this long; a better version that would come
/// later is not worth the waiting.
const STORY_TIME: f32 = 480.0;

impl Studio {
    /// Writes, checks and corrects, until one of the reasons in domain/improve.rs ends it.
    pub fn draft(&self, b: &Brief, to: &dyn Audience) -> Result<Draft> {
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        let desk = Desk::new(self, writer, b, to);
        let (text, bad, record) = desk.write()?;
        to.scenes(&text);
        let mut d = Draft { text, invented: 0.0, records: vec![record], warnings: bad.into_iter().filter(|f| f.cost > 0.5).map(|f| f.text).collect() };
        let drafted = d.text.clone();
        if desk.strict()
            && let Err(e) = desk.verify(&mut d)
        {
            // somebody who also takes an invented story does not lose this one because nobody could check it
            if b.kind.truth == Truth::Only || format!("{e:#}").ends_with("stopped") {
                return Err(e);
            }
            d.text.clone_from(&drafted);
            d.warnings.push(format!("I could not compare the story with the articles ({e:#}). Please read it yourself."));
        }
        // after the check: what it put in must fit, and nothing may destroy a good beginning
        desk.edit(&mut d, &drafted)?;
        desk.pitch(&mut d)?;
        d.text = once_said(&d.text);
        if matches!(b.kind.play.as_str(), "story" | "photos") {
            let (text, gone) = dressed(&d.text);
            if gone > 0 {
                d.text = text;
                d.warnings.push(format!("I left out {gone} {} in which somebody has no clothes on.", if gone == 1 { "sentence" } else { "sentences" }));
            }
        }
        d.text = desk.recipe.dress(&desk.finished(&d.text)?);
        if desk.recipe.wanted.contains("thing") && !d.text.split("\n---").next().unwrap_or("").contains("\nthing:") {
            d.warnings.push("You wanted one thing that comes back three times. I could not find it in this story; write it again, or choose something else that keeps people in it.".into());
        }
        Ok(d)
    }
}

/// Everything that stays the same while one story is written.
struct Desk<'a> {
    studio: &'a Studio,
    writer: Arc<dyn Writer>,
    brief: &'a Brief<'a>,
    to: &'a dyn Audience,
    system: &'a str,
    /// The articles as the writer gets them, cut to a length it can read.
    told: String,
    /// The articles uncut, and what the user added: that is not invented either.
    all: String,
    /// How every question about this story begins. A writer that remembers how the last
    /// question began reads it only once; a small model on this computer needs up to 40
    /// seconds for that.
    known: String,
    /// What makes this story another one than the last ones of the channel.
    recipe: Recipe,
}

impl<'a> Desk<'a> {
    fn new(studio: &'a Studio, writer: Arc<dyn Writer>, b: &'a Brief<'a>, to: &'a dyn Audience) -> Self {
        let mut told = String::new();
        for (title, _, text) in &b.facts.pages {
            let most = if b.facts.pages.len() > 3 { 2400 } else if told.is_empty() { 9000 } else { 3000 };
            told += &format!("## {title}\n{}\n\n", clip(text, most));
        }
        let all = [b.facts.all(), b.wish.own.join("\n"), b.wish.opening.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
        let known = if b.kind.fun() { String::new() } else { claims::known(&format!("{told}{}", b.wish.own.join("\n"))) };
        Self { studio, writer, brief: b, to, system: voice(b.kind), told, all, known, recipe: studio.recipe_after(b.before, b.channel, b.kind) }
    }

    fn note(&self, what: &str) -> Result<()> {
        ensure!(self.to.note(what), "stopped");
        Ok(())
    }

    /// The question for the whole story.
    fn question(&self) -> String {
        let (channel, kind) = (self.brief.channel, self.brief.kind);
        let mut who = String::new();
        for (name, value) in [("THE CHANNEL", &channel.about), ("HOW IT TALKS", &channel.tone)] {
            // most channels promise true stories; this one is none
            if !value.is_empty() && !(kind.invented() && name == "THE CHANNEL") {
                who += &format!("\n{name}: {value}");
            }
        }
        format!(
            "{}{}\n{who}\n\nEXAMPLE of the start of a good one (another story, told in another way):\n{}\n{}\n{}\n{}{}\nTOPIC: {}\n{}",
            self.known,
            kind.rules.trim(),
            kind.example.trim(),
            // who wants a calm beginning, or wrote it, gets no other one
            self.recipe.ask(!kind.calm && self.brief.wish.opening.trim().is_empty()),
            hook::ask(kind),
            hook::ask_title(hook::from(kind)),
            lessons::lessons(&self.studio.root, self.writer.name(), kind),
            self.brief.topic,
            self.brief.wish.ask()
        )
    }

    /// What code can correct by itself.
    fn mended(&self, raw: &str) -> String {
        open_with(&faults::mend(raw, self.brief.topic, self.brief.kind), &self.brief.wish.opening)
    }

    /// Asks for a whole text. Every scene that is complete is handed on while the next one grows.
    fn whole_text(&self, prompt: &str) -> Result<String> {
        let ready = std::cell::Cell::new(0);
        self.writer.write_well(self.system, prompt, &|t| {
            if let Some((n, scenes)) = complete(t).filter(|x| x.0 > ready.get()) {
                ready.set(n);
                self.to.scenes(&self.mended(&tidy(scenes)));
            }
            self.to.typed(t)
        })
    }

    /// Lets the writer write, checks with code and asks for corrections. The best version,
    /// what is still wrong with it, and what happened.
    fn write(&self) -> Result<(String, Vec<Fault>, Record)> {
        let kind = self.brief.kind;
        let start = Instant::now();
        let ask = self.question();
        let mut work = Loop::new("The story", Limits { rounds: self.brief.rounds, seconds: STORY_TIME, good: 0.5, patience: 2 });
        let mut prompt = ask.clone();
        // the text whose single sentences are being corrected
        let mut base: Option<String> = None;
        for round in 1.. {
            self.note(&match (&base, round) {
                (_, 1) => "First draft".to_string(),
                (Some(_), n) => format!("Correcting single sentences, version {n}"),
                (None, n) => format!("Better version, number {n}"),
            })?;
            let (answer, raw) = match &base {
                // while single sentences are corrected, the page goes on showing the story
                Some(old) => {
                    let answer = self.writer.write_live(self.system, &prompt, &|_| self.to.typed(old))?;
                    let raw = faults::apply(old, &answer, &self.all, kind);
                    (answer, raw)
                }
                None => {
                    let answer = self.whole_text(&prompt)?;
                    let raw = tidy(&answer);
                    (answer, raw)
                }
            };
            if round == 1 {
                lessons::note(&self.studio.root, self.writer.name(), kind, &faults::find(&raw, &self.all, kind), &editor::craft(&raw, kind));
            }
            let text = self.mended(&raw);
            let bad = faults::find(&text, &self.all, kind);
            let names = bad.iter().map(|f| f.text.clone()).collect();
            let cost = faults::cost(&bad);
            // small corrections did not help: then a whole new text
            let stuck = base.is_some() && work.best_so_far().is_some_and(|(c, _)| cost >= *c);
            if work.look((text, bad), mark(&answer), cost, names, start.elapsed().as_secs_f32()).is_some() {
                break;
            }
            let (_, (text, bad)) = work.best_so_far().context("the writer gave nothing")?;
            if !stuck && faults::small(bad, text, kind) {
                prompt = format!("{}{}", self.known, faults::small_ask(text, bad, kind));
                base = Some(text.clone());
            } else {
                let list: Vec<&str> = bad.iter().map(|f| f.text.as_str()).collect();
                prompt = format!("{ask}\n\nYOUR LAST DRAFT\n{text}\n\nFix these problems and send the complete narration again, in the same format:\n- {}", list.join("\n- "));
                base = None;
            }
        }
        let (_, (text, bad), record) = work.best().context("the writer gave nothing")?;
        Ok((text, bad, record))
    }

    /// Must every sentence be in the articles?
    fn strict(&self) -> bool {
        !self.brief.kind.fun() && matches!(self.brief.kind.play.as_str(), "story" | "photos")
    }

    /// The words of the user; nobody argues with them.
    fn sure(&self) -> String {
        format!("{}\n{}", self.brief.wish.opening, self.brief.wish.own.join("\n"))
    }

    /// Compares every sentence with the articles.
    fn verify(&self, d: &mut Draft) -> Result<()> {
        let c = claims::check(self.writer.as_ref(), self.system, &self.known, std::mem::take(&mut d.text), &self.sure(), &|t| self.to.note(t))?;
        // a sentence made of the words of the article is hardly invented
        let read = format!("{}{}", self.told, self.brief.wish.own.join(" "));
        let open = |s: &&String| about(s, &read) < 0.75;
        d.warnings.extend(c.left.iter().map(|x| &x.sentence).filter(open).map(|s| format!("I did not find this in the articles, please check it: \"{s}\"")));
        d.warnings.extend(c.jokes.iter().filter(open).map(|j| only_a_joke(j)));
        (d.text, d.invented) = (claims::once(&c.text), c.share);
        d.records.push(c.record);
        Ok(())
    }

    /// Improves how it is told, if there is something to improve.
    fn edit(&self, d: &mut Draft, drafted: &str) -> Result<()> {
        let kind = self.brief.kind;
        let Some(wanted) = editor::Wanted::find(&d.text, drafted, &self.all, kind, self.brief.wish.opening.trim().is_empty()) else { return Ok(()) };
        self.note(&format!("Telling it better: {} {}", wanted.count(), if wanted.count() == 1 { "place" } else { "places" }))?;
        let answer = match self.writer.write_well(self.system, &wanted.ask(&self.known, &d.text), &|_| self.to.typed(&d.text)) {
            Ok(a) => a,
            Err(e) if format!("{e:#}").ends_with("stopped") => return Err(e),
            // it is a complete story without this
            Err(_) => return Ok(()),
        };
        let mut changes = wanted.read(&d.text, &answer, &self.all);
        if self.strict() {
            // the last joke is no claim; the user hears about it
            let new: Vec<String> = changes.iter().filter(|c| c.place != Place::After).filter_map(|c| c.says()).map(String::from).collect();
            if !new.is_empty() {
                self.note("Checking the new sentences against the facts")?;
                let Ok(wrong) = claims::invented(self.writer.as_ref(), self.system, &self.known, &new, &self.sure()) else { return Ok(()) };
                changes.retain(|c| !wrong.iter().any(|w| w.sentence == c.new));
            }
        }
        d.text = editor::apply(&d.text, &changes, &self.all, kind);
        // nobody needs to look at a sentence that is gone
        d.warnings.retain(|w| !changes.iter().any(|c| w.contains(&c.old) && !d.text.contains(&c.old)));
        if self.strict() {
            d.warnings.extend(changes.iter().filter(|c| c.place == Place::After && d.text.contains(&c.new)).map(|c| only_a_joke(&c.new)));
        }
        Ok(())
    }

    /// A title without survival or urgency is written again, with its thumbnail.
    fn pitch(&self, d: &mut Draft) -> Result<()> {
        let now = d.text.clone();
        d.text = self.studio.pitched(&now, self.brief.kind, &|| self.to.typed(&now))?;
        Ok(())
    }

    /// With the sources in the header.
    fn finished(&self, text: &str) -> Result<String> {
        let Some((head, body)) = text.split_once("\n---") else {
            unusable("the story", text);
            bail!("the writer did not follow the format; try again")
        };
        let own = Some(self.brief.kind.own()).filter(|o| !o.is_empty()).map_or(String::new(), |o| format!("own: {o}\n"));
        let sources: String = self.brief.facts.used(body).into_iter().map(|(title, url, _)| format!("source: {title} {url}\n")).collect();
        Ok(format!("{}\n{own}{sources}---{body}\n", head.trim()))
    }
}

fn only_a_joke(s: &str) -> String {
    format!("This is not in the articles; it stays as a joke or an opinion. Is that all right? \"{s}\"")
}

/// How many scenes are complete in a text that is still growing, and the text up to there.
fn complete(t: &str) -> Option<(usize, &str)> {
    let body = t.find("\n---")? + 4;
    let end = body + t[body..].rfind("\n\n")?;
    let n = t[body..end].matches("\n[").count();
    (n > 0).then(|| (n, &t[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_scenes_are_handed_on() {
        let t = "title: X\n---\n[farm] emu\nBirds came.\n\n[city] you\nThey w";
        assert_eq!(complete(t), Some((1, "title: X\n---\n[farm] emu\nBirds came.")));
        for none in ["", "title: X", "title: X\n---\n", "title: X\n---\n\n[farm] emu\nBirds"] {
            assert_eq!(complete(none), None, "{none:?}");
        }
    }
}
