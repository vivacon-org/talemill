//! Studying a story before ten minutes of video are made of it. One article is enough for a Short; a long
//! video also needs the people, the places and the world in which it happened: why somebody did this, how
//! things worked then, and what was at stake. The writer says what to look for and which paragraphs matter;
//! code reads them, and keeps only what really belongs to this story.
use crate::Studio;
use crate::research::{Facts, Page};
use crate::wording::{about, clean_name, clip};
use anyhow::{Result, ensure};
use std::collections::BTreeSet;
use studio_domain::kind::Kind;

/// So many articles are read, with the one about the story itself.
const MOST: usize = 9;
/// So much of a long article is looked at, and so much fits into one question.
const PAGE: usize = 16_000;
const QUESTION: usize = 30_000;
/// So much of all articles together a plan is made from; more does not fit into a model on this computer.
const PLAN: usize = 34_000;
const LIBRARIAN: &str = "You are the researcher of a documentary. You are careful, and you never invent an article.";

/// Something to look for.
#[derive(Debug, PartialEq)]
enum Lead {
    /// An article about somebody or something in the story.
    Story(String),
    /// An article that explains the world around it, and what it explains.
    World(String, String),
    /// Words for a search in old books and newspapers.
    Search(String),
}

fn leads(answer: &str) -> Vec<Lead> {
    let lead = |l: &str| {
        let f: Vec<&str> = l.trim().trim_start_matches(['-', '*', ' ']).split('|').map(str::trim).collect();
        let name = clean_name(f.get(1)?);
        if name.is_empty() || name.len() > 90 || name.contains(['#', '<', '[']) || name.starts_with("List of") {
            return None;
        }
        match f[0].trim_matches(['*', ' ']).to_uppercase().as_str() {
            "STORY" => Some(Lead::Story(name)),
            "BACKGROUND" => Some(Lead::World(name, f.get(2).unwrap_or(&"").to_string())),
            "SEARCH" => Some(Lead::Search(name)),
            _ => None,
        }
    };
    answer.lines().filter_map(lead).take(20).collect()
}

/// "Owney (dog)": the words in brackets only tell it from others with the same name.
fn bare(title: &str) -> &str {
    title.split(" (").next().unwrap_or(title)
}

/// The name of an article in its source line.
pub(crate) fn name_of(line: &str) -> &str {
    line.split('"').nth(1).unwrap_or(line)
}

