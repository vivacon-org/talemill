//! Titles and thumbnails that nobody scrolls past: survival and urgency, and only what is really in
//! the story. The writer proposes, code throws away what is too long, untrue or costs the ads.
use crate::{Episode, Studio};
use crate::draft::voice;
use crate::editor::lines;
use crate::faults::listed;
use crate::retell::in_its_language;
use crate::wording::{clip, strip_stars};
use anyhow::{Context, Result, ensure};
use studio_domain::hook::{Pitch, ask_title};
use studio_domain::kind::Kind;
use studio_domain::length::{CHAPTERS, PARTS};
use studio_domain::play::plain_text;

/// So many to choose from.
const PAIRS: usize = 5;

impl Studio {
    /// Other titles for a video that is there.
    pub fn titles(&self, e: &Episode, go_on: &dyn Fn() -> bool) -> Result<Vec<Pitch>> {
        let s = &e.script;
        // a long one: every chapter is a story, and the title is for all of them; unless its chapters are
        // the parts of one story
        let parts: Vec<&str> = if s.get(CHAPTERS) == PARTS { vec![] } else { s.scenes.iter().filter_map(|x| x.args.get("chapter")).map(String::as_str).collect() };
        self.pitches(&(for_all(&parts) + &s.narration()), &Pitch::of(s.get("title"), s.get("thumb")), &self.kind_of(s), go_on)
    }

    /// Titles with the words of their thumbnails, the one first that a stranger would click.
    pub fn pitches(&self, story: &str, now: &Pitch, kind: &Kind, go_on: &dyn Fn() -> bool) -> Result<Vec<Pitch>> {
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        ensure!(!story.trim().is_empty(), "there are no words yet");
        let ask = format!(
            "THE STORY OF A VIDEO\n{}\n{}\nIts title is \"{}\" and its thumbnail says \"{}\". That is too weak.\n\n{}\nWrite {PAIRS} pairs that are really different from each other. No name and no number that is not in the story. One pair per line, in this form:\ntitle under 45 characters | 2 to 4 words | 1 to 3 words\nand then one more line, and nothing else:\nBEST | the number of the pair that a stranger would click first",
            clip(story, 9000),
            in_its_language(story),
            now.title,
            now.thumb,
            ask_title("in the story")
        );
        let found = read(&writer.write_live(voice(kind), &ask, &|_| go_on())?, story, now);
        ensure!(!found.is_empty(), "The writer had no better title. Try again, or write one yourself.");
        Ok(found)
    }

    /// An outline with a title that has survival or urgency in it. A good one costs nothing, and
    /// without a writer everything stays.
    pub fn pitched(&self, outline: &str, kind: &Kind, go_on: &dyn Fn() -> bool) -> Result<String> {
        let Some((head, body)) = outline.split_once("\n---") else { return Ok(outline.into()) };
        // nobody sees the title of a part of a long story
        if kind.part.1 > 0 {
            return Ok(outline.into());
        }
        let get = |k: &str| head.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("");
        let now = Pitch::of(get("title:"), get("thumb:"));
        if now.urgent() && now.fits() || self.writer.as_ref().is_none() {
            return Ok(outline.into());
        }
        let story = if kind.play == "story" { listed(outline).sentences.join(" ") } else { strip_stars(&plain_text(outline)) };
        let new = match self.pitches(&story, &now, kind, go_on) {
            Ok(all) => all.into_iter().find(Pitch::urgent),
            Err(e) if format!("{e:#}").ends_with("stopped") => return Err(e),
            // the old one is a title too
            Err(_) => None,
        };
        let Some(new) = new else { return Ok(outline.into()) };
        let rest = head.lines().filter(|l| !l.starts_with("title:") && !l.starts_with("thumb:")).collect::<Vec<_>>().join("\n");
        Ok(format!("title: {}\n{}\nthumb: {}\n---{body}", new.title, rest.trim(), new.thumb))
    }
}

/// What the writer has to know about a long video; nothing about one without chapters.
pub(crate) fn for_all(chapters: &[&str]) -> String {
    if chapters.is_empty() {
        return String::new();
    }
    format!("It tells {} stories one after the other, and the title must be true for all of them together, not only for one: {}.\n\n", chapters.len(), chapters.join("; "))
}

/// The pairs of an answer that can be used, the best first.
fn read(answer: &str, story: &str, now: &Pitch) -> Vec<Pitch> {
    let clean = |t: &str| t.replace(['"', '*', '{', '}', '\u{201c}', '\u{201d}'], "").replace('\u{2019}', "'").trim().trim_end_matches('.').to_string();
    let pair = |l: &str| {
        let l = l.trim().trim_start_matches(['-', '*', ' ']);
        // "2. 9 Minutes Left": only the number of the list goes
        let l = l.split_once(['.', ')']).filter(|x| x.0.len() < 3 && x.0.parse::<usize>().is_ok()).map_or(l, |x| x.1);
        let mut p = l.split('|').map(clean);
        let title = p.next()?;
        let thumb = p.filter(|w| !w.is_empty()).map(|w| w.to_uppercase()).collect::<Vec<_>>().join("|");
        (!title.eq_ignore_ascii_case("best") && !thumb.is_empty()).then_some(Pitch { title, thumb })
    };
    let mut all: Vec<Pitch> = answer.lines().filter_map(pair).collect();
    let best = lines(answer, "BEST").first().and_then(|b| b.split(|c: char| !c.is_ascii_digit()).find(|p| !p.is_empty())?.parse::<usize>().ok()).unwrap_or(1);
    if (1..=all.len()).contains(&best) {
        all[..best].rotate_right(1);
    }
    let mut out: Vec<Pitch> = vec![];
    for p in all {
        if p.fits() && p.honest(story) && p.title != now.title && !out.iter().any(|o| o.title == p.title) {
            out.push(p);
        }
    }
    // the best one of the writer stays in front of the others that are as urgent
    out.sort_by_key(|p| !p.urgent());
    out.truncate(PAIRS);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_titles_that_can_be_used_are_shown() {
        let story = "In 1932 the army had nine days to stop 20,000 birds.";
        let now = Pitch::of("Birds", "A|B");
        let answer = "Here they are:\n1. A Quiet Walk | HELLO|THERE\n2. **9 Days to Stop 20,000 Birds** | 9 days | left\n3. \"The Army Lost Everything\" | no way | out\n4. 45 Guns Against Birds | RUN|NOW\n5. The Dead Birds of 1932 | RUN|NOW\nBEST | 3";
        let v = read(answer, story, &now);
        assert_eq!(v.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["The Army Lost Everything", "9 Days to Stop 20,000 Birds", "A Quiet Walk"], "the best first, nothing invented, no death");
        assert_eq!(v[1].thumb, "9 DAYS|LEFT");
        assert!(read("I like it as it is.", story, &now).is_empty());
        assert_eq!(read(answer, story, &v[0]).len(), 2, "the title that is there is no proposal");
    }
}
