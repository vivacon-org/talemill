//! Finds out what is known about a topic, before anybody writes.
use crate::Studio;
use crate::wording::{about, clean_name, key_words, stems};
use anyhow::{Context, Result, anyhow, bail};
use std::collections::BTreeSet;
use studio_domain::kind::Kind;
use studio_domain::plan::{Sheet, pick};
use studio_domain::review::plain;

/// (source line, address, text)
pub(crate) type Page = (String, String, String);

/// What was found about a topic. Nothing, when the video claims nothing.
#[derive(Default)]
pub struct Facts {
    pub pages: Vec<Page>,
}

impl Facts {
    /// Everything that is known, in one text.
    pub fn all(&self) -> String {
        self.pages.iter().map(|p| p.2.as_str()).collect::<Vec<_>>().join("\n")
    }

    /// The same articles for a writer who reads only the beginning of each: first what speaks about
    /// "what", then the rest. The first article is the story itself; of the others only the "most"
    /// that say something about it.
    pub fn around(&self, what: &str, most: usize) -> Facts {
        let want = stems(what);
        let hits = |t: &str| want.intersection(&stems(t)).count();
        let near = |(i, (title, url, text)): (usize, &Page)| {
            let all: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
            let score: Vec<usize> = all.iter().map(|p| if p.starts_with('=') { 0 } else { hits(p) }).collect();
            let mut best: Vec<usize> = (1..all.len()).filter(|k| score[*k] > 1).collect();
            best.sort_by_key(|k| std::cmp::Reverse(score[*k]));
            // the beginning says who or what this is
            let (mut first, mut size) = (vec![0], all.first().map_or(0, |p| p.len()));
            for k in best {
                if size + all[k].len() < if i == 0 { 8500 } else { 2300 } {
                    size += all[k].len();
                    first.push(k);
                }
            }
            first.sort();
            let rest = (0..all.len()).filter(|k| !first.contains(k));
            let told: Vec<&str> = first.iter().copied().chain(rest).filter_map(|k| all.get(k).copied()).collect();
            (score.iter().max().copied().unwrap_or(0), i, (title.clone(), url.clone(), told.join("\n")))
        };
        let mut pages: Vec<(usize, usize, Page)> = self.pages.iter().enumerate().map(near).collect();
        let main = pages.drain(..pages.len().min(1)).map(|p| p.2).collect::<Vec<_>>();
        pages.retain(|p| p.0 > 1);
        pages.sort_by_key(|p| std::cmp::Reverse(p.0));
        pages.truncate(most);
        pages.sort_by_key(|p| p.1);
        Facts { pages: main.into_iter().chain(pages.into_iter().map(|p| p.2)).collect() }
    }

    /// The articles a story was made from. Of a theme only some are used: each part of the
    /// story belongs to the article that has most of its rare words.
    pub fn used(&self, story: &str) -> Vec<&Page> {
        let pages = &self.pages;
        if pages.len() <= 3 {
            return pages.iter().collect();
        }
        let words: Vec<BTreeSet<String>> = pages.iter().map(|p| plain(&p.2).into_iter().filter(|w| w.len() > 3).collect()).collect();
        let mut hit = vec![false; pages.len()];
        for part in story.split("\n\n") {
            let said: BTreeSet<String> = plain(part).into_iter().filter(|w| w.len() > 3).collect();
            let score = |i: usize| said.iter().filter(|w| words[i].contains(*w)).map(|w| 1.0 / words.iter().filter(|x| x.contains(w)).count() as f32).sum::<f32>();
            let best = (0..pages.len()).map(|i| (score(i), i)).max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, i)) = best.filter(|b| b.0 >= 1.5) {
                hit[i] = true;
            }
        }
        let out: Vec<&Page> = pages.iter().zip(&hit).filter(|x| *x.1).map(|x| x.0).collect();
        if out.is_empty() { pages.iter().collect() } else { out }
    }
}

/// What a story is made of, and how it is told then.
pub struct Basis {
    pub facts: Facts,
    pub kind: Kind,
    /// What the user should know about it.
    pub note: Option<String>,
}

