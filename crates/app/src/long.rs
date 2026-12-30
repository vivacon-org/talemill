//! A long video from one idea. It is ONE video in the list, and it is about what was asked for: one story
//! from its beginning to its end, planned as a whole and written part by part (write_story).
//!
//! Only who asks for several stories gets chapters that are stories of their own (write_chapters), with a
//! few sentences that hold them together and a beginning with pictures of them (cold_open).
use crate::Studio;
use crate::audience::{self, Audience};
use crate::draft::{Brief, Draft, voice};
use crate::episode::join;
use crate::pitch::for_all;
use crate::research::{Basis, Facts, made_up};
use crate::wording::{about, clean_name, clip, stems, unusable};
use anyhow::{Context, Result, ensure};
use studio_domain::channel::Channel;
use studio_domain::hook::{Pitch, ask_title};
use studio_domain::kind::Kind;
use studio_domain::length::{CHAPTERS, LONG, PARTS, estimate};
use studio_domain::plan::{Ready, Wish};
use studio_domain::script::{Args, Cue, Line, SceneSrc, Script, Word, parse, print};
use std::collections::BTreeMap;
use studio_domain::stage::year_in;
use studio_domain::tension;
use studio_domain::truth::{FICTION, Truth, claims_nothing};
use studio_domain::variety::Print;

/// So many parts of a story make about ten minutes, and so many there are at most.
const PARTS_WANTED: usize = 8;
const PARTS_MOST: usize = 10;

/// A story of a long video, or a part of its one story.
pub struct Chapter {
    /// Its name in the channel; "" = it is no video of its own, and nobody finds it in the list.
    pub slug: String,
    pub script: Script,
    pub title: String,
    pub about: String,
    pub seconds: f32,
    /// It is made up, or a part of it.
    pub invented: bool,
    /// The addresses of its articles: no other chapter may use them.
    pages: Vec<String>,
}

impl Chapter {
    fn new(slug: &str, script: Script) -> Self {
        let pages = script.sources.iter().filter_map(|x| x.split_whitespace().last()).filter(|x| x.starts_with("http")).map(String::from).collect();
        Self { slug: slug.into(), title: script.get("title").into(), about: script.get("about").into(), seconds: estimate(&script), invented: script.get("own") == FICTION, pages, script }
    }
}

/// What the long video calls a chapter while it is put together.
fn named(i: usize, c: &Chapter) -> String {
    if c.slug.is_empty() { format!("chapter-{}", i + 1) } else { c.slug.clone() }
}

/// Puts the scenes of the chapters into the long video itself: one order, one video, one script.
fn inline(s: &mut Script, chapters: &[Chapter]) -> Result<()> {
    join(s, &|name| chapters.iter().enumerate().find(|(i, c)| named(*i, c) == name).map(|(_, c)| c.script.clone()).context("this chapter is missing"))
}

/// The name of an article (or a situation), and why it belongs to the idea. In a long story: the name of
/// a part, and what happens in it.
pub type Subject = (String, String);

fn line((name, what): &Subject) -> String {
    if what.is_empty() { name.clone() } else { format!("{name} | {what}") }
}

/// In front of the question that holds a long story together, in an answer and in a plan that is kept.
const QUESTION: &str = "QUESTION";

/// One long story before a word of it is written.
#[derive(Debug, Default, Clone, PartialEq)]
struct Plan {
    /// What people want to know until the end; "" = the writer had none.
    question: String,
    parts: Vec<Subject>,
}

impl Plan {
    fn kept(&self) -> Vec<String> {
        let q = Some(format!("{QUESTION} | {}", self.question)).filter(|_| !self.question.is_empty());
        q.into_iter().chain(self.parts.iter().map(line)).collect()
    }
    fn again(lines: &[String]) -> Self {
        let (q, parts): (Vec<Subject>, Vec<Subject>) = lines.iter().map(|l| subject(l)).partition(|s| s.0 == QUESTION);
        Self { question: q.into_iter().next().map(|q| q.1).unwrap_or_default(), parts }
    }
    fn read(answer: &str) -> Self {
        let q = answer.lines().map(subject).find(|s| s.0.trim_matches(['*', ' ']).eq_ignore_ascii_case(QUESTION));
        Self { question: q.map(|q| q.1).unwrap_or_default(), parts: parts_in(answer) }
    }
}

/// The parts of a long story in the answer of the writer.
fn parts_in(answer: &str) -> Vec<Subject> {
    let all = answer.lines().map(subject).map(|(name, what)| (clean_name(&name).replace(['"', '*'], ""), what)).filter(|p| !p.0.eq_ignore_ascii_case(QUESTION));
    all.filter(|(name, what)| (1..=12).contains(&name.split_whitespace().count()) && what.split_whitespace().count() >= 4).take(PARTS_MOST).collect()
}

/// What the user wants to be told belongs to the part that speaks about it.
fn wish_of(wish: &Wish, plan: &[Subject], at: usize) -> Wish {
    let place = |x: &str| {
        let fits: Vec<f32> = plan.iter().map(|p| about(x, &line(p))).collect();
        (0..plan.len()).rev().max_by(|a, b| fits[*a].total_cmp(&fits[*b])).unwrap_or(0)
    };
    let mine = |l: &[String]| l.iter().filter(|x| place(x) == at).cloned().collect();
    Wish { facts: mine(&wish.facts), own: mine(&wish.own), opening: if at == 0 { wish.opening.clone() } else { String::new() }, ..Default::default() }
}

/// The year in which a part happens: its own, or the one of the parts before it, or after it.
fn year_of(plan: &[Subject], at: usize) -> Option<u32> {
    let year = |s: &Subject| year_in(&s.1);
    year(&plan[at]).or_else(|| plan[..at].iter().rev().find_map(year)).or_else(|| plan[at + 1..].iter().find_map(year))
}

/// What the writer of one part has to know about the whole. "told": the words of the parts before it;
/// "seen": the pictures that were there already.
fn part_rules(idea: &str, whole: &Plan, at: usize, told: &[String], seen: &[String]) -> String {
    let plan = &whole.parts;
    let n = plan.len();
    let list: String = plan.iter().enumerate().map(|(i, (name, what))| format!("  {}. {name}: {what}{}\n", i + 1, if i == at { " (THIS PART)" } else { "" })).collect();
    let mut t = format!(
        "\n\nTHIS IS PART {} OF {n} OF ONE LONG VIDEO. All parts together tell one story: {idea}. They are seen one after the other, and nobody sees this one alone. Where the rules above say something else, these count:\n- THE WHOLE STORY:\n{list}- Tell only part {}, with everything that is known about it. What belongs to another part is told there. Tell no other story, also no similar one.\n",
        at + 1,
        at + 1
    );
    if !whole.question.is_empty() {
        t += &format!("- The question that keeps people watching: {} It is answered only near the end; until then every part makes it more pressing.\n", whole.question);
    }
    t += "- Be deep, not quick: why people did it, how things worked at that time, what it cost and what could go wrong. Explain what a viewer of today does not know, in one simple sentence, where it is needed. Show moments: who stood where and did what. No general words like \"it was a difficult time\".\n";
    if let Some((last, before)) = told.split_last() {
        if !before.is_empty() {
            t += &format!("- This was told before: \"{}\"\n", before.join(" ").replace('"', "'"));
        }
        t += &format!("- These words come right before yours: \"{}\" Go on from there. Introduce nobody again, and repeat no event, no number and no joke that was there already.\n", last.replace('"', "'"));
    }
    t += if at + 1 < n { "- The story is not over when this part ends: no summary, no moral, nothing about today, no goodbye. After the last sentence people want to know what happens next.\n" } else { "- This is the end of the whole video: how the story ended, then what is left of it. The last sentence is the last one of the video.\n" };
    if !seen.is_empty() {
        t += &format!("- These pictures were shown already, so look for other ones: {}.\n", seen.join("; "));
    }
    t + "- The lines of the header are only about this part; nobody sees them."
}

