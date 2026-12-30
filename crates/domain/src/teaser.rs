//! A teaser: a tall Short that begins like the best chapter of a long video and stops right before the
//! surprise, so that people want to see the rest. Its scenes, its pictures and its voice are those of
//! the long video; only the last words are new, and the first ones when the chapter begins too calmly.
use crate::hook::{Pitch, holds};
use crate::length::QUICK;
use crate::review::plain as words;
use crate::script::{SceneSrc, Script, parse};
use anyhow::{Context, Result};
use std::ops::RangeInclusive;

/// Words of the long video that a teaser shows: enough to care, not enough to know.
const SHOWN: RangeInclusive<usize> = 35..=75;

/// How a teaser can stop. When all of them stop with a question, nobody hears it any more.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct End {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// What the writer hears: where it stops, and what the last words do.
    pub ask: &'static str,
    /// The last words when the writer has no better ones. They are true in every story.
    pub words: &'static str,
    /// How the one who says them looks: face, pose, and a sound before it.
    look: [&'static str; 3],
}

pub const ENDS: [End; 5] = [
    End { id: "question", name: "A question", about: "Somebody asks what everybody wants to know now", ask: "right before the answer. The last words say what is at stake, and then ask a question that only the rest of the video answers", words: "And that was the easy part. How does this end?", look: ["sus", "think", "boom"] },
    End { id: "twist", name: "A twist", about: "What everybody believed is not true", ask: "right before it comes out that something is wrong that everybody believed until now. The last words say that it is wrong, and never what is true", words: "So far everything looks clear. It is not.", look: ["shock", "pointup", "scratch"] },
    End { id: "feeling", name: "An unsaid word", about: "It stops right before somebody says or does what matters most", ask: "right before somebody says or does what nobody there ever forgets. The last words say who is waiting, and for what, quietly and without a joke", words: "The next sentence is the one that stays with you.", look: ["sad", "stand", ""] },
    End { id: "half", name: "Half of the truth", about: "One part is told, the stranger part is missing", ask: "after one part of the answer. The last words say that this was only a part, and that the other part is stranger, but not what it is", words: "That is only half of the story. The other half is stranger.", look: ["smug", "hips", "ding"] },
    End { id: "danger", name: "Danger arrives", about: "It is there, and no time is left", ask: "at the moment when the danger arrives. The last words say how near it is and how little time is left", words: "And that was the quiet part. Now it is here.", look: ["shock", "panic", "boom"] },
];

/// The one with this name; None = the studio chooses.
pub fn end(id: &str) -> Option<End> {
    ENDS.into_iter().find(|e| e.id == id.trim().trim_matches('"').to_lowercase())
}

/// How this teaser stops. The ones from before there was a choice all ask a question.
pub fn end_of(s: &Script) -> End {
    end(s.get("stops")).unwrap_or(ENDS[0])
}

/// Does this script only make people curious about another video?
pub fn is_teaser(s: &Script) -> bool {
    !s.get("full").is_empty() && s.get("length") == QUICK.id
}

/// The lines after which a teaser of this chapter may stop, counted over all scenes. There is always
/// something left that it does not tell.
pub fn stops(chapter: &Script) -> Vec<usize> {
    let lines: Vec<_> = chapter.scenes.iter().flat_map(|s| &s.lines).collect();
    let mut words = 0;
    let sums: Vec<usize> = lines.iter().map(|l| { words += l.words.len(); words }).collect();
    // two or three words alone are mostly the surprise itself: "Machine guns."
    let whole = |i: usize| lines[i].words.len() > 3 && lines[i].words.last().is_some_and(|w| w.text.ends_with(['.', '!', '?', '"']));
    let last = lines.len().saturating_sub(1);
    let v: Vec<usize> = (0..last).filter(|i| SHOWN.contains(&sums[*i]) && whole(*i)).collect();
    // a very short chapter, or one with very long lines
    if v.is_empty() && last > 0 { vec![(0..last).rev().find(|i| sums[*i] <= *SHOWN.end()).unwrap_or(0)] } else { v }
}

/// Where code would stop: before the story turns, or as late as possible.
pub fn usual_stop(chapter: &Script) -> Option<usize> {
    let lines: Vec<_> = chapter.scenes.iter().flat_map(|s| &s.lines).collect();
    let all = stops(chapter);
    let turns = |i: &&usize| lines.get(**i + 1).and_then(|l| l.words.first()).is_some_and(|w| ["but", "then", "until", "suddenly"].contains(&w.text.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric())));
    all.iter().rev().find(turns).or(all.last()).copied()
}

