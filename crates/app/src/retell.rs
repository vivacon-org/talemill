//! A finished story, told again in another language. A plug-in tells it (the one that also translates the
//! subtitles), part by part and with the whole story before its eyes; plain code says what is asked, checks
//! every answer and asks once more for the ones that are wrong (domain/retell.rs).
use crate::Studio;
use crate::wording::unusable;
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;
use studio_domain::album::{TONGUES, Tongue, speaks, tongue};
use studio_domain::ports::Choice;
use studio_domain::retell::{Piece, Place, bare, key, open, put, put_own, room, wrong};
use studio_domain::script::{Script, parse};
use studio_domain::subtitle::numbered;

/// So many texts are asked for in one question.
const BATCH: usize = 24;
/// Everything once, then twice what is wrong.
const ROUNDS: usize = 3;
/// Texts before a part that show how the story is told.
const BEFORE: usize = 24;

fn system(to: &Tongue) -> String {
    let more = if to.code == "vi" {
        " You choose how every person and every animal is called (anh, ông, cô, chú chó, nó...) and never change it; the viewer is always \"bạn\". Numbers in digits have a point for thousands: 143.000. Miles stay \"dặm\"."
    } else {
        ""
    };
    format!(
        "You are a {0} storyteller with a big channel for short, funny, well told videos. You get the script of a finished video and tell it again in {0}, for a voice that reads it aloud. It sounds as if somebody had thought of it in {0}: the words that people really say, the order of words that is natural, a joke that is funny in {0}. Never word for word. Every fact, every name and every number stays. Names of people and places are written as {0} newspapers write them. No word stays in the old language when {0} has one for it.{more}",
        to.english
    )
}

fn about(p: &Piece, to: &Tongue) -> String {
    let most = room(p, to);
    match p.place {
        Place::Title => format!("title of the video, makes people curious, at most {most} letters"),
        Place::About => "description under the video".into(),
        Place::Tags => format!("search words in {}, with commas between them", to.english),
        Place::Thumb => format!("huge words on the cover, keep the \" / \", at most {most} letters"),
        Place::Part => format!("name of a part of the video, at most {most} letters"),
        Place::Shown => format!("written in the picture, at most {most} letters"),
        Place::Said if p.who.is_empty() => format!("said, at most {most} words"),
        Place::Said => format!("said by {}, at most {most} words", p.who),
    }
}

/// For a question about a story that is told in another language than English; "" about all others.
pub(crate) fn in_its_language(story: &str) -> String {
    TONGUES.iter().find(|t| !t.code.is_empty() && t.has(story)).map_or(String::new(), |t| format!("\nThe video is in {0}: everything that you write for it is in natural {0}.\n", t.english))
}

/// "CALL | the clerk | anh nhân viên"
fn calls(answer: &str) -> Vec<String> {
    let line = |l: &str| {
        let f: Vec<&str> = l.trim().trim_start_matches(['*', '-', ' ']).split('|').map(str::trim).collect();
        matches!(f.as_slice(), ["CALL", a, b, ..] if !a.is_empty() && !b.is_empty()).then(|| format!("{} = {}", f[1], f[2..].join(", ")))
    };
    answer.lines().filter_map(line).take(12).collect()
}

fn question(story: &str, to: &Tongue, names: Option<&[String]>, before: &[String], list: &[(&Piece, String)]) -> String {
    let lines: Vec<String> = list.iter().enumerate().map(|(n, (p, why))| format!("{}. ({}{why}) {}", n + 1, about(p, to), p.text)).collect();
    let (form, known) = match names {
        None => ("First at most 10 lines for the people, animals and things that come again and again, how you call them and which small words you use for them:\nCALL | name in the story | in the new language\nThen one line for each text:\n".to_string(), String::new()),
        Some([]) => (String::new(), String::new()),
        Some(n) => (String::new(), format!("THIS IS HOW YOU CALL THEM\n{}\n\n", n.join("\n"))),
    };
    let before = if before.is_empty() { String::new() } else { format!("YOU HAVE TOLD THIS ALREADY, go on in the same way\n{}\n\n", before.join("\n")) };
    format!(
        "THE WHOLE STORY\n{story}\n\n{known}{before}Tell these texts in {}. They come one after the other in the video. A mark like {{1}} stands before a word at which something happens in the picture: put it before the word that means the same, and leave none out. The most words or letters are a limit, because the pictures do not wait; shorter is fine.\n\nAnswer in exactly this form and write nothing else:\n{form}number | text\n\n{}",
        to.english,
        lines.join("\n")
    )
}