/// "Rat-catcher | caught rats for the queen" -> name and reason; the reason may be missing.
pub fn subject(line: &str) -> Subject {
    let (name, why) = line.split_once('|').unwrap_or((line, ""));
    (name.trim().to_string(), why.trim().to_string())
}

/// Different subjects first. "Working dog" after "Dogs in warfare" may tell the same
/// story again, so it waits at the end. Words of the idea itself do not count.
fn apart(list: Vec<Subject>, idea: &str) -> Vec<Subject> {
    let all = stems(idea);
    let mut seen = std::collections::BTreeSet::new();
    let (mut first, later): (Vec<Subject>, Vec<Subject>) = list
        .into_iter()
        .partition(|t| {
            let own: Vec<String> = stems(&t.0).into_iter().map(|w| w.trim_end_matches('s').to_string()).filter(|w| !all.iter().any(|a| a.trim_end_matches('s') == w)).collect();
            let new = !own.iter().any(|w| seen.contains(w));
            if new {
                seen.extend(own);
            }
            new
        });
    first.extend(later);
    first
}

/// The words between the chapters.
#[derive(Debug, Default, PartialEq)]
struct Frame {
    title: String,
    about: String,
    tags: String,
    thumb: String,
    intro: String,
    links: Vec<String>,
    end: String,
}

impl Studio {
    /// Names more chapters than are needed: some will not work out.
    pub fn chapters(&self, idea: &str, channel: &Channel, kind: &Kind, have: &[String]) -> Result<Vec<Subject>> {
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        let not = if have.is_empty() { String::new() } else { format!("\nNOT THESE, THEY EXIST: {}", have.join("; ")) };
        if kind.invented() {
            let ask = format!(
                "An invented story of ten minutes needs chapters. The same hero is in all of them.\nTHE IDEA: {idea}\nTHE KIND OF VIDEO: {} {}\nHOW IT TALKS: {}{not}\n\nName 8 chapters in the order in which they happen. In each one something else goes wrong, and it is worse than before; the last one turns everything around. Give the people names, and use the same names in all chapters. Everything is made up: no real persons, nothing from films, comics, books or games.\nOne per line in this form:\nthe chapter in 3 to 9 words | what happens in it, under 25 words",
                kind.name, kind.about, channel.tone
            );
            let list: Vec<Subject> = writer.write(voice(kind), &ask)?.lines().map(subject).map(|(t, why)| (clean_name(&t), why)).filter(|(t, _)| (2..=14).contains(&t.split_whitespace().count()) && studio_domain::earning::unkind(t).is_none()).collect();
            ensure!(list.len() >= 4, "I found too few chapters for this idea. Try a wider one.");
            return Ok(list);
        }
        if kind.fun() {
            let ask = format!(
                "A comedy video of ten minutes needs chapters. The same people are in all of them.\nTHE IDEA: {idea}\nTHE KIND OF VIDEO: {} {}{not}\n\nName 10 chapters: everyday situations that belong to this idea, in an order that tells one day or one week and gets worse and worse. Every situation is really different from the others. Kind jokes about habits.\nOne per line, 3 to 9 words, nothing else.",
                kind.name, kind.about
            );
            let text = writer.write("You write short, kind comedy about everyday life for an American audience.", &ask)?;
            let list: Vec<String> = text.lines().map(clean_name).filter(|t| (2..=14).contains(&t.split_whitespace().count()) && studio_domain::earning::unkind(t).is_none()).collect();
            ensure!(list.len() >= 4, "I found too few chapters for this idea. Try a wider one.");
            return Ok(list.into_iter().map(|t| (t, String::new())).collect());
        }
        let source = self.facts.as_ref().context("no fact source plug-in is set up")?;
        let mut list: Vec<Subject> = vec![];
        // a narrow idea has only a few articles of its own; then its neighbours help
        for wider in ["", " Not many things fit exactly, so take also things that are close to the idea: the same kind of surprise, the same time, the same subject. Use well-known articles."] {
            let ask = format!(
                "A video of ten minutes needs chapters. Every chapter tells one true story.\nTHE IDEA: {idea}\nTHE CHANNEL: {}{not}\n\nName 14 real, documented events, persons of the past, animals or things that belong to this idea and have their own Wikipedia article. Really different ones, not the same kind of animal, person or thing twice, the strangest last. No living persons, no crimes, no wars with many victims.{wider}\nThe article must be about exactly this, not about a company or a person with the same name.\nOne per line in this form:\nexact name of the Wikipedia article | the strange true thing about it that fits the idea, under 15 words",
                channel.about
            );
            let text = writer.write("You know unusual true stories from history, science and everyday technology. You never invent topics.", &ask)?;
            let (names, why): (Vec<String>, Vec<String>) = text.lines().map(|l| l.split_once('|').unwrap_or((l, ""))).map(|(n, w)| (clean_name(n), w.trim().to_string())).filter(|(n, _)| !n.is_empty() && n.len() < 90 && !n.contains(['#', '<', '['])).take(20).unzip();
            for (t, why) in if names.is_empty() { vec![] } else { source.titles(&names)? }.into_iter().zip(why) {
                if let Some(t) = t.filter(|t| !have.contains(t) && !list.iter().any(|l| l.0 == *t)) {
                    list.push((t, why));
                }
            }
            if list.len() >= 8 {
                break;
            }
        }
        ensure!(list.len() >= 4, "I found too few true stories for this idea. Try a wider one, like \"inventions that went wrong\".");
        Ok(list)
    }

    /// Proposals for the chapters of a long video, different ones first. "not": names that are taken.
    pub fn propose_chapters(&self, idea: &str, channel: &Channel, kind: &Kind, not: &[String]) -> Result<Vec<Subject>> {
        // what this channel told already: the articles and the titles
        let mut have: Vec<String> = self.scripts(&channel.id).into_iter().flat_map(|(_, s)| s.sources.into_iter().map(|x| x.split('"').nth(1).unwrap_or("").to_string()).chain([s.meta.get("title").cloned().unwrap_or_default()]).collect::<Vec<_>>()).filter(|t| !t.is_empty()).collect();
        have.extend(not.iter().cloned());
        let list = self.chapters(idea, channel, kind, &have)?;
        Ok(if kind.fun() { list } else { apart(list, idea) })
    }

    /// Several stories that belong to one idea: writes one after the other, until the video is long enough.
    /// None of them is saved as a video of its own (save_chapters does that for who wants Shorts).
    /// "chosen": the chapters of the user, "name | what is strange about it"; then only these, all of them.
    /// When there are too few true stories and the user allowed it, the whole video is invented.
    /// "ready": what was written before the work stopped; it goes on after that.
    pub fn write_chapters(&self, idea: &str, channel: &Channel, kind: &Kind, chosen: &[String], ready: &[Ready], to: &dyn Audience) -> Result<(Vec<Chapter>, Vec<String>)> {
        match (self.all_chapters(idea, channel, kind, chosen, ready, to), kind.instead()) {
            (Err(e), Some(tale)) if chosen.is_empty() && !format!("{e:#}").ends_with("stopped") => {
                log::info!("too few true stories, so the whole video is invented: {e:#}");
                let (chapters, mut warnings) = self.all_chapters(idea, channel, tale, &[], &[], to)?;
                warnings.insert(0, made_up(&e));
                Ok((chapters, warnings))
            }
            (told, _) => told,
        }
    }

