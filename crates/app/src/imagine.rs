//! What the pictures of a painted film show, in the words of the writer. The rules know who is there and
//! how they stand; only somebody who has read the story knows what is worth a picture.
use crate::{Episode, Studio};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use studio_domain::earning::bare;
use studio_domain::script::{Args, Script};
use studio_domain::shots::{Shot, Size, order};
use studio_domain::storyboard::Storyboard;

/// So many pictures are asked for at once.
const PART: usize = 30;

const ASK: &str = "Below is a story, cut into numbered pictures. For every picture write one line in exactly this form, and nothing else:
number | size | picture

- size: wide (a place, far away), medium (one or two people from the waist up) or close (one face)
- picture: ONE plain sentence of 8 to 25 words: who, what they are doing, where, and what else can be seen
- the painter has not read the story and sees one line at a time: never write \"he\", \"she\", \"again\" or \"the same\"
- call people exactly as in the list below, for example \"the rower\", and never by a real name; at most two of them in one picture
- the painter knows from the list how they look: never write about their age, hair or clothes, and nobody gets older or changes
- only what an eye can see: no thoughts, no numbers, no letters, no signs with words, no camera words
- show what the sentence says, and what surprises in it; the first picture is the strongest one
- when a sentence tells the name of somebody, or speaks about somebody, that person is in the picture
- the weather and the time of day stay as they are in the story: no sun in a storm
- change the size often: wide for a new place, close for a strong feeling
- everybody is dressed; write about clothes and faces, never about bodies or skin
- nothing bloody, no weapons that point at somebody
";

fn size(s: &str) -> Option<&'static str> {
    ["wide", "medium", "close"].into_iter().find(|k| s.trim().eq_ignore_ascii_case(k))
}

/// "3 | close | the rower ..." -> 3, close, the rower ...
fn read(line: &str) -> Option<(usize, &'static str, String)> {
    let mut f = line.splitn(3, '|').map(|x| x.trim().trim_matches(['*', '"', '.']));
    let (n, size, see) = (f.next()?.parse().ok()?, size(f.next()?)?, f.next()?);
    let see = see.trim().trim_end_matches('.').to_string();
    // a picture that nobody may paint keeps the words of the stage
    ((4..=45).contains(&see.split_whitespace().count()) && !bare(&see)).then_some((n, size, see))
}

fn question(b: &Storyboard, shots: &[&Shot], from: usize) -> String {
    let mut people: BTreeMap<&str, &str> = BTreeMap::new();
    for f in b.shots.iter().flat_map(|s| &s.who) {
        people.insert(&f.name, &f.look);
    }
    let people: Vec<String> = people.iter().map(|(n, l)| format!("- the {n}: {l}")).collect();
    let list: Vec<String> = shots.iter().enumerate().map(|(i, s)| format!("{}. \"{}\" (now: {})", from + i + 1, s.said, s.see)).collect();
    format!("{ASK}\nTITLE: {}\n\nPEOPLE\n{}\n\nPICTURES (in brackets what the stage has now; make it better)\n{}", b.title, if people.is_empty() { "- nobody".into() } else { people.join("\n") }, list.join("\n"))
}

impl Studio {
    /// The script with words for its pictures. Words that are there stay, unless "all" is wanted.
    pub fn imagine(&self, e: &Episode, raw: &Script, b: &Storyboard, all: bool, go_on: &dyn Fn(&str) -> bool) -> Result<Script> {
        let writer = self.writer.as_ref().context("Nobody writes: choose a writer under Settings, Plug-ins")?;
        ensure!(raw.scenes.iter().all(|s| s.include.is_empty()), "a long video takes the pictures of its parts: describe them there");
        let words = raw.scenes.iter().flat_map(|s| &s.lines).map(|l| l.words.len()).sum::<usize>();
        ensure!(words == b.words.len(), "{}: the story changed in the meantime", e.slug);
        let open: Vec<&Shot> = b.shots.iter().filter(|s| (all || !s.told) && s.word < words).collect();
        let (mut out, mut got) = (raw.clone(), 0);
        for (k, part) in open.chunks(PART).enumerate() {
            let typed = |t: &str| go_on(&format!("Pictures: {} of {}", (k * PART + t.lines().count()).min(open.len()), open.len()));
            let answer = writer.write_live("You are the storyboard artist of a short animated film. You describe pictures for a painter.", &question(b, part, k * PART), &typed)?;
            for (n, size, see) in answer.lines().filter_map(read) {
                let Some(s) = n.checked_sub(k * PART + 1).and_then(|i| part.get(i)) else { continue };
                // a face of nobody is a face of somebody else every time
                let size = if size == "close" && s.size == Size::Wide && s.who.is_empty() { "medium" } else { size };
                order(&mut out, s.word, &Args::from([("see".into(), see), ("shot".into(), size.into())]));
                got += 1;
            }
        }
        ensure!(open.is_empty() || got > 0, "the writer answered, but described no picture");
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_read_or_left_out() {
        assert_eq!(read("3 | Close | \"The rower looks at the black waves.\""), Some((3, "close", "The rower looks at the black waves".into())));
        assert_eq!(read("**4** | wide | a white lighthouse on a rock | far away").map(|x| x.2), Some("a white lighthouse on a rock | far away".into()));
        for bad in ["number | size | picture", "3 | huge | the rower looks at the sea", "3 | wide | a boat", "3 | wide | the naked boy climbs up the chimney", "Here are the pictures:"] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
}
