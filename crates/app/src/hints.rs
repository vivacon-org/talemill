//! Who acts in a sentence, how, what appears, and how it sounds: ideas of the writer for the staging.
use crate::Studio;
use crate::wording::{strip_stars, unusable};
use anyhow::{Context, Result, bail};
use studio_domain::acting::{MOODS, Thought};
use studio_domain::catalog::{FACES, Named, POSES};
use studio_domain::script::Script;
use studio_domain::stage::{Hint, sentences};

/// What the writer must know about the moods of a voice.
fn moods() -> String {
    let all: Vec<String> = MOODS.iter().map(|m| format!("{} ({})", m.0, m.2)).collect();
    format!("- mood: how the voice says it: {}\n- word: the ONE word of the sentence that the voice stresses, copied exactly\n", all.join(", "))
}
const LISTEN: &str = "The mood follows the story, not single words: a funny war is not serious, and the last line of a joke is dry.\n";

impl Studio {
    /// Lets the writer propose who acts, how, and what appears, sentence by
    /// sentence. The rules decide wherever it says nothing useful.
    pub fn hints(&self, outline: &str, go_on: &dyn Fn(&str) -> bool) -> Vec<Hint> {
        let all = sentences(outline);
        let mut out = vec![Hint::default(); all.len()];
        let Some(writer) = self.writer.as_ref() else { return out };
        let names = |l: &[Named]| l.iter().map(|x| x.0).collect::<Vec<_>>().join(", ");
        let ask = format!(
            "For every sentence write one line in exactly this form, and nothing else:\nnumber | who | face | pose | thing | mood | word\n\n- who: the one of the people in brackets who acts or reacts\n- face: {}\n- pose: {}\n- thing: ONE object that everybody can draw and that makes this sentence clear, one or two words (camera, money bag, ship, crown, clock...). No people, no animals, no abstract words. Another thing in every line. Write none if nothing fits.\n{}The face and the pose show what the sentence says: bad news is never smiling. {LISTEN}\n",
            names(FACES),
            names(POSES),
            moods()
        );
        for (k, part) in all.chunks(24).enumerate() {
            let list: Vec<String> = part.iter().enumerate().map(|(i, (who, s))| format!("{}. ({who}) {}", i + 1, strip_stars(s).trim())).collect();
            let stopped = std::cell::Cell::new(false);
            let typed = |t: &str| {
                stopped.set(!go_on(&format!("Scene ideas {} of {}", (k * 24 + t.lines().count()).min(all.len()), all.len())));
                !stopped.get()
            };
            let Ok(answer) = writer.write_live("You are the director of a funny animated video with paper figures.", &format!("{ask}{}", list.join("\n")), &typed) else { break };
            for l in answer.lines() {
                let f: Vec<String> = l.split('|').map(|x| x.trim().trim_matches(['*', '.', '(', ')', '"']).to_lowercase()).collect();
                // a small model forgets the end of the line
                let ([n, who, face, pose, thing], more) = match f.as_slice() {
                    [a, b, c, d, e, more @ ..] => ([a, b, c, d, e], more),
                    _ => continue,
                };
                let more = |i: usize| more.get(i).cloned().unwrap_or_default();
                if let Some(h) = n.parse::<usize>().ok().filter(|n| (1..=part.len()).contains(n)).and_then(|n| out.get_mut(k * 24 + n - 1)) {
                    *h = Hint { who: who.clone(), face: face.clone(), pose: pose.clone(), thing: thing.clone(), mood: more(0), word: more(1) };
                }
            }
        }
        out
    }

    /// Asks the writer how the voice says every sentence of a story that is written already.
    pub fn thoughts(&self, s: &Script) -> Result<Vec<Thought>> {
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        let mut out: Vec<Thought> = s.scenes.iter().flat_map(|x| &x.lines).map(|l| Thought { text: l.caption_text(), ..Default::default() }).filter(|t| !t.text.trim().is_empty()).collect();
        let ask = format!("You direct the voice of a storyteller. For every sentence write one line in exactly this form, and nothing else:\nnumber | mood | word\n\n{}{LISTEN}\n", moods());
        let all = out.len();
        let mut said = String::new();
        for part in out.chunks_mut(60) {
            let list: Vec<String> = part.iter().enumerate().map(|(i, t)| format!("{}. {}", i + 1, t.text)).collect();
            let answer = writer.write("You are a voice director. You read the whole story before you decide.", &format!("{ask}THE STORY: {}\n{}", s.get("title"), list.join("\n")))?;
            for l in answer.lines() {
                let f: Vec<&str> = l.split('|').map(|x| x.trim().trim_matches(['*', '.', '(', ')', '"'])).collect();
                let [n, mood, more @ ..] = f.as_slice() else { continue };
                if let Some(t) = n.parse::<usize>().ok().and_then(|n| part.get_mut(n.wrapping_sub(1))) {
                    t.mood = mood.to_lowercase();
                    t.word = more.first().map(|w| w.to_string()).unwrap_or_default();
                }
            }
            said += &answer;
        }
        if out.iter().filter(|t| studio_domain::acting::is_mood(&t.mood)).count() * 2 < all {
            unusable("the moods of the voice", &said);
            bail!("the writer did not follow the form; try again");
        }
        Ok(out)
    }
}