impl Studio {
    /// The voice for a story in this language: the wanted one if it speaks it, or one that is like the one
    /// that would have told it, a man for a man.
    pub fn voice_for(&self, language: &str, wanted: &str, before: &str) -> String {
        let all = self.voice.voices();
        let mine: Vec<&Choice> = all.iter().filter(|v| speaks(v, language)).collect();
        if mine.iter().any(|v| v.id == wanted) {
            return wanted.into();
        }
        let woman = all.iter().find(|v| v.id == before).is_some_and(|v| v.about.contains("woman"));
        mine.iter().find(|v| v.about.contains("woman") == woman).or(mine.first()).map(|v| v.id.clone()).unwrap_or_default()
    }

    /// Says at once what would stop the work later.
    pub fn ready_to_tell(&self, language: &str) -> Result<()> {
        let to = tongue(language);
        ensure!(to.code == language, "the studio does not speak this language yet");
        ensure!(self.voice.voices().iter().any(|v| speaks(v, language)), "The voice for {} is not on this computer yet. Get it under Settings, Plug-ins, Vietnamese voice (0.6 GB, free).", to.name);
        ensure!(language.is_empty() || self.translator.is_some() || self.writer.is_some(), "Nobody is there who can tell it in {}. Choose a writer under Settings, Plug-ins.", to.name);
        Ok(())
    }

    /// The same script in this language, with a voice that speaks it. What is in this language already stays
    /// as it is. "say" hears how far it is and answers false to stop.
    pub fn retell(&self, s: &Script, language: &str, voice: &str, say: &dyn Fn(&str) -> bool) -> Result<Script> {
        let to = tongue(language);
        self.ready_to_tell(language)?;
        let mut out = s.clone();
        let all = open(s, to);
        if !all.is_empty() {
            let told = self.told_in(&all, &s.narration(), to, say)?;
            put(&mut out, &told);
        }
        let teller = self.voice_for(language, voice, s.get("voice"));
        // the voice of a language has its own speed; the one of the channel is made for English
        let speed = if to.code == s.get("language") { s.get("speed") } else { to.speed }.to_string();
        for (k, v) in [("language", to.code.to_string()), ("voice", teller), ("speed", speed)] {
            if v.is_empty() {
                out.meta.remove(k);
            } else {
                out.meta.insert(k.into(), v);
            }
        }
        Ok(out)
    }

    /// The same for a video that is in the list.
    pub fn retell_video(&self, channel: &str, slug: &str, language: &str, voice: &str, say: &dyn Fn(&str) -> bool) -> Result<()> {
        let was = self.written(channel, slug)?;
        let mut s = parse(&was.script)?;
        // nobody chose a voice: the one of the channel, if it speaks this language
        let usual = self.channel(channel)?.voice;
        if s.get("voice").is_empty() {
            s.meta.insert("voice".into(), usual.clone());
        }
        let new = self.retell(&s, language, if voice.is_empty() { &usual } else { voice }, say)?;
        self.save_script_after(channel, slug, &new, Some(was.version))?;
        Ok(())
    }