    /// A chapter that was written before, if it is still there.
    fn written_before(&self, channel: &Channel, r: &Ready) -> Option<Chapter> {
        // an order from before: every chapter was a video in the list
        let s = if r.script.is_empty() { self.read_script(&channel.id, &r.slug).ok()? } else { parse(&r.script).ok()? };
        Some(Chapter::new(&r.slug, s))
    }

    fn all_chapters(&self, idea: &str, channel: &Channel, kind: &Kind, chosen: &[String], ready: &[Ready], to: &dyn Audience) -> Result<(Vec<Chapter>, Vec<String>)> {
        let own = !chosen.is_empty();
        // a chapter that I proposed and that no article tells makes room for the next one;
        // the user's own ones are all told
        let kind = &if own { kind.clone() } else { kind.with(if kind.invented() { Truth::Invented } else { Truth::Only }) };
        ensure!(!own || chosen.len() >= 3, "a long video needs 3 chapters or more");
        ensure!(to.note("Choosing the chapters"), "stopped");
        let mut done: Vec<Chapter> = ready.iter().filter_map(|r| self.written_before(channel, r)).collect();
        if !done.is_empty() {
            log::info!("{} chapters are written already: {}", done.len(), done.iter().map(|c| c.title.as_str()).collect::<Vec<_>>().join("; "));
        }
        let long = |done: &[Chapter]| done.iter().map(|c| c.seconds + 7.0).sum::<f32>() + 25.0;
        let enough = |done: &[Chapter]| !own && long(done) >= LONG.from + 15.0;
        let mut tried: Vec<String> = ready.iter().map(|r| r.topic.clone()).filter(|t| !t.is_empty()).collect();
        let list = if own {
            chosen.iter().map(|c| subject(c)).filter(|c| !tried.contains(&c.0)).collect()
        } else if enough(&done) {
            vec![]
        } else {
            self.propose_chapters(idea, channel, kind, &[])?
        };
        let mut warnings = vec![];
        let mut who = ready.iter().map(|r| r.who.clone()).find(|w| !w.is_empty()).unwrap_or_default();
        let mut rounds = if own { 3 } else { 1 };
        let mut list = std::collections::VecDeque::from(list);
        loop {
            let seconds = long(&done);
            if enough(&done) {
                break;
            }
            let Some((topic, why)) = list.pop_front() else {
                // not every subject works out: look for others until it is long enough
                if kind.fun() || rounds == 3 {
                    break;
                }
                rounds += 1;
                ensure!(to.note("Looking for more chapters"), "stopped");
                list.extend(self.propose_chapters(idea, channel, kind, &tried).unwrap_or_default());
                if list.is_empty() {
                    break;
                }
                continue;
            };
            let (topic, why) = (&topic, &why);
            tried.push(topic.clone());
            let at = format!("Chapter {}, {topic} ({:.0}:{:02.0} of about 10 minutes)", done.len() + 1, (seconds / 60.0).floor(), seconds % 60.0);
            ensure!(to.note(&at), "stopped");
            match self.chapter((topic, why), idea, channel, kind, (&who, &done), &audience::Chapter { at, all: to }) {
                Ok((c, script_who, w)) => {
                    warnings.extend(w.into_iter().map(|w| format!("Chapter {}: {w}", done.len() + 1)));
                    if who.is_empty() {
                        who = script_who;
                    }
                    to.kept(Ready { topic: topic.clone(), who: who.clone(), script: print(&c.script), ..Default::default() });
                    done.push(c);
                }
                Err(e) if format!("{e:#}").ends_with("stopped") => return Err(e),
                Err(e) if own => warnings.push(format!("I left out your chapter \"{topic}\": {e:#}.")),
                // the next topic may work
                Err(e) => log::warn!("no chapter about \"{topic}\": {e:#}"),
            }
        }
        ensure!(done.len() >= 3, "too few chapters worked out; try a wider idea");
        let seconds = long(&done);
        if seconds < 480.0 {
            warnings.insert(0, format!("{} {:.0} minutes only. YouTube shows ads in the middle from 8 minutes on. Add chapters, or take a wider idea.", if kind.fun() { "The chapters fill" } else { "I found true stories for" }, seconds / 60.0));
        }
        Ok((done, warnings))
    }

    fn chapter(&self, (topic, why): (&str, &str), idea: &str, channel: &Channel, kind: &Kind, (who, told): (&str, &[Chapter]), to: &dyn Audience) -> Result<(Chapter, String, Vec<String>)> {
        let Basis { mut facts, mut kind, note } = self.or_invented(kind, || self.find_facts(topic))?;
        facts.pages.retain(|p| !told.iter().any(|c| c.pages.contains(&p.1)));
        ensure!(kind.fun() || !facts.pages.is_empty(), "this was told already");
        if !who.is_empty() {
            kind.rules += &format!("\n- Use exactly these people, with this line in the header: {who}");
        }
        if !told.is_empty() {
            let list: Vec<String> = told.iter().map(|c| format!("{} ({})", c.title, c.about)).collect();
            kind.rules += &format!("\n- It is a chapter of a longer video. These chapters come before it: {}. Tell nothing of that again, and open in another way.", list.join("; "));
        }
        if kind.fun() {
            kind.rules += &format!("\n- It is one part of a longer story: {idea}. It must also work alone.");
        }
        if kind.invented() && !told.is_empty() {
            kind.rules += "\n- The people, their names and the rules of this world stay as they are in the chapters before.";
        }
        // the reason to choose this article must be in the article
        let read: String = facts.pages.iter().map(|p| p.2.as_str()).collect();
        ensure!(why.is_empty() || kind.fun() || about(why, &read) >= 0.6, "the articles do not say that {why}");
        // the article alone would lead to any story about it
        let subject = if why.is_empty() { topic.to_string() } else if kind.fun() { format!("{topic}: {why}") } else { format!("{topic}, as an example of \"{idea}\". If the FACTS say so, tell this: {why}. Leave out what has nothing to do with \"{idea}\".") };
        let before = self.told_before(told, channel, &kind);
        let mut d = self.draft(&Brief { topic: &subject, facts: &facts, wish: &Default::default(), channel, kind: &kind, rounds: 3, before: &before }, to)?;
        ensure!(d.invented < 0.35, "the articles do not tell this story");
        d.warnings.splice(0..0, note);
        let (s, who) = self.on_stage(&d, channel, &kind, &self.seen(told), None, to)?;
        let mut c = Chapter::new("", s);
        // also an article of which nothing was used: no other chapter tells it
        c.pages = facts.pages.into_iter().map(|p| p.1).collect();
        Ok((c, who, d.warnings))
    }

    /// How the chapters so far were told, the newest first: the next one is told in another way.
    fn told_before(&self, told: &[Chapter], channel: &Channel, kind: &Kind) -> Vec<Print> {
        told.iter().rev().map(|c| Print::of(&c.script, channel).chosen(kind)).collect()
    }

    /// The real pictures in the chapters so far: (id, title).
    fn seen(&self, told: &[Chapter]) -> Vec<(String, String)> {
        let files = told.iter().flat_map(|c| &c.script.scenes).filter_map(|x| x.args.get("file"));
        files.filter_map(|f| self.picture_note(f)).map(|p| (p.id, p.title)).collect()
    }