/// The numbers in an answer like "3, 7 and 12".
fn numbers(answer: &str) -> BTreeSet<usize> {
    answer.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

fn stopped(e: &anyhow::Error) -> bool {
    format!("{e:#}").ends_with("stopped")
}

impl Facts {
    /// Everything a plan needs, the story itself first and in full.
    pub(crate) fn for_a_plan(&self) -> String {
        let main = 12_000;
        let each = (PLAN - main) / self.pages.len().saturating_sub(1).max(1);
        self.pages.iter().enumerate().map(|(i, p)| format!("## {}\n{}\n\n", p.0, clip(&p.2, if i == 0 { main } else { each.min(6000) }))).collect()
    }
}

impl Studio {
    /// Everything about one story: its own articles, those about its people, places and things, what its
    /// world was like, and what old books and newspapers wrote. "chosen": the articles of the user.
    pub(crate) fn study(&self, topic: &str, kind: &Kind, chosen: &[String], say: &dyn Fn(&str) -> bool) -> Result<Facts> {
        let mut facts = if chosen.is_empty() { self.facts_for(topic, kind)? } else { self.facts_of(chosen)? };
        let (Some(source), Some(writer), Some(main)) = (self.facts.as_ref(), self.writer.as_ref(), facts.pages.first().cloned()) else { return Ok(facts) };
        ensure!(say("Looking for the people and the world behind the story"), "stopped");
        let ask = format!(
            "THE STORY\n{}\n\nA documentary of ten minutes tells this story: \"{topic}\". One article is not enough for it. What else has to be read, so that it becomes deep: who these people were, why they did it, how their world worked, what was at stake, and what came of it?\nWrite one line for everything that is worth reading, the most useful first, and nothing else, in one of these three forms:\nSTORY | exact name of a Wikipedia article about a person, a place, an organisation, a machine or an event in this story\nBACKGROUND | exact name of a Wikipedia article about the time, the work, the technology or the custom around it | what a viewer learns there to understand this story, under 15 words\nSEARCH | 2 to 4 words to find this story in old newspapers and books\nUp to 8 STORY, up to 5 BACKGROUND and 2 SEARCH. Never an article about another story that is only similar.",
            clip(&main.2, 12_000)
        );
        let found = match writer.write_live(LIBRARIAN, &ask, &|_| say("")) {
            Ok(a) => leads(&a),
            Err(e) if stopped(&e) => return Err(e),
            Err(e) => {
                log::warn!("nothing more to read about \"{topic}\": {e:#}");
                return Ok(facts);
            }
        };
        let subject = bare(name_of(&main.0)).to_string();
        // it speaks about this story, or the story speaks about it
        let belongs = |title: &str, p: &Page| about(&subject, &p.2) >= 0.99 || about(bare(title), &main.2) >= 0.99;
        // the real names of all of them with one question
        let names: Vec<String> = found.iter().filter_map(|l| match l { Lead::Story(n) | Lead::World(n, _) => Some(n.clone()), Lead::Search(_) => None }).collect();
        let mut titles = if names.is_empty() { vec![] } else { source.titles(&names).unwrap_or_else(|e| { log::warn!("{e:#}"); vec![] }) }.into_iter();
        for lead in &found {
            let hits: Vec<String> = match lead {
                Lead::Search(words) => source.search(words).unwrap_or_else(|e| { log::warn!("{words}: {e:#}"); vec![] }).into_iter().map(|h| h.0).take(4).collect(),
                _ => titles.next().flatten().into_iter().collect(),
            };
            for t in hits {
                if facts.pages.len() >= MOST || facts.pages.iter().any(|p| name_of(&p.0) == t) {
                    continue;
                }
                ensure!(say(&format!("Reading \"{t}\"")), "stopped");
                let fits = |p: &Page| match lead {
                    Lead::Story(_) => belongs(&t, p),
                    // it must really explain what the researcher hopes to find there
                    Lead::World(_, why) => belongs(&t, p) || !why.is_empty() && about(why, &p.2) >= 0.6,
                    Lead::Search(_) => about(&subject, &p.2) >= 0.99,
                };
                match source.page(&t) {
                    Ok(Some(p)) if fits(&p) && !facts.pages.iter().any(|f| f.1 == p.1) => facts.pages.push(p),
                    Ok(_) => log::info!("\"{t}\" does not help with \"{topic}\""),
                    Err(e) => log::warn!("\"{t}\": {e:#}"),
                }
            }
        }
        self.mark(topic, &mut facts, say)?;
        log::info!("\"{topic}\": {} articles were read: {}", facts.pages.len(), facts.pages.iter().map(|p| name_of(&p.0)).collect::<Vec<_>>().join("; "));
        Ok(facts)
    }

    /// Puts the paragraphs first that help with this story. The writer only says their numbers, so not one
    /// word of the articles changes on the way.
    fn mark(&self, topic: &str, facts: &mut Facts, say: &dyn Fn(&str) -> bool) -> Result<()> {
        let (Some(writer), Some(main)) = (self.writer.as_ref(), facts.pages.first().cloned()) else { return Ok(()) };
        // (page, paragraph, text)
        let mut all: Vec<(usize, usize, String)> = vec![];
        for (i, p) in facts.pages.iter().enumerate().skip(1) {
            let mut size = 0;
            for (k, t) in p.2.lines().enumerate().filter(|(_, t)| t.len() > 60 && !t.starts_with('=')) {
                size += t.len();
                if size > PAGE {
                    break;
                }
                all.push((i, k, t.to_string()));
            }
        }
        let mut good: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut from = 0;
        while from < all.len() {
            let (mut to, mut size) = (from, 0);
            while to < all.len() && (to == from || size + all[to].2.len() < QUESTION) {
                size += all[to].2.len();
                to += 1;
            }
            ensure!(say("Choosing what matters for this story"), "stopped");
            let mut list = String::new();
            for (n, (i, _, t)) in all[from..to].iter().enumerate() {
                if n == 0 || all[from + n - 1].0 != *i {
                    list += &format!("\nFROM {}\n", facts.pages[*i].0);
                }
                list += &format!("[{}] {t}\n", n + 1);
            }
            let ask = format!("THE STORY OF A DOCUMENTARY: {topic}\n{}\n\nPARAGRAPHS FROM OTHER ARTICLES{list}\nWhich of these paragraphs make this story deeper: an event of it, somebody in it, a number that shows how big or how dangerous it was, how things worked then, why people acted as they did? Not what has nothing to do with it.\nAnswer only with the numbers of the paragraphs, separated by commas, at most 25. If there are none, answer NONE.", clip(&main.2, 3000));
            match writer.write_live(LIBRARIAN, &ask, &|_| say("")) {
                Ok(a) => good.extend(numbers(&a).into_iter().filter(|n| (1..=to - from).contains(n)).map(|n| (all[from + n - 1].0, all[from + n - 1].1))),
                Err(e) if stopped(&e) => return Err(e),
                Err(e) => {
                    // then the plan reads the beginning of each
                    log::warn!("nobody chose the paragraphs: {e:#}");
                    return Ok(());
                }
            }
            from = to;
        }
        // an article of which nothing helps is no source of this video
        let mut kept = vec![];
        for (i, mut p) in std::mem::take(&mut facts.pages).into_iter().enumerate() {
            let (first, rest): (Vec<_>, Vec<_>) = p.2.lines().enumerate().partition(|(k, _)| good.contains(&(i, *k)));
            if i > 0 && first.is_empty() {
                log::info!("nothing in {} helps with \"{topic}\"", p.0);
                continue;
            }
            if i > 0 {
                p.2 = first.into_iter().chain(rest).map(|x| x.1).collect::<Vec<_>>().join("\n");
            }
            kept.push(p);
        }
        facts.pages = kept;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lead_is_read_or_left_out() {
        let all = leads("Here is my list:\nSTORY | Railway Mail Service\n**BACKGROUND** | *Railway post office* | how clerks sorted mail in a moving train\nSEARCH | Owney postal dog\nSTORY | List of dogs\nSTORY |\nI hope this helps");
        assert_eq!(all, [Lead::Story("Railway Mail Service".into()), Lead::World("Railway post office".into(), "how clerks sorted mail in a moving train".into()), Lead::Search("Owney postal dog".into())]);
        assert_eq!(numbers("[3], 7 and 12."), [3, 7, 12].into());
        assert!(numbers("NONE").is_empty());
        assert_eq!((bare("Owney (dog)"), name_of("Wikipedia, \"Owney (dog)\" (CC BY-SA 4.0)")), ("Owney", "Owney (dog)"));
    }

    #[test]
    fn a_plan_reads_the_story_itself_in_full() {
        let page = |n: usize, len: usize| (format!("Wikipedia, \"P{n}\""), format!("u{n}"), "One more word. ".repeat(len / 15));
        let t = Facts { pages: (0..9).map(|n| page(n, 40_000)).collect() }.for_a_plan();
        assert!(t.len() < PLAN + 500 && t.len() > PLAN - 1000, "{}", t.len());
        assert!((0..9).all(|n| t.contains(&format!("\"P{n}\""))));
    }
}
