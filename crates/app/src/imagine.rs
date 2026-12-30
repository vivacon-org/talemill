//! What the pictures of a painted film show, in the words of the writer. The rules know who is there and
//! how they stand; only somebody who has read the story knows what is worth a picture.
use crate::{Episode, Studio};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use studio_domain::earning::bare;
use studio_domain::script::{Args, Script};
use studio_domain::shots::{Shot, Size, WORLD, dress, order, settle};
use studio_domain::storyboard::Storyboard;

/// The painter has not read the story: without these lines everybody in ancient Egypt wears a hoodie.
const WHEN: &str = "First say when and where the story happens, and how its people look there, in lines of exactly this form:
WORLD | the time and the place, then what one sees there: the walls, the light, the dishes, the tools (15 to 40 words)
LOOK | name from the list of people | how this person looks there (12 to 30 words)
ELSEWHERE | number of a picture | the same as WORLD, only for a picture that shows another time or place than the story

- a story of today has only the line WORLD | today, and no LOOK line
- otherwise there is one LOOK line for everybody in the list. The people of the story are people of that time and place: skin, hair, beard, clothes and what they wear on the head are what was usual there, as in a good museum, and never a caricature
- the viewer is one of them: they wake up as somebody of that time, and wear nothing of today
- a man stays a man, a woman a woman, old stays old, heavy stays heavy; everybody has another colour in their clothes, so that nobody is mixed up
- for example: LOOK | the smith | a heavy Viking man with fair skin and a red braided beard, wearing a grey wool tunic with a leather apron and a blue belt
- everybody is fully dressed
- the painter knows the things of today best. So say how a thing looks instead of what it is called: \"small clay bowls with a flame\" and not \"oil lamps\", \"small square holes in the wall\" and not \"windows\"
- skin is fair, light brown, tan, brown or dark brown; other words, like \"olive\", become a green face
- plain words for things that an eye can see; no names of real people, and no words like \"typical\" or \"authentic\"

";

/// So many pictures are asked for at once.
const PART: usize = 30;

const STORY: &str = "Below is a story, cut into numbered pictures.";
const ASK: &str = "For every picture write one line in exactly this form, and nothing else:
number | size | picture

- size: wide (a place, far away), medium (one or two people from the waist up) or close (one face)
- picture: ONE plain sentence of 8 to 25 words: who, what they are doing, where, and what else can be seen
- the painter has not read the story and sees one line at a time: never write \"he\", \"she\", \"again\" or \"the same\"
- call people exactly as in the list below, for example \"the rower\", and never by a real name; at most two of them in one picture
- the painter knows from the list how they look: never write about their age, hair or clothes, and nobody gets older or changes
- only things that exist in the time and at the place of the story: where nobody knows glass, steel or paper, there is none, and a thing of today that the stage has now becomes what people used then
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

/// What the writer says about the whole story.
#[derive(Debug, Default, PartialEq)]
struct Told {
    /// Empty = today.
    world: Option<String>,
    /// (name, how they look)
    looks: Vec<(String, String)>,
    /// (picture, its own time and place)
    elsewhere: Vec<(usize, String)>,
}

fn told(answer: &str) -> Told {
    let mut t = Told::default();
    let good = |s: &str, words: std::ops::RangeInclusive<usize>| words.contains(&s.split_whitespace().count()) && !bare(s);
    for line in answer.lines() {
        let f: Vec<&str> = line.split('|').map(|x| x.trim().trim_matches(['*', '"', '-', ' '])).collect();
        match (f[0].to_uppercase().as_str(), &f[1..]) {
            ("WORLD", [w]) if w.to_lowercase().starts_with("today") => t.world = Some(String::new()),
            ("WORLD", [w]) if good(w, 2..=70) => t.world = Some(w.to_string()),
            // a painter takes it for the colour
            ("LOOK", [who, how]) if good(how, 4..=50) => t.looks.push((who.to_lowercase().trim_start_matches("the ").to_string(), how.trim_end_matches('.').replace("olive skin", "light brown skin").replace("olive-skinned", "light brown skinned"))),
            ("ELSEWHERE", [n, w]) if good(w, 2..=70) => t.elsewhere.extend(n.parse().ok().map(|n| (n, w.to_string()))),
            _ => {}
        }
    }
    // a story of today: everybody stays as they are
    if t.world.as_ref().is_none_or(String::is_empty) {
        t.looks.clear();
    }
    t
}