    /// A chapter that is written -> its script, already given to the voice, and the line with its people.
    /// "when": the year in which it happens, if its own words may not say it.
    fn on_stage(&self, d: &Draft, channel: &Channel, kind: &Kind, seen: &[(String, String)], when: Option<u32>, to: &dyn Audience) -> Result<(Script, String)> {
        let say = |t: &str| to.note(t);
        let hints = if kind.play == "story" { self.hints(&d.text, &say) } else { vec![] };
        let seen: Vec<String> = seen.iter().map(|s| s.0.clone()).collect();
        let text = when.map_or(d.text.clone(), |y| format!("when: {y}\n{}", d.text));
        let mut s = self.stage_as(kind, &text, channel, &hints, &self.new_pictures_for(&d.text, &seen, &say)?)?;
        s.meta.remove("when");
        to.part(&self.episode("chapter", channel.clone(), s.clone())?.script);
        Ok((s, d.text.lines().find(|l| l.starts_with("who:")).unwrap_or("").to_string()))
    }

    /// Every story of a long video also as a video of its own, for somebody who wants Shorts of them.
    /// "full": the name of the long one, to which they lead.
    pub fn save_chapters(&self, channel: &Channel, chapters: &mut [Chapter], full: &str) -> Result<()> {
        for c in chapters {
            if c.slug.is_empty() {
                c.slug = self.free_slug(&channel.id, if c.title.is_empty() { "chapter" } else { &c.title })?;
            }
            c.script.meta.insert("full".into(), full.into());
            self.save_script(&channel.id, &c.slug, &c.script)?;
        }
        Ok(())
    }

    /// One long story, from its beginning to its end, in parts that follow each other. All of it is about
    /// what was asked for: when the articles know too little for ten minutes the video is shorter, and the
    /// user hears that; no other story fills it up. "ready": the parts that were written before the work
    /// stopped, with the plan they belong to.
    pub fn write_story(&self, idea: &str, channel: &Channel, kind: &Kind, wish: &Wish, ready: &[Ready], to: &dyn Audience) -> Result<(Vec<Chapter>, Vec<String>)> {
        // whoever begins again keeps the plan; without it the old parts would not fit the new ones
        let mut whole = ready.iter().rev().find(|r| !r.plan.is_empty()).map_or(Plan::default(), |r| Plan::again(&r.plan));
        let mut done: Vec<Chapter> = if whole.parts.is_empty() { vec![] } else { ready.iter().filter(|r| !r.plan.is_empty()).map_while(|r| self.written_before(channel, r)).take(whole.parts.len()).collect() };
        if !done.is_empty() && done.len() == whole.parts.len() {
            return Ok((done, vec![]));
        }
        ensure!(to.note("Studying the story"), "stopped");
        let Basis { facts, kind, note } = self.or_invented(kind, || self.study(idea, kind, &wish.pages, &|t| to.note(t)))?;
        let mut warnings: Vec<String> = note.into_iter().collect();
        let mut who = ready.iter().map(|r| r.who.clone()).find(|w| !w.is_empty()).unwrap_or_default();
        if done.is_empty() {
            ensure!(to.note("Planning the whole story"), "stopped");
            whole = self.parts(idea, channel, &kind, &facts, wish, &|| to.note(""))?;
        }
        log::info!("\"{idea}\" in {} parts, {} of them written: {}", whole.parts.len(), done.len(), whole.kept().join(" / "));
        let long = |done: &[Chapter]| done.iter().fold(0.0, |t, c| t + c.seconds);
        let mut asked = false;
        while done.len() < whole.parts.len() {
            let (at, seconds) = (done.len(), long(&done));
            // only the end is still to come: now it is known how long the parts really are
            if at + 1 == whole.parts.len() && at > 1 && !std::mem::replace(&mut asked, true) {
                let each = seconds / at as f32;
                let missing = ((LONG.from + 15.0 - seconds - each) / each).ceil().max(0.0) as usize;
                let more = self.more_parts(idea, &kind, &facts, &whole.parts, missing.min(PARTS_MOST.saturating_sub(whole.parts.len())), &|| to.note(""))?;
                whole.parts.splice(at..at, more);
            }
            let plan = &whole.parts;
            let (name, what) = plan[at].clone();
            let here = format!("Part {} of {}, {name} ({:.0}:{:02.0} of about 10 minutes)", at + 1, plan.len(), (seconds / 60.0).floor(), seconds % 60.0);
            ensure!(to.note(&here), "stopped");
            let to_part = audience::Chapter { at: here, all: to };
            let seen = self.seen(&done);
            let mut k = kind.clone().part(at + 1, plan.len());
            if !who.is_empty() {
                k.rules += &format!("\n- Use exactly these people, with this line in the header: {who}");
            }
            let told: Vec<String> = done.iter().map(|c| c.script.narration()).collect();
            k.rules += &part_rules(idea, &whole, at, &told, &seen.iter().map(|s| s.1.clone()).collect::<Vec<_>>());
            let topic = format!("{idea}. This part: {name}. {what}");
            let (facts, wish, before) = (facts.around(&topic, 2), wish_of(wish, plan, at), self.told_before(&done, channel, &kind));
            let d = self.draft(&Brief { topic: &topic, facts: &facts, wish: &wish, channel, kind: &k, rounds: 3, before: &before }, &to_part)?;
            let (mut s, people) = self.on_stage(&d, channel, &k, &seen, year_of(plan, at), &to_part)?;
            // the marks of YouTube show the names of the plan
            s.meta.insert("title".into(), name.clone());
            if who.is_empty() {
                who = people;
            }
            warnings.extend(d.warnings.into_iter().map(|w| format!("Part {} ({name}): {w}", at + 1)));
            to.kept(Ready { topic: name, who: who.clone(), script: print(&s), plan: whole.kept(), ..Default::default() });
            done.push(Chapter::new("", s));
        }
        let seconds = long(&done);
        if seconds < 480.0 {
            let why = if kind.fun() { "The story is told after" } else { "The articles know enough about this story for" };
            warnings.insert(0, format!("{why} {:.0} minutes, so the video is shorter than 10. YouTube shows ads in the middle from 8 minutes on. For a longer one choose \"Several stories\" under Length, or a bigger story.", (seconds / 60.0).max(1.0)));
        }
        Ok((done, warnings))
    }

    /// The articles as a plan needs them.
    fn known(facts: &Facts) -> String {
        if facts.pages.is_empty() { String::new() } else { crate::claims::known(&facts.for_a_plan()) }
    }