/// How the message begins when nobody knows the story.
const NOTHING: &str = "I found no article that tells this story";

/// Why a story is invented although it could have been true.
pub(crate) fn made_up(why: &anyhow::Error) -> String {
    let why = format!("{why:#}");
    // that little is known about it is no surprise; that nobody could look is one
    let why = if why.is_empty() || ["I found", "too few"].iter().any(|k| why.starts_with(k)) { String::new() } else { format!(" ({why})") };
    format!("I found nothing about this{why}, so I invented the story. The description of the video says so.")
}

impl Studio {
    /// The facts for a video of this kind, or the permission to do without them. "pages": the
    /// articles that the user chose while planning.
    pub fn basis(&self, topic: &str, kind: &Kind, pages: &[String]) -> Result<Basis> {
        self.or_invented(kind, || if pages.is_empty() { self.facts_for(topic, kind) } else { self.facts_of(pages) })
    }

    /// When nothing is found, or nobody can look now, the story is invented if the user allowed
    /// that: a missing article stops no video then.
    pub(crate) fn or_invented(&self, kind: &Kind, find: impl FnOnce() -> Result<Facts>) -> Result<Basis> {
        let same = |facts| Basis { facts, kind: kind.clone(), note: None };
        if kind.fun() {
            return Ok(same(Facts::default()));
        }
        match (find(), kind.instead()) {
            (Ok(f), Some(_)) if !f.pages.is_empty() => Ok(same(f)),
            (found, Some(tale)) => Ok(Basis { facts: Facts::default(), kind: tale.clone(), note: Some(made_up(&found.err().unwrap_or(anyhow!("")))) }),
            (Err(e), None) if kind.tale.is_some() && e.to_string().starts_with(NOTHING) => bail!("{e:#} Or choose \"Invented\" for this video, and I make the story up."),
            (found, None) => found.map(same),
        }
    }

    /// What a video of this kind needs: one story, or several small ones for a theme.
    pub fn facts_for(&self, topic: &str, kind: &Kind) -> Result<Facts> {
        if kind.fun() {
            return Ok(Facts::default());
        }
        let source = self.facts.as_ref().context("no fact source plug-in is set up")?;
        let theme = match kind.facts.as_str() {
            "many" => true,
            "any" => source.page(topic)?.is_none(),
            _ => false,
        };
        let Some(w) = self.writer.as_ref().filter(|_| theme) else { return self.find_facts(topic) };
        let ask = format!("THE THEME: {topic}\n\nName 10 real things, animals, places, inventions or events that belong to this theme and have their own Wikipedia article. Really different ones, each with something surprising about it. No lists, no living persons, no crimes.\nOne per line, only the exact name of the Wikipedia article.");
        let answer = w.write("You know a lot about everything and you never invent topics.", &ask)?;
        let names: Vec<String> = answer.lines().map(clean_name).filter(|t| !t.is_empty() && t.len() < 90 && !t.contains(['|', '#', '<', '['])).take(12).collect();
        let mut pages: Vec<Page> = vec![];
        for t in if names.is_empty() { vec![] } else { source.titles(&names)? }.into_iter().flatten() {
            if let Some(p) = source.page(&t)?.filter(|p| !t.starts_with("List of") && !pages.iter().any(|x| x.1 == p.1)) {
                pages.push(p);
            }
            if pages.len() == 7 {
                break;
            }
        }
        if pages.len() < 5 {
            return self.find_facts(topic);
        }
        Ok(Facts { pages })
    }