    fn told_in(&self, all: &[Piece], story: &str, to: &Tongue, say: &dyn Fn(&str) -> bool) -> Result<BTreeMap<Piece, String>> {
        let w = self.translator.as_ref().or(self.writer.as_ref()).context("Nobody is there who can tell it in another language. Choose a writer under Settings, Plug-ins.")?;
        let system = system(to);
        let mut out: BTreeMap<Piece, String> = BTreeMap::new();
        let mut names: Option<Vec<String>> = None;
        let mut before: Vec<String> = vec![];
        for (k, part) in all.chunks(BATCH).enumerate() {
            let mut list: Vec<(&Piece, String)> = part.iter().map(|p| (p, String::new())).collect();
            for round in 0..ROUNDS {
                let note = |t: &str| say(&format!("{}: {} of {}{}", to.name, (k * BATCH + if round == 0 { t.lines().count() } else { part.len() }).min(all.len()), all.len(), if round > 0 { ", correcting" } else { "" }));
                ensure!(note(""), "stopped");
                let answer = w.write_live(&system, &question(story, to, names.as_deref(), &before, &list), &note)?;
                names.get_or_insert_with(|| calls(&answer));
                let found = numbered(&answer, list.len());
                if found.iter().all(Option::is_none) {
                    unusable(&format!("the story in {}", to.english), &answer);
                }
                for ((p, _), new) in list.iter().zip(found) {
                    let Some(new) = new else { continue };
                    // the better one stays
                    if out.get(*p).is_none_or(|old| wrong(p, &new, to).len() < wrong(p, old, to).len()) {
                        out.insert((*p).clone(), new);
                    }
                }
                list = part.iter().map(|p| (p, wrong(p, out.get(p).map_or("", String::as_str), to))).filter(|x| !x.1.is_empty()).map(|(p, w)| (p, format!("; your last answer {}", w.join(" and ")))).collect();
                if list.is_empty() {
                    break;
                }
            }
            before.extend(part.iter().filter_map(|p| out.get(p).map(|t| format!("{} = {}", bare(&p.text), bare(t)))));
            before.drain(..before.len().saturating_sub(BEFORE));
        }
        // a card in the old language is a pity, a voice in the old language is a mistake
        let silent = all.iter().filter(|p| p.place == Place::Said && !out.contains_key(p)).count();
        if silent > 0 {
            bail!("{silent} sentences could not be told in {}. Try again, or choose another translator under Settings, Plug-ins.", to.english);
        }
        Ok(out)
    }

    /// The user's own words in another language, in English, so that the rules can choose places, people and
    /// things for them; and for every English text what the user wrote.
    pub fn outline_in_english(&self, outline: &str, say: &dyn Fn(&str) -> bool) -> Result<(String, BTreeMap<String, String>)> {
        let en = tongue("");
        let mut all: Vec<Piece> = vec![];
        let pieces = english_of(outline, &mut |t| {
            let p = Piece { place: Place::Said, who: String::new(), text: t.into() };
            if !en.has(t) && !all.contains(&p) {
                all.push(p);
            }
            t.into()
        });
        if all.is_empty() {
            return Ok((pieces, BTreeMap::new()));
        }
        let told = self.told_in(&all, &pieces, en, say)?;
        let mut own = BTreeMap::new();
        let text = english_of(outline, &mut |t| {
            let Some(new) = told.get(&Piece { place: Place::Said, who: String::new(), text: t.into() }) else { return t.into() };
            let new = one_sentence(new);
            own.insert(key(&new), t.to_string());
            new
        });
        Ok((text, own))
    }

    /// Puts the user's own words back into the script that was staged in English.
    pub fn own_words(&self, s: &mut Script, own: &BTreeMap<String, String>) {
        put_own(s, own);
    }

    /// An idea in another language, in English: the sources and the rules of the studio know English. Without an
    /// answer it stays as it is.
    pub fn in_english(&self, idea: &str) -> String {
        let en = tongue("");
        let Some(w) = self.translator.as_ref().or(self.writer.as_ref()).filter(|_| !en.has(idea)) else { return idea.into() };
        match w.write("You translate into English. You answer with the translation and nothing else.", &format!("Say this idea for a video in English. Names of people, places and events as the English Wikipedia writes them.\n\n{idea}")) {
            Ok(t) if !t.trim().is_empty() && en.has(&t) => t.trim().trim_matches('"').to_string(),
            Ok(t) => {
                unusable("the idea in English", &t);
                idea.into()
            }
            Err(e) => {
                log::warn!("the idea stays in its language: {e:#}");
                idea.into()
            }
        }
    }
}