    /// Divides one story into parts, from its beginning to its end.
    fn parts(&self, idea: &str, channel: &Channel, kind: &Kind, facts: &Facts, wish: &Wish, go_on: &dyn Fn() -> bool) -> Result<Plan> {
        if kind.fun() {
            // the user's own order, or one that the writer invents: the same people from part to part
            let list = if wish.points.len() >= 3 { wish.points.iter().map(|p| subject(p)).collect() } else { self.chapters(idea, channel, kind, &[])? };
            return Ok(Plan { parts: list.into_iter().take(PARTS_MOST - 1).collect(), ..Default::default() });
        }
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        let mut wanted = String::new();
        if !wish.points.is_empty() {
            wanted += &format!("\nTHE ORDER THAT THE USER WANTS. Every part tells one or more of these points, in this order, and none is missing:\n{}\n", wish.points.iter().enumerate().map(|(i, p)| format!("{}. {}", i + 1, p.trim())).collect::<Vec<_>>().join("\n"));
        }
        if !wish.facts.is_empty() || !wish.own.is_empty() {
            wanted += &format!("\nTHE USER WANTS THAT THIS IS TOLD, each in the part where it belongs:\n{}\n", wish.facts.iter().chain(&wish.own).map(|f| format!("- {}", f.trim())).collect::<Vec<_>>().join("\n"));
        }
        let ask = format!(
            "{}ONE VIDEO OF TEN MINUTES TELLS ONE TRUE STORY: {idea}\nTHE KIND OF VIDEO: {} {}\nHOW IT TALKS: {}\n{wanted}{}\nPlan the whole story before anybody writes it. Divide it into {PARTS_WANTED} parts that follow each other from the beginning to the end.\n- First find the one question that keeps people watching for ten minutes: what somebody wanted, what stood against it, and what could be lost. The video answers it only near the end.\n- Every part tells what happens next in this same story. No other story, no other hero, no list of similar cases.\n- The first part throws us into it and says who and what it is about. In the middle it gets harder and harder. The strongest turn comes near the end. The last part tells how it ended and what is left of it.\n- Go deep. The world around it belongs to the story: how the work was done, what was dangerous, what people believed, why they acted like this. Put it into the part where it explains what happens, never into a part of its own that has no event.\n- Every part has its own events from the FACTS, enough to talk about for 80 seconds: names, places, numbers, what people did and said. Nothing comes in two parts.\n- Everything is in the FACTS. If they are not enough for {PARTS_WANTED} parts, write fewer: a short good story is better than a long thin one.\nFirst one line with the question, then one part per line in the order of the video, and nothing else, in this form:\n{QUESTION} | the question, under 20 words\nname of the part in 2 to 6 words | what happens in it and what is explained there, with names, places and numbers from the FACTS, 30 to 60 words",
            Self::known(facts),
            kind.name,
            kind.about,
            channel.tone,
            tension::ask(&tension::tools(&kind.tension), false, false)
        );
        let mut plan = Plan::default();
        for more in ["", "\n\nYour last answer could not be read. Write one part per line, each with its name, the sign | and what happens in it."] {
            // the plan decides more about the video than any sentence of it
            let answer = writer.write_well(voice(kind), &format!("{ask}{more}"), &|_| go_on())?;
            plan = Plan::read(&answer);
            if plan.parts.len() >= 3 {
                break;
            }
            unusable("the plan of the story", &answer);
        }
        ensure!(plan.parts.len() >= 3, "I found too little about this for a long video. Choose \"Short\", or \"Several stories\" under Length, or a bigger story.");
        Ok(plan)
    }

    /// Parts that the plan forgot, for a story that is too short; they come before the last one. None is
    /// an answer too.
    fn more_parts(&self, idea: &str, kind: &Kind, facts: &Facts, plan: &[Subject], n: usize, go_on: &dyn Fn() -> bool) -> Result<Vec<Subject>> {
        let Some(writer) = self.writer.as_ref().filter(|_| n > 0 && !kind.fun()) else { return Ok(vec![]) };
        let list: String = plan.iter().enumerate().map(|(i, (name, what))| format!("{}. {name}: {what}\n", i + 1)).collect();
        let ask = format!(
            "{}ONE LONG VIDEO TELLS ONE TRUE STORY: {idea}\nITS PLAN\n{list}\nThe video is too short. Which {n} more {} of this same story can come between part {} and part {}? Only events that are in the FACTS and in no part of the plan. No other story. If there is nothing left to tell, answer only NONE.\nOne part per line, and nothing else, in this form:\nname of the part in 2 to 6 words | what happens in it, with its names, places and numbers from the FACTS, 20 to 50 words",
            Self::known(facts),
            if n == 1 { "part" } else { "parts" },
            plan.len() - 1,
            plan.len()
        );
        match writer.write_live(voice(kind), &ask, &|_| go_on()) {
            Ok(a) => Ok(parts_in(&a).into_iter().filter(|p| !plan.iter().any(|x| x.0.eq_ignore_ascii_case(&p.0))).take(n).collect()),
            Err(e) if format!("{e:#}").ends_with("stopped") => Err(e),
            Err(e) => {
                log::warn!("no more parts: {e:#}");
                Ok(vec![])
            }
        }
    }

    /// The parts of one story -> one script: no cards and no host between them, only what is said beside
    /// the video, its title and its description, is about the whole.
    pub fn join_story(&self, idea: &str, channel: &Channel, kind: &Kind, parts: &[Chapter], go_on: &dyn Fn() -> bool) -> Result<(Script, Vec<String>)> {
        let first = &parts.first().context("there is no story")?.script;
        let own = if parts.iter().any(|c| c.invented) { FICTION } else { kind.own() };
        let story: String = parts.iter().map(|c| c.script.narration() + "\n").collect();
        let ask = format!(
            "THE WORDS OF A VIDEO OF TEN MINUTES\n{}\n\nIt tells one story: {idea}\nWrite what stands beside it on YouTube, about the whole story and not about one part of it. Answer with exactly these lines and nothing else:\ntitle: <under 55 characters, makes people curious{}>\nabout: <two sentences>\ntags: <8 tags, separated by commas>\nthumb: <2 to 4 words>|<1 to 3 words>\n\nNo name and no number that is not in the story. No emojis.\n\n{}",
            clip(&story, 14_000),
            if claims_nothing(own) { "" } else { ", true" },
            ask_title("in the story")
        );
        let mut warnings = vec![];
        let f = match self.framed(&ask, 0, "the title of the long story", &|f| !f.title.is_empty() && !f.about.is_empty(), go_on) {
            Ok(f) => f,
            Err(e) if format!("{e:#}").ends_with("stopped") => return Err(e),
            Err(e) => {
                log::warn!("the studio writes the title itself: {e:#}");
                warnings.push(format!("The title and the description are simple ones from the studio, because the writer had none ({e:#}). Change them under Finish as you like."));
                Frame { title: idea.chars().take(60).collect(), about: first.get("about").into(), tags: first.get("tags").into(), ..Default::default() }
            }
        };
        let f = self.titled(f, idea, &story, kind, go_on);
        let mut s = Script { meta: first.meta.clone(), ..Default::default() };
        // what the first part says only about itself; its world goes with its scenes
        for k in ["shape", "tension", "thing", "teaser", "full", studio_domain::shots::WORLD] {
            s.meta.remove(k);
        }
        s.meta.insert("about".into(), f.about.clone());
        s.meta.insert("tags".into(), if f.tags.is_empty() { first.get("tags").into() } else { f.tags.clone() });
        Pitch::of(&f.title, &if f.thumb.is_empty() { Pitch::of("", first.get("thumb")).thumb } else { f.thumb.to_uppercase() }).put(&mut s);
        s.scenes = parts.iter().enumerate().map(|(i, c)| SceneSrc { include: named(i, c), ..Default::default() }).collect();
        inline(&mut s, parts)?;
        self.dress_long(&mut s, channel, kind, own);
        s.meta.insert(CHAPTERS.into(), PARTS.into());
        let tension = tension::read(&kind.tension);
        if !tension.is_empty() {
            s.meta.insert("tension".into(), tension);
        }
        Ok((s, warnings))
    }