/// The scenes of a chapter up to this line.
fn until(chapter: &Script, stop: usize) -> Vec<SceneSrc> {
    let (mut out, mut before) = (vec![], 0);
    for s in &chapter.scenes {
        let mut s = s.clone();
        let n = s.lines.len();
        s.lines.truncate((stop + 1).saturating_sub(before));
        before += n;
        let done = before > stop;
        if done && let Some(l) = s.lines.last_mut() {
            // silence, and then the question
            l.pause = l.pause.clamp(0.35, 0.6);
        }
        out.push(s);
        if done {
            break;
        }
    }
    out
}

/// What a teaser is made of.
pub struct Cut<'a> {
    /// The long video as it is written down, and its name in the channel.
    pub long: &'a Script,
    pub slug: &'a str,
    pub chapter: &'a Script,
    pub stop: usize,
    /// Who asks the question in the end: a character of the studio.
    pub host: &'a str,
    pub hook: &'a str,
    pub end: End,
    pub cliff: &'a str,
    pub pitch: &'a Pitch,
}

/// Nobody hears the same last words twice in a row.
const LEADS: [&str; 4] = ["The full video has the answer.", "The full video shows how it ends.", "You find out in the full video.", "The rest is in the full video."];

/// Words that cannot be mistaken for cues.
fn plain(t: &str) -> String {
    t.replace(['{', '}', '"', '*', '[', ']', '<', '>', '|', ';', '~', '^', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Was most of this sentence said in the other one?
fn repeats(new: &str, said: &str) -> bool {
    let (a, b) = (words(said), words(new));
    !b.is_empty() && b.iter().filter(|w| a.contains(w)).count() * 5 >= b.len() * 3
}

pub fn cut(c: &Cut) -> Result<Script> {
    let mut s = c.chapter.clone();
    s.scenes = until(c.chapter, c.stop);
    let first: Vec<String> = s.scenes.iter().flat_map(|x| &x.lines).map(|l| l.caption_text()).collect();
    let hook = plain(c.hook);
    // the writer likes to repeat the first sentence of the chapter
    if !hook.is_empty() && !holds(&first) && !first.iter().take(3).any(|s| repeats(&hook, s))
        && let Some(line) = parse(&format!("title: X\n---\n== paper\n{hook}\n"))?.scenes.remove(0).lines.into_iter().next()
    {
        s.scenes.first_mut().context("the chapter is empty")?.lines.insert(0, line);
    }
    // the last scene: somebody asks what everybody wants to know now, and not what was just said
    let cliff = plain(c.cliff);
    let mut asked: Vec<&str> = cliff.split_inclusive(['.', '!', '?']).map(str::trim).filter(|x| !x.is_empty() && !first.iter().any(|s| repeats(x, s))).collect();
    let asks = c.end.id == "question";
    if if asks { !asked.iter().any(|x| x.ends_with('?')) } else { asked.is_empty() } {
        asked.push("What happens now?");
    }
    // only a question has an answer
    let leads = &LEADS[usize::from(!asks)..];
    let lead = leads[c.slug.len().wrapping_add(c.stop) % leads.len()];
    let [face, pose, sound] = c.end.look;
    let sound = if sound.is_empty() { String::new() } else { format!("{{!{sound}}} ") };
    let card = plain(c.long.get("title")).to_uppercase();
    let host = c.host;
    let end = format!("title: X\n---\n== rays color=purple cut=whip\n@ {host}#host c face={face} pose={pose} s=0.8\n{sound}{}\n{{host face=shock pose=pointup; +label#full c.top dy=-90 text=\"THE FULL VIDEO\"; \"{card}\" c.mid dy=-250}} {lead} (0.9)\n", asked.join(" "));
    s.scenes.append(&mut parse(&end)?.scenes);
    for (k, v) in &c.long.cast {
        s.cast.entry(k.clone()).or_insert(v.clone());
    }
    // the chapter was heard and seen as the long video wants it
    for k in ["shape", "formats", "hook", "posted", "teaser", "series"] {
        s.meta.remove(k);
    }
    for k in ["style", "voice", "speed", "language", "captions", "ambience", "own"] {
        if !c.long.get(k).is_empty() {
            s.meta.insert(k.into(), c.long.get(k).into());
        }
    }
    s.meta.remove("thumb");
    c.pitch.put(&mut s);
    for (k, v) in [("about", plain(c.cliff)), ("length", QUICK.id.into()), ("full", c.slug.into()), ("stops", c.end.id.into())] {
        s.meta.insert(k.into(), v);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::length::{estimate, format};
    use crate::storyboard::Aspect;

    /// Twelve lines of eight words, two in every scene.
    fn chapter(turn: usize) -> Script {
        let line = |i: usize| if i == turn { "But then the birds came back at night." } else { "The army drove to the farm with trucks." };
        let scenes: String = (0..6).map(|k| format!("== city\n@ major#a l\n{}\n{} {{\"BANG\" c.top}} (0.1)\n\n", line(2 * k), line(2 * k + 1))).collect();
        parse(&format!("title: Birds\nabout: Old.\ntags: emu\nmusic: tune\nshape: list\nformats: wide\nstyle: old\n---\n{scenes}")).unwrap()
    }

    #[test]
    fn it_stops_before_the_story_turns() {
        assert_eq!(stops(&chapter(99)), [4, 5, 6, 7, 8]);
        assert_eq!(usual_stop(&chapter(99)), Some(8), "as late as possible");
        assert_eq!(usual_stop(&chapter(7)), Some(6), "before the turn");
        let short = parse("title: X\n---\n== city\nOne two.\nThree four.\n").unwrap();
        assert_eq!((stops(&short), usual_stop(&short)), (vec![0], Some(0)), "the end is never told");
        assert_eq!(usual_stop(&parse("title: X\n---\n== city\nOne two.\n").unwrap()), None);
    }

    #[test]
    fn a_teaser_shows_the_beginning_and_asks_the_question() {
        let long = parse("title: Ten \"Bad\" Ideas\nstyle: ink\nvoice: af_heart\nlength: long\n---\n== rays\nHello there.\n\n<< birds\n").unwrap();
        let (chapter, pitch) = (chapter(7), Pitch { title: "They Came Back at Night".into(), thumb: "TOO LATE|TO RUN".into() });
        let c = Cut { long: &long, slug: "ten-bad-ideas", chapter: &chapter, stop: 6, host: "you", end: ENDS[0], hook: "Two guns against {20,000} birds.", cliff: "They had one night left. Who won?", pitch: &pitch };
        let s = cut(&c).unwrap();
        assert!(is_teaser(&s) && !is_teaser(&long) && !is_teaser(&chapter));
        assert_eq!((format(&s), s.scenes.len()), (Aspect::Tall, 5));
        let told = s.narration();
        assert!(told.starts_with("Two guns against 20,000 birds. The army drove"), "{told}");
        assert!(!told.contains("But then") && told.contains("They had one night left. Who won?") && told.ends_with("full video."), "{told}");
        assert!((18.0..45.0).contains(&estimate(&s)), "{}", estimate(&s));
        for (k, v) in [("title", "They Came Back at Night"), ("thumb", "auto \"TOO LATE|TO RUN\""), ("style", "ink"), ("voice", "af_heart"), ("music", "tune"), ("tags", "emu"), ("full", "ten-bad-ideas"), ("shape", ""), ("formats", "")] {
            assert_eq!(s.get(k), v, "{k}");
        }
        // it can be written down and read again
        assert_eq!(parse(&crate::script::print(&s)).unwrap().narration(), told);
        // the first sentence is not said twice, and the surprise is not told
        assert!(cut(&Cut { hook: "The army drove to a farm with trucks!", ..Cut { long: &long, slug: "x", chapter: &chapter, stop: 6, host: "you", end: ENDS[0], hook: "", cliff: "Who won?", pitch: &pitch } }).unwrap().narration().starts_with("The army drove to the farm"));
        let again = cut(&Cut { cliff: "The army drove to the farm with all trucks. Who won?", ..Cut { long: &long, slug: "x", chapter: &chapter, stop: 6, host: "you", end: ENDS[0], hook: "", cliff: "", pitch: &pitch } }).unwrap();
        assert!(!again.narration().contains("all trucks") && again.narration().contains("Who won?"), "the end does not repeat what was shown");
        let again = cut(&Cut { cliff: "Who drove to the farm with trucks?", ..Cut { long: &long, slug: "x", chapter: &chapter, stop: 6, host: "you", end: ENDS[0], hook: "", cliff: "", pitch: &pitch } }).unwrap();
        assert!(again.narration().contains("What happens now?"), "there is always a question");
        let told = parse(&crate::script::print(&chapter).replacen("The army drove to the farm with trucks. {", "Machine guns. {", 9)).unwrap();
        assert_eq!(stops(&told), [6, 7, 8, 10], "never after two words");
        // the other ends need no question, and nobody says that there is an answer
        for e in ENDS {
            let s = cut(&Cut { end: e, cliff: e.words, ..Cut { long: &long, slug: "x", chapter: &chapter, stop: 6, host: "you", end: ENDS[0], hook: "", cliff: "", pitch: &pitch } }).unwrap();
            let told = s.narration();
            assert!(told.contains(e.words) && end_of(&s) == e && told.contains('?') == (e.id == "question"), "{told}");
            assert!(e.id == "question" || !told.contains("answer"), "{told}");
        }
        assert_eq!((end(" Twist"), end("banana"), end_of(&long).id), (Some(ENDS[1]), None, "question"));
        // a chapter that begins with a hook keeps it
        let strong = parse(&crate::script::print(&chapter).replacen("The army drove to the farm with trucks.", "The war was lost in nine days, sir.", 1)).unwrap();
        assert!(cut(&Cut { chapter: &strong, ..c }).unwrap().narration().starts_with("The war was lost"));
    }
}
