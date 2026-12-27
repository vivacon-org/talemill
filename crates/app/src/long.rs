//! A long video from one idea: chapters that are complete short videos, and a
//! few sentences that hold them together. It begins with pictures of the chapters
//! (cold_open), and a teaser brings people to it (teaser.rs).
use crate::Studio;
use crate::audience::{self, Audience};
use crate::draft::{Brief, voice};
use crate::pitch::for_all;
use crate::research::{Basis, made_up};
use crate::wording::{about, clean_name, stems, unusable};
use anyhow::{Context, Result, ensure};
use studio_domain::channel::Channel;
use studio_domain::hook::{Pitch, ask_title};
use studio_domain::kind::Kind;
use studio_domain::length::{LONG, estimate};
use studio_domain::plan::Ready;
use studio_domain::script::{Args, Cue, Line, SceneSrc, Script, Word, parse};
use std::collections::BTreeMap;
use studio_domain::truth::{FICTION, Truth, claims_nothing};

pub struct Chapter {
    pub slug: String,
    pub title: String,
    pub about: String,
    pub seconds: f32,
    /// It is made up, or a part of it.
    pub invented: bool,
    /// The addresses of its articles: no other chapter may use them.
    pages: Vec<String>,
}

/// The name of an article (or a situation), and why it belongs to the idea.
pub type Subject = (String, String);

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

    /// Writes chapter after chapter as a video of its own, until the long one is long enough.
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
        let s = self.read_script(&channel.id, &r.slug).ok()?;
        let pages = s.sources.iter().filter_map(|x| x.split_whitespace().last()).filter(|x| x.starts_with("http")).map(String::from).collect();
        Some(Chapter { slug: r.slug.clone(), title: s.get("title").into(), about: s.get("about").into(), seconds: estimate(&s), invented: s.get("own") == FICTION, pages })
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
                    to.kept(Ready { slug: c.slug.clone(), topic: topic.clone(), who: who.clone() });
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
        let mut d = self.draft(&Brief { topic: &subject, facts: &facts, wish: &Default::default(), channel, kind: &kind, rounds: 3 }, to)?;
        ensure!(d.invented < 0.35, "the articles do not tell this story");
        d.warnings.splice(0..0, note);
        let say = |t: &str| to.note(t);
        let hints = if kind.play == "story" { self.hints(&d.text, &say) } else { vec![] };
        let s = self.stage_as(&kind, &d.text, channel, &hints, &self.pictures_for(&d.text, &say)?)?;
        let slug = self.free_slug(&channel.id, if s.get("title").is_empty() { topic } else { s.get("title") })?;
        self.save_script(&channel.id, &slug, &s)?;
        to.part(&self.open_video(&channel.id, &slug)?.script);
        let who = d.text.lines().find(|l| l.starts_with("who:")).unwrap_or("").to_string();
        Ok((Chapter { slug, title: s.get("title").to_string(), about: s.get("about").to_string(), seconds: estimate(&s), invented: kind.invented(), pages: facts.pages.into_iter().map(|p| p.1).collect() }, who, d.warnings))
    }

    /// The words around the chapters as the writer has them, or why there are none. An answer that
    /// cannot be read is asked for once more.
    fn framed(&self, ask: &str, chapters: usize, go_on: &dyn Fn() -> bool) -> Result<Frame> {
        const AGAIN: &str = "\n\nYour last answer could not be read. Write all lines of the form, each with its name, a colon and its words on the same line. Begin with \"title:\".";
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        for more in ["", AGAIN] {
            let answer = writer.write_live("You write the narration of long, entertaining videos. Short sentences, simple words, dry humor.", &format!("{ask}{more}"), &|_| go_on())?;
            let f = frame(&answer, chapters);
            if !f.intro.is_empty() {
                return Ok(f);
            }
            unusable("the words between the chapters", &answer);
        }
        anyhow::bail!("the writer did not follow the format")
    }

    /// Simple words around the chapters, without a writer. The chapters are the work, and they are
    /// there: a long video never fails because of the few sentences between them.
    fn simple_frame(&self, idea: &str, channel: &Channel, kind: &Kind, chapters: &[Chapter]) -> Frame {
        let told: Vec<Script> = chapters.iter().filter_map(|c| self.read_script(&channel.id, &c.slug).ok()).collect();
        // every chapter begins with its strongest moment; the last ones are what people wait for
        let first = |s: &Script| s.scenes.iter().flat_map(|x| &x.lines).map(|l| l.caption_text()).find(|t| t.ends_with(['.', '!', '?']));
        let mut intro: Vec<String> = if kind.calm { vec![] } else { told.iter().rev().filter_map(first).take(2).collect() };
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

    /// The long video around the chapters, and what a person should look at.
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
        let mut f = match self.framed(&ask, chapters.len(), go_on) {
            Ok(f) => f,
            Err(e) if format!("{e:#}").ends_with("stopped") => return Err(e),
            Err(e) => {
                log::warn!("the studio writes the words between the chapters itself: {e:#}");
                warnings.push(format!("The words between the chapters are simple ones from the studio, because the writer had none ({e:#}). Read them under Story, and change them as you like."));
                self.simple_frame(idea, channel, kind, chapters)
            }
        };
        let plain = |t: &str| t.replace(['{', '}', '<', '>', '"', '*', '['], "").replace('\n', " ");
        for t in [&mut f.title, &mut f.about, &mut f.tags, &mut f.thumb, &mut f.intro, &mut f.end].into_iter().chain(f.links.iter_mut()) {
            *t = plain(t).trim().to_string();
        }
        if f.title.is_empty() {
            f.title = idea.chars().take(60).collect();
        }
        let now = Pitch::of(&f.title, &f.thumb);
        if !(now.urgent() && now.fits())
            && let Some(p) = self.pitches(&format!("{}{}\n{}", for_all(&chapters.iter().map(|c| c.title.as_str()).collect::<Vec<_>>()), f.intro, list.join("\n")), &now, kind, go_on).unwrap_or_default().into_iter().find(Pitch::urgent)
        {
            (f.title, f.thumb) = (p.title, p.thumb);
        }
        let mut s = parse(&assemble(&f, &self.host(channel), chapters))?;
        if !kind.calm {
            let told: Vec<Script> = chapters.iter().filter_map(|c| self.read_script(&channel.id, &c.slug).ok()).collect();
            cold_open(&mut s, &told);
        }
        // the music that was not heard for the longest time
        let tune = self.recipe(channel, kind).music;
        if !tune.is_empty() {
            for x in s.scenes.iter_mut().filter(|x| x.include.is_empty()) {
                x.args.insert("tune".into(), tune.clone());
            }
            s.meta.insert("music".into(), tune);
        }
        for (k, v) in [("ambience", "yes"), ("kind", kind.id.as_str()), ("voice", &channel.voice), ("speed", &channel.speed.to_string()), ("style", &channel.style), ("length", "long"), ("hook", if kind.calm { "no" } else { "" }), ("own", own)] {
            if !v.is_empty() {
                s.meta.insert(k.into(), v.to_string());
            }
        }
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
        o += &format!("\n<< {}\n", c.slug);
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
        let c = |s: &str| Chapter { slug: s.into(), title: s.into(), about: String::new(), seconds: 80.0, invented: false, pages: vec![] };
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