    /// Without signs that a script would misunderstand, and with a title that has danger in it.
    fn titled(&self, mut f: Frame, idea: &str, story: &str, kind: &Kind, go_on: &dyn Fn() -> bool) -> Frame {
        let plain = |t: &str| t.replace(['{', '}', '<', '>', '"', '*', '['], "").replace('\n', " ");
        for t in [&mut f.title, &mut f.about, &mut f.tags, &mut f.thumb, &mut f.intro, &mut f.end].into_iter().chain(f.links.iter_mut()) {
            *t = plain(t).trim().to_string();
        }
        if f.title.is_empty() {
            f.title = idea.chars().take(60).collect();
        }
        let now = Pitch::of(&f.title, &f.thumb);
        if !(now.urgent() && now.fits())
            && let Some(p) = self.pitches(story, &now, kind, go_on).unwrap_or_default().into_iter().find(Pitch::urgent)
        {
            (f.title, f.thumb) = (p.title, p.thumb);
        }
        f
    }

    /// What every long video says in its header.
    fn dress_long(&self, s: &mut Script, channel: &Channel, kind: &Kind, own: &str) {
        for (k, v) in [("ambience", "yes"), ("kind", kind.id.as_str()), ("voice", &channel.voice), ("speed", &channel.speed.to_string()), ("style", &channel.style), ("length", "long"), ("hook", if kind.calm { "no" } else { "" }), ("own", own)] {
            if !v.is_empty() {
                s.meta.insert(k.into(), v.to_string());
            }
        }
    }

    /// The words around the chapters as the writer has them, or why there are none. An answer that
    /// cannot be read is asked for once more.
    fn framed(&self, ask: &str, chapters: usize, what: &str, good: &dyn Fn(&Frame) -> bool, go_on: &dyn Fn() -> bool) -> Result<Frame> {
        const AGAIN: &str = "\n\nYour last answer could not be read. Write all lines of the form, each with its name, a colon and its words on the same line. Begin with \"title:\".";
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        for more in ["", AGAIN] {
            let answer = writer.write_live("You write the narration of long, entertaining videos. Short sentences, simple words, dry humor.", &format!("{ask}{more}"), &|_| go_on())?;
            let f = frame(&answer, chapters);
            if good(&f) {
                return Ok(f);
            }
            unusable(what, &answer);
        }
        anyhow::bail!("the writer did not follow the format")
    }

    /// Simple words around the chapters, without a writer. The chapters are the work, and they are
    /// there: a long video never fails because of the few sentences between them.
    fn simple_frame(&self, idea: &str, kind: &Kind, chapters: &[Chapter]) -> Frame {
        let told: Vec<&Script> = chapters.iter().map(|c| &c.script).collect();
        // every chapter begins with its strongest moment; the last ones are what people wait for
        let first = |s: &Script| s.scenes.iter().flat_map(|x| &x.lines).map(|l| l.caption_text()).find(|t| t.ends_with(['.', '!', '?']));
        let mut intro: Vec<String> = if kind.calm { vec![] } else { told.iter().rev().filter_map(|s| first(s)).take(2).collect() };
        intro.push(format!("Here are {} stories, one after the other.", chapters.len()));
        intro.push(if kind.calm { "Take your time." } else { "Stay for the last one." }.into());
        let mut tags: Vec<&str> = vec![];
        for t in told.iter().flat_map(|s| s.get("tags").split(',')).map(str::trim).filter(|t| !t.is_empty()) {
            if !tags.contains(&t) && tags.len() < 8 {
                tags.push(t);
            }
        }
        let title: String = idea.chars().take(60).collect();
        Frame { about: format!("{title}: {}.", chapters.iter().map(|c| c.title.as_str()).collect::<Vec<_>>().join("; ")), title, tags: tags.join(", "), intro: intro.join(" "), ..Default::default() }
    }

    /// The long video around several stories, and what a person should look at. The stories are in its own
    /// script, unless they were saved as videos: then it shows those.
    pub fn join_chapters(&self, idea: &str, channel: &Channel, kind: &Kind, chapters: &[Chapter], go_on: &dyn Fn() -> bool) -> Result<(Script, Vec<String>)> {
        let list: Vec<String> = chapters.iter().enumerate().map(|(i, c)| format!("{}. {}: {}", i + 1, c.title, c.about)).collect();
        // one invented chapter is enough: then the long video says it too
        let own = if chapters.iter().any(|c| c.invented) { FICTION } else { kind.own() };
        let intro = if kind.calm {
            "three short sentences: calmly, what this video is about, what connects the stories, and who is in them. No question and no promise"
        } else {
            "four short sentences, ten seconds that decide whether anybody stays: first the most dangerous or the strangest moment of all stories, as if it happened right now; then what is at stake; then what connects the stories; then a question that only the last story answers"
        };
        let ask = format!(
            "A long video tells {} stories one after the other.\nTHE IDEA: {idea}\nHOW IT TALKS: {}\n\nTHE STORIES\n{}\n\nWrite the words that hold them together. Answer with exactly these lines and nothing else:\ntitle: <under 55 characters, makes people curious{}>\nabout: <two sentences>\ntags: <8 tags, separated by commas>\nthumb: <2 to 4 words>|<1 to 3 words>\nINTRO: <{intro}>\nLINK 2: <one or two short sentences after story 1 that lead to story 2>\n{}\nEND: <two short sentences: what all stories have in common, and a small joke>\n\nRules: 5 to 13 words per sentence. Add no facts, names or numbers that are not in the list. No semicolons, no emojis. Never say subscribe.\n\n{}",
            chapters.len(),
            channel.tone,
            list.join("\n"),
            if claims_nothing(own) { "" } else { ", true" },
            (3..=chapters.len()).map(|n| format!("LINK {n}: ...")).collect::<Vec<_>>().join("\n"),
            ask_title("in the stories, and the title is true for all of them together, not only for one")
        );
        let mut warnings = vec![];
        let f = match self.framed(&ask, chapters.len(), "the words between the chapters", &|f| !f.intro.is_empty(), go_on) {
            Ok(f) => f,
            Err(e) if format!("{e:#}").ends_with("stopped") => return Err(e),
            Err(e) => {
                log::warn!("the studio writes the words between the chapters itself: {e:#}");
                warnings.push(format!("The words between the chapters are simple ones from the studio, because the writer had none ({e:#}). Read them under Story, and change them as you like."));
                self.simple_frame(idea, kind, chapters)
            }
        };
        let story = format!("{}{}\n{}", for_all(&chapters.iter().map(|c| c.title.as_str()).collect::<Vec<_>>()), f.intro, list.join("\n"));
        let f = self.titled(f, idea, &story, kind, go_on);
        let mut s = parse(&assemble(&f, &self.host(channel), chapters))?;
        if !kind.calm {
            let told: Vec<Script> = chapters.iter().map(|c| c.script.clone()).collect();
            cold_open(&mut s, &told);
        }
        // the music that was not heard for the longest time
        let tune = self.recipe_after(&self.told_before(chapters, channel, kind), channel, kind).music;
        if !tune.is_empty() {
            for x in s.scenes.iter_mut().filter(|x| x.include.is_empty()) {
                x.args.insert("tune".into(), tune.clone());
            }
            s.meta.insert("music".into(), tune);
        }
        if chapters.iter().any(|c| c.slug.is_empty()) {
            inline(&mut s, chapters)?;
        }
        self.dress_long(&mut s, channel, kind, own);
        Ok((s, warnings))
    }

    /// The face of the channel, when it is somebody who can talk.
    pub(crate) fn host(&self, channel: &Channel) -> String {
        let alive = self.shared_cast().contains_key(&channel.face) || studio_domain::catalog::ANIMALS.iter().any(|a| a.0 == channel.face);
        if alive { channel.face.clone() } else { "you".into() }
    }
}