    pub fn find_facts(&self, topic: &str) -> Result<Facts> {
        let source = self.facts.as_ref().context("no fact source plug-in is set up")?;
        if let Some(p) = source.page(topic)? {
            // the topic is the name of an article; a second one adds details
            let others = source.search(topic)?.into_iter().filter(|h| !p.0.contains(&format!("\"{}\"", h.0)));
            // "Great Dane Trailers" is not about the dog: another thing with the same name
            let others = others.filter(|h| !format!("{} ", h.0.to_lowercase()).starts_with(&format!("{} ", topic.trim().to_lowercase())));
            // "RocketMail" was a mail service on the internet, not mail by rocket
            let bare = |s: &str| s.to_lowercase().replace(|c: char| !c.is_alphanumeric(), "");
            let others = others.filter(|h| bare(&h.0) != bare(topic));
            let mut more = None;
            for h in others.take(3) {
                more = source.page(&h.0)?.filter(|m| about(topic, &m.2) >= 0.7);
                if more.is_some() {
                    break;
                }
            }
            return Ok(Facts { pages: [p].into_iter().chain(more).collect() });
        }
        // an idea is a sentence ("the war Australia lost to birds"), but a
        // search needs the two or three words that matter
        let mut tries = vec![key_words(topic).into_iter().take(5).collect::<Vec<_>>().join(" ")];
        if let Some(w) = self.writer.as_ref() {
            let ask = format!("Somebody wants a video about this: \"{topic}\"\nWrite 3 different searches for an encyclopedia that could find this story. Each search has only 2 or 3 words: the event, the place, the person or the thing. One per line, nothing else.");
            let answer = w.write("You are a librarian.", &ask)?;
            tries.extend(answer.lines().map(clean_name).filter(|l| (1..=5).contains(&l.split_whitespace().count())).take(3));
        }
        let mut hits: Vec<(String, String)> = vec![];
        for t in tries.iter().filter(|t| !t.is_empty()) {
            for h in source.search(t)? {
                if !hits.iter().any(|x| x.0 == h.0) {
                    hits.push(h);
                }
            }
        }
        if let Some(w) = self.writer.as_ref().filter(|_| !hits.is_empty()) {
            let list: Vec<String> = hits.iter().enumerate().map(|(i, h)| format!("{}. {}: {}", i + 1, h.0, h.1)).collect();
            let ask = format!("An idea for a video: \"{topic}\"\n\nARTICLES\n{}\n\nWhich of these articles are about this? Answer only with their numbers, the best first, at most three. If the idea is made up or no article is about it, answer NONE.", list.join("\n"));
            let answer = w.write("You are a careful librarian.", &ask)?;
            let mut picks: Vec<usize> = answer.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<usize>().ok()).filter(|n| (1..=hits.len()).contains(n)).collect();
            picks.truncate(3);
            hits = picks.into_iter().map(|i| hits[i - 1].clone()).collect();
        }
        // a page that does not speak about the idea would make the writer invent
        let mut found: Vec<Page> = vec![];
        for h in hits.iter().take(3) {
            if let Some(p) = source.page(&h.0)?.filter(|p| about(topic, &p.2) >= 0.6 && !found.iter().any(|f| f.1 == p.1)) {
                found.push(p);
            }
            if found.len() == 2 {
                break;
            }
        }
        if found.is_empty() {
            bail!("{NOTHING}, and I do not want to invent one. Name the event, the person or the thing, or write the story yourself.");
        }
        Ok(Facts { pages: found })
    }

    /// The articles the user chose while planning.
    pub fn facts_of(&self, pages: &[String]) -> Result<Facts> {
        let source = self.facts.as_ref().context("no fact source plug-in is set up")?;
        let mut found = vec![];
        for p in pages.iter().take(7) {
            found.extend(source.page(p)?);
        }
        Ok(Facts { pages: found })
    }

    /// What is known about an idea, sentence by sentence, for the user to choose from.
    pub fn look_up(&self, topic: &str, kind: &Kind) -> Result<Sheet> {
        let facts = self.basis(topic, kind, &[])?.facts;
        let name = |line: &str| line.split('"').nth(1).unwrap_or(line).to_string();
        let texts: Vec<(String, String)> = facts.pages.iter().map(|p| (name(&p.0), p.2.clone())).collect();
        Ok(Sheet { pages: facts.pages.iter().map(|p| (name(&p.0), p.1.clone())).collect(), facts: pick(&texts, 26) })
    }
}