/// Everybody in the pictures, and how they look.
fn people(b: &Storyboard) -> BTreeMap<String, String> {
    b.shots.iter().flat_map(|s| &s.who).map(|f| (f.name.clone(), f.look.clone())).collect()
}

/// "world" is what is known already; None: the writer says it first.
fn question(b: &Storyboard, people: &BTreeMap<String, String>, world: Option<&str>, shots: &[&Shot], from: usize) -> String {
    let people: Vec<String> = people.iter().map(|(n, l)| format!("- the {n}: {l}")).collect();
    let list: Vec<String> = shots.iter().enumerate().map(|(i, s)| format!("{}. \"{}\" (now: {})", from + i + 1, s.said, s.see)).collect();
    let (first, known) = match world {
        None => (WHEN, String::new()),
        Some("") => ("", String::new()),
        Some(w) => ("", format!("\nWHEN AND WHERE: {w}")),
    };
    // the lines about the story come before those about the pictures
    let gap = if first.is_empty() { " " } else { "\n\n" };
    let known = known + if b.meta.get("language").is_some_and(|l| !l.is_empty()) { "\nThe story is not in English, but the painter knows only English: write every line in English." } else { "" };
    format!("{STORY}{gap}{first}{ASK}\nTITLE: {}{known}\n\nPEOPLE\n{}\n\nPICTURES (in brackets what the stage has now; make it better)\n{}", b.title, if people.is_empty() { "- nobody".into() } else { people.join("\n") }, list.join("\n"))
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
        let (shared, mut people) = (self.shared_cast(), people(b));
        // what somebody wrote stays, unless everything is asked for again
        let mut world = b.meta.get(WORLD).filter(|_| !all).cloned();
        for (k, part) in open.chunks(PART).enumerate() {
            let typed = |t: &str| go_on(&format!("Pictures: {} of {}", (k * PART + t.lines().count()).min(open.len()), open.len()));
            let answer = writer.write_live("You are the storyboard artist of a short animated film. You describe pictures for a painter.", &question(b, &people, world.as_deref(), part, k * PART), &typed)?;
            if world.is_none() {
                let t = told(&answer);
                // an older answer is no longer true
                open.iter().for_each(|s| order(&mut out, s.word, &Args::from([(WORLD.into(), String::new())])));
                for (who, how) in t.looks {
                    if let Some(look) = people.get_mut(&who) {
                        dress(&mut out, &shared, &who, &how);
                        *look = how;
                    }
                }
                for (n, w) in t.elsewhere {
                    if let Some(s) = n.checked_sub(1).and_then(|i| part.get(i)) {
                        order(&mut out, s.word, &Args::from([(WORLD.into(), w)]));
                    }
                }
                settle(&mut out, t.world.as_deref().unwrap_or(""));
                world = Some(t.world.unwrap_or_default());
            }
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
    fn the_story_has_a_time_and_a_place() {
        let t = told("WORLD | Ancient Egypt, mud-brick walls, clay pots\n**LOOK** | The Viewer | an Egyptian man with olive skin, wearing a linen tunic.\nLOOK | the king | a naked man on a golden throne\nELSEWHERE | 7 | Baghdad, a palace of the caliph\n1 | close | the viewer kneads dough on a stone");
        assert_eq!(t.world.as_deref(), Some("Ancient Egypt, mud-brick walls, clay pots"));
        assert_eq!(t.looks, [("viewer".to_string(), "an Egyptian man with light brown skin, wearing a linen tunic".to_string())]);
        assert_eq!(t.elsewhere, [(7, "Baghdad, a palace of the caliph".to_string())]);
        // today everybody stays as they are, and so it is when the writer says nothing
        assert_eq!(told("WORLD | today\nLOOK | the clerk | a man in a grey suit with a tie"), Told { world: Some(String::new()), ..Default::default() });
        assert_eq!(told("1 | close | the viewer kneads dough on a stone"), Told::default());
    }

    #[test]
    fn a_line_is_read_or_left_out() {
        assert_eq!(read("3 | Close | \"The rower looks at the black waves.\""), Some((3, "close", "The rower looks at the black waves".into())));
        assert_eq!(read("**4** | wide | a white lighthouse on a rock | far away").map(|x| x.2), Some("a white lighthouse on a rock | far away".into()));
        for bad in ["number | size | picture", "3 | huge | the rower looks at the sea", "3 | wide | a boat", "3 | wide | the naked boy climbs up the chimney", "Here are the pictures:"] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
}