/// An outline with every text shown to "f", which answers what stands there instead. What belongs to the form
/// stays: "[photo: ...]", "MIA:", and the stars around words that are shown.
fn english_of(outline: &str, f: &mut dyn FnMut(&str) -> String) -> String {
    let mut body = !outline.contains("\n---");
    let line = |l: &str, f: &mut dyn FnMut(&str) -> String| {
        // "*SHOWN* said"
        let parts: Vec<String> = l.split('*').enumerate().map(|(i, x)| if x.trim().is_empty() { x.to_string() } else if i % 2 == 1 { format!("*{}*", f(x.trim())) } else { format!(" {} ", f(x.trim())) }).collect();
        parts.concat().split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let mut out: Vec<String> = vec![];
    for l in outline.lines() {
        let t = l.trim();
        if t == "---" {
            body = true;
            out.push(l.into());
        } else if t.is_empty() || t.starts_with('[') {
            out.push(l.into());
        } else if !body {
            out.push(match t.split_once(':') {
                Some((k @ ("title" | "about"), v)) if !v.trim().is_empty() => format!("{k}: {}", f(v.trim())),
                _ => l.into(),
            });
        } else {
            match t.split_once(':').filter(|(who, _)| who.chars().count() < 16 && who.chars().any(char::is_alphabetic) && !who.chars().any(char::is_lowercase)) {
                Some((who, said)) if !said.trim().is_empty() => out.push(format!("{who}: {}", line(said.trim(), f))),
                _ => out.push(line(t, f)),
            }
        }
    }
    out.join("\n") + "\n"
}

/// One sentence stays one, so that everybody knows which words belong to it.
fn one_sentence(t: &str) -> String {
    let words: Vec<&str> = t.split_whitespace().collect();
    let n = words.len();
    words.iter().enumerate().map(|(i, w)| if i + 1 < n && w.len() > 2 { w.trim_end_matches(['.', '!', '?']) } else { w }).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_words_keep_their_form() {
        let own = "title: Con chó\nown: 1\n---\n[photo: old dog]\nMIA: Chào bạn.\n*GIỎI LẮM* Nó chạy đi.\n\nHết: thật đấy.\n";
        let mut seen = vec![];
        let text = english_of(own, &mut |t| {
            seen.push(t.to_string());
            format!("<{t}>")
        });
        assert_eq!(text, "title: <Con chó>\nown: 1\n---\n[photo: old dog]\nMIA: <Chào bạn.>\n*<GIỎI LẮM>* <Nó chạy đi.>\n\n<Hết: thật đấy.>\n");
        assert_eq!(seen.len(), 5);
        assert_eq!(one_sentence("He ran. It was 5 a.m. today!"), "He ran It was 5 a.m today!");
    }

    #[test]
    fn the_question_says_how_everybody_is_called() {
        let to = tongue("vi");
        let p = Piece { place: Place::Said, who: "clerk".into(), text: "The {1} dog sleeps.".into() };
        let q = question("The dog sleeps.", to, None, &[], &[(&p, String::new())]);
        assert!(q.contains("CALL | name") && q.contains("1. (said by clerk, at most 7 words) The {1} dog sleeps."), "{q}");
        let names = calls("CALL | Owney | chú chó Owney | chú\n**CALL | x\n1 | Con chó");
        assert_eq!(names, ["Owney = chú chó Owney, chú"]);
        let q = question("The dog sleeps.", to, Some(&names), &["a = b".into()], &[(&p, "; your last answer is too long".into())]);
        assert!(!q.contains("CALL |") && q.contains("Owney = chú chó Owney") && q.contains("a = b") && q.contains("your last answer is too long)"), "{q}");
    }
}