/// The scene for a sentence of the beginning: the one that speaks of the same thing, and among equal ones
/// that with the strongest faces, as early as possible. The end of a chapter is not given away.
fn scene_for(said: &str, chapter: &Script) -> Option<SceneSrc> {
    let half = chapter.scenes.len().div_ceil(2);
    let alive = |s: &&SceneSrc| !["chat", "split", "quiz"].contains(&s.bg.as_str()) && s.setup.iter().any(|c| matches!(c, Cue::Enter { .. }));
    let worth = |s: &SceneSrc| {
        let words = s.lines.iter().map(Line::caption_text).collect::<Vec<_>>().join(" ");
        let strong = s.setup.iter().filter(|c| matches!(c, Cue::Enter { args, .. } if args.get("face").is_some_and(|f| STRONG.contains(&f.as_str())))).count();
        about(said, &words) * 10.0 + strong as f32
    };
    // the first one of those that are as good
    chapter.scenes[..half].iter().filter(alive).rev().max_by(|a, b| worth(a).total_cmp(&worth(b))).cloned()
}

const STRONG: [&str; 6] = ["shock", "yell", "crazy", "angry", "worried", "sick"];

/// The first ten seconds of a long video show pictures of its chapters, one for every sentence: from the
/// chapter that the sentence speaks of, or from the last one that is left, because that is what the
/// beginning promises. The host comes with the last sentence.
fn cold_open(s: &mut Script, chapters: &[Script]) {
    let Some(host) = s.scenes.first_mut().filter(|x| x.include.is_empty()) else { return };
    let args = |list: &[(&str, &str)]| -> Args { list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
    let mut left: Vec<&Script> = chapters.iter().collect();
    let mut open: Vec<SceneSrc> = vec![];
    while host.lines.len() > 1 && !left.is_empty() {
        let said = host.lines[0].caption_text();
        let fits: Vec<f32> = left.iter().map(|c| about(&said, &c.narration())).collect();
        let best = (0..left.len()).max_by(|a, b| fits[*a].total_cmp(&fits[*b])).unwrap_or(0);
        let Some(mut scene) = scene_for(&said, left.remove(best)) else { continue };
        let line = host.lines.remove(0);
        let mut words: Vec<Word> = line.words.into_iter().map(|w| Word { cues: vec![], ..w }).collect();
        // slowly nearer, and a blow with the first picture
        if let Some(w) = words.first_mut() {
            w.cues = vec![Cue::Camera(args(&[("zoom", "1.15"), ("dur", "2.5")])), Cue::Sfx { name: if open.is_empty() { "boom" } else { "whoosh" }.into(), args: Args::new() }];
        }
        // nobody smiles at the worst moment, and in the middle of the sentence it gets worse
        let mut then = vec![];
        for c in &mut scene.setup {
            if let Cue::Enter { id, args: a, .. } = c
                && let Some(face) = a.get_mut("face")
            {
                if !STRONG.contains(&face.as_str()) {
                    *face = "worried".into();
                }
                let mut more = args(&[("face", if face == "shock" { "yell" } else { "shock" })]);
                if a.get("pose").is_some_and(|p| ["stand", "hips", "cross", "think", "present"].contains(&p.as_str())) {
                    more.insert("pose".into(), "panic".into());
                }
                then.push(Cue::Change { id: id.clone(), args: more });
            }
        }
        let middle = words.len() / 2;
        if middle > 0 {
            words[middle].cues = then;
        }
        scene.lines = vec![Line { words, tail: vec![], ..line }];
        if !open.is_empty() {
            scene.args.insert("cut".into(), "whip".into());
        }
        open.push(scene);
    }
    if !open.is_empty() {
        host.args.insert("cut".into(), "whip".into());
        s.scenes.splice(0..0, open);
    }
}

/// Reads the answer line by line; what is missing stays empty. Writers like stars, capital letters,
/// and the words on the lines below their name.
fn frame(text: &str, n: usize) -> Frame {
    let names: Vec<String> = ["title", "about", "tags", "thumb", "intro", "end"].map(String::from).into_iter().chain((2..=n).map(|i| format!("link {i}"))).collect();
    let mut told: BTreeMap<&str, String> = BTreeMap::new();
    // the name whose words are still to come
    let mut open: Option<&str> = None;
    for l in text.lines().map(|l| l.trim().trim_start_matches(['*', '#', '-', '`', ' '])) {
        let named = names.iter().find_map(|k| {
            let (head, rest) = l.split_at_checked(k.len())?;
            let rest = rest.trim_start_matches(['*', ' ']).strip_prefix(':')?;
            head.eq_ignore_ascii_case(k).then(|| (k.as_str(), rest.trim_matches(['*', ' '])))
        });
        if let Some((k, words)) = named {
            open = (words.is_empty() && !told.contains_key(k)).then_some(k);
            if !words.is_empty() {
                told.entry(k).or_insert(words.into());
            }
        } else if let Some(k) = open {
            match (l.is_empty(), told.contains_key(k)) {
                (true, true) => open = None,
                (true, false) => {}
                (false, _) => {
                    let t = told.entry(k).or_default();
                    *t = format!("{t} {}", l.trim_matches(['*', ' '])).trim().to_string();
                }
            }
        }
    }
    let mut get = |k: &str| told.remove(k).unwrap_or_default();
    Frame { title: get("title"), about: get("about"), tags: get("tags"), thumb: get("thumb"), intro: get("intro"), links: (2..=n).map(|i| get(&format!("link {i}"))).collect(), end: get("end") }
}

fn assemble(f: &Frame, host: &str, chapters: &[Chapter]) -> String {
    let thumb = if f.thumb.is_empty() { format!("{} STORIES", chapters.len()) } else { f.thumb.to_uppercase() };
    let mut o = format!("title: {}\nabout: {}\ntags: {}\nthumb: auto \"{thumb}\"\n---\n", f.title, f.about, f.tags);
    let mut parts = f.intro.split_inclusive(['.', '!', '?']).map(str::trim).filter(|s| !s.is_empty());
    o += &format!("== rays color=gold\n@ {host}#host c face=smug pose=hips\n{{host face=happy pose=present; !whoosh}} {}\n", parts.next().unwrap_or("Here we go."));
    for (i, p) in parts.enumerate() {
        o += &format!("{{host face={} pose={}}} {p}\n", ["sus", "grin", "smug"][i % 3], ["think", "pointup", "hips"][i % 3]);
    }
    for (i, c) in chapters.iter().enumerate() {
        if i > 0 {
            let link = f.links.get(i - 1).filter(|l| !l.is_empty()).cloned().unwrap_or_else(|| "And the next one is stranger.".into());
            let bg = ["rays color=teal", "dots", "rays color=purple", "rays color=gold"][i % 4];
            let card = c.title.replace('"', "").to_uppercase();
            o += &format!("\n== {bg} cut=whip\n@ {host}#host l face=happy pose=pointup; label#n c.top text=\"{} OF {}\"\n{{host face={} pose={}}} {link} {{\"{card}\" c.mid; !ding}} (0.9)\n", i + 1, chapters.len(), ["smug", "sus", "grin"][i % 3], ["hips", "think", "present"][i % 3]);
        }
        o += &format!("\n<< {}\n", named(i, c));
    }
    let end = if f.end.is_empty() { "That is all for today." } else { &f.end };
    o += &format!("\n== rays color=gold cut=iris\n@ {host}#host c face=happy pose=hips\n{{host face=smug pose=shrug}} {end}\n");
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_chapter_has_a_name_and_a_reason() {
        assert_eq!(subject("Rat-catcher | caught rats"), ("Rat-catcher".to_string(), "caught rats".to_string()));
        assert_eq!(subject(" The Great Stink "), ("The Great Stink".to_string(), String::new()));
    }

    #[test]
    fn a_plan_has_a_question_and_parts() {
        let p = Plan::read("Here is the plan.\n**QUESTION** | Will the dog come home?\n1. **The Bags** | A small dog sleeps on the mail bags\nToo short | no\n2. Montreal | The postmaster locks him up and sends a bill");
        assert_eq!((p.question.as_str(), p.parts.iter().map(|x| x.0.as_str()).collect::<Vec<_>>()), ("Will the dog come home?", vec!["The Bags", "Montreal"]));
        assert_eq!(Plan::again(&p.kept()), p, "it is the same after a stop");
        let told = ["He slept.".to_string(), "He ran.".to_string()];
        let (first, last) = (part_rules("Owney", &p, 0, &[], &[]), part_rules("Owney", &p, 1, &told, &["Mail car".into()]));
        assert!(first.contains("PART 1 OF 2") && first.contains("is not over") && !first.contains("right before yours") && first.contains("Will the dog come home?"));
        assert!(last.contains("told before: \"He slept.\"") && last.contains("right before yours: \"He ran.\"") && last.contains("the end of the whole video") && last.contains("Mail car"));
        // what the user knows is told once, where it fits
        let wish = Wish { own: vec!["The postmaster of Montreal had a red beard".into()], opening: "Wake up.".into(), ..Default::default() };
        assert_eq!((wish_of(&wish, &p.parts, 0).own.len(), wish_of(&wish, &p.parts, 1).own.len(), wish_of(&wish, &p.parts, 1).opening.as_str()), (0, 1, ""));
    }

    #[test]
    fn every_part_knows_its_year() {
        let plan = |all: &[&str]| all.iter().map(|w| ("Name".to_string(), w.to_string())).collect::<Vec<Subject>>();
        let p = plan(&["A dog sleeps on 600 bags", "In 1888 he rides", "He is lost", "Shot on June 11, 1897"]);
        assert_eq!((0..4).map(|i| year_of(&p, i)).collect::<Vec<_>>(), [Some(1888), Some(1888), Some(1888), Some(1897)]);
        assert_eq!(year_of(&plan(&["Dora meets an alien"]), 0), None);
    }

    #[test]
    fn the_same_subject_waits() {
        let l = ["Dogs in warfare", "Working dog", "Mounted police", "Animals in space", "Wojtek (bear)"].map(|t| (t.to_string(), String::new())).to_vec();
        let left: Vec<String> = apart(l, "Animals with strange jobs").into_iter().map(|t| t.0).collect();
        assert_eq!(left, ["Dogs in warfare", "Mounted police", "Animals in space", "Wojtek (bear)", "Working dog"]);
    }

    #[test]
    fn the_answer_is_read_however_it_is_written() {
        let usual = frame("title: T\nabout: A.\ntags: a, b\nthumb: X|Y\nINTRO: One. Two?\nLINK 2: Next.\nEND: Bye.", 2);
        assert_eq!((usual.title.as_str(), usual.intro.as_str(), usual.links[0].as_str(), usual.end.as_str()), ("T", "One. Two?", "Next.", "Bye."));
        for other in [
            "**Title:** T\n**About:** A.\n**Tags:** a, b\n**Thumb:** X|Y\n**Intro:** One. Two?\n**Link 2:** Next.\n**End:** Bye.",
            "Here it is:\n\n## title: T\n- about: A.\n- tags: a, b\n- thumb: X|Y\n\nINTRO:\nOne.\nTwo?\n\nLINK 2:\n\nNext.\n\nEND:\nBye.\n\nI hope this helps!",
            "TITLE : T\nABOUT : A.\nTAGS : a, b\nTHUMB : X|Y\nINTRO : One. Two?\nLINK 2 : Next.\nEND : Bye.\nINTRO : again",
        ] {
            assert_eq!(frame(other, 2), usual, "{other}");
        }
        assert_eq!(frame("I cannot help with that.", 3).intro, "");
        assert_eq!(frame("LINK 12: far\nLINK 2: near", 2).links, ["near"]);
    }

    #[test]
    fn a_long_video_holds_its_chapters_together() {
        let f = frame("title: Bad Ideas\nabout: Two.\ntags: a, b\nthumb: BAD|IDEAS\nINTRO: Three ideas. All of them were bad! Wait for the last one.\n**LINK 2:** Now a worse one.\nLINK 3: And now the worst.\nEND: Ideas are free. Now you know why.", 3);
        assert_eq!(f.links, ["Now a worse one.", "And now the worst."]);
        let c = |s: &str| Chapter::new(s, parse(&format!("title: {s}\n---\n== city\nHello.\n")).unwrap());
        let s = parse(&assemble(&f, "you", &[c("one"), c("two"), c("three")])).unwrap();
        let order: Vec<&str> = s.scenes.iter().map(|x| x.include.as_str()).collect();
        assert_eq!(order, ["", "one", "", "two", "", "three", ""]);
        assert!(s.narration().starts_with("Three ideas. All of them were bad!"));
        assert!(s.narration().contains("Now a worse one."));
        // with a hook the pictures of the chapters come before the host
        let chapter = |who: &str| parse(&format!("title: X\n---\n== city\n@ {who}#a l face=smug\nHello.\n\n== farm\n@ {who}#a l face=shock\nOh {{a pose=run}} no.\n\n== sea\n@ {who}#a l face=yell\nThe end.\n\n== sea\nBye.\n")).unwrap();
        let (told, mut open) = (s.narration(), s.clone());
        cold_open(&mut open, &[chapter("major"), chapter("queen"), chapter("emu")]);
        assert_eq!(open.scenes[..3].iter().map(|x| x.bg.as_str()).collect::<Vec<_>>(), ["farm", "farm", "rays"], "the end of a chapter is not given away");
        assert!(matches!(&open.scenes[0].setup[0], Cue::Enter { kind, .. } if kind == "emu"), "the last chapter first");
        assert_eq!(open.narration(), told, "every word stays");
        assert!(studio_domain::script::print(&open).contains("face=yell"), "and in the middle of a sentence it gets worse");
        // a sentence gets the chapter that it speaks of
        let mut fits = s.clone();
        let wolf = parse("title: X\n---\n== snow\n@ fox#a l face=happy pose=hips\nThe first story is about a wolf.\n\n== sea\nBye.\n").unwrap();
        let first = fits.scenes[0].lines[0].caption_text();
        let wolf = Script { scenes: vec![SceneSrc { lines: fits.scenes[0].lines[..1].to_vec(), ..wolf.scenes[0].clone() }], ..wolf };
        cold_open(&mut fits, &[wolf, chapter("queen"), chapter("emu")]);
        assert_eq!(fits.scenes[0].bg, "snow", "{first}");
        assert!(matches!(&fits.scenes[0].setup[0], Cue::Enter { args, .. } if args["face"] == "worried"), "nobody smiles there");
        assert!(parse(&studio_domain::script::print(&open)).is_ok());
        cold_open(&mut open, &[]);
        assert_eq!(open.scenes.len(), s.scenes.len() + 2);
    }
}
